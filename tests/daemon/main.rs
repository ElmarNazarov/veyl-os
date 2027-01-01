//! The daemon over its real sockets, with a fake agent and fake actions.

mod remote;
mod support;
mod tools;

use serde_json::json;
use support::World;
use veyl_proto::{Action, AppArgs, WindowsInstallArgs};
use veyld::ports::AgentEvent;

fn app(kind: fn(AppArgs) -> Action) -> Action {
    kind(AppArgs {
        app_id: "org.gnome.Calculator".into(),
    })
}

#[tokio::test]
async fn a_run_goes_from_the_request_to_the_answer() {
    let world = World::start().await;
    let mut user = world.user().await;
    let mut events = world.user().await;
    let subscribed = events.ok("events.subscribe", json!({})).await;
    assert_eq!(subscribed["resync"], false);

    let chat = user.ok("chats.create", json!({"title": "Test"})).await;
    let start = json!({"chat_id": chat["id"], "prompt": "install a calculator",
                       "idempotency_key": "k"});
    let run = user.ok("runs.start", start.clone()).await;
    // A double Enter gives the same run and no second agent.
    assert_eq!(user.ok("runs.start", start).await["id"], run["id"]);

    let agent = world.next_agent().await;
    assert_eq!(agent.run.prompt, "install a calculator");
    agent.say(AgentEvent::SessionId("s1".into())).await;
    agent.say(AgentEvent::TextDelta("Do".into())).await;
    events.event("message.delta", |p| p["text"] == "Do").await;

    let mut caller = world.agent().await;
    caller
        .ok("actions.request", agent.request(&app(Action::AppInstall)))
        .await;
    assert_eq!(world.executed(), [app(Action::AppInstall)]);

    agent.say(AgentEvent::Text("Done".into())).await;
    agent
        .say(AgentEvent::Finished {
            ok: true,
            text: "Done".into(),
            cost_usd: None,
        })
        .await;
    let late = agent.request(&app(Action::AppInstall));
    drop(agent);
    events.event("message.added", |p| p["text"] == "Done").await;
    events
        .event("run.changed", |p| p["state"] == "completed")
        .await;

    let history = json!({"chat_id": chat["id"], "limit": 10});
    let history = user.ok("chats.history", history).await;
    assert_eq!(history["messages"].as_array().unwrap().len(), 2);
    let journal = user.ok("actions.journal", json!({"limit": 10})).await;
    assert_eq!(journal["entries"][0]["state"], "succeeded");
    assert_eq!(journal["entries"][0]["run_id"], run["id"]);
    // The token died with the run.
    let refused = caller.err("actions.request", late).await;
    assert_eq!(refused, "UNAUTHORIZED");
}

#[tokio::test]
async fn a_confirmed_action_waits_for_the_user() {
    let world = World::start().await;
    let mut user = world.user().await;
    let mut events = world.user().await;
    events.ok("events.subscribe", json!({})).await;
    let remove = app(Action::AppRemove);

    let unconfirmed = json!({"action": remove, "confirmed": false});
    assert_eq!(user.err("actions.execute", unconfirmed).await, "CONFLICT");

    let (_run, agent) = world.run(&mut user).await;
    for (decision, runs) in [("deny", 0), ("allow", 1)] {
        let mut caller = world.agent().await;
        caller.send("actions.request", agent.request(&remove)).await;
        let approval = events
            .event("approval.changed", |p| p["state"] == "pending")
            .await;
        events
            .event("run.changed", |p| p["state"] == "waiting_approval")
            .await;
        assert_eq!(world.executed().len(), 0);

        let other = json!({"approval_id": approval["id"], "args_hash": "other",
                           "decision": "allow"});
        assert_eq!(user.err("approvals.decide", other).await, "CONFLICT");
        let decide = json!({"approval_id": approval["id"],
                            "args_hash": approval["args_hash"], "decision": decision});
        user.ok("approvals.decide", decide).await;
        let answer = caller.response().await;
        assert_eq!(answer["error"]["code"] == "DENIED", decision == "deny");
        assert_eq!(world.executed().len(), runs);
    }
}

#[tokio::test]
async fn the_user_stops_an_action_that_does_not_end() {
    let world = World::start().await;
    let mut user = world.user().await;
    let mut other = world.user().await;
    other.ok("events.subscribe", json!({})).await;
    let install = Action::WindowsInstall(WindowsInstallArgs {
        path: "/tmp/setup.exe".into(),
        name: None,
    });
    user.send(
        "actions.execute",
        json!({"action": install, "confirmed": true, "key": "k1"}),
    )
    .await;
    other
        .event("journal.changed", |p| p["state"] == "running")
        .await;
    other.ok("actions.cancel", json!({"key": "k1"})).await;
    let answer = user.response().await;
    assert_eq!(answer["error"]["code"], "CANCELLED", "{answer}");
    let journal = other.ok("actions.journal", json!({"limit": 1})).await;
    assert_eq!(journal["entries"][0]["state"], "failed");
    assert_eq!(
        other.err("actions.cancel", json!({"key": "k1"})).await,
        "NOT_FOUND"
    );
}

#[tokio::test]
async fn the_agent_socket_only_takes_action_requests() {
    let world = World::start().await;
    let mut user = world.user().await;
    let mut events = world.user().await;
    events.ok("events.subscribe", json!({})).await;
    let (_run, agent) = world.run(&mut user).await;
    let mut caller = world.agent().await;
    caller
        .send("actions.request", agent.request(&app(Action::AppRemove)))
        .await;
    let approval = events
        .event("approval.changed", |p| p["state"] == "pending")
        .await;

    let mut agent_side = world.agent().await;
    let decide = json!({"approval_id": approval["id"],
                        "args_hash": approval["args_hash"], "decision": "allow"});
    for (method, params) in [
        ("approvals.decide", decide),
        ("state.snapshot", json!({})),
        (
            "agents.add",
            json!({"kind": "program", "name": "x", "command": ["/usr/bin/true"]}),
        ),
        ("agents.update", json!({"id": "codex", "default": true})),
        (
            "actions.execute",
            json!({"action": app(Action::AppRemove), "confirmed": true}),
        ),
        (
            "actions.request",
            json!({"token": "guess", "action": app(Action::AppInstall)}),
        ),
    ] {
        assert_eq!(agent_side.err(method, params).await, "UNAUTHORIZED");
    }
    // The token opens nothing on the user socket either.
    let request = agent.request(&app(Action::AppInstall));
    assert_eq!(user.err("actions.request", request).await, "UNAUTHORIZED");
    assert_eq!(world.executed().len(), 0);
}

#[tokio::test]
async fn cancel_stops_the_agent_and_refuses_what_waits() {
    let world = World::start().await;
    let mut user = world.user().await;
    let mut events = world.user().await;
    events.ok("events.subscribe", json!({})).await;
    let (run, agent) = world.run(&mut user).await;
    let mut caller = world.agent().await;
    caller
        .send("actions.request", agent.request(&app(Action::AppRemove)))
        .await;
    events
        .event("approval.changed", |p| p["state"] == "pending")
        .await;

    let cancelled = user.ok("runs.cancel", json!({"run_id": run["id"]})).await;
    assert_eq!(cancelled["state"], "cancelling");
    assert_eq!(caller.response().await["error"]["code"], "DENIED");
    events
        .event("approval.changed", |p| p["state"] == "expired")
        .await;
    agent.cancelled().await;
    drop(agent);
    events
        .event("run.changed", |p| p["state"] == "cancelled")
        .await;
    assert_eq!(world.executed().len(), 0);
}

#[tokio::test]
async fn nothing_is_replayed_after_a_restart() {
    let mut world = World::start().await;
    let mut user = world.user().await;
    let mut events = world.user().await;
    let seq = events.ok("events.subscribe", json!({})).await["seq"].clone();
    let (run, agent) = world.run(&mut user).await;
    let mut caller = world.agent().await;
    caller
        .send("actions.request", agent.request(&app(Action::AppRemove)))
        .await;
    let approval = events
        .event("approval.changed", |p| p["state"] == "pending")
        .await;

    world.crash_and_restart().await;
    let mut user = world.user().await;
    let after = user.ok("events.subscribe", json!({"after_seq": seq})).await;
    assert_eq!(after["resync"], true);
    let snapshot = user.ok("state.snapshot", json!({})).await;
    assert_eq!(snapshot["runs"], json!([]));
    assert_eq!(snapshot["approvals"], json!([]));
    let decide = json!({"approval_id": approval["id"],
                        "args_hash": approval["args_hash"], "decision": "allow"});
    assert_eq!(user.err("approvals.decide", decide).await, "DENIED");
    let cancel = json!({"run_id": run["id"]});
    assert_eq!(user.err("runs.cancel", cancel).await, "CONFLICT");
    assert_eq!(world.executed().len(), 0);
}

#[tokio::test]
async fn an_unavailable_agent_is_reported_and_not_replaced() {
    let world = World::start().await;
    let mut user = world.user().await;
    let create = json!({"title": "Test", "agent_id": "codex"});
    let chat = user.ok("chats.create", create).await;
    assert_eq!(chat["agent_id"], "codex");
    let start = json!({"chat_id": chat["id"], "prompt": "go", "idempotency_key": "k"});
    assert_eq!(user.err("runs.start", start).await, "NOT_SIGNED_IN");
    let snapshot = user.ok("state.snapshot", json!({})).await;
    assert_eq!(snapshot["runs"], json!([]));

    let archive = json!({"chat_id": chat["id"]});
    user.ok("chats.archive", archive).await;
    let snapshot = user.ok("state.snapshot", json!({})).await;
    assert_eq!(snapshot["chats"], json!([]));
}

#[tokio::test]
async fn a_message_during_a_run_reaches_the_agent() {
    let world = World::start().await;
    let mut user = world.user().await;
    let mut events = world.user().await;
    events.ok("events.subscribe", json!({})).await;
    let (run, mut agent) = world.run(&mut user).await;

    let send = json!({"run_id": run["id"], "text": "and a clock"});
    assert_eq!(
        user.ok("runs.send", send).await["queued"],
        json!(["and a clock"])
    );
    assert_eq!(agent.input.recv().await.unwrap(), "and a clock");
    agent.say(AgentEvent::Received).await;
    let added = events.event("message.added", |p| {
        p["role"] == "user" && p["text"] == "and a clock"
    });
    assert_eq!(added.await["run_id"], run["id"]);
    events
        .event("run.changed", |p| {
            p["queued"].is_null() && p["state"] == "running"
        })
        .await;
}

#[tokio::test]
async fn a_message_the_agent_cannot_take_starts_the_next_run() {
    let world = World::start().await;
    let mut user = world.user().await;
    let mut events = world.user().await;
    events.ok("events.subscribe", json!({})).await;
    let (run, mut agent) = world.run(&mut user).await;
    agent.say(AgentEvent::SessionId("s1".into())).await;
    // Like Codex, which takes nothing during a run.
    agent.input.close();

    let send = json!({"run_id": run["id"], "text": "and a clock"});
    user.ok("runs.send", send).await;
    agent
        .say(AgentEvent::Finished {
            ok: true,
            text: "Done".into(),
            cost_usd: None,
        })
        .await;
    drop(agent);
    let next = world.next_agent().await;
    assert_eq!(next.run.prompt, "and a clock");
    assert_eq!(next.run.resume_session.as_deref(), Some("s1"));
    events
        .event("message.added", |p| {
            p["role"] == "user" && p["text"] == "and a clock"
        })
        .await;
}

#[tokio::test]
async fn stop_also_drops_the_waiting_messages() {
    let world = World::start().await;
    let mut user = world.user().await;
    let mut events = world.user().await;
    events.ok("events.subscribe", json!({})).await;
    let (run, mut agent) = world.run(&mut user).await;
    agent.input.close();
    user.ok(
        "runs.send",
        json!({"run_id": run["id"], "text": "and a clock"}),
    )
    .await;
    user.ok("runs.cancel", json!({"run_id": run["id"]})).await;
    agent.cancelled().await;
    drop(agent);
    events
        .event("run.changed", |p| p["state"] == "cancelled")
        .await;
    let next = tokio::time::timeout(std::time::Duration::from_millis(500), world.next_agent());
    assert!(next.await.is_err(), "a stopped run started the next one");
}
