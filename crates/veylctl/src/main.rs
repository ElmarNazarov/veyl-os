//! `veylctl`: the command line client of `veyld`.

mod client;
mod commands;
mod text;

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use serde_json::json;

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
    /// Check that Veyl and its agent are ready.
    Doctor,
    /// Show the version, unfinished runs and open questions.
    Status,
}

async fn run(cli: Cli) -> Result<(), Failure> {
    match cli.command {
        Command::Doctor => commands::doctor(cli.json).await,
        Command::Status => commands::status(cli.json).await,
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
