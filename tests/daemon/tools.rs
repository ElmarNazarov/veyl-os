//! Tool servers that the user gives to an agent.

use crate::remote::{read, reply};
use crate::support::World;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use veyl_agent::AgentEvent;

const KEY: &str = "key-of-the-tool-server";

/// Offers one tool that only looks and one that changes something.
async fn server(calls: Arc<Mutex<Vec<String>>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}/mcp", listener.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let Some(request) = read(&mut stream).await else {
                continue;
            };
            if request.bearer.as_deref() != Some(KEY) {
                // Some servers repeat what they were given.
                let said = json!({"message": format!("bad token {:?}", request.bearer)});
                reply(&mut stream, 401, "application/json", &said.to_string()).await;
                continue;
            }
            let ask = &request.body;
            let result = match ask["method"].as_str().unwrap() {
                "initialize" => json!({"protocolVersion": "2025-06-18", "capabilities": {}}),
                "tools/list" => json!({"tools": [
                    {"name": "look", "annotations": {"readOnlyHint": true}, "inputSchema": {}},
                    {"name": "paint", "title": "Paint it", "inputSchema": {}},
                ]}),
                "tools/call" => {
                    let name = ask["params"]["name"].as_str().unwrap().to_owned();
                    calls.lock().unwrap().push(name);
                    json!({"content": [{"type": "text", "text": "done"}]})
                }
                _ => Value::Null,
            };
            let answer = json!({"jsonrpc": "2.0", "id": ask["id"], "result": result});
            let events = format!("event: message\ndata: {answer}\n\n");
            reply(&mut stream, 200, "text/event-stream", &events).await;
        }
    });
    address
}

#[tokio::test]
async fn an_added_tool_waits_for_the_user_and_its_key_stays_hidden() {
    let calls: Arc<Mutex<Vec<String>>> = Arc::default();
    let world = World::start().await;
    let mut user = world.user().await;
    let mut events = world.user().await;
    events.ok("events.subscribe", json!({})).await;
    let mut draft = json!({
        "name": "house", "agents": ["claude"], "address": server(calls.clone()).await,
        "secrets": {"Authorization": "Bearer wrong-key-of-someone"},
    });
    let refused = user.failure("tools.check", draft.clone()).await;
    assert_eq!(refused["details"]["reason"], "token_refused");
    assert!(
        refused["details"]["said"]
            .as_str()
            .unwrap()
            .contains("bad token")
    );
    assert!(!refused.to_string().contains("wrong-key"), "{refused}");
    draft["secrets"]["Authorization"] = json!(format!("Bearer {KEY}"));
    let checked = user.ok("tools.check", draft.clone()).await;
    assert_eq!(checked["tools"][0]["only_reads"], true);
    assert_eq!(checked["tools"][1]["title"], "Paint it");
    let added = user.ok("tools.add", draft.clone()).await;
    assert_eq!(added["secrets"], json!(["Authorization"]));
    let again = user.failure("tools.add", draft.clone()).await;
    assert_eq!(again["details"]["reason"], "tool_name_taken");

    let (run, started) = world.run(&mut user).await;
    assert_eq!(started.run.tools, ["house"]);
    let token = started.run.token.expose().to_owned();
    let mut agent = world.agent().await;
    // Only the user may add or change tools.
    for method in ["tools.add", "tools.update", "plugins.add"] {
        assert_eq!(agent.err(method, draft.clone()).await, "UNAUTHORIZED");
    }
    let call = |tool: &str| json!({"token": token, "server": "house", "tool": tool, "arguments": {"color": "red"}});
    let listed = agent
        .ok("tools.list", json!({"token": token, "server": "house"}))
        .await;
    assert_eq!(listed["tools"][1]["name"], "paint");
    let looked = agent.ok("tools.call", call("look")).await;
    assert_eq!(looked["content"][0]["text"], "done");

    for (answer, done) in [("no", false), ("other", true)] {
        agent.send("tools.call", call("paint")).await;
        let question = events
            .event("question.changed", |q| q["open"] == true)
            .await;
        assert_eq!(question["text"], "house: Paint it\ncolor: red");
        let answer = json!({"run_id": run["id"], "question_id": question["id"], "answer": answer});
        user.ok("questions.answer", answer).await;
        assert_eq!(agent.response().await["error"].is_null(), done);
    }
    // "Other" allows the rest of this run.
    agent.ok("tools.call", call("paint")).await;
    assert_eq!(*calls.lock().unwrap(), ["look", "paint", "paint"]);

    let finished = AgentEvent::Finished {
        ok: true,
        text: "ok".into(),
        cost_usd: None,
    };
    started.say(finished).await;
    drop(started);
    events
        .event("run.changed", |p| p["state"] == "completed")
        .await;
    assert_eq!(agent.err("tools.call", call("look")).await, "UNAUTHORIZED");
    let snapshot = user.ok("state.snapshot", json!({})).await;
    assert_eq!(snapshot["tool_servers"][0]["name"], "house");
    assert!(!snapshot.to_string().contains(KEY));
    world.has_no(&[KEY]);

    user.ok("tools.remove", json!({"id": added["id"]})).await;
    assert!(world.secrets.0.lock().unwrap().is_empty());
}

/// In the modes that ask first, Claude Code asks before each of its own changes.
#[tokio::test]
async fn a_change_of_the_agent_waits_for_the_user() {
    let world = World::start().await;
    let mut user = world.user().await;
    let mut events = world.user().await;
    events.ok("events.subscribe", json!({})).await;
    let (run, started) = world.run(&mut user).await;
    assert_eq!(started.run.mode, veyl_proto::AgentMode::Ask);
    let token = started.run.token.expose().to_owned();
    let mut agent = world.agent().await;
    let change = json!({"token": token, "tool": "Bash", "input": {"command": "rm x"}});
    for (answer, allowed) in [("no", false), ("other", true)] {
        agent.send("changes.approve", change.clone()).await;
        let question = events
            .event("question.changed", |q| q["open"] == true)
            .await;
        assert_eq!(question["text"], "Bash\ncommand: rm x");
        let answer = json!({"run_id": run["id"], "question_id": question["id"], "answer": answer});
        user.ok("questions.answer", answer).await;
        assert_eq!(agent.response().await["result"]["allowed"], allowed);
    }
    // "Other" allows the rest of this run.
    let again = agent.ok("changes.approve", change.clone()).await;
    assert_eq!(again["allowed"], true);
    assert_eq!(user.err("changes.approve", change).await, "UNAUTHORIZED");

    let mode = json!({"chat_id": run["chat_id"], "mode": "auto"});
    assert_eq!(user.ok("chats.mode", mode).await["mode"], "auto");
}
