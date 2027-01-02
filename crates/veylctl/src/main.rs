//! `veylctl`: the command line client of `veyld`.

mod agents;
mod ask;
mod client;
mod commands;
mod confirmed;
mod foreign;
mod mcp;
mod text;
mod tools;
mod update;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use serde_json::json;
use veyl_proto::{Answer, Decision};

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

#[derive(Subcommand)]
enum Command {
    /// Check that Veyl and its agents are ready.
    Doctor,
    /// Sign in to an agent for Veyl.
    Login {
        /// Its name or identifier.
        #[arg(default_value = "claude")]
        agent: String,
    },
    /// List, add and remove agents.
    #[command(subcommand)]
    Agents(agents::Agents),
    /// Ask an agent and follow its work.
    Ask {
        /// Its name or identifier. The default agent if not given.
        #[arg(long)]
        agent: Option<String>,
        #[arg(required = true)]
        text: Vec<String>,
    },
    /// Show the version, unfinished runs and open questions.
    Status,
    /// Allow an action that waits for you.
    Approve { id: String },
    /// Refuse an action that waits for you.
    Deny { id: String },
    /// Answer a question that an agent asked about its own work.
    Answer {
        id: String,
        /// `yes`, `no` or `other`.
        #[arg(value_parser = answer)]
        answer: Answer,
    },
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
        /// Only say whether a new version is waiting. Changes nothing.
        #[arg(long)]
        check: bool,
    },
    /// Go back to the previous version of Veyl.
    Rollback {
        /// Do not ask for confirmation.
        #[arg(long)]
        yes: bool,
    },
    /// Install or run a Windows program (.exe or .msi). Other programs get an explanation.
    Open {
        file: PathBuf,
        /// Do not ask for confirmation.
        #[arg(long)]
        yes: bool,
    },
    /// Start an installed program.
    Launch { app_id: String },
    /// Serve MCP on stdin and stdout for the agent.
    Mcp {
        /// Tools that the user added, by their name, instead of those of Veyl.
        #[arg(long)]
        server: Option<String>,
    },
}

fn answer(word: &str) -> Result<Answer, String> {
    serde_json::from_value(json!(word)).map_err(|_| "say yes, no or other".into())
}

async fn run(cli: Cli) -> Result<(), Failure> {
    match cli.command {
        Command::Doctor => commands::doctor(cli.json).await,
        Command::Login { agent } => agents::login(&agent, cli.json).await,
        Command::Agents(command) => agents::run(command, cli.json).await,
        Command::Ask { agent, text } => ask::ask(agent.as_deref(), &text.join(" "), cli.json).await,
        Command::Status => commands::status(cli.json).await,
        Command::Approve { id } => commands::decide(&id, Decision::Allow, cli.json).await,
        Command::Deny { id } => commands::decide(&id, Decision::Deny, cli.json).await,
        Command::Answer { id, answer } => commands::answer(&id, answer, cli.json).await,
        Command::Undo { entry } => commands::undo(&entry, cli.json).await,
        Command::Journal { limit } => commands::journal(limit, cli.json).await,
        Command::Update { check: true, .. } => confirmed::check_update(cli.json).await,
        Command::Update { yes, .. } => confirmed::update(yes, cli.json).await,
        Command::Rollback { yes } => confirmed::rollback(yes, cli.json).await,
        Command::Open { file, yes } => confirmed::open(&file, yes, cli.json).await,
        Command::Launch { app_id } => commands::launch(&app_id, cli.json).await,
        Command::Mcp { server } => mcp::serve(server).await,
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
