//! What a run reports, and how the `stream-json` output of Claude Code says it.

use serde_json::Value;
use std::collections::HashMap;
use veyl_proto::ErrorCode;

const SUMMARY_CHARS: usize = 200;

/// What a run reports. `Finished` or `Failed` comes last, exactly once.
#[derive(Debug, Clone, PartialEq)]
pub enum AgentEvent {
    /// Pass this as `resume_session` to continue the conversation.
    SessionId(String),
    /// A piece of the text that is being written.
    TextDelta(String),
    /// A complete block of text. It repeats what the deltas before it said.
    Text(String),
    ToolStarted {
        /// The agent's name for the tool: "Bash", "mcp__veyl__app_install".
        name: String,
        /// One short line about the arguments.
        summary: String,
    },
    ToolFinished {
        name: String,
        ok: bool,
    },
    /// Something the user should know that the agent did not say itself.
    Note(String),
    /// The agent asks about its own work and waits. Asking again with the same
    /// identifier opens the question again.
    Asked {
        id: String,
        text: String,
        yes: String,
        no: String,
        other: Option<String>,
    },
    /// The question was answered somewhere else, or nobody waits any more.
    Settled {
        id: String,
    },
    /// The agent has taken the oldest message sent with `RunHandle::input`.
    Received,
    /// The agent ended its turn. With `ok: false` the text says what went wrong.
    Finished {
        ok: bool,
        text: String,
        cost_usd: Option<f64>,
    },
    /// The run did not end normally. `Cancelled` and `NotSignedIn` come here too.
    Failed {
        kind: ErrorCode,
        message: String,
    },
}

/// Reads the output of one agent process.
pub(crate) trait Reader: Send {
    /// Reads one line. Unknown and broken lines give no events.
    fn line(&mut self, line: &[u8]) -> Vec<AgentEvent>;

    fn has_result(&self) -> bool;

    /// The final event, if the agent reported a result. `last_words` is the end
    /// of its error output.
    fn into_result(self: Box<Self>, last_words: &str) -> Option<AgentEvent>;
}

#[derive(Debug, Default)]
pub(crate) struct ClaudeReader {
    /// Names of the tools that are running, by call identifier.
    tools: HashMap<String, String>,
    auth_failed: bool,
    result: Option<AgentEvent>,
    /// Messages from stdin that the agent has repeated, the prompt included.
    replays: usize,
}

impl Reader for ClaudeReader {
    fn line(&mut self, line: &[u8]) -> Vec<AgentEvent> {
        let Some(event) = json(line) else {
            return Vec::new();
        };
        // Messages of a subagent are not part of this conversation.
        if event["parent_tool_use_id"].is_string() {
            return Vec::new();
        }
        match event["type"].as_str() {
            Some("system") if event["subtype"] == "init" => text(&event["session_id"])
                .map(AgentEvent::SessionId)
                .into_iter()
                .collect(),
            Some("stream_event") => {
                let delta = &event["event"]["delta"];
                if delta["type"] != "text_delta" {
                    return Vec::new();
                }
                text(&delta["text"])
                    .map(AgentEvent::TextDelta)
                    .into_iter()
                    .collect()
            }
            Some("assistant") => self.assistant(&event),
            Some("user") if event["isReplay"] == true => {
                self.replays += 1;
                if self.replays == 1 {
                    return Vec::new(); // The prompt.
                }
                // It starts another turn, if the last one had ended.
                self.result = None;
                vec![AgentEvent::Received]
            }
            Some("user") => self.tool_results(&event),
            Some("result") => {
                self.result = Some(self.read_result(&event));
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn has_result(&self) -> bool {
        self.result.is_some()
    }

    fn into_result(self: Box<Self>, _last_words: &str) -> Option<AgentEvent> {
        self.result
    }
}

impl ClaudeReader {
    fn assistant(&mut self, event: &Value) -> Vec<AgentEvent> {
        if let Some(error) = event["error"].as_str() {
            // The same text comes again in the result.
            self.auth_failed |= error == "authentication_failed";
            return Vec::new();
        }
        let mut events = Vec::new();
        for block in blocks(event) {
            match block["type"].as_str() {
                Some("text") => events.extend(text(&block["text"]).map(AgentEvent::Text)),
                Some("tool_use") => {
                    let name = block["name"].as_str().unwrap_or("tool").to_owned();
                    if let Some(id) = text(&block["id"]) {
                        self.tools.insert(id, name.clone());
                    }
                    let summary = summary(&block["input"]);
                    events.push(AgentEvent::ToolStarted { name, summary });
                }
                _ => {}
            }
        }
        events
    }

    fn tool_results(&mut self, event: &Value) -> Vec<AgentEvent> {
        blocks(event)
            .iter()
            .filter(|block| block["type"] == "tool_result")
            .filter_map(|block| {
                let name = self.tools.remove(block["tool_use_id"].as_str()?)?;
                let ok = block["is_error"] != true;
                Some(AgentEvent::ToolFinished { name, ok })
            })
            .collect()
    }

    fn read_result(&self, event: &Value) -> AgentEvent {
        // `subtype` can be "success" for a failed run, so it is not looked at.
        let ok = event["is_error"] == false;
        let message = text(&event["result"])
            .or_else(|| text(&event["errors"][0]))
            .unwrap_or_default();
        let kind = if ok {
            None
        } else if self.auth_failed || event["api_error"] == "no_credential" {
            Some(ErrorCode::NotSignedIn)
        } else if event["api_error"] == "connection_failed" {
            Some(ErrorCode::Network)
        } else if event["startup_failure_reason"] == "resume_target_not_found" {
            Some(ErrorCode::NotFound)
        } else {
            None
        };
        match kind {
            Some(kind) => AgentEvent::Failed { kind, message },
            None => AgentEvent::Finished {
                ok,
                text: message,
                cost_usd: event["total_cost_usd"].as_f64(),
            },
        }
    }
}

pub(crate) fn json(line: &[u8]) -> Option<Value> {
    if line.trim_ascii().is_empty() {
        return None;
    }
    let value = serde_json::from_slice(line).ok();
    if value.is_none() {
        // The content may be private, so only its size is logged.
        tracing::warn!(bytes = line.len(), "agent output line is not JSON");
    }
    value
}

fn blocks(event: &Value) -> &[Value] {
    event["message"]["content"]
        .as_array()
        .map_or(&[], Vec::as_slice)
}

pub(crate) fn text(value: &Value) -> Option<String> {
    value.as_str().filter(|s| !s.is_empty()).map(str::to_owned)
}

pub(crate) fn summary(input: &Value) -> String {
    let main = ["command", "file_path", "pattern"]
        .iter()
        .find_map(|key| input[key].as_str());
    let full = match (main, input) {
        (Some(main), _) => main.to_owned(),
        (None, Value::Object(args)) if !args.is_empty() => input.to_string(),
        _ => return String::new(),
    };
    one_line(&full)
}

pub(crate) fn one_line(full: &str) -> String {
    let line = full.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= SUMMARY_CHARS {
        return line;
    }
    let mut short: String = line.chars().take(SUMMARY_CHARS - 1).collect();
    short.push('…');
    short
}

#[cfg(test)]
mod tests {
    use super::*;

    fn replay(output: &str) -> (Vec<AgentEvent>, Option<AgentEvent>) {
        let mut parser = Box::new(ClaudeReader::default());
        let events = output
            .lines()
            .flat_map(|line| parser.line(line.as_bytes()))
            .collect();
        (events, parser.into_result(""))
    }

    fn started(name: &str, summary: &str) -> AgentEvent {
        AgentEvent::ToolStarted {
            name: name.into(),
            summary: summary.into(),
        }
    }

    fn finished(name: &str, ok: bool) -> AgentEvent {
        AgentEvent::ToolFinished {
            name: name.into(),
            ok,
        }
    }

    #[test]
    fn reads_text_as_deltas_and_as_a_whole() {
        let (events, result) = replay(include_str!("../tests/fixtures/text.jsonl"));
        assert!(matches!(&events[0], AgentEvent::SessionId(id) if id.len() == 36));
        assert_eq!(
            events[1..],
            [
                AgentEvent::TextDelta("Гото".into()),
                AgentEvent::TextDelta("во.".into()),
                AgentEvent::Text("Готово.".into()),
            ]
        );
        let Some(AgentEvent::Finished { ok, text, cost_usd }) = result else {
            panic!("no result");
        };
        assert!(ok);
        assert_eq!(text, "Готово.");
        assert!(cost_usd.unwrap() > 0.0);
    }

    #[test]
    fn reports_tools_with_their_outcome() {
        let (events, _) = replay(include_str!("../tests/fixtures/tools.jsonl"));
        let tools: Vec<_> = events
            .into_iter()
            .filter(|e| {
                matches!(
                    e,
                    AgentEvent::ToolStarted { .. } | AgentEvent::ToolFinished { .. }
                )
            })
            .collect();
        let install = "mcp__veyl__app_install";
        assert_eq!(
            tools,
            [
                started("Bash", "echo hi"),
                finished("Bash", true),
                started(install, r#"{"app_id":"org.gnome.Calculator"}"#),
                finished(install, true),
                started("Bash", "exit 3"),
                finished("Bash", false),
            ]
        );
    }

    #[test]
    fn missing_sign_in_is_its_own_failure_although_subtype_is_success() {
        let output = include_str!("../tests/fixtures/not_signed_in.jsonl");
        assert!(output.contains(r#""subtype":"success""#));
        let (events, result) = replay(output);
        assert_eq!(events.len(), 1, "only the session: {events:?}");
        assert!(matches!(
            result,
            Some(AgentEvent::Failed {
                kind: ErrorCode::NotSignedIn,
                ..
            })
        ));
    }

    #[test]
    fn no_connection_is_a_network_failure() {
        let (_, result) = replay(include_str!("../tests/fixtures/offline.jsonl"));
        let Some(AgentEvent::Failed { kind, message }) = result else {
            panic!("{result:?}");
        };
        assert_eq!(kind, ErrorCode::Network);
        assert!(message.contains("ECONNREFUSED"));
    }

    #[test]
    fn a_lost_session_is_not_found() {
        let (_, result) = replay(include_str!("../tests/fixtures/resume_missing.jsonl"));
        let Some(AgentEvent::Failed { kind, message }) = result else {
            panic!("{result:?}");
        };
        assert_eq!(kind, ErrorCode::NotFound);
        assert!(message.starts_with("No conversation found"));
    }

    #[test]
    fn other_errors_finish_with_ok_false() {
        let (_, result) = replay(
            r#"{"type":"result","subtype":"success","is_error":true,"result":"Limit reached","total_cost_usd":0.5}"#,
        );
        assert_eq!(
            result,
            Some(AgentEvent::Finished {
                ok: false,
                text: "Limit reached".into(),
                cost_usd: Some(0.5),
            })
        );
    }

    #[test]
    fn ignores_garbage_unknown_events_and_subagents() {
        let (events, result) = replay(concat!(
            "not json\n\n[]\n42\n\"text\"\n{\"type\":7}\n",
            r#"{"type":"from_the_future","data":[1,2]}"#,
            "\n",
            r#"{"type":"assistant","message":{"content":"plain"}}"#,
            "\n",
            r#"{"type":"assistant","parent_tool_use_id":"t","message":{"content":[{"type":"text","text":"sub"}]}}"#,
        ));
        assert_eq!((events, result), (Vec::new(), None));
    }

    #[test]
    fn summaries_are_one_short_line() {
        let input = serde_json::json!({ "command": format!("echo a\n  b {}", "я".repeat(500)) });
        let line = summary(&input);
        assert!(line.starts_with("echo a b я"));
        assert_eq!(line.chars().count(), SUMMARY_CHARS);
        assert_eq!(summary(&serde_json::json!({})), "");
    }
}
