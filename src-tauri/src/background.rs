//! The opt-in scheduled agent is independent of the "open at login" helper.
//! The caller holds the shared engine lock through apply and settings commit.
use afterrun_core::Settings;
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    ffi::{CStr, CString},
    fs::{self, DirBuilder, OpenOptions},
    io::{ErrorKind, Read, Write},
    os::unix::{
        ffi::OsStrExt,
        fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const LABEL: &str = "io.github.yuhangwu97.afterrun.schedule";
const DUE_ARG: &str = "--run-due-only";
const CONFLICT: &str = "检测到非收工的同名文件或服务，已停止操作 · Unrecognized file or service at the schedule location";
const UNAVAILABLE: &str =
    "请核对系统设置中的登录项及后台活动 · Check Login Items & Extensions in System Settings";
const ROLLBACK: &str = "未完整还原后台计划，请检查登录项 · Could not fully restore the previous background schedule. Check Login Items.";

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Calendar {
    hour: u32,
    minute: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    weekday: Option<u32>,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Agent {
    label: String,
    program_arguments: Vec<String>,
    run_at_load: bool,
    start_calendar_interval: Calendar,
    environment_variables: BTreeMap<String, String>,
}

impl Agent {
    fn new(path: String, calendar: Calendar) -> Self {
        Self {
            label: LABEL.into(),
            program_arguments: vec![path, DUE_ARG.into()],
            run_at_load: true,
            start_calendar_interval: calendar,
            environment_variables: BTreeMap::from([("AFTERRUN_SCHEDULE_AGENT".into(), "1".into())]),
        }
    }

    fn for_settings(settings: &Settings) -> Result<Self> {
        ensure!(
            matches!(settings.cadence.as_str(), "daily" | "weekly")
                && settings.schedule_hour <= 23
                && settings.schedule_minute <= 59
                && (1..=7).contains(&settings.schedule_weekday),
            "Invalid schedule"
        );
        let executable = std::env::current_exe()?.canonicalize()?;
        let path = executable.to_str().context("Invalid executable path")?;
        ensure!(
            executable.is_absolute()
                && !path.chars().any(char::is_control)
                && !path.contains("/AppTranslocation/"),
            "请先将收工安装到应用程序目录 · Install AfterRun in Applications first"
        );
        Ok(Self::new(
            path.into(),
            Calendar {
                hour: settings.schedule_hour,
                minute: settings.schedule_minute,
                // launchd accepts Sunday as 0 or 7.
                weekday: (settings.cadence == "weekly").then_some(settings.schedule_weekday),
            },
        ))
    }

    fn encode(&self) -> Result<Vec<u8>> {
        let mut xml = Vec::new();
        plist::to_writer_xml(&mut xml, self)?;
        Ok(xml)
    }

    fn decode(xml: &[u8]) -> Result<Self> {
        let agent: Agent = plist::from_reader_xml(xml).context(CONFLICT)?;
        let executable = agent.program_arguments.first().context(CONFLICT)?;
        let path = Path::new(executable);
        let expected = std::env::current_exe()?;
        let cal = &agent.start_calendar_interval;
        // Allow a relocated app, but never a different executable, extra
        // arguments or keys, a wrapper, or a plist with the label alone.
        ensure!(
            path.is_absolute()
                && path.file_name() == expected.file_name()
                && !executable.chars().any(char::is_control)
                && cal.hour <= 23
                && cal.minute <= 59
                && cal.weekday.is_none_or(|d| (1..=7).contains(&d))
                && agent.label == LABEL
                && agent.run_at_load
                && agent.program_arguments.len() == 2
                && agent.program_arguments[1] == DUE_ARG
                && agent.environment_variables.len() == 1
                && agent
                    .environment_variables
                    .get("AFTERRUN_SCHEDULE_AGENT")
                    .is_some_and(|v| v == "1")
                && agent.encode()? == xml,
            CONFLICT
        );
        Ok(agent)
    }
}

fn uid() -> u32 {
    // SAFETY: geteuid takes no arguments.
    unsafe { libc::geteuid() }
}

fn location(create: bool) -> Result<PathBuf> {
    let user = uid();
    ensure!(user != 0, "Run as a regular user");
    // A developer may launch a second copy with an isolated HOME. Registering
    // that profile in the real GUI login session would target the wrong data.
    let mut pwd = std::mem::MaybeUninit::<libc::passwd>::uninit();
    let mut buf = vec![0u8; 65536];
    let mut result = std::ptr::null_mut();
    // SAFETY: pwd, buffer and result remain live through the lookup and copy.
    let home = unsafe {
        let code = libc::getpwuid_r(
            user,
            pwd.as_mut_ptr(),
            buf.as_mut_ptr().cast(),
            buf.len(),
            &mut result,
        );
        ensure!(
            code == 0 && !result.is_null() && !(*result).pw_dir.is_null(),
            UNAVAILABLE
        );
        PathBuf::from(std::ffi::OsStr::from_bytes(
            CStr::from_ptr((*result).pw_dir).to_bytes(),
        ))
    };
    let profile = PathBuf::from(std::env::var_os("HOME").context(UNAVAILABLE)?);
    ensure!(
        home.is_absolute() && home == profile && home.canonicalize()? == home,
        UNAVAILABLE
    );
    let library = home.join("Library");
    let dir = library.join("LaunchAgents");
    for parent in [&home, &library, &dir] {
        if parent == &dir && create {
            match DirBuilder::new().mode(0o700).create(parent) {
                Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(e.into()),
                _ => {}
            }
        }
        let info = match parent.symlink_metadata() {
            Err(e) if parent == &dir && !create && e.kind() == ErrorKind::NotFound => break,
            meta => meta?,
        };
        ensure!(
            info.is_dir() && info.uid() == user && info.mode() & 0o022 == 0,
            CONFLICT
        );
    }
    Ok(dir.join(format!("{LABEL}.plist")))
}

fn read(path: &Path) -> Result<Option<Agent>> {
    let handle = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(path)
    {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        file => file.context(CONFLICT)?,
    };
    let info = handle.metadata()?;
    ensure!(
        info.is_file()
            && info.nlink() == 1
            && info.uid() == uid()
            && info.mode() & 0o7777 == 0o600
            && info.len() < 16384,
        CONFLICT
    );
    let mut xml = Vec::new();
    handle.take(16384).read_to_end(&mut xml)?;
    ensure!(xml.len() < 16384, CONFLICT);
    Agent::decode(&xml).map(Some)
}

fn launchctl() -> Command {
    let mut cmd = Command::new("/bin/launchctl");
    cmd.env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

fn loaded(path: &Path) -> Result<bool> {
    let service = format!("gui/{}/{LABEL}", uid());
    let output = launchctl().args(["print", &service]).output()?;
    if !output.status.success() {
        // launchctl's service-not-found result. Other errors must not be
        // interpreted as permission to replace a possibly unrelated job.
        ensure!(
            matches!(output.status.code(), Some(113) | Some(libc::ESRCH)),
            UNAVAILABLE
        );
        return Ok(false);
    }
    // Never log launchctl print: its output can include the user's environment.
    let expected = path.to_str().context(CONFLICT)?;
    ensure!(
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .find_map(|line| line.trim().strip_prefix("path = "))
            == Some(expected),
        CONFLICT
    );
    Ok(true)
}

fn change(action: &str, path: &Path) -> Result<()> {
    let status = launchctl()
        .arg(action)
        .arg(format!("gui/{}", uid()))
        .arg(path)
        .stdout(Stdio::null())
        .status()?;
    ensure!(status.success(), "{UNAVAILABLE} ({action})");
    Ok(())
}

// All exchanges are within the same user directory. Never use an ordinary
// overwriting rename, even after checking that a target doesn't exist.
fn rename(from: &Path, to: &Path, flags: libc::c_uint) -> Result<()> {
    let from = CString::new(from.as_os_str().as_bytes())?;
    let to = CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: both paths are live nul-terminated strings.
    if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), flags) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

fn install(path: &Path, old: Option<&Agent>, next: &Agent) -> Result<()> {
    let xml = next.encode()?;
    // SAFETY: arc4random takes no arguments. create_new prevents collisions.
    let suffix = unsafe { libc::arc4random() };
    let temp = path.with_file_name(format!(".{LABEL}.{suffix:08x}.tmp"));
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW_ANY)
        .open(&temp)?;
    let stage = (|| -> Result<()> {
        file.write_all(&xml)?;
        file.sync_all()?;
        ensure!(
            read(&temp)?.as_ref() == Some(next) && read(path)?.as_ref() == old,
            CONFLICT
        );
        Ok(())
    })();
    let mode = if old.is_some() {
        libc::RENAME_SWAP
    } else {
        libc::RENAME_EXCL
    };
    if let Err(e) = stage.and_then(|()| rename(&temp, path, mode)) {
        let _ = fs::remove_file(&temp);
        return Err(e);
    }
    let register = (|| -> Result<()> {
        ensure!(
            read(&temp)?.as_ref() == old && read(path)?.as_ref() == Some(next),
            CONFLICT
        );
        change("bootstrap", path)
    })();
    if let Err(err) = register {
        ensure!(read(path)?.as_ref() == Some(next), ROLLBACK);
        if old.is_some() {
            rename(&temp, path, libc::RENAME_SWAP).context(ROLLBACK)?;
        } else {
            rename(path, &temp, libc::RENAME_EXCL).context(ROLLBACK)?;
        }
        fs::remove_file(&temp).context(ROLLBACK)?;
        return Err(err);
    }
    // bootstrap has committed the new job. A failure to remove the private,
    // non-launchable backup must not send apply down its rollback branch.
    if old.is_some() && read(&temp).is_ok_and(|value| value.as_ref() == old) {
        let _ = fs::remove_file(&temp);
    }
    Ok(())
}

pub fn apply(settings: &Settings) -> Result<()> {
    let enabled = settings.background_schedule;
    let path = location(enabled)?;
    let prior = read(&path)?;
    let active = loaded(&path)?;
    if !enabled && prior.is_none() {
        ensure!(!active, "注册文件已丢失，请注销并重新登录 macOS · Registration file missing. Sign out and back in.");
        return Ok(());
    }
    ensure!(!active || prior.is_some(), CONFLICT);
    let wanted = if enabled {
        Some(Agent::for_settings(settings)?)
    } else {
        None
    };
    if active && prior == wanted {
        return Ok(());
    }
    if active {
        change("bootout", &path)?;
    }
    let operation = if let Some(next) = wanted {
        install(&path, prior.as_ref(), &next)
    } else {
        (|| -> Result<()> {
            ensure!(read(&path)? == prior, CONFLICT);
            fs::remove_file(&path)?;
            Ok(())
        })()
    };
    if let Err(err) = operation {
        // Never reactivate a job after the user withdrew permission. The
        // saved background flag also blocks any surviving launchd process.
        if active && enabled {
            ensure!(read(&path)? == prior, ROLLBACK);
            change("bootstrap", &path).context(ROLLBACK)?;
        }
        return Err(err);
    }
    Ok(())
}

pub fn status(settings: &Settings) -> Result<String> {
    let path = location(false)?;
    let previous = match read(&path) {
        Ok(value) => value,
        Err(_) => return Ok("conflict".into()),
    };
    let Some(agent) = previous else {
        return Ok(if loaded(&path)? { "orphan" } else { "absent" }.into());
    };
    let state = if loaded(&path)?
        && settings.background_schedule
        && agent == Agent::for_settings(settings)?
    {
        "registered"
    } else {
        "repair"
    };
    Ok(state.into())
}
