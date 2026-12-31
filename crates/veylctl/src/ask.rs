//! `veylctl ask`: one request in a new assistant chat, followed to its end.

use std::collections::HashSet;
use std::io::Write;

use serde_json::{Value, json};
use veyl_proto::{Approval, ApprovalState, Chat, Message, Question, Role, Run, RunState};

use crate::agents::find;
use crate::client::{Connection, Failure};
use crate::commands::{describe, parse};
use crate::text::{safe, safe_line};

const TITLE_CHARS: usize = 60;

pub async fn ask(agent: Option<&str>, prompt: &str, json_output: bool) -> Result<(), Failure> {
    if prompt.trim().is_empty() {
        return Err(Failure::Usage("the request is empty".into()));
    }
    let mut commands = Connection::user().await?;
    let title: String = prompt
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(TITLE_CHARS)
        .collect();
    let mut new = json!({"title": title});
    if let Some(agent) = agent {
        new["agent_id"] = json!(find(&mut commands, agent).await?.id);
    }
    let chat: Chat = parse(commands.call("chats.create", new).await?)?;
    // Subscribe before the run starts, so that no event is missed.
    let mut events = Connection::user().await?;
    events.call("events.subscribe", json!({})).await?;
    let run: Run = parse(
        commands
            .call(
                "runs.start",
                json!({
                    "chat_id": chat.id,
                    "prompt": prompt,
                    // Each invocation is a new request.
                    "idempotency_key": idempotency_key(),
                }),
            )
            .await?,
    )?;

    let mut printer = Printer::default();
    loop {
        let mut event = events.receive().await?;
        let kind = event["type"].as_str().unwrap_or_default().to_owned();
        let payload = event["payload"].take();
        let ours = payload["chat_id"] == chat.id.as_str();
        if !ours {
            continue;
        }
        if json_output {
            println!("{}", json!({"type": kind, "payload": payload}));
        }
        if kind == "run.changed" {
            let changed: Run = parse(payload)?;
            if changed.id == run.id && changed.state.is_final() {
                if !json_output {
                    printer.end_line();
                }
                return finished(changed);
            }
        } else if !json_output {
            printer.event(&kind, payload)?;
        }
    }
}

fn idempotency_key() -> String {
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    format!("veylctl-{}-{}", std::process::id(), time.as_nanos())
}

fn finished(run: Run) -> Result<(), Failure> {
    let reason = run.error.unwrap_or_else(|| "no reason was given".into());
    match run.state {
        RunState::Completed => Ok(()),
        RunState::Cancelled => Err(Failure::Failed("the run was cancelled".into())),
        RunState::Interrupted => Err(Failure::Failed("the run was interrupted".into())),
        _ => Err(Failure::Failed(format!("the run failed: {reason}"))),
    }
}

#[derive(Default)]
struct Printer {
    /// Text of the current message was already printed piece by piece.
    streamed: bool,
    mid_line: bool,
    asked: HashSet<String>,
}

impl Printer {
    fn text(&mut self, text: &str) {
        let text = safe(text);
        if !text.is_empty() {
            self.mid_line = !text.ends_with('\n');
            print!("{text}");
            let _ = std::io::stdout().flush();
        }
    }

    fn end_line(&mut self) {
        if self.mid_line {
            println!();
            self.mid_line = false;
        }
    }

    fn event(&mut self, kind: &str, payload: Value) -> Result<(), Failure> {
        match kind {
            "message.delta" => {
                self.streamed = true;
                self.text(payload["text"].as_str().unwrap_or_default());
            }
            "message.added" => {
                let message: Message = parse(payload)?;
                if message.role == Role::Assistant {
                    if !self.streamed {
                        self.end_line();
                        self.text(&message.text);
                    }
                    self.end_line();
                    self.streamed = false;
                } else if message.role == Role::System {
                    self.end_line();
                    println!("{}", safe(&message.text));
                }
            }
            "run.tool" => {
                self.end_line();
                let field = |name: &str| safe_line(payload[name].as_str().unwrap_or_default());
                println!(
                    "[{}] {}: {}",
                    field("name"),
                    field("summary"),
                    field("state")
                );
            }
            "approval.changed" => {
                let approval: Approval = parse(payload)?;
                if approval.state == ApprovalState::Pending
                    && self.asked.insert(approval.id.clone())
                {
                    self.end_line();
                    let id = safe_line(&approval.id);
                    println!(
                        "Your confirmation is needed: {}",
                        describe(&approval.action)
                    );
                    println!("  veylctl approve {id}\n  veylctl deny {id}");
                }
            }
            "question.changed" => {
                let question: Question = parse(payload)?;
                if question.open {
                    self.end_line();
                    let id = safe_line(&question.id);
                    println!("The agent asks: {}", safe(&question.text));
                    for (word, label) in [
                        ("yes", Some(&question.yes)),
                        ("no", Some(&question.no)),
                        ("other", question.other.as_ref()),
                    ] {
                        if let Some(label) = label {
                            println!("  veylctl answer {id} {word}  ({})", safe_line(label));
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}
