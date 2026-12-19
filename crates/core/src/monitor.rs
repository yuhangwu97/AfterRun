//! Per-user process accounting. No argv, environment, activity contents or shell
//! commands are read. Generic runtimes inherit the nearest known tool ancestor
//! for display only. Neither process names nor numeric PIDs authorize a signal.
use crate::{Monitor, Process};
use anyhow::{bail, ensure, Context, Result};
use std::{
    collections::{HashMap, HashSet},
    ffi::CStr,
    io,
    mem::{size_of, size_of_val},
    path::Path,
    ptr,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

// Public macOS SDK: libproc.h, mach/mach_traps.h, mach/task_info.h.
// Keep audit tokens opaque. The kernel checks the PID *and* execution version.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
struct Audit([u32; 8]);

extern "C" {
    fn task_name_for_pid(task: u32, pid: libc::pid_t, name: *mut u32) -> i32;
    fn mach_port_deallocate(task: u32, name: u32) -> i32;
}

// Some supported macOS releases lack this symbol in libSystem. Allow a
// read-only monitor there instead of making the app fail to launch.
type Signal = unsafe extern "C" fn(*mut Audit, i32) -> i32;
static SIGNAL: LazyLock<Option<Signal>> = LazyLock::new(|| {
    // SAFETY: the fixed symbol and its C signature come from libproc.h.
    let sym = unsafe { libc::dlsym(libc::RTLD_DEFAULT, c"proc_signal_with_audittoken".as_ptr()) };
    (!sym.is_null()).then(|| unsafe { std::mem::transmute::<*mut libc::c_void, Signal>(sym) })
});

#[allow(deprecated)] // Bind Darwin's task-name API without adding a second Mach FFI crate.
fn audit(pid: u32) -> Option<Audit> {
    const TASK_AUDIT_TOKEN: u32 = 15;
    let mut token = Audit([0; 8]);
    let mut count = token.0.len() as u32;
    let mut port = 0;
    // SAFETY: A name port only allows metadata queries. task_info receives
    // eight 32-bit words of writable storage. Release the send right on error too.
    let result = unsafe {
        let me = libc::mach_task_self();
        if task_name_for_pid(me, pid as i32, &mut port) != 0 {
            return None;
        }
        let rc = libc::task_info(
            port,
            TASK_AUDIT_TOKEN,
            token.0.as_mut_ptr().cast(),
            &mut count,
        );
        mach_port_deallocate(me, port);
        rc
    };
    (result == 0 && count == 8 && token.0 != [0; 8]).then_some(token)
}

// SAFETY: callers choose the fixed integer/struct type documented for each
// sysctl. All storage is initialized before the kernel fills it.
unsafe fn read_sysctl<T>(name: &CStr) -> Option<T> {
    let mut n = size_of::<T>();
    let mut value: T = unsafe { std::mem::zeroed() };
    let status = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            ptr::addr_of_mut!(value).cast(),
            &mut n,
            ptr::null_mut(),
            0,
        )
    };
    (status == 0 && n == size_of::<T>()).then_some(value)
}

#[derive(Clone, PartialEq, Eq)]
struct Identity {
    pid: u32,
    parent: u32,
    started_us: u64,
    executable: String,
}

struct Node {
    identity: Identity,
    rss: u64,
    ticks: u64,
}

impl Identity {
    fn name(&self) -> &str {
        self.executable.rsplit('/').next().unwrap_or("")
    }

    fn tool(&self) -> Option<&'static str> {
        let path = Path::new(&self.executable);
        // Attribution only. Standalone macOS editors often ship Electron.
        // Never infer a harness from the command line of a shared interpreter.
        for app in [
            "Windsurf",
            "Antigravity",
            "Kiro",
            "TRAE",
            "Zed",
            "CodeBuddy",
            "Qoder",
            "Goose",
        ] {
            if (matches!(self.name(), "Electron" | "zed" | "goose") || self.name() == app)
                && path
                    .parent()?
                    .ends_with(format!("{app}.app/Contents/MacOS"))
            {
                return Some(app);
            }
        }
        match self.name() {
            "Codex" if path.ends_with("Codex.app/Contents/MacOS/Codex") => Some("Codex"),
            "Cursor" if path.ends_with("Cursor.app/Contents/MacOS/Cursor") => Some("Cursor"),
            "OpenCode" if path.ends_with("OpenCode.app/Contents/MacOS/OpenCode") => {
                Some("OpenCode")
            }
            "codex" | "codex-aarch64-apple-darwin" | "codex-x86_64-apple-darwin" => Some("Codex"),
            "claude" | "claude-code" => Some("Claude Code"),
            // Native Claude Code often resolves ~/.local/bin/claude to a
            // versioned executable, rather than a file named "claude".
            name if self.executable.contains("/.local/share/claude/versions/")
                && name.starts_with(|c: char| c.is_ascii_digit())
                && name.bytes().all(|b| b.is_ascii_digit() || b == b'.') =>
            {
                Some("Claude Code")
            }
            "opencode" => Some("OpenCode"),
            "copilot" => Some("GitHub Copilot CLI"),
            "droid" => Some("Droid"),
            "auggie" => Some("Auggie"),
            "openhands" => Some("OpenHands"),
            "openclaw" => Some("OpenClaw"),
            "cline" => Some("Cline"),
            "goose" if self.executable.contains("/.local/bin/") => Some("Goose"),
            "aider" => Some("Aider"),
            "kimi" => Some("Kimi CLI"),
            "qwen" => Some("Qwen Code"),
            "gemini" if self.executable.contains("/gemini-cli/") => Some("Gemini CLI"),
            _ => None,
        }
    }

    fn recognized_installation(&self) -> bool {
        let path = self.executable.as_str();
        path.contains("/Applications/Codex.app/Contents/")
            || path.ends_with("/Applications/ChatGPT.app/Contents/Resources/codex")
            || path.contains("/Applications/Cursor.app/Contents/")
            || path.contains("/Applications/OpenCode.app/Contents/")
            || path.contains("/.local/share/claude/versions/")
            || path.contains("/node_modules/@openai/codex/")
            || path.contains("/node_modules/@openai/codex-darwin-")
            || path.contains("/node_modules/@anthropic-ai/claude-code/")
            || path.contains("/node_modules/@google/gemini-cli/")
            || path.contains("/.opencode/bin/")
            || path.starts_with("/opt/homebrew/Caskroom/codex/")
            || path.starts_with("/usr/local/Caskroom/codex/")
    }

    fn helper(&self, tool: &str) -> bool {
        let path = Path::new(&self.executable);
        if [
            "/System",
            "/usr/bin",
            "/usr/sbin",
            "/bin",
            "/sbin",
            "/Library/Apple",
        ]
        .iter()
        .any(|dir| path.starts_with(dir))
        {
            return false;
        }
        let name = self.name();
        let dedicated_mcp = matches!(name, "playwright-mcp" | "mcp-server" | "mcp-proxy")
            || name.starts_with("mcp-server-");
        let headless = self.executable.contains("/ms-playwright/")
            && matches!(
                name,
                "headless_shell" | "chrome-headless-shell" | "headless_shell_macos"
            );
        let gpu = matches!(tool, "Codex" | "Cursor")
            && name == format!("{tool} Helper (GPU)")
            && path.ends_with(format!(
                "{tool}.app/Contents/Frameworks/{name}.app/Contents/MacOS/{name}"
            ));
        dedicated_mcp || headless || gpu
    }
}

fn node(pid: u32, uid: u32) -> Option<Node> {
    if !(2..=i32::MAX as u32).contains(&pid) {
        return None;
    }
    // SAFETY: proc_taskallinfo only contains numeric fields. Require the full
    // fixed-layout result and the requested PID before using its contents.
    let mut info: libc::proc_taskallinfo = unsafe { std::mem::zeroed() };
    let bytes = size_of_val(&info) as i32;
    let got = unsafe {
        libc::proc_pidinfo(
            pid as i32,
            libc::PROC_PIDTASKALLINFO,
            0,
            ptr::addr_of_mut!(info).cast(),
            bytes,
        )
    };
    let b = info.pbsd;
    if got != bytes
        || b.pbi_pid != pid
        || b.pbi_status == libc::SZOMB
        || b.pbi_uid != uid
        || b.pbi_ruid != uid
        || b.pbi_svuid != uid
        || b.pbi_start_tvsec == 0
    {
        return None;
    }
    let mut path = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: a writable buffer with the maximum path size, never an argv buffer.
    let len =
        unsafe { libc::proc_pidpath(pid as i32, path.as_mut_ptr().cast(), path.len() as u32) };
    if len <= 0 || len as usize >= path.len() {
        return None;
    }
    let executable = CStr::from_bytes_until_nul(&path).ok()?.to_str().ok()?;
    if !executable.starts_with('/') || executable.chars().any(char::is_control) {
        return None;
    }
    Some(Node {
        identity: Identity {
            pid,
            parent: b.pbi_ppid,
            executable: executable.to_owned(),
            started_us: b
                .pbi_start_tvsec
                .checked_mul(1_000_000)?
                .checked_add(b.pbi_start_tvusec)?,
        },
        rss: info.ptinfo.pti_resident_size,
        ticks: info
            .ptinfo
            .pti_total_user
            .saturating_add(info.ptinfo.pti_total_system),
    })
}

struct Tree {
    nodes: HashMap<u32, Node>,
    protected: Option<HashSet<u32>>,
}

impl Tree {
    fn read() -> Result<Self> {
        const PROC_UID_ONLY: u32 = 4;
        let uid = unsafe { libc::geteuid() };
        ensure!(
            uid != 0 && uid == unsafe { libc::getuid() },
            "Use a regular user account"
        );
        let mut list = vec![0i32; 1024];
        loop {
            let capacity = size_of_val(list.as_slice()) as i32;
            // SAFETY: proc_listpids takes/returns byte counts, not element counts.
            let bytes = unsafe {
                libc::proc_listpids(PROC_UID_ONLY, uid, list.as_mut_ptr().cast(), capacity)
            };
            ensure!(
                bytes > 0 && bytes <= capacity,
                "Unable to read local processes"
            );
            if bytes < capacity {
                list.truncate(bytes as usize / size_of::<i32>());
                break;
            }
            ensure!(list.len() < 131072, "Process list too large");
            list.resize(list.len() * 2, 0);
        }
        let nodes: HashMap<_, _> = list
            .into_iter()
            .filter_map(|pid| {
                let pid = u32::try_from(pid).ok()?;
                Some((pid, node(pid, uid)?))
            })
            .collect();

        // An incomplete parent chain disables *all* stop actions. Monitoring
        // continues even when TCC or a process exit hid one of our ancestors.
        let mut protected = HashSet::new();
        let mut pid = std::process::id();
        while pid > 1 && protected.insert(pid) {
            let Some(n) = nodes.get(&pid) else { break };
            pid = n.identity.parent;
        }
        Ok(Self {
            nodes,
            protected: (pid == 1).then_some(protected),
        })
    }

    fn lineage(&self, mut pid: u32) -> Option<(&'static str, Vec<&Identity>)> {
        let mut chain = Vec::new();
        let mut youngest = u64::MAX;
        for _ in 0..64 {
            if pid == std::process::id() {
                return None;
            }
            let identity = &self.nodes.get(&pid)?.identity;
            if identity.started_us > youngest {
                return None;
            }
            chain.push(identity);
            if let Some(tool) = identity.tool() {
                return Some((tool, chain));
            }
            youngest = identity.started_us;
            pid = identity.parent;
        }
        None
    }

    fn stoppable(&self, tool: &str, chain: &[&Identity]) -> Option<Proof> {
        let protected = self.protected.as_ref()?;
        let child = chain.first()?;
        if !matches!(
            tool,
            "Codex" | "Claude Code" | "Cursor" | "OpenCode" | "Gemini CLI"
        ) || chain.len() < 2
            || protected.contains(&child.pid)
            || !child.helper(tool)
            || !chain.last()?.recognized_installation()
            || SIGNAL.is_none()
        {
            return None;
        }
        // A shell, IDE terminal, build tool or user script between the root
        // and the helper breaks authority. Generic Node/Python never qualify.
        if !chain[1..chain.len() - 1]
            .iter()
            .all(|parent| parent.helper(tool))
        {
            return None;
        }
        let uid = unsafe { libc::geteuid() };
        let token = audit(child.pid)?;
        for identity in chain {
            if node(identity.pid, uid)?.identity != **identity {
                return None;
            }
        }
        if token != audit(child.pid)? {
            return None;
        }
        Some(Proof {
            token,
            chain: chain.iter().map(|p| (*p).clone()).collect(),
        })
    }
}

#[derive(PartialEq, Eq)]
struct Proof {
    token: Audit,
    chain: Vec<Identity>,
}

struct Ticket {
    key: String,
    created: Instant,
    proof: Proof,
}

const LIFETIME: Duration = Duration::from_secs(60);
static TICKETS: LazyLock<Mutex<HashMap<u32, Ticket>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

// XNU fill_taskprocinfo returns Mach absolute time ticks, not nanoseconds.
// Lifetime CPU percentage uses one logical CPU as 100%.
#[allow(deprecated)]
fn tick_ns() -> Result<f64> {
    let mut ratio = libc::mach_timebase_info { numer: 0, denom: 0 };
    // SAFETY: ratio is a valid writable mach_timebase_info.
    ensure!(
        unsafe { libc::mach_timebase_info(&mut ratio) } == 0 && ratio.denom != 0,
        "CPU timebase unavailable"
    );
    Ok(f64::from(ratio.numer) / f64::from(ratio.denom))
}

pub fn monitor() -> Result<Monitor> {
    let tree = Tree::read()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_micros() as u64;
    let ns = tick_ns()?;
    let mut processes = Vec::new();
    let mut tickets = TICKETS
        .lock()
        .map_err(|_| anyhow::anyhow!("Monitor unavailable"))?;
    let mut next = HashMap::new();
    for (&pid, n) in &tree.nodes {
        let Some((tool, chain)) = tree.lineage(pid) else {
            continue;
        };
        let mut token = String::new();
        if let Some(proof) = tree.stoppable(tool, &chain) {
            let ticket = tickets
                .remove(&pid)
                .filter(|ticket| ticket.proof == proof && ticket.created.elapsed() < LIFETIME)
                .unwrap_or_else(|| Ticket {
                    key: Uuid::new_v4().to_string(),
                    created: Instant::now(),
                    proof,
                });
            token = ticket.key.clone();
            next.insert(pid, ticket);
        }
        let elapsed_us = now.saturating_sub(n.identity.started_us);
        let cpu = if elapsed_us > 0 {
            n.ticks as f64 * ns / (elapsed_us as f64 * 10.0)
        } else {
            0.0
        };
        let name = if n
            .identity
            .executable
            .contains("/.local/share/claude/versions/")
        {
            "claude".into()
        } else {
            n.identity.name().to_owned()
        };
        processes.push(Process {
            pid,
            ppid: n.identity.parent,
            name,
            tool: tool.into(),
            rss: n.rss,
            cpu,
            elapsed: elapsed_us / 1_000_000,
            can_stop: !token.is_empty(),
            token,
        });
    }
    *tickets = next;
    drop(tickets);
    processes.sort_by_key(|p| (std::cmp::Reverse(p.rss), p.pid));
    // SAFETY: these are the exact sysctl types from sys/sysctl.h. Pressure
    // flags use the public dispatch/source.h values. Unknown stays unknown.
    let memory =
        unsafe { read_sysctl::<u64>(c"hw.memsize") }.context("Physical memory unavailable")?;
    let swap = unsafe { read_sysctl::<libc::xsw_usage>(c"vm.swapusage") }
        .context("Swap usage unavailable")?
        .xsu_used;
    let pressure = match unsafe { read_sysctl::<u32>(c"kern.memorystatus_vm_pressure_level") } {
        Some(1) => "normal",
        Some(2) => "warning",
        Some(4) => "critical",
        _ => "unknown",
    }
    .into();
    Ok(Monitor {
        processes,
        memory,
        swap,
        pressure,
    })
}

/// Called only after an explicit confirmation. Never fall back to kill(pid),
/// escalate privileges, send SIGKILL, or signal a process group.
pub fn terminate(pid: u32, token: &str) -> Result<()> {
    let stale =
        "进程状态已变化，请刷新 · Process changed or selection expired. Refresh before retrying.";
    let ticket = TICKETS
        .lock()
        .map_err(|_| anyhow::anyhow!("Monitor unavailable"))?
        .remove(&pid)
        .filter(|t| t.key == token && t.created.elapsed() < LIFETIME)
        .context(stale)?;
    let current = Tree::read()?;
    let (tool, chain) = current.lineage(pid).context(stale)?;
    let mut proof = current.stoppable(tool, &chain).context(stale)?;
    ensure!(ticket.proof == proof, "{stale}");
    // SAFETY: full kernel-supplied audit token for this exact execution.
    // libproc returns a positive errno on failure, not -1.
    let signal = (*SIGNAL).context(stale)?;
    let rc = unsafe { signal(&mut proof.token, libc::SIGTERM) };
    if rc != 0 {
        bail!("SIGTERM: {}", io::Error::from_raw_os_error(rc))
    }
    Ok(())
}
