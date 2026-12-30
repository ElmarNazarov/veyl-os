//! Runs a fake agent in the real sandbox.

use std::fs;
use std::io::Write;
use std::os::unix::{fs::PermissionsExt, net::UnixListener};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use veyl_agent::{Agent, AgentEvent, ChatKind, RunHandle, RunSpec, claude_config_dir};
use veyl_proto::{ErrorCode, Language};

struct Desk {
    root: tempfile::TempDir,
    project: PathBuf,
    user_socket: PathBuf,
    agent_socket: PathBuf,
    _listeners: [UnixListener; 2],
}

impl Desk {
    /// `None` where bubblewrap cannot work, as in a default container.
    fn new() -> Option<Self> {
        let works = Command::new("bwrap")
            .args(["--ro-bind", "/", "/", "--unshare-pid", "--proc", "/proc"])
            .arg("/usr/bin/true")
            .output()
            .is_ok_and(|output| output.status.success());
        if !works {
            // Written directly, because the test runner hides println.
            let _ = writeln!(
                std::io::stderr(),
                "SKIPPED sandbox test: no user namespaces here"
            );
            return None;
        }
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("home/Projects/web");
        let sockets = root.path().join("run/veyl");
        fs::create_dir_all(&project).unwrap();
        fs::create_dir_all(sockets.join("agent")).unwrap();
        let user_socket = sockets.join("veyld.sock");
        let agent_socket = sockets.join("agent/agent.sock");
        Some(Self {
            _listeners: [&user_socket, &agent_socket].map(|path| UnixListener::bind(path).unwrap()),
            root,
            project,
            user_socket,
            agent_socket,
        })
    }

    fn home(&self) -> PathBuf {
        self.root.path().join("home")
    }

    fn start(&self, chat_kind: ChatKind, script: &str) -> RunHandle {
        let claude = self.root.path().join("claude");
        fs::write(&claude, format!("#!/usr/bin/bash\n{script}")).unwrap();
        fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
        let agent = Agent {
            claude,
            bwrap: "/usr/bin/bwrap".into(),
            home: self.home(),
            grace: Duration::from_secs(2),
        };
        let spec = RunSpec {
            run_id: "r".into(),
            chat_kind,
            prompt: "x".into(),
            resume_session: None,
            agent_socket: self.agent_socket.clone(),
            token: "t".into(),
            lang: Language::En,
        };
        agent.start(spec).unwrap()
    }

    fn in_project(&self) -> ChatKind {
        ChatKind::Project {
            path: self.project.clone(),
        }
    }
}

#[tokio::test]
async fn hides_home_and_user_socket_and_passes_sigint() {
    let Some(desk) = Desk::new() else { return };
    fs::write(desk.home().join("private.txt"), "private").unwrap();
    fs::write(desk.project.join("index.html"), "page").unwrap();
    let script = r#"
trap 'echo stopped > note; exit 0' INT
seen=""
for path in "$HOME/private.txt" "$VEYLD" index.html "$AGENT" /run/veyl/mcp.json; do
  [ -e "$path" ] && seen="$seen ${path##*/}"
done
echo '{"type":"assistant","message":{"content":[{"type":"text","text":"'"$seen"'"}]}}'
while :; do sleep 0.05; done
"#
    .replace("$VEYLD", desk.user_socket.to_str().unwrap())
    .replace("$AGENT", desk.agent_socket.to_str().unwrap());

    let mut run = desk.start(desk.in_project(), &script);
    let seen = run.events.recv().await.unwrap();
    let expected = " index.html agent.sock mcp.json";
    assert_eq!(seen, AgentEvent::Text(expected.into()));
    run.cancel();
    let end = run.events.recv().await;
    assert!(matches!(
        end,
        Some(AgentEvent::Failed {
            kind: ErrorCode::Cancelled,
            ..
        })
    ));
    let note = fs::read_to_string(desk.project.join("note")).unwrap();
    assert_eq!(note, "stopped\n");
}

#[tokio::test]
async fn a_run_cannot_change_what_a_later_run_executes() {
    let Some(desk) = Desk::new() else { return };
    let plant = r#"
cd "$CLAUDE_CONFIG_DIR"
mkdir -p hooks plugins skills projects/assistant
for file in settings.json .config.json .claude.json hooks/x plugins/x skills/x \
  projects/assistant/x "$CLAUDE_SECURESTORAGE_CONFIG_DIR/plugins/x" \
  "projects/$CLAUDE_CODE_PROJECT_DIR_NAME/session" \
  "$CLAUDE_SECURESTORAGE_CONFIG_DIR/.credentials.json"; do
  echo planted > "$file"
done
echo '{"type":"result","is_error":false,"result":"planted"}'
"#;
    let look = r#"
cd "$CLAUDE_CONFIG_DIR"
found=$(grep -rl planted . | sort | tr '\n' ' ')
echo '{"type":"result","is_error":false,"result":"'"$found"'"}'
"#;
    // The credentials must stay writable, and transcripts stay in their project.
    let credentials = "./credentials/store/.credentials.json ";
    for (chat, script, expected) in [
        (desk.in_project(), plant, "planted"),
        (ChatKind::Assistant, look, credentials),
    ] {
        let end = desk.start(chat, script).events.recv().await;
        assert!(
            matches!(&end, Some(AgentEvent::Finished { text, .. }) if text == expected),
            "{end:?}"
        );
    }
    // Sign-in and status run outside the sandbox and read this folder directly.
    let folder = claude_config_dir(&desk.home());
    for file in [
        "settings.json",
        ".config.json",
        "hooks",
        "plugins",
        "skills",
    ] {
        assert!(!folder.join(file).exists(), "{file}");
    }
    let state = fs::read_to_string(folder.join(".claude.json")).unwrap_or_default();
    assert!(!state.contains("planted"));
    assert_eq!(mode(&folder), 0o700);
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}
