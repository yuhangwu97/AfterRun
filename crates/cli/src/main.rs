//! CLI output on stdout is structured; diagnostics go to stderr.
mod mcp;
use afterrun_core::{advice, analyzer, monitor, resources, Engine};
use anyhow::{ensure, Result};
use clap::{Parser, Subcommand};
use std::io::{self, BufRead, IsTerminal, Read};

#[derive(Parser)]
#[command(
    version,
    about = "AfterRun · Inspect AI developer storage and own your scratch space"
)]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Scan known tool directories. Prints the preview ID and eligible file IDs.
    Scan,
    /// Show settings, latest inventory, weekly data, tasks and receipts.
    Status,
    /// Inspect AI process trees. Never sends a signal.
    Processes,
    /// Read image references and build cache from the selected local Docker context.
    Docker,
    /// Inspect local model weights and shared storage.
    Models,
    /// Find large files. --duplicates explicitly permits reading contents for local comparison.
    Analyze {
        #[arg(value_parser = ["downloads","movies","scratch"])]
        scope: String,
        #[arg(long, default_value_t = 100)]
        min_mb: u64,
        #[arg(long)]
        duplicates: bool,
    },
    /// Preview a path-free report. Sending requires --model and --confirm STAMP.
    Advice {
        #[arg(long, default_value="space",value_parser=["space","growth","schedule"])]
        focus: String,
        #[arg(long)]
        model: Option<String>,
        #[arg(long, default_value="local",value_parser=["local","deepseek","openai"])]
        service: String,
        /// Loopback only. Defaults to 11434.
        #[arg(long)]
        port: Option<u16>,
        /// Read one cloud API key from a pipe. Never pass a key as an argument.
        #[arg(long, requires = "confirm")]
        key_stdin: bool,
        #[arg(long)]
        confirm: Option<String>,
    },
    /// Run at most one due occurrence using the saved desktop policy.
    RunDue,
    /// Move only explicitly selected IDs from a recent preview to Trash.
    Clean {
        #[arg(long)]
        scan: String,
        #[arg(required = true, long = "id")]
        ids: Vec<String>,
        /// Acknowledge the move to system Trash.
        #[arg(long, required = true)]
        confirm: bool,
    },
    /// List batches, skipped items and recovery counts.
    History {
        #[arg(long)]
        batch: Option<String>,
    },
    /// Recover a previous batch without overwriting existing files.
    Restore { batch: String },
    /// Manage dedicated disposable scratch directories.
    Task {
        #[command(subcommand)]
        operation: TaskCommand,
    },
    /// Serve the restricted task workspace protocol on standard input/output.
    Mcp,
}

#[derive(Subcommand)]
enum TaskCommand {
    List,
    /// Create a new empty private scratch folder, never point at an existing path.
    Create {
        name: String,
    },
    /// Mark a task as finished after preserving deliverables outside its folder.
    Finish {
        id: String,
        #[arg(long, required = true)]
        disposable: bool,
    },
    /// Withdraw a disposal declaration. Use restore separately for moved items.
    Reopen {
        id: String,
    },
}

fn print(value: impl serde::Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(&value)?);
    Ok(())
}

fn main() -> Result<()> {
    let args = Args::parse();
    match args.command {
        Command::Mcp => return mcp::serve(),
        Command::Processes => return print(monitor::monitor()?),
        Command::Docker => return print(resources::docker_report()?),
        Command::Models => return print(resources::model_report()?),
        Command::Analyze {
            scope,
            min_mb,
            duplicates,
        } => return print(analyzer::analyze_disk(&scope, min_mb, duplicates)?),
        Command::Advice {
            focus,
            model,
            port,
            service,
            key_stdin,
            confirm,
        } => {
            let local = service == "local";
            ensure!(local || port.is_none(), "--port is for loopback only");
            ensure!(!local || !key_stdin, "Loopback does not accept a key");
            let endpoint = match service.as_str() {
                "deepseek" => "https://api.deepseek.com/v1".to_owned(),
                "openai" => "https://api.openai.com/v1".to_owned(),
                "local" => format!("http://127.0.0.1:{}/v1", port.unwrap_or(11434)),
                _ => anyhow::bail!("Unknown service"),
            };
            let preview = Engine::open()?.advice_preview(&focus)?;
            let Some(stamp) = confirm else {
                return print(preview.for_destination(endpoint, model.unwrap_or_default())?);
            };
            let model = model.ok_or_else(|| anyhow::anyhow!("--confirm requires --model"))?;
            let mut key = String::new();
            if !local {
                ensure!(
                    key_stdin && !io::stdin().is_terminal(),
                    "Cloud requests require --key-stdin and a non-interactive pipe"
                );
                io::stdin().lock().take(2051).read_line(&mut key)?;
                key.truncate(key.trim_end_matches(['\r', '\n']).len());
            }
            let answer = advice::analyze(
                advice::Request {
                    endpoint,
                    model,
                    focus,
                    key,
                    stamp,
                    confirm: true,
                },
                preview,
            )?;
            return print(serde_json::json!({"answer":answer}));
        }
        _ => {}
    }
    let mut e = Engine::open()?;
    match args.command {
        Command::Scan => print(e.scan()?),
        Command::Status => print(e.state()?),
        Command::RunDue => print(e.scheduled()?),
        Command::Clean { scan, ids, confirm } => {
            ensure!(confirm, "Pass --confirm");
            print(e.clean(&scan, &ids)?)
        }
        Command::Restore { batch } => print(e.restore(&batch)?),
        Command::History { batch } => match batch {
            Some(id) => print(e.details(&id)?),
            None => print(e.history()?),
        },
        Command::Task { operation } => match operation {
            TaskCommand::List => print(e.tasks()?),
            TaskCommand::Create { name } => print(e.create_task(&name)?),
            TaskCommand::Finish { id, disposable } => {
                ensure!(
                    disposable,
                    "Pass --disposable after exporting the task's deliverables"
                );
                e.change_task(&id, true)?;
                print(serde_json::json!({"finished":id}))
            }
            TaskCommand::Reopen { id } => {
                e.change_task(&id, false)?;
                print(serde_json::json!({"reopened":id}))
            }
        },
        _ => unreachable!(),
    }
}
