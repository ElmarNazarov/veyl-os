//! `veylctl`: the command line client of `veyld`.

mod ask;
mod client;
mod commands;
mod confirmed;
mod login;
mod mcp;
mod text;
mod tools;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use serde_json::json;
use veyl_proto::{Decision, Provider};

use client::Failure;

#[derive(Parser)]
#[command(name = "veylctl", version, about = "Control Veyl from the terminal")]
struct Cli {
    /// Print machine-readable JSON.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Copy, ValueEnum)]
enum Agent {
    Claude,
    Codex,
}

impl From<Agent> for Provider {
    fn from(agent: Agent) -> Self {
        match agent {
            Agent::Claude => Self::Claude,
            Agent::Codex => Self::Codex,
        }
    }
}

#[derive(Subcommand)]
enum Command {
    /// Check that Veyl and its agents are ready.
    Doctor,
    /// Sign in to an agent for Veyl.
    Login {
        #[arg(value_enum, default_value = "claude")]
        agent: Agent,
    },
    /// Ask an agent and follow its work.
    Ask {
        #[arg(long, value_enum, default_value = "claude")]
        agent: Agent,
        #[arg(required = true)]
        text: Vec<String>,
    },
    /// Show the version, unfinished runs and open questions.
    Status,
    /// Allow an action that waits for you.
    Approve { id: String },
    /// Refuse an action that waits for you.
    Deny { id: String },
    /// Undo a journal entry.
    Undo { entry: String },
    /// List what was done, newest first.
    Journal {
        #[arg(long, default_value_t = 20)]
        limit: u32,
    },
    /// Download a new version of Veyl.
    Update {
        /// Do not ask for confirmation.
        #[arg(long)]
        yes: bool,
    },
    /// Go back to the previous version of Veyl.
    Rollback {
        /// Do not ask for confirmation.
        #[arg(long)]
        yes: bool,
    },
    /// Install or run a Windows program (.exe or .msi).
    Open {
        file: PathBuf,
        /// Do not ask for confirmation.
        #[arg(long)]
        yes: bool,
    },
    /// Start an installed program.
    Launch { app_id: String },
    /// Serve MCP on stdin and stdout for the agent.
    Mcp,
}

async fn run(cli: Cli) -> Result<(), Failure> {
    match cli.command {
        Command::Doctor => commands::doctor(cli.json).await,
        Command::Login { agent } => login::login(agent.into()).map(|never| match never {}),
        Command::Ask { agent, text } => ask::ask(agent.into(), &text.join(" "), cli.json).await,
        Command::Status => commands::status(cli.json).await,
        Command::Approve { id } => commands::decide(&id, Decision::Allow, cli.json).await,
        Command::Deny { id } => commands::decide(&id, Decision::Deny, cli.json).await,
        Command::Undo { entry } => commands::undo(&entry, cli.json).await,
        Command::Journal { limit } => commands::journal(limit, cli.json).await,
        Command::Update { yes } => confirmed::update(yes, cli.json).await,
        Command::Rollback { yes } => confirmed::rollback(yes, cli.json).await,
        Command::Open { file, yes } => confirmed::open(&file, yes, cli.json).await,
        Command::Launch { app_id } => commands::launch(&app_id, cli.json).await,
        Command::Mcp => mcp::serve().await,
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    // clap exits with code 2 on a usage error.
    let cli = Cli::parse();
    let json_output = cli.json;
    match run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            report(&failure, json_output);
            ExitCode::from(failure.exit_code())
        }
    }
}

fn report(failure: &Failure, json_output: bool) {
    if json_output {
        let error = match failure {
            Failure::Daemon(body) => json!(body),
            other => json!({"message": other.message()}),
        };
        eprintln!("{}", json!({"error": error}));
    } else {
        eprintln!("veylctl: {}", text::safe(&failure.message()));
    }
}
