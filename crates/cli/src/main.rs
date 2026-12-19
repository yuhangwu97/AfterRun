//! CLI output on stdout is structured; diagnostics go to stderr.
mod mcp;
use afterrun_core::{monitor, Engine};
use anyhow::{ensure, Result};
use clap::{Parser, Subcommand};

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
