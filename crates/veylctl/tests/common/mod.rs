//! A small fake `veyld` on a real Unix socket, and a runner for the binary.
#![allow(dead_code)]

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use veyl_proto::{ErrorBody, ErrorCode, Request, Response};

pub const BIN: &str = env!("CARGO_BIN_EXE_veylctl");

pub struct Fake {
    pub runtime: tempfile::TempDir,
    pub requests: Arc<Mutex<Vec<Request>>>,
}

impl Fake {
    /// Serves the user socket. `handler` writes the answer of each request.
    pub fn user(handler: impl Fn(&Request, &mut UnixStream) + Send + Sync + 'static) -> Self {
        Self::serve(veyl_proto::paths::user_socket, handler)
    }

    pub fn agent(handler: impl Fn(&Request, &mut UnixStream) + Send + Sync + 'static) -> Self {
        Self::serve(veyl_proto::paths::agent_socket, handler)
    }

    fn serve(
        path: fn(&Path) -> PathBuf,
        handler: impl Fn(&Request, &mut UnixStream) + Send + Sync + 'static,
    ) -> Self {
        let runtime = tempfile::tempdir().unwrap();
        let socket = path(runtime.path());
        std::fs::create_dir_all(socket.parent().unwrap()).unwrap();
        let listener = UnixListener::bind(&socket).unwrap();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = requests.clone();
        let handler = Arc::new(handler);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let (seen, handler) = (seen.clone(), handler.clone());
                std::thread::spawn(move || {
                    let reader = BufReader::new(stream.try_clone().unwrap());
                    for line in reader.lines() {
                        let Ok(line) = line else { break };
                        let request: Request = serde_json::from_str(&line).unwrap();
                        seen.lock().unwrap().push(request.clone());
                        handler(&request, &mut stream);
                    }
                });
            }
        });
        Self { runtime, requests }
    }

    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(BIN);
        command
            .args(args)
            .env("XDG_RUNTIME_DIR", self.runtime.path())
            .stdin(Stdio::null());
        command
    }

    pub fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    pub fn methods(&self) -> Vec<String> {
        let requests = self.requests.lock().unwrap();
        requests.iter().map(|r| r.method.clone()).collect()
    }

    pub fn params(&self, method: &str) -> Value {
        let requests = self.requests.lock().unwrap();
        let found = requests.iter().find(|r| r.method == method);
        found
            .unwrap_or_else(|| panic!("no {method}"))
            .params
            .clone()
    }
}

pub fn send(stream: &mut UnixStream, message: &impl serde::Serialize) {
    let mut line = serde_json::to_vec(message).unwrap();
    line.push(b'\n');
    // The client may already be gone.
    let _ = stream.write_all(&line);
}

pub fn ok(stream: &mut UnixStream, request: &Request, result: Value) {
    send(stream, &Response::ok(&request.id, result));
}

pub fn err(stream: &mut UnixStream, request: &Request, code: ErrorCode, message: &str) {
    send(
        stream,
        &Response::err(&request.id, ErrorBody::new(code, message)),
    );
}

pub fn event(stream: &mut UnixStream, seq: u64, kind: &str, payload: Value) {
    send(
        stream,
        &json!({"v": 1, "seq": seq, "type": kind, "payload": payload}),
    );
}

pub fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

pub fn code(output: &Output) -> i32 {
    output.status.code().unwrap()
}
