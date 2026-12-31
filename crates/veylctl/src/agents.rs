//! `veylctl agents` and `veylctl login`.

use std::convert::Infallible;
use std::io::{BufRead, ErrorKind, IsTerminal};
use std::os::unix::process::CommandExt;

use clap::{Args, Subcommand};
use serde_json::{Value, json};
use veyl_agent::Local;
use veyl_proto::{Agent, AgentState, CLAUDE, CODEX};

use crate::client::{Connection, Failure};
use crate::commands::parse;
use crate::text::safe_line;

#[derive(Subcommand)]
pub enum Agents {
    /// List the agents and their state.
    List,
    /// Add an agent of your own.
    #[command(subcommand)]
    Add(Add),
    /// Remove an agent. Its chats stay readable.
    Remove { agent: String },
    /// Sign in to an agent.
    Login { agent: String },
}

#[derive(Subcommand)]
pub enum Add {
    /// Your Alex server. Asks for the password.
    Alex {
        #[command(flatten)]
        server: Server,
        /// The account name on that server.
        #[arg(long)]
        account: String,
    },
    /// A server with models, for example Ollama. Chat only.
    Models {
        #[command(flatten)]
        server: Server,
        /// One of the models of the server.
        #[arg(long)]
        model: Option<String>,
        /// Ask for a key.
        #[arg(long)]
        key: bool,
    },
    /// A program on this computer that speaks docs/agent-protocol.md.
    Program {
        #[arg(long)]
        name: String,
        /// The full path of the program and its arguments.
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        command: Vec<String>,
    },
}

#[derive(Args)]
pub struct Server {
    #[arg(long)]
    name: String,
    #[arg(long)]
    address: String,
}

pub async fn run(command: Agents, json_output: bool) -> Result<(), Failure> {
    match command {
        Agents::List => list(json_output).await,
        Agents::Add(add) => add_agent(add, json_output).await,
        Agents::Remove { agent } => {
            let mut connection = Connection::user().await?;
            let agent = find(&mut connection, &agent).await?;
            let removed = connection.call("agents.remove", json!({"id": agent.id}));
            print(removed.await?, "Removed", json_output)
        }
        Agents::Login { agent } => login(&agent, json_output).await,
    }
}

pub fn line(agent: &Agent) -> String {
    let name = safe_line(&agent.name);
    let version = agent.status.version.as_deref().map(safe_line);
    let named = version.map_or_else(|| name.clone(), |version| format!("{name} {version}"));
    // The name could look like an option or hold spaces; an identifier cannot.
    let id = safe_line(&agent.id);
    if !agent.enabled {
        return format!("{name} is turned off");
    }
    match agent.status.state {
        AgentState::Ready if agent.kind.is_remote() => format!("{named}, connected"),
        AgentState::Ready => format!("{named}, ready"),
        AgentState::Unknown => format!("{name} was not checked yet"),
        AgentState::Missing => format!("{name} is not installed"),
        AgentState::SignedOut => {
            format!("{named} is not signed in: run `veylctl login {id}`")
        }
        AgentState::Unreachable => format!("{name} does not answer"),
    }
}

/// The agents that were not removed, as last seen by the daemon.
pub async fn known(connection: &mut Connection) -> Result<Vec<Agent>, Failure> {
    let mut snapshot = connection.call("state.snapshot", json!({})).await?;
    let agents: Vec<Agent> = parse(snapshot["agents"].take())?;
    Ok(agents.into_iter().filter(|agent| !agent.removed).collect())
}

/// By identifier or name.
pub async fn find(connection: &mut Connection, wanted: &str) -> Result<Agent, Failure> {
    let agents = known(connection).await?;
    let name = wanted.to_lowercase();
    let by_id = agents.iter().find(|agent| agent.id == wanted);
    by_id
        .or_else(|| agents.iter().find(|a| a.name.to_lowercase() == name))
        .cloned()
        .ok_or_else(|| Failure::Failed(format!("there is no agent called {wanted}")))
}

async fn list(json_output: bool) -> Result<(), Failure> {
    let mut connection = Connection::user().await?;
    let agents = known(&mut connection).await?;
    if json_output {
        println!("{}", json!({"agents": agents}));
        return Ok(());
    }
    for agent in agents {
        println!("{}  {}", safe_line(&agent.id), line(&agent));
    }
    Ok(())
}

async fn add_agent(add: Add, json_output: bool) -> Result<(), Failure> {
    let draft = match add {
        Add::Alex { server, account } => json!({
            "kind": "alex", "name": server.name, "address": server.address, "account": account,
            "secret": secret("Password")?,
        }),
        Add::Models { server, model, key } => {
            let mut draft = json!({
                "kind": "models", "name": server.name, "address": server.address, "model": model,
            });
            if key {
                draft["secret"] = json!(secret("Key")?);
            }
            if model.is_none() {
                draft["model"] = json!(only_model(&draft).await?);
            }
            draft
        }
        Add::Program { name, command } => {
            json!({"kind": "program", "name": name, "command": command})
        }
    };
    let mut connection = Connection::user().await?;
    print(
        connection.call("agents.add", draft).await?,
        "Added",
        json_output,
    )
}

/// The model of a server that has just one. With more, the user has to say.
async fn only_model(draft: &Value) -> Result<String, Failure> {
    let mut connection = Connection::user().await?;
    let checked = connection.call("agents.check", draft.clone()).await?;
    let models = checked["models"].as_array().into_iter().flatten();
    let models: Vec<_> = models.filter_map(|m| m["id"].as_str()).collect();
    match models[..] {
        [one] => Ok(one.into()),
        _ => Err(Failure::Usage(format!(
            "choose a model with --model: {}",
            safe_line(&models.join(", "))
        ))),
    }
}

fn print(agent: Value, done: &str, json_output: bool) -> Result<(), Failure> {
    if json_output {
        println!("{agent}");
    } else {
        let agent: Agent = parse(agent)?;
        println!("{done}: {}", safe_line(&agent.name));
    }
    Ok(())
}

/// Never an argument: other programs can read a command line.
fn secret(what: &str) -> Result<String, Failure> {
    let read = if std::io::stdin().is_terminal() {
        rpassword::prompt_password(format!("{what}: "))
    } else {
        let mut line = String::new();
        std::io::stdin().lock().read_line(&mut line).map(|_| line)
    };
    let secret = read.map_err(|_| Failure::Failed("cannot read the secret".into()))?;
    let secret = secret.trim_end_matches(['\r', '\n']);
    if secret.is_empty() {
        return Err(Failure::Usage(format!("{what} is missing")));
    }
    Ok(secret.into())
}

pub async fn login(wanted: &str, json_output: bool) -> Result<(), Failure> {
    // These two work without the daemon.
    match wanted.to_lowercase().as_str() {
        CLAUDE => return in_terminal(&Local::Claude, "Claude Code").map(|never| match never {}),
        CODEX => return in_terminal(&Local::Codex, "Codex").map(|never| match never {}),
        _ => {}
    }
    let mut connection = Connection::user().await?;
    let agent = find(&mut connection, wanted).await?;
    if !agent.kind.is_remote() {
        return Err(Failure::Failed("this agent needs no sign-in".into()));
    }
    let login = json!({"id": agent.id, "secret": secret("Password or key")?});
    print(
        connection.call("agents.login", login).await?,
        "Signed in",
        json_output,
    )
}

/// Signs in within Veyl's own folder, so that the sandboxed agent never touches
/// the user's `~/.claude` or `~/.codex`. Replaces this process with the agent's
/// own sign-in, so it returns only on failure.
fn in_terminal(agent: &Local, name: &str) -> Result<Infallible, Failure> {
    // Built by the crate that runs the agent, so both use the same account.
    let error = veyl_agent::login_command(agent)
        .map_err(|e| Failure::Failed(e.message))?
        .exec();
    Err(Failure::Failed(if error.kind() == ErrorKind::NotFound {
        format!("{name} is not installed")
    } else {
        format!("cannot start {name}: {error}")
    }))
}
