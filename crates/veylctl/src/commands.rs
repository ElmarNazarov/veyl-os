//! The subcommands that send a request and print the answer.

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use veyl_proto::AgentStatus;

use crate::client::{Connection, Failure, protocol};
use crate::text::safe_line;

pub fn parse<T: DeserializeOwned>(value: Value) -> Result<T, Failure> {
    serde_json::from_value(value).map_err(protocol)
}

fn agent_line(agent: &AgentStatus) -> String {
    let version = safe_line(agent.version.as_deref().unwrap_or("unknown version"));
    if !agent.installed {
        "Claude Code is not installed".into()
    } else if !agent.signed_in {
        format!("Claude Code {version} is not signed in: run `claude` in a terminal and sign in")
    } else {
        format!("Claude Code {version}, signed in")
    }
}

pub async fn doctor(json_output: bool) -> Result<(), Failure> {
    let mut connection = Connection::user().await?;
    let system = connection.call("system.status", json!({})).await?;
    let agent: AgentStatus = parse(connection.call("agent.status", json!({})).await?)?;
    let ok = agent.installed && agent.signed_in;
    if json_output {
        println!("{}", json!({"ok": ok, "system": system, "agent": agent}));
    } else {
        println!("veyld: running, version {}", version(&system));
        println!("agent: {}", agent_line(&agent));
    }
    if ok {
        Ok(())
    } else {
        Err(Failure::Failed("the agent is not ready".into()))
    }
}

fn version(system: &Value) -> String {
    safe_line(system["version"].as_str().unwrap_or("unknown"))
}

pub async fn status(json_output: bool) -> Result<(), Failure> {
    let mut connection = Connection::user().await?;
    let system = connection.call("system.status", json!({})).await?;
    let agent: AgentStatus = parse(connection.call("agent.status", json!({})).await?)?;
    let snapshot = connection.call("state.snapshot", json!({})).await?;
    let (runs, approvals) = (&snapshot["runs"], &snapshot["approvals"]);
    if json_output {
        println!(
            "{}",
            json!({"system": system, "agent": agent, "runs": runs, "approvals": approvals})
        );
        return Ok(());
    }
    println!("Veyl {}", version(&system));
    if let Some(staged) = system["staged_version"].as_str() {
        println!("Version {} starts after a restart", safe_line(staged));
    }
    println!("Agent: {}", agent_line(&agent));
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
    Ok(())
}
