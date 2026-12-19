//! Launch one foreground process without intercepting its terminal or output.
use afterrun_core::{tasks::WrapOutcome, Engine, Task};
use anyhow::{Context, Result};
use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, IsTerminal, Write},
    os::unix::{
        fs::{MetadataExt, OpenOptionsExt},
        process::ExitStatusExt,
    },
    process::{Child, Command, ExitStatus},
    sync::atomic::{AtomicI32, Ordering},
    thread,
    time::Duration,
};

#[derive(clap::Args)]
pub struct Wrap {
    /// Allow later cleanup of eligible scratch files only on successful exit.
    #[arg(long)]
    disposable: bool,
    /// Short task name stored in local history. Do not put secrets here.
    label: String,
    /// Foreground executable and arguments. Only files written under
    /// $AFTERRUN_TASK_DIR can be listed in the archive. The cwd is unchanged.
    #[arg(last = true, required = true, num_args = 1.., value_name = "PROGRAM_AND_ARGS")]
    command: Vec<OsString>,
}

static SIGNAL: AtomicI32 = AtomicI32::new(0);

extern "C" fn interrupted(signal: libc::c_int) {
    SIGNAL.store(signal, Ordering::SeqCst);
}

fn watch_signals() -> io::Result<()> {
    // This command owns the CLI process and exits when run() returns. Caught
    // handlers reset on exec. The handler itself only touches an atomic.
    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = interrupted as *const () as libc::sighandler_t;
        action.sa_flags = libc::SA_RESTART;
        libc::sigemptyset(&mut action.sa_mask);
        for signal in [libc::SIGINT, libc::SIGQUIT, libc::SIGHUP, libc::SIGTERM] {
            if libc::sigaction(signal, &action, std::ptr::null_mut()) != 0 {
                return Err(io::Error::last_os_error());
            }
        }
    }
    Ok(())
}

fn wait(mut child: Child) -> io::Result<(ExitStatus, bool)> {
    let mut interrupted = false;
    let tty = io::stdin().is_terminal();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok((status, interrupted));
        }
        let signal = SIGNAL.swap(0, Ordering::SeqCst);
        if signal != 0 {
            interrupted = true;
            // The terminal already sends keyboard interrupts to the entire
            // foreground group. Forward other signals to this unreaped child
            // only. Never escalate them or signal the child's process group.
            if !(tty && matches!(signal, libc::SIGINT | libc::SIGQUIT)) {
                unsafe { libc::kill(child.id() as libc::pid_t, signal) };
            }
        }
        thread::sleep(Duration::from_millis(80));
    }
}

fn engine() -> Result<Engine> {
    for _ in 0..30 {
        match Engine::open() {
            Err(e) if matches!(e.downcast_ref(), Some(fs::TryLockError::WouldBlock)) => {
                thread::sleep(Duration::from_millis(100));
            }
            result => return result,
        }
    }
    Engine::open()
}

// No command, label, arguments, environment, paths or child output in messages.
fn notice(task: &Task, text: &str) {
    let _ = writeln!(io::stderr().lock(), "AfterRun {} · {text}", task.id);
}

fn archive(task: &Task, dir: &File, outcome: WrapOutcome) -> Result<()> {
    let engine = engine()?;
    let original = dir.metadata()?;
    let current = fs::symlink_metadata(&task.path)?;
    anyhow::ensure!(
        current.is_dir() && (original.dev(), original.ino()) == (current.dev(), current.ino()),
        "Task folder replaced"
    );
    engine.finish_wrap(&task.id, outcome)
}

pub fn run(args: Wrap) -> Result<i32> {
    let (program, argv) = args.command.split_first().context("Missing executable")?;
    watch_signals()?;
    // Release the profile lock before starting the child. A long session
    // must not block other tasks, the desktop, or scheduled scans.
    let task = engine()?.create_task(&args.label)?;
    notice(
        &task,
        "仅归档 $AFTERRUN_TASK_DIR 下的文件清单 · Only files in $AFTERRUN_TASK_DIR are listed. No content backup.",
    );
    let dir = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW_ANY)
        .open(&task.path)
        .context("Task folder unavailable. Check the active task before retrying.")?;
    let pending = SIGNAL.load(Ordering::SeqCst);
    let (code, outcome) = if pending != 0 {
        (128 + pending, WrapOutcome::Interrupted(128 + pending))
    } else {
        match Command::new(program)
            .args(argv)
            .env("AFTERRUN_TASK_ID", &task.id)
            .env("AFTERRUN_TASK_DIR", &task.path)
            .spawn()
        {
            Err(e) => {
                let code = if e.kind() == io::ErrorKind::NotFound {
                    127
                } else {
                    126
                };
                notice(&task, "无法启动指定程序 · Could not launch executable.");
                (code, WrapOutcome::LaunchFailed(code))
            }
            Ok(child) => match wait(child) {
                Ok((status, interrupted)) => {
                    let code = status
                        .code()
                        .unwrap_or_else(|| 128 + status.signal().unwrap_or(0));
                    let outcome = if status.signal().is_some() {
                        WrapOutcome::Signaled(code)
                    } else if interrupted || SIGNAL.load(Ordering::SeqCst) != 0 {
                        WrapOutcome::Interrupted(code)
                    } else if status.success() {
                        WrapOutcome::Success {
                            disposable: args.disposable,
                        }
                    } else {
                        WrapOutcome::Failed(code)
                    };
                    (code, outcome)
                }
                Err(_) => {
                    notice(
                        &task,
                        "未能确认退出，保留任务 · Exit unknown. Review the active task.",
                    );
                    return Ok(125);
                }
            },
        }
    };
    let opted_in = matches!(outcome, WrapOutcome::Success { disposable: true });
    if archive(&task, &dir, outcome).is_err() {
        notice(
            &task,
            "未能自动归档，请核对任务 · Automatic archive failed. Review the task.",
        );
    } else if opted_in {
        notice(
            &task,
            "已归档，允许到期整理 · Archived. Eligible files may be cleaned after retention.",
        );
    } else {
        notice(
            &task,
            "仅归档，文件仍受保护 · Archived. Files remain protected.",
        );
    }
    Ok(code)
}
