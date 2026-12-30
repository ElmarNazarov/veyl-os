//! Runs a fake agent in the real sandbox.

use std::fs;
use std::io::Write;
use std::os::unix::{fs::PermissionsExt, net::UnixListener};
use std::process::Command;
use std::time::Duration;
use veyl_agent::{Agent, AgentEvent, ChatKind, RunSpec};
use veyl_proto::{ErrorCode, Language};

/// Reports what it can see, then waits for SIGINT and notes it in the project.
const FAKE: &str = r#"#!/usr/bin/bash
trap 'echo stopped > note; exit 0' INT
seen=""
for path in "$HOME/private.txt" "$VEYLD" "$HOME/Projects/web/index.html" "$AGENT" /run/veyl/mcp.json; do
  [ -e "$path" ] && seen="$seen ${path##*/}"
done
echo '{"type":"assistant","message":{"content":[{"type":"text","text":"'"$seen"'"}]}}'
while :; do sleep 0.05; done
"#;

fn namespaces_work() -> bool {
    Command::new("bwrap")
        .args(["--ro-bind", "/", "/", "--unshare-pid", "--proc", "/proc"])
        .arg("/usr/bin/true")
        .output()
        .is_ok_and(|output| output.status.success())
}

#[tokio::test]
async fn hides_home_and_user_socket_and_passes_sigint() {
    if !namespaces_work() {
        // Written directly, because the test runner hides println.
        let _ = writeln!(
            std::io::stderr(),
            "SKIPPED sandbox test: no user namespaces here"
        );
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    let project = home.join("Projects/web");
    let sockets = root.path().join("run/veyl");
    fs::create_dir_all(&project).unwrap();
    fs::create_dir_all(sockets.join("agent")).unwrap();
    fs::write(home.join("private.txt"), "private").unwrap();
    fs::write(project.join("index.html"), "page").unwrap();
    let user_socket = sockets.join("veyld.sock");
    let agent_socket = sockets.join("agent/agent.sock");
    let _user = UnixListener::bind(&user_socket).unwrap();
    let _agent = UnixListener::bind(&agent_socket).unwrap();
    let claude = root.path().join("claude");
    let script = FAKE
        .replace("$VEYLD", user_socket.to_str().unwrap())
        .replace("$AGENT", agent_socket.to_str().unwrap());
    fs::write(&claude, script).unwrap();
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();

    let agent = Agent {
        claude,
        bwrap: "/usr/bin/bwrap".into(),
        home,
        grace: Duration::from_secs(2),
    };
    let mut run = agent
        .start(RunSpec {
            run_id: "r".into(),
            chat_kind: ChatKind::Project {
                path: project.clone(),
            },
            prompt: "x".into(),
            resume_session: None,
            agent_socket,
            token: "t".into(),
            lang: Language::En,
        })
        .unwrap();

    let seen = run.events.recv().await.unwrap();
    assert_eq!(
        seen,
        AgentEvent::Text(" index.html agent.sock mcp.json".into())
    );
    run.cancel();
    let end = run.events.recv().await;
    assert!(matches!(
        end,
        Some(AgentEvent::Failed {
            kind: ErrorCode::Cancelled,
            ..
        })
    ));
    assert_eq!(
        fs::read_to_string(project.join("note")).unwrap(),
        "stopped\n"
    );
}
