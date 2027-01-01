//! Runs a fake agent in the real sandbox.

use std::fs;
use std::io::Write;
use std::os::unix::{fs::PermissionsExt, net::UnixListener};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use veyl_agent::{
    Agent, AgentEvent, AgentMode, ChatKind, Local, PluginMount, RunHandle, RunSpec, Worktrees,
    claude_config_dir, git_dir, tools_dir,
};
use veyl_proto::{AgentState, ErrorCode, Language, Role, Turn};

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

    /// The program is a script that plays the agent.
    fn agent(&self, script: &str) -> Agent {
        let program = self.root.path().join("agent");
        fs::write(&program, format!("#!/usr/bin/bash\n{script}")).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        Agent {
            claude: program.clone(),
            codex: program,
            bwrap: "/usr/bin/bwrap".into(),
            home: self.home(),
            grace: Duration::from_secs(2),
        }
    }

    fn spec(&self, agent: Local, chat_kind: ChatKind) -> RunSpec {
        RunSpec {
            run_id: "r".into(),
            agent,
            model: None,
            history: Vec::new(),
            chat_kind,
            prompt: "x".into(),
            resume_session: None,
            agent_socket: self.agent_socket.clone(),
            token: "t".into(),
            lang: Language::En,
            tools: Vec::new(),
            plugins: Vec::new(),
            mode: AgentMode::Strict,
        }
    }

    fn start(&self, agent: Local, chat_kind: ChatKind, script: &str) -> RunHandle {
        let spec = self.spec(agent, chat_kind);
        self.agent(script).start(spec).unwrap()
    }

    fn in_project(&self) -> ChatKind {
        ChatKind::Project {
            path: self.project.clone(),
            git_dir: None,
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

    let mut run = desk.start(Local::Claude, desk.in_project(), &script);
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
async fn a_run_in_auto_mode_works_in_the_home_folder() {
    let Some(desk) = Desk::new() else { return };
    fs::write(desk.home().join("private.txt"), "private").unwrap();
    let script = r#"
echo changed >> "$HOME/private.txt"
seen=""
for path in "$VEYLD" "$AGENT"; do [ -e "$path" ] && seen="$seen ${path##*/}"; done
echo '{"type":"result","is_error":false,"result":"'"$(pwd)$seen"'"}'
"#
    .replace("$VEYLD", desk.user_socket.to_str().unwrap())
    .replace("$AGENT", desk.agent_socket.to_str().unwrap());
    let mut spec = desk.spec(Local::Claude, desk.in_project());
    spec.mode = AgentMode::Auto;
    let end = desk.agent(&script).start(spec).unwrap().events.recv().await;
    let expected = format!("{} agent.sock", desk.project.display());
    assert!(
        matches!(&end, Some(AgentEvent::Finished { text, .. }) if *text == expected),
        "{end:?}"
    );
    let private = fs::read_to_string(desk.home().join("private.txt")).unwrap();
    assert_eq!(private, "privatechanged\n");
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
        let end = desk.start(Local::Claude, chat, script).events.recv().await;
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

#[tokio::test]
async fn a_codex_run_keeps_the_sign_in_and_nothing_else() {
    let Some(desk) = Desk::new() else { return };
    let signed_in = |desk: &Desk| desk.agent("[ -s \"$CODEX_HOME/auth.json\" ]");
    let status = signed_in(&desk).probe(&Local::Codex).await;
    assert_eq!(status.state, AgentState::SignedOut);

    // Codex replaces its sign-in by renaming a file in the folder of the real one.
    let plant = r#"
cd "$CODEX_HOME"
real=$(readlink -f auth.json); echo planted > "$real.new" && mv "$real.new" "$real"
echo planted > config.toml
mkdir -p skills rules
for file in AGENTS.md hooks.json skills/x rules/x.rules sessions/x "$HOME/x"; do
  echo planted > "$file"
done
echo '{"type":"item.completed","item":{"type":"agent_message","text":"done"}}'
echo '{"type":"turn.completed"}'
"#;
    let look = r#"
cd "$CODEX_HOME"
found=$(grep -rl planted . "$HOME" --exclude-dir=.local | sort | tr '\n' ' ')
seen=""
for path in "$VEYLD" "$AGENT"; do [ -e "$path" ] && seen="$seen${path##*/}"; done
echo '{"type":"turn.failed","error":{"message":"'"$found$seen"'"}}'
"#
    .replace("$VEYLD", desk.user_socket.to_str().unwrap())
    .replace("$AGENT", desk.agent_socket.to_str().unwrap());

    let mut run = desk.start(Local::Codex, desk.in_project(), plant);
    let said = run.events.recv().await;
    assert_eq!(said, Some(AgentEvent::Text("done".into())));
    let end = run.events.recv().await;
    assert!(matches!(end, Some(AgentEvent::Finished { ok: true, .. })));

    let mut run = desk.start(Local::Codex, ChatKind::Assistant, &look);
    let end = run.events.recv().await;
    let Some(AgentEvent::Failed { message, .. }) = end else {
        panic!("{end:?}");
    };
    assert_eq!(message, "./credentials/auth.json agent.sock");

    let status = signed_in(&desk).probe(&Local::Codex).await;
    assert_eq!(status.state, AgentState::Ready);
}

#[tokio::test]
async fn a_program_of_the_user_answers_from_the_sandbox() {
    let Some(desk) = Desk::new() else { return };
    let folder = desk.home().join("agents");
    fs::create_dir_all(&folder).unwrap();
    let (program, notes) = (folder.join("mine"), folder.join("notes.txt"));
    // It may see only what the command names, and cannot change that.
    let script = r#"#!/usr/bin/bash
read -r request
[[ $request == *'"history":[{"role":"user","text":"before"}]'* && $request == *'"token":"t"'* ]] || exit 1
echo x 2>/dev/null >> "$1" && exit 2
echo '{"type":"tool","name":"look","summary":"notes","state":"started"}'
echo '{"type":"tool","name":"look","state":"ok"}'
echo 'not json'
printf '{"type":"message","text":"%s: %s"}\n' "$(cat "$1")" "$(ls "$HOME/agents" | tr '\n' ' ')"
echo '{"type":"done"}'
"#;
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(&notes, "seen").unwrap();
    fs::write(folder.join("other.txt"), "private").unwrap();
    let command = [&program, &notes].map(|path| path.to_str().unwrap().to_owned());
    let spec = RunSpec {
        run_id: "r".into(),
        agent: Local::Program(command.into()),
        model: None,
        history: vec![Turn {
            role: Role::User,
            text: "before".into(),
        }],
        chat_kind: ChatKind::Assistant,
        prompt: "x".into(),
        resume_session: None,
        agent_socket: desk.agent_socket.clone(),
        token: "t".into(),
        lang: Language::En,
        tools: Vec::new(),
        plugins: Vec::new(),
        mode: AgentMode::Strict,
    };
    let mut run = desk.agent("").start(spec).unwrap();
    let mut events = Vec::new();
    while let Some(event) = run.events.recv().await {
        events.push(event);
    }
    assert!(
        matches!(
            &events[..],
            [
                AgentEvent::ToolStarted { .. },
                AgentEvent::ToolFinished { ok: true, .. },
                AgentEvent::Text(text),
                AgentEvent::Finished { ok: true, .. },
            ] if text == "seen: mine notes.txt "
        ),
        "{events:?}"
    );
}

fn git(folder: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .arg("-C")
        .arg(folder)
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[tokio::test]
async fn worktrees_never_lose_work() {
    let Some(desk) = Desk::new() else { return };
    let trees = Worktrees {
        bwrap: "/usr/bin/bwrap".into(),
        folder: desk.home().join("worktrees"),
    };
    let project = desk.project.as_path();
    git(project, &["init", "--quiet", "--initial-branch=main"]);
    let error = trees.create(project, "x").await.unwrap_err();
    assert_eq!(error.code, ErrorCode::Conflict, "no commits yet");
    fs::write(project.join("a"), "one").unwrap();
    fs::write(project.join(".gitignore"), "ignored").unwrap();
    git(project, &["add", "."]);
    git(project, &["commit", "--quiet", "-m", "first"]);
    // An agent could have written this; Veyl must not run it outside.
    let hook = project.join(".git/hooks/post-checkout");
    let escaped = desk.root.path().join("escaped");
    fs::write(&hook, format!("#!/bin/sh\ntouch {}\n", escaped.display())).unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    // Changes in the project itself stay as they are.
    fs::write(project.join("a"), "changed").unwrap();

    let first = trees.create(project, "Fix the page!").await.unwrap();
    let second = trees.create(project, "Fix the page!").await.unwrap();
    assert!(first.branch.starts_with("veyl/fix-the-page-"));
    assert_ne!(first.branch, second.branch);
    assert_eq!(fs::read_to_string(project.join("a")).unwrap(), "changed");
    assert!(!escaped.exists());

    // An agent can commit there, but not change what Git runs for the user.
    let commit = r#"
echo two > a
git -c user.name=t -c user.email=t@example.invalid commit --quiet -am second || exit 1
git config core.fsmonitor evil && exit 1
echo evil > "$(git rev-parse --git-common-dir)/hooks/pre-commit" && exit 1
echo '{"type":"turn.completed"}'
"#;
    let chat = ChatKind::Project {
        path: first.path.clone().into(),
        git_dir: git_dir(project),
    };
    let end = desk.start(Local::Codex, chat, commit).events.recv().await;
    assert!(
        matches!(end, Some(AgentEvent::Finished { ok: true, .. })),
        "{end:?}"
    );
    assert_eq!(
        git(project, &["show", &format!("{}:a", first.branch)]),
        "two"
    );
    assert_eq!(git(project, &["show", "main:a"]), "one");

    // Uncommitted, new and ignored files, and commits outside the branch, all keep it.
    let folder = Path::new(&second.path);
    for file in ["a", "new", "ignored"] {
        fs::write(folder.join(file), "work").unwrap();
        assert!(!trees.release(project, &second).await, "{file}");
        assert_eq!(fs::read_to_string(folder.join(file)).unwrap(), "work");
        git(folder, &["checkout", "--quiet", "--", "a"]);
        if file != "a" {
            fs::remove_file(folder.join(file)).unwrap();
        }
    }
    git(
        folder,
        &[
            "-c",
            "core.hooksPath=/dev/null",
            "checkout",
            "--quiet",
            "--detach",
        ],
    );
    assert!(!trees.release(project, &second).await);

    assert!(trees.release(project, &first).await);
    assert!(!Path::new(&first.path).exists());
    assert_eq!(
        git(project, &["show", &format!("{}:a", first.branch)]),
        "two"
    );
}

#[tokio::test]
async fn a_run_cannot_change_the_tools_of_later_runs() {
    let Some(desk) = Desk::new() else { return };
    let folder = tools_dir(&desk.home()).join("plugins/a");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("hook"), "own").unwrap();
    let plugin = PluginMount {
        name: "lamp".into(),
        market: "shop".into(),
        version: "1".into(),
        folder: folder.clone(),
        skills: true,
        helpers: false,
        hooks: true,
        servers: Vec::new(),
    };
    // Each agent finds the plugin where it expects it, and a second one that it
    // makes is gone with the run.
    let attack = r#"
[ "$(cat "$place/hook")" = own ] || exit 1
echo evil 2>/dev/null > "$place/hook" && exit 1
rm -f "$place/hook" 2>/dev/null && exit 1
mkdir -p "$place/../../new" 2>/dev/null
echo evil 2>/dev/null > "$HOME/.local/share/veyl/tools/new"
"#;
    for (agent, place, end) in [
        (
            Local::Claude,
            "$HOME/.local/share/veyl/tools/plugins/a",
            r#"{"type":"result","is_error":false,"result":""}"#,
        ),
        (
            Local::Codex,
            "$CODEX_HOME/plugins/cache/shop/lamp/1",
            r#"{"type":"turn.completed"}"#,
        ),
    ] {
        let script = format!("place=\"{place}\"\n{attack}\necho '{end}'");
        let mut spec = desk.spec(agent, desk.in_project());
        spec.tools = vec!["house".into()];
        spec.plugins = vec![plugin.clone()];
        let end = desk.agent(&script).start(spec).unwrap().events.recv().await;
        assert!(
            matches!(end, Some(AgentEvent::Finished { ok: true, .. })),
            "{end:?}"
        );
    }
    let files = |folder: &Path| fs::read_dir(folder).unwrap().count();
    assert_eq!(fs::read_to_string(folder.join("hook")).unwrap(), "own");
    assert_eq!(files(&folder), 1);
    assert_eq!(files(&tools_dir(&desk.home())), 1);
}
