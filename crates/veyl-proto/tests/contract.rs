use serde_json::json;
use veyl_proto::*;

fn parse(value: serde_json::Value) -> serde_json::Result<Action> {
    serde_json::from_value(value)
}

#[test]
fn every_action_survives_a_round_trip_under_its_documented_name() {
    use Policy::{Automatic, Confirm};
    let cases = [
        (
            json!({"type":"app.search","args":{"query":"calculator"}}),
            Automatic,
        ),
        (json!({"type":"app.list","args":{}}), Automatic),
        (
            json!({"type":"app.launch","args":{"app_id":"org.gnome.Calculator"}}),
            Automatic,
        ),
        (
            json!({"type":"app.install","args":{"app_id":"org.gnome.Calculator"}}),
            Automatic,
        ),
        (
            json!({"type":"app.remove","args":{"app_id":"org.gnome.Calculator"}}),
            Confirm,
        ),
        (
            json!({"type":"windows.install","args":{"path":"/home/u/setup.exe"}}),
            Confirm,
        ),
        (
            json!({"type":"appearance.set","args":{"theme":"light","glass":"solid"}}),
            Automatic,
        ),
        (
            json!({"type":"settings.set","args":{"key":"dock_autohide","value":true}}),
            Automatic,
        ),
        (
            json!({"type":"project.create","args":{"name":"Site"}}),
            Automatic,
        ),
        (
            json!({"type":"project.open","args":{"project_id":"p1"}}),
            Automatic,
        ),
        (json!({"type":"system.update","args":{}}), Confirm),
        (json!({"type":"system.rollback","args":{}}), Confirm),
    ];
    for (value, policy) in cases {
        let action = parse(value.clone()).unwrap_or_else(|e| panic!("{value}: {e}"));
        assert_eq!(serde_json::to_value(&action).unwrap(), value);
        assert_eq!(action.policy(), policy, "{value}");
    }
}

#[test]
fn unknown_actions_fields_and_settings_are_rejected() {
    for value in [
        json!({"type":"shell.run","args":{"command":"id"}}),
        json!({"type":"app.install","args":{"app_id":"a.b.C","system":true}}),
        json!({"type":"app.install","args":{"app_id":"a.b.C"},"approved":true}),
        json!({"type":"settings.set","args":{"key":"sudo","value":true}}),
        json!({"type":"settings.set","args":{"key":"dock_autohide","value":"yes"}}),
        json!({"type":"appearance.set","args":{"theme":"neon"}}),
    ] {
        assert!(parse(value.clone()).is_err(), "accepted {value}");
    }
}

#[test]
fn hash_is_stable_and_covers_the_arguments() {
    let install = |id: &str| Action::AppInstall(AppArgs { app_id: id.into() });
    let remove = Action::AppRemove(AppArgs {
        app_id: "a.b.C".into(),
    });
    assert_eq!(install("a.b.C").hash(), install("a.b.C").hash());
    assert_eq!(install("a.b.C").hash().len(), 64);
    assert_ne!(install("a.b.C").hash(), install("a.b.D").hash());
    assert_ne!(install("a.b.C").hash(), remove.hash());
}

#[test]
fn finished_runs_never_change_state() {
    use RunState::*;
    let all = [
        Queued,
        Starting,
        Running,
        WaitingApproval,
        Cancelling,
        Completed,
        Failed,
        Cancelled,
        Interrupted,
    ];
    for from in all.into_iter().filter(|s| s.is_final()) {
        for to in all {
            assert!(!from.can_become(to), "{from:?} -> {to:?}");
        }
    }
    assert!(Running.can_become(WaitingApproval) && WaitingApproval.can_become(Running));
    assert!(!Queued.can_become(Completed));
}

#[test]
fn errors_use_the_documented_codes() {
    let body = ErrorBody::new(ErrorCode::Network, "offline");
    assert_eq!(
        serde_json::to_value(&body).unwrap(),
        json!({"code":"NETWORK","message":"offline","retryable":true})
    );
    assert_eq!(ErrorCode::NotSignedIn.to_string(), "NOT_SIGNED_IN");
}

#[test]
fn a_sandbox_can_bind_the_agent_folder_without_the_user_socket() {
    let run = std::path::Path::new("/run/user/1000");
    let agent_dir = paths::agent_socket(run).parent().unwrap().to_owned();
    assert!(!paths::user_socket(run).starts_with(agent_dir));
}
