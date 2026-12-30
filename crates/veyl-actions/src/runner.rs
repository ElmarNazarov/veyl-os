//! Starts other programs, always from an argument vector.

use crate::{ActionError, Result};
use async_trait::async_trait;
use std::{
    ffi::OsString,
    io,
    path::PathBuf,
    process::Stdio,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::Command,
    task::JoinHandle,
};
use veyl_proto::ErrorCode;

const MAX_OUTPUT: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    pub program: OsString,
    pub args: Vec<OsString>,
    /// Added to the environment of the daemon.
    pub env: Vec<(OsString, OsString)>,
    pub cwd: Option<PathBuf>,
    pub timeout: Duration,
}

impl CommandSpec {
    pub fn new(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            env: Vec::new(),
            cwd: None,
            timeout: Duration::from_secs(60),
        }
    }

    pub fn arg(mut self, arg: impl Into<OsString>) -> Self {
        self.args.push(arg.into());
        self
    }

    pub fn args<T: Into<OsString>>(mut self, args: impl IntoIterator<Item = T>) -> Self {
        self.args.extend(args.into_iter().map(Into::into));
        self
    }

    pub fn env(mut self, key: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.env.push((key.into(), value.into()));
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Program and arguments as text, for tests and comparisons.
    pub fn argv(&self) -> Vec<String> {
        std::iter::once(&self.program)
            .chain(&self.args)
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandOutput {
    /// Exit code, `None` if a signal ended the program.
    pub status: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl CommandOutput {
    pub fn success(&self) -> bool {
        self.status == Some(0)
    }

    pub fn check(self, what: &str) -> Result<Self> {
        if self.success() {
            Ok(self)
        } else {
            Err(ActionError::from_stderr(what, &self.stderr))
        }
    }
}

#[async_trait]
pub trait CommandRunner: Send + Sync {
    /// Runs to the end. Dropping the future or reaching the timeout stops the
    /// program and its children; a timeout gives `ErrorKind::TimedOut`.
    async fn run(&self, cmd: CommandSpec) -> io::Result<CommandOutput>;
    /// Starts a program that lives on by itself.
    async fn spawn_detached(&self, cmd: CommandSpec) -> io::Result<()>;
}

/// Runs a command and names the missing tool if it is not installed.
pub async fn run(runner: &dyn CommandRunner, cmd: CommandSpec) -> Result<CommandOutput> {
    let program = cmd.program.to_string_lossy().into_owned();
    runner.run(cmd).await.map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => ActionError::new(
            ErrorCode::Unsupported,
            format!("{program} is not installed"),
        ),
        io::ErrorKind::TimedOut => {
            ActionError::new(ErrorCode::Timeout, format!("{program} took too long"))
        }
        _ => ActionError::from(error),
    })
}

pub struct SystemRunner;

/// Kills the whole process group unless the program ended by itself. Killing
/// only bubblewrap would leave the sandboxed programs running.
struct GroupGuard(Option<rustix::process::Pid>);

impl Drop for GroupGuard {
    fn drop(&mut self) {
        if let Some(group) = self.0 {
            let _ = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
        }
    }
}

fn command(spec: &CommandSpec) -> Command {
    let mut command = Command::new(&spec.program);
    command
        .args(&spec.args)
        .envs(spec.env.iter().map(|(key, value)| (key, value)))
        .stdin(Stdio::null())
        .process_group(0);
    if let Some(cwd) = &spec.cwd {
        command.current_dir(cwd);
    }
    command
}

/// Keeps reading until the pipe closes, so a program that outlives the command
/// never blocks on a full pipe. Only the first `MAX_OUTPUT` bytes are kept.
fn collect(
    mut pipe: impl AsyncRead + Send + Unpin + 'static,
) -> (Arc<Mutex<Vec<u8>>>, JoinHandle<()>) {
    let kept = Arc::new(Mutex::new(Vec::new()));
    let sink = kept.clone();
    let task = tokio::spawn(async move {
        let mut chunk = [0; 8192];
        while let Ok(n @ 1..) = pipe.read(&mut chunk).await {
            let mut sink = sink.lock().unwrap_or_else(|e| e.into_inner());
            let room = MAX_OUTPUT.saturating_sub(sink.len());
            sink.extend_from_slice(&chunk[..n.min(room)]);
        }
    });
    (kept, task)
}

#[async_trait]
impl CommandRunner for SystemRunner {
    async fn run(&self, spec: CommandSpec) -> io::Result<CommandOutput> {
        let mut child = command(&spec)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut guard = GroupGuard(
            child
                .id()
                .and_then(|id| rustix::process::Pid::from_raw(id as i32)),
        );
        let (stdout, out_task) = collect(child.stdout.take().expect("stdout is piped"));
        let (stderr, err_task) = collect(child.stderr.take().expect("stderr is piped"));

        let status = tokio::time::timeout(spec.timeout, child.wait())
            .await
            .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))??;
        guard.0 = None;

        // A background child may hold the pipes open for as long as it runs.
        let _ = tokio::time::timeout(Duration::from_millis(500), async {
            let _ = tokio::join!(out_task, err_task);
        })
        .await;
        let text = |bytes: Arc<Mutex<Vec<u8>>>| {
            String::from_utf8_lossy(&bytes.lock().unwrap_or_else(|e| e.into_inner())).into_owned()
        };
        Ok(CommandOutput {
            status: status.code(),
            stdout: text(stdout),
            stderr: text(stderr),
        })
    }

    async fn spawn_detached(&self, spec: CommandSpec) -> io::Result<()> {
        let mut child = command(&spec)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        tokio::spawn(async move { child.wait().await });
        Ok(())
    }
}

type Reply = Box<dyn Fn(&CommandSpec) -> io::Result<CommandOutput> + Send + Sync>;

/// Records commands instead of running them. A command without a matching rule
/// succeeds with empty output.
#[derive(Default)]
pub struct FakeRunner {
    calls: Mutex<Vec<CommandSpec>>,
    rules: Mutex<Vec<(String, Reply)>>,
}

impl FakeRunner {
    pub fn new() -> Self {
        Self::default()
    }

    /// Answers commands whose arguments, joined by spaces, contain `needle`.
    /// The newest matching rule wins.
    pub fn on(
        &self,
        needle: &str,
        reply: impl Fn(&CommandSpec) -> io::Result<CommandOutput> + Send + Sync + 'static,
    ) {
        let mut rules = self.rules.lock().expect("no test panicked");
        rules.insert(0, (needle.to_owned(), Box::new(reply)));
    }

    pub fn fail(&self, needle: &str, stderr: &str) {
        let output = CommandOutput {
            status: Some(1),
            stderr: stderr.to_owned(),
            ..Default::default()
        };
        self.on(needle, move |_| Ok(output.clone()));
    }

    pub fn succeed(&self, needle: &str, stdout: &str) {
        let output = CommandOutput {
            status: Some(0),
            stdout: stdout.to_owned(),
            ..Default::default()
        };
        self.on(needle, move |_| Ok(output.clone()));
    }

    pub fn calls(&self) -> Vec<Vec<String>> {
        let calls = self.calls.lock().expect("no test panicked");
        calls.iter().map(CommandSpec::argv).collect()
    }
}

#[async_trait]
impl CommandRunner for FakeRunner {
    async fn run(&self, cmd: CommandSpec) -> io::Result<CommandOutput> {
        let line = cmd.argv().join(" ");
        self.calls
            .lock()
            .expect("no test panicked")
            .push(cmd.clone());
        let rules = self.rules.lock().expect("no test panicked");
        match rules.iter().find(|(needle, _)| line.contains(needle)) {
            Some((_, reply)) => reply(&cmd),
            None => Ok(CommandOutput {
                status: Some(0),
                ..Default::default()
            }),
        }
    }

    async fn spawn_detached(&self, cmd: CommandSpec) -> io::Result<()> {
        self.run(cmd).await.map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn timeout_stops_the_whole_process_group() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("marker");
        let script = format!("(sleep 1; touch {}) & wait", marker.display());
        let cmd = CommandSpec::new("bash")
            .args(["-c", &script])
            .timeout(Duration::from_millis(200));
        let error = SystemRunner.run(cmd).await.unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        tokio::time::sleep(Duration::from_millis(1200)).await;
        assert!(!marker.exists());
    }
}
