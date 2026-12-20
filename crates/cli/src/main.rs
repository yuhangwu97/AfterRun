//! CLI output on stdout is structured; diagnostics go to stderr.
mod mcp;
mod wrap;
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
    /// List the built-in harness IDs and their default inventory locations.
    Harnesses,
    /// Inventory known local memory, instruction and skill files. Metadata only.
    Memories,
    /// Read up to 32 selected files locally and print sensitive extracts to stdout.
    AnalyzeMemories {
        /// File ID from 'afterrun memories'. Repeat for each selected document.
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
        /// Allow local content reads. Masking may miss confidential details.
        #[arg(long, required = true)]
        confirm: bool,
    },
    /// Inspect local MCP declarations. Does not start or contact servers.
    McpInventory,
    /// Count registered AfterRun MCP sessions sharing this local profile.
    McpSessions,
    /// Add a custom home-relative tool directory to read-only inventory.
    Track { id: String, folder: String },
    /// Stop tracking one custom tool. Does not change its files or historical trends.
    Untrack { id: String },
    /// Run a CLI with a private task directory and archive its file list on exit.
    Wrap(wrap::Wrap),
    /// Scan known tool directories. Prints the preview ID and eligible file IDs.
    Scan,
    /// Explain Codex and Antigravity allocations without reading file bodies.
    Diagnose,
    /// Compare local startup-disk metadata with the last completed baseline.
    DiskGrowth {
        /// Save one private baseline, including selected local paths. Read-only on scanned files.
        #[arg(long, conflicts_with = "clear")]
        scan: bool,
        /// Forget this profile's disk baseline and last comparison.
        #[arg(long, requires = "confirm")]
        clear: bool,
        #[arg(long)]
        confirm: bool,
    },
    /// Session metadata only. Optionally attach a local review label.
    Sessions {
        #[arg(long, requires = "review")]
        id: Option<String>,
        #[arg(long, requires="id",value_parser=["keep","later","clear"])]
        review: Option<String>,
    },
    /// Project ledger, or an independent one-off local session estimate.
    ProjectCosts {
        #[arg(long, default_value_t = 7)]
        days: u32,
        /// Read aggregate JSON from stdin. Without --confirm only preview.
        #[arg(long, conflicts_with_all=["sessions","clear"])]
        import: bool,
        /// Explicitly allow local session reads, without saving their contents.
        #[arg(long, requires = "confirm", conflicts_with = "clear")]
        sessions: bool,
        #[arg(long, requires = "confirm")]
        clear: bool,
        #[arg(long)]
        confirm: bool,
    },
    /// Summarize cold files suitable for transparent compression. No paths or file bodies.
    ArchivePreview {
        #[arg(long, default_value_t = 7)]
        days: u32,
        /// One-based batch number. Read the returned page and pages before selecting.
        #[arg(long, default_value_t = 1)]
        page: usize,
        #[arg(long)]
        restore: bool,
    },
    /// Trial, pack or expand an explicitly reviewed group of idle files.
    Archive {
        #[arg(long)]
        stamp: String,
        /// Use the same batch number as the confirmed preview.
        #[arg(long, default_value_t = 1)]
        page: usize,
        #[arg(long, default_value_t = 7)]
        days: u32,
        #[arg(long = "group", required = true)]
        groups: Vec<String>,
        /// Restrict Antigravity groups to opaque task IDs from the same preview.
        #[arg(long = "task")]
        tasks: Vec<String>,
        #[arg(long,value_parser=["trial","pack","restore"])]
        operation: String,
        #[arg(long, required = true)]
        confirm: bool,
    },
    /// Show settings, latest inventory, weekly data, tasks and receipts.
    Status,
    /// Inspect AI process trees. Never sends a signal.
    Processes,
    /// Read image references and build cache from the selected local Docker context.
    Docker,
    /// Read-only eligibility check. Removing an image requires the desktop.
    DockerPreview { image_id: String },
    /// Inspect local model weights and shared storage.
    Models,
    /// Validate an independent LM Studio weight, including its GGUF header.
    ModelTrashPreview { path: String },
    /// Move one verified weight to Trash with a fresh, one-use preview.
    ModelTrash {
        #[arg(long)]
        stamp: String,
        #[arg(long, required = true)]
        confirm: bool,
    },
    /// Inspect a single tool's daily JSON on stdin. Save only with --confirm.
    ImportCosts {
        #[arg(long)]
        source: String,
        #[arg(long)]
        confirm: bool,
    },
    /// Read daily agent totals imported from user-selected reports.
    DailyCosts,
    /// Summarize up to 90 days of local activity. No file names or chat text.
    Digest {
        /// Save today's aggregate memory, skill and MCP counts after approval.
        #[arg(long, requires = "confirm")]
        capture: bool,
        #[arg(long, requires = "capture")]
        confirm: bool,
    },
    /// Find large files. --duplicates explicitly permits reading contents for local comparison.
    Analyze {
        #[arg(value_parser = ["downloads","movies","scratch"])]
        scope: String,
        #[arg(long, default_value_t = 100)]
        min_mb: u64,
        #[arg(long)]
        duplicates: bool,
    },
    /// Local usage and estimates for AfterRun's own model requests.
    Costs {
        /// 7, 30, or 0 for all recorded requests.
        #[arg(long, default_value_t = 30)]
        days: u32,
    },
    /// Preview a path-free report. Sends record local usage. Requires --model and --confirm STAMP to send.
    Advice {
        /// Checkup inspects document metadata and MCP declarations without a disk scan.
        #[arg(long, default_value="space",value_parser=["space","growth","schedule","checkup","archive","diagnosis"])]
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
    /// Estimate automatic candidates without saving settings or moving files.
    SchedulePreview {
        #[arg(long)]
        days: Option<u32>,
        #[arg(long, value_parser=["manual","daily","weekly"])]
        cadence: Option<String>,
        /// Local 24-hour clock, e.g. 18:30.
        #[arg(long)]
        time: Option<String>,
        /// 1 for Monday through 7 for Sunday, for weekly plans.
        #[arg(long)]
        weekday: Option<u32>,
    },
    /// Keep this group out of manual and scheduled moves. Manage exceptions in Settings.
    Protect {
        #[arg(long)]
        scan: String,
        #[arg(long)]
        group: String,
    },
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
    Restore {
        batch: String,
        /// Restore only this entry (count from 1 in the original batch listing).
        #[arg(long)]
        item: Option<usize>,
    },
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
    /// Show finish records or the original manifest for one archive.
    Archives {
        #[arg(long)]
        id: Option<String>,
    },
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
        Command::DiskGrowth {
            scan,
            clear,
            confirm,
        } => {
            use afterrun_core::growth;
            if clear {
                ensure!(confirm, "Pass --confirm");
                growth::clear()?;
                return print(serde_json::json!({"cleared":true}));
            }
            return if scan {
                print(growth::scan(|_| true)?)
            } else {
                print(growth::last()?)
            };
        }
        Command::ProjectCosts {
            days,
            import,
            sessions,
            clear,
            confirm,
        } => {
            use afterrun_core::project_costs;
            if import {
                let mut body = String::new();
                io::stdin().take(4_000_001).read_to_string(&mut body)?;
                return print(project_costs::import(&body, confirm)?);
            }
            if clear {
                ensure!(confirm, "Pass --confirm");
                project_costs::clear()?;
                return print(serde_json::json!({"cleared":true}));
            }
            if sessions {
                return print(project_costs::sessions(days, confirm)?);
            }
            return print(project_costs::report(days)?);
        }
        Command::Sessions { id, review } => {
            use afterrun_core::lifecycle;
            let engine = Engine::open()?;
            return match (id, review) {
                (Some(id), Some(action)) => print(lifecycle::set_review(&engine, &id, &action)?),
                _ => print(lifecycle::report(&engine)?),
            };
        }
        Command::Harnesses => return print(afterrun_core::harnesses::catalog()),
        Command::Memories => return print(Engine::open()?.memories()?),
        Command::AnalyzeMemories { ids, confirm } => {
            ensure!(confirm, "Pass --confirm to read the selected documents");
            return print(Engine::open()?.analyze_memories(&ids)?);
        }
        Command::McpInventory => return print(Engine::open()?.mcp_inventory()?),
        Command::McpSessions => return print(Engine::open()?.mcp_sessions()?),
        Command::Wrap(args) => std::process::exit(wrap::run(args)?),
        Command::Track { id, folder } => {
            let mut engine = Engine::open()?;
            engine.track(&id, Some(folder))?;
            return print(engine.settings()?.harness_roots);
        }
        Command::Untrack { id } => {
            let mut engine = Engine::open()?;
            engine.track(&id, None)?;
            return print(engine.settings()?.harness_roots);
        }
        Command::Mcp => return mcp::serve(),
        Command::Processes => return print(monitor::monitor()?),
        Command::Docker => return print(resources::docker_report()?),
        Command::DockerPreview { image_id } => {
            return print(resources::docker_preview(
                image_id,
                resources::docker_report()?.engine,
            )?)
        }
        Command::ModelTrashPreview { path } => {
            return print(Engine::open()?.model_trash_preview(&path)?)
        }
        Command::ModelTrash { stamp, confirm } => {
            return print(Engine::open()?.model_trash(&stamp, confirm)?)
        }
        Command::DailyCosts => return print(afterrun_core::daily_costs::report()?),
        Command::Digest { capture, confirm } => {
            let engine = Engine::open()?;
            let action = if capture && confirm {
                "capture"
            } else {
                "read"
            };
            return print(afterrun_core::digest::report(&engine, action)?);
        }
        Command::ImportCosts { source, confirm } => {
            ensure!(
                !io::stdin().is_terminal(),
                "Pipe in a daily report on stdin"
            );
            let mut body = String::new();
            io::stdin()
                .lock()
                .take(4_000_001)
                .read_to_string(&mut body)?;
            return print(afterrun_core::daily_costs::import(&source, &body, confirm)?);
        }
        Command::Models => return print(resources::model_report()?),
        Command::Costs { days } => return print(afterrun_core::costs::report(days)?),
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
            let Some(stamp) = confirm else {
                let preview = Engine::open()?.advice_preview(&focus)?;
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
            // Reading a credential pipe may block. Recheck the reviewed
            // report only once we're ready to send, then release the lock.
            let preview = Engine::open()?.advice_preview(&focus)?;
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
        Command::Diagnose => print(afterrun_core::diagnosis::report(&e)?),
        Command::ArchivePreview {
            days,
            restore,
            page,
        } => print(e.archive_preview_page(days, restore, page)?),
        Command::Archive {
            stamp,
            page,
            days,
            groups,
            tasks,
            operation,
            confirm,
        } => print(e.archive_run(
            afterrun_core::archive::Request {
                stamp,
                page,
                days,
                groups,
                tasks,
                operation,
                confirm,
            },
            |_, _| true,
        )?),
        Command::Status => print(e.state()?),
        Command::RunDue => print(e.scheduled()?),
        Command::SchedulePreview {
            days,
            cadence,
            time,
            weekday,
        } => {
            let mut cfg = e.settings()?;
            if let Some(days) = days {
                cfg.retention_days = days;
            }
            if let Some(cadence) = cadence {
                cfg.cadence = cadence;
                cfg.background_schedule = false;
            }
            if let Some(time) = time {
                let (h, m) = time
                    .split_once(':')
                    .ok_or_else(|| anyhow::anyhow!("Use HH:MM"))?;
                cfg.schedule_hour = h.parse()?;
                cfg.schedule_minute = m.parse()?;
            }
            if let Some(day) = weekday {
                cfg.schedule_weekday = day;
            }
            print(e.schedule_preview(&cfg)?)
        }
        Command::Protect { scan, group } => {
            e.protect(&scan, &group)?;
            print(serde_json::json!({"protected":group}))
        }
        Command::Clean { scan, ids, confirm } => {
            ensure!(confirm, "Pass --confirm");
            print(e.clean(&scan, &ids)?)
        }
        Command::Restore { batch, item } => match item {
            Some(n) => print(
                e.restore_one(
                    &batch,
                    n.checked_sub(1)
                        .ok_or_else(|| anyhow::anyhow!("Entry numbers start at 1"))?,
                )?,
            ),
            None => print(e.restore(&batch)?),
        },
        Command::History { batch } => match batch {
            Some(id) => print(e.details(&id)?),
            None => print(e.history()?),
        },
        Command::Task { operation } => match operation {
            TaskCommand::List => print(e.tasks()?),
            TaskCommand::Archives { id } => match id {
                Some(id) => print(e.archive_details(&id)?),
                None => print(e.archives()?),
            },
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
