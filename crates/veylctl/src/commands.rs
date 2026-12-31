//! The subcommands that send a request and print the answer.

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use veyl_proto::{
    Action, Agent, AgentState, Answer, AppArgs, Approval, ApprovalState, Decision, JournalEntry,
    Question,
};

use crate::agents::{known, line};
use crate::client::{Connection, Failure, protocol};
use crate::text::{safe, safe_line};

pub fn parse<T: DeserializeOwned>(value: Value) -> Result<T, Failure> {
    serde_json::from_value(value).map_err(protocol)
}

/// Asks every agent that is turned on how it is.
async fn agents(connection: &mut Connection) -> Result<Vec<Agent>, Failure> {
    let mut agents = known(connection).await?;
    for agent in agents.iter_mut().filter(|agent| agent.enabled) {
        *agent = parse(
            connection
                .call("agents.status", json!({"id": agent.id}))
                .await?,
        )?;
    }
    Ok(agents)
}

/// Fails only if there is no agent to work with.
pub async fn doctor(json_output: bool) -> Result<(), Failure> {
    let mut connection = Connection::user().await?;
    let system = connection.call("system.status", json!({})).await?;
    let agents = agents(&mut connection).await?;
    let ok = agents
        .iter()
        .any(|a| a.enabled && a.status.state == AgentState::Ready);
    if json_output {
        println!("{}", json!({"ok": ok, "system": system, "agents": agents}));
    } else {
        println!("veyld: running, version {}", version(&system));
        for agent in &agents {
            println!("agent: {}", line(agent));
        }
    }
    if ok {
        Ok(())
    } else {
        Err(Failure::Failed("no agent is ready".into()))
    }
}

fn version(system: &Value) -> String {
    safe_line(system["version"].as_str().unwrap_or("unknown"))
}

pub async fn status(json_output: bool) -> Result<(), Failure> {
    let mut connection = Connection::user().await?;
    let system = connection.call("system.status", json!({})).await?;
    let agents = agents(&mut connection).await?;
    let snapshot = connection.call("state.snapshot", json!({})).await?;
    let (runs, approvals) = (&snapshot["runs"], &snapshot["approvals"]);
    if json_output {
        println!(
            "{}",
            json!({"system": system, "agents": agents, "runs": runs, "approvals": approvals})
        );
        return Ok(());
    }
    println!("Veyl {}", version(&system));
    if let Some(staged) = system["staged_version"].as_str() {
        println!("Version {} starts after a restart", safe_line(staged));
    }
    for agent in &agents {
        println!("Agent: {}", line(agent));
    }
    println!("Unfinished runs: {}", runs.as_array().map_or(0, Vec::len));
    for approval in approvals.as_array().into_iter().flatten() {
        if approval["state"] == "pending" {
            println!(
                "Waiting for you: {} (veylctl approve {})",
                safe_line(approval["action"]["type"].as_str().unwrap_or("unknown")),
                safe_line(approval["id"].as_str().unwrap_or("?")),
            );
        }
    }
    for question in snapshot["questions"].as_array().into_iter().flatten() {
        println!(
            "Waiting for you: {} (veylctl answer {} yes)",
            safe_line(question["text"].as_str().unwrap_or_default()),
            safe_line(question["id"].as_str().unwrap_or("?")),
        );
    }
    Ok(())
}

/// The type and exact arguments of an action, safe to print.
pub fn describe(action: &Action) -> String {
    let json = serde_json::to_value(action).unwrap_or_default();
    let args = serde_json::to_string_pretty(&json["args"]).unwrap_or_default();
    let kind = json["type"].as_str().unwrap_or("unknown");
    format!("{kind} {}", safe(&args))
}

fn kind(action: &Action) -> String {
    let json = serde_json::to_value(action).unwrap_or_default();
    json["type"].as_str().unwrap_or("unknown").into()
}

pub async fn decide(id: &str, decision: Decision, json_output: bool) -> Result<(), Failure> {
    let mut connection = Connection::user().await?;
    let mut snapshot = connection.call("state.snapshot", json!({})).await?;
    let approvals: Vec<Approval> = parse(snapshot["approvals"].take())?;
    let approval = approvals
        .into_iter()
        .find(|a| a.id == id && a.state == ApprovalState::Pending)
        .ok_or_else(|| Failure::Failed(format!("no action with id {id} is waiting")))?;
    // Never confirm something other than what is on the screen.
    if approval.action.hash() != approval.args_hash {
        return Err(Failure::Failed(
            "the action does not match its hash, so it was not answered".into(),
        ));
    }
    if !json_output {
        println!("{}", describe(&approval.action));
    }
    let result = connection
        .call(
            "approvals.decide",
            json!({"approval_id": id, "args_hash": approval.args_hash, "decision": decision}),
        )
        .await?;
    if json_output {
        println!("{result}");
    } else if decision == Decision::Allow {
        println!("Allowed.");
    } else {
        println!("Refused.");
    }
    Ok(())
}

pub async fn answer(id: &str, answer: Answer, json_output: bool) -> Result<(), Failure> {
    let mut connection = Connection::user().await?;
    let mut snapshot = connection.call("state.snapshot", json!({})).await?;
    let questions: Vec<Question> = parse(snapshot["questions"].take())?;
    let question = questions
        .into_iter()
        .find(|q| q.id == id)
        .ok_or_else(|| Failure::Failed(format!("no question with id {id} is waiting")))?;
    if answer == Answer::Other && question.other.is_none() {
        return Err(Failure::Usage("this question takes only yes or no".into()));
    }
    let answer = json!({"run_id": question.run_id, "question_id": id, "answer": answer});
    let result = connection.call("questions.answer", answer).await?;
    if json_output {
        println!("{result}");
    } else {
        println!("Answered: {}", safe(&question.text));
    }
    Ok(())
}

pub async fn launch(app_id: &str, json_output: bool) -> Result<(), Failure> {
    let action = Action::AppLaunch(AppArgs {
        app_id: app_id.to_owned(),
    });
    let mut connection = Connection::user().await?;
    let params = json!({"action": action, "confirmed": false});
    let result = connection.call("actions.execute", params).await?;
    if json_output {
        println!("{result}");
    }
    Ok(())
}

pub async fn undo(entry: &str, json_output: bool) -> Result<(), Failure> {
    let mut connection = Connection::user().await?;
    let result = connection
        .call("actions.undo", json!({"entry_id": entry}))
        .await?;
    if json_output {
        println!("{result}");
    } else {
        let entry: JournalEntry = parse(result)?;
        println!("Undone: {}", describe(&entry.action));
    }
    Ok(())
}

pub async fn journal(limit: u32, json_output: bool) -> Result<(), Failure> {
    let mut connection = Connection::user().await?;
    let mut result = connection
        .call("actions.journal", json!({"limit": limit}))
        .await?;
    if json_output {
        println!("{result}");
        return Ok(());
    }
    let entries: Vec<JournalEntry> = parse(result["entries"].take())?;
    if entries.is_empty() {
        println!("Nothing has been done yet.");
    }
    for entry in entries {
        let state = serde_json::to_value(entry.state).unwrap_or_default();
        let args = serde_json::to_value(&entry.action).unwrap_or_default();
        let error = entry.error.map(|e| format!("  {e}")).unwrap_or_default();
        println!(
            "{}  {:9}  {} {}{}",
            safe_line(&entry.id),
            state.as_str().unwrap_or("unknown"),
            kind(&entry.action),
            safe_line(&args["args"].to_string()),
            safe_line(&error),
        );
    }
    Ok(())
}
