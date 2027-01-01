//! The methods of both sockets.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use veyl_proto::{Action, AgentMode, Answer, Decision, ErrorCode, Message};

use crate::chats::NewChat;
use crate::daemon::Core;
use crate::error::{Error, Result};
use crate::hub::Subscription;
use crate::limits::{PAYLOAD_BYTES, fitting};
use crate::state::check_size;
use crate::system;

const MAX_TITLE_CHARS: usize = 200;
const MAX_KEY_BYTES: usize = 200;
const HISTORY_STEP: u32 = 20;
const MAX_LIST: u32 = 1000;

pub enum Reply {
    Value(Value),
    Subscribed(Value, Subscription),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nothing {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Subscribe {
    after_seq: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateChat {
    project_id: Option<String>,
    title: String,
    agent_id: Option<String>,
    #[serde(default)]
    worktree: bool,
    /// The agent's own if `None`.
    mode: Option<AgentMode>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChatMode {
    chat_id: String,
    mode: AgentMode,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArchiveChat {
    chat_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Which {
    id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerQuestion {
    run_id: String,
    question_id: String,
    answer: Answer,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RenameChat {
    chat_id: String,
    title: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct History {
    chat_id: String,
    before_seq: Option<i64>,
    limit: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartRun {
    chat_id: String,
    prompt: String,
    idempotency_key: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CancelRun {
    run_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SendToRun {
    run_id: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decide {
    approval_id: String,
    args_hash: String,
    decision: Decision,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Execute {
    action: Action,
    confirmed: bool,
    /// Chosen by the client, for `actions.cancel`.
    #[serde(default)]
    key: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CancelAction {
    key: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Propose {
    action: Action,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Limit {
    limit: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Undo {
    entry_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AgentRequest {
    token: String,
    action: Action,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListTools {
    token: String,
    server: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CallTool {
    token: String,
    server: String,
    tool: String,
    #[serde(default)]
    arguments: Value,
}

/// A change that the agent wants to make with a tool of its own.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ApproveChange {
    token: String,
    tool: String,
    #[serde(default)]
    input: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Paste {
    text: String,
}

pub fn params<T: DeserializeOwned>(params: Value) -> Result<T> {
    let params = if params.is_null() { json!({}) } else { params };
    serde_json::from_value(params).map_err(|e| Error::invalid(e.to_string()))
}

/// Like [`params`], but the error never repeats a value: one is a secret.
fn private<T: DeserializeOwned>(given: Value) -> Result<T> {
    serde_json::from_value(given)
        .map_err(|_| Error::invalid("the details are not complete or not valid"))
}

fn title(title: String) -> Result<String> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > MAX_TITLE_CHARS {
        return Err(Error::invalid("the title is empty or too long"));
    }
    Ok(title.into())
}

/// The agent can ask for an action and use the tools that the user gave it.
pub async fn agent(core: &Arc<Core>, method: &str, given: Value) -> Result<Reply> {
    let value = match method {
        "actions.request" => {
            let AgentRequest { token, action } = params(given)?;
            json!(core.request(token, action).await?)
        }
        "tools.list" => {
            let ListTools { token, server } = params(given)?;
            json!({"tools": core.list_tools(token, server).await?})
        }
        "tools.call" => {
            let call: CallTool = params(given)?;
            core.call_tool(call.token, call.server, call.tool, call.arguments)
                .await?
        }
        "changes.approve" => {
            let change: ApproveChange = params(given)?;
            let allowed = core.approve_change(change.token, change.tool, change.input);
            json!({"allowed": allowed.await?})
        }
        _ => {
            return Err(Error::new(
                ErrorCode::Unauthorized,
                "an agent may only request actions and use its tools",
            ));
        }
    };
    Ok(Reply::Value(value))
}

pub async fn user(core: &Arc<Core>, method: &str, given: Value) -> Result<Reply> {
    if [
        "actions.request",
        "tools.list",
        "tools.call",
        "changes.approve",
    ]
    .contains(&method)
        || given.get("token").is_some()
    {
        return Err(Error::new(
            ErrorCode::Unauthorized,
            "agents have their own socket",
        ));
    }
    let state = &core.state;
    let value = match method {
        "state.snapshot" => {
            params::<Nothing>(given)?;
            state.call(|s| s.snapshot()).await?
        }
        "events.subscribe" => {
            let Subscribe { after_seq } = params(given)?;
            let (events, seq, resync) = state.call(move |s| Ok(s.hub.subscribe(after_seq))).await?;
            let value = json!({"seq": seq, "resync": resync});
            return Ok(Reply::Subscribed(value, events));
        }
        "chats.create" => {
            let new: CreateChat = params(given)?;
            let created = core.create_chat(NewChat {
                project_id: new.project_id,
                title: title(new.title)?,
                agent_id: new.agent_id,
                worktree: new.worktree,
                mode: new.mode,
            });
            json!(created.await?)
        }
        "chats.archive" => {
            let ArchiveChat { chat_id } = params(given)?;
            core.archive_chat(chat_id).await?
        }
        "chats.rename" => {
            let new: RenameChat = params(given)?;
            let title = title(new.title)?;
            let renamed = state.call(move |s| {
                let chat = s.store.rename_chat(&new.chat_id, &title)?;
                s.hub.emit("chat.changed", &chat);
                Ok(chat)
            });
            json!(renamed.await?)
        }
        "chats.mode" => {
            let ChatMode { chat_id, mode } = params(given)?;
            let changed = state.call(move |s| {
                let chat = s.store.set_chat_mode(&chat_id, mode)?;
                s.hub.emit("chat.changed", &chat);
                Ok(chat)
            });
            json!(changed.await?)
        }
        "chats.history" => json!({"messages": history(core, params(given)?).await?}),
        "runs.start" => {
            let new: StartRun = params(given)?;
            if new.idempotency_key.len() > MAX_KEY_BYTES {
                return Err(Error::invalid("the idempotency key is too long"));
            }
            let run = core.start_run(new.chat_id, new.prompt, new.idempotency_key);
            json!(run.await?)
        }
        "runs.send" => {
            let SendToRun { run_id, text } = params(given)?;
            if text.trim().is_empty() {
                return Err(Error::invalid("the message is empty"));
            }
            json!(state.call(move |s| s.send_to_run(&run_id, &text)).await?)
        }
        "runs.cancel" => {
            let CancelRun { run_id } = params(given)?;
            json!(state.call(move |s| s.cancel_run(&run_id)).await?)
        }
        "approvals.decide" => {
            let d: Decide = params(given)?;
            let decided = state.call(move |s| s.decide(&d.approval_id, &d.args_hash, d.decision));
            json!(decided.await?)
        }
        "actions.execute" => {
            let Execute {
                action,
                confirmed,
                key,
            } = params(given)?;
            let (entry, outcome) = core.execute(action, confirmed, key).await?;
            json!({"entry": entry, "outcome": outcome})
        }
        "actions.cancel" => {
            let CancelAction { key } = params(given)?;
            core.stops.stop(&key)?;
            json!({})
        }
        "actions.propose" => {
            let Propose { action } = params(given)?;
            check_size(&action)?;
            let proposed = state.call(move |s| {
                if !s.hub.has_subscribers() {
                    return Err(Error::new(
                        ErrorCode::Unsupported,
                        "the desktop is not running, so nobody can confirm",
                    ));
                }
                s.hub.emit("action.proposed", json!({"action": action}));
                Ok(())
            });
            proposed.await?;
            json!({})
        }
        "actions.journal" => {
            let Limit { limit } = params(given)?;
            let entries = state.call(move |s| Ok(s.store.journal(limit.min(MAX_LIST))?));
            let mut entries = entries.await?;
            entries.truncate(fitting(&entries, PAYLOAD_BYTES));
            json!({"entries": entries})
        }
        "actions.undo" => {
            let Undo { entry_id } = params(given)?;
            json!(core.undo(entry_id).await?)
        }
        "agents.status" => {
            let Which { id } = params(given)?;
            json!(core.probe_agent(id).await?)
        }
        "agents.check" => core.check_draft(private(given)?).await?,
        "agents.add" => json!(core.add_agent(private(given)?).await?),
        "agents.update" => json!(core.change_agent(params(given)?).await?),
        "agents.login" => json!(core.sign_in_agent(private(given)?).await?),
        "agents.logout" => {
            let Which { id } = params(given)?;
            json!(core.sign_out_agent(id).await?)
        }
        "agents.models" => {
            let Which { id } = params(given)?;
            json!({"models": core.models_of(id).await?})
        }
        "agents.remove" => {
            let Which { id } = params(given)?;
            json!(core.remove_agent(id).await?)
        }
        "tools.parse" => {
            let Paste { text } = private(given)?;
            json!({"servers": veyl_tools::parse_paste(&text)?})
        }
        "tools.check" if given.get("id").is_some() => {
            let Which { id } = params(given)?;
            core.check_known_tools(id).await?
        }
        "tools.check" => core.check_tools(private(given)?).await?,
        "tools.add" => json!(core.add_tools(private(given)?).await?),
        "tools.update" => core.change_tools(private(given)?).await?,
        "tools.remove" => {
            let Which { id } = params(given)?;
            core.remove_tools(id).await?;
            json!({})
        }
        "plugins.browse" => json!(core.browse_plugins(params(given)?).await?),
        "plugins.look" => core.look_at_plugin(params(given)?).await?,
        "plugins.forget" => {
            params::<Nothing>(given)?;
            core.forget_plugins().await?;
            json!({})
        }
        "plugins.add" => json!(core.add_plugin(private(given)?).await?),
        "questions.answer" => {
            let q: AnswerQuestion = params(given)?;
            let answered = state.call(move |s| s.answer(&q.run_id, &q.question_id, q.answer));
            json!(answered.await?)
        }
        "system.status" => {
            params::<Nothing>(given)?;
            tokio::task::spawn_blocking(|| system::status(Path::new("/")))
                .await
                .map_err(|e| Error::io("cannot read the system state", e))?
        }
        _ if method.starts_with("vms.") => core.machines.answer(method, given).await?,
        _ => return Err(Error::new(ErrorCode::Unsupported, "unknown method")),
    };
    Ok(Reply::Value(value))
}

/// Reads in small steps, because single messages can be large. Returns fewer
/// messages than asked if they would not fit; `before_seq` gets the rest.
async fn history(core: &Arc<Core>, asked: History) -> Result<Vec<Message>> {
    let limit = asked.limit.min(MAX_LIST) as usize;
    let mut before = asked.before_seq;
    let mut newest_first: Vec<Message> = Vec::new();
    loop {
        let step = HISTORY_STEP.min((limit - newest_first.len()) as u32);
        let id = asked.chat_id.clone();
        let page = core
            .state
            .call(move |s| Ok(s.store.history(&id, before, step)?))
            .await?;
        let more = page.len() == HISTORY_STEP as usize;
        newest_first.extend(page.into_iter().rev());
        let fits = fitting(&newest_first, PAYLOAD_BYTES);
        if fits < newest_first.len() || !more || newest_first.len() >= limit {
            newest_first.truncate(fits);
            newest_first.reverse();
            return Ok(newest_first);
        }
        before = newest_first.last().map(|m| m.seq);
    }
}
