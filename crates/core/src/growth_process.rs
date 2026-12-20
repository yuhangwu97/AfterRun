//! Read-only Darwin evidence for disk growth. A writable handle is only a
//! possible writer. Process-wide disk I/O cannot be assigned to that file.
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    mem::{size_of, size_of_val, zeroed},
    ptr,
    sync::{mpsc, Mutex},
    time::{Duration, Instant},
};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Writer {
    pub name: String,
    pub pid: i32,
    pub bytes: u64,
}

#[derive(Clone, PartialEq, Eq)]
struct Identity {
    name: String,
    started: (u64, u64),
}

#[derive(Default)]
struct Handles {
    by_file: HashMap<(u64, u64), Vec<String>>,
    visible: bool,
}

#[derive(Default)]
pub(crate) struct Sample {
    counters: BTreeMap<i32, (Identity, u64)>,
    handles: Handles,
}

impl Sample {
    /// Called on the scan worker, never on the UI thread.
    pub(crate) fn take() -> Self {
        let mut sample = Self::default();
        let uid = unsafe { libc::geteuid() };
        if uid == 0 || uid != unsafe { libc::getuid() } {
            return sample;
        }
        const PROC_UID_ONLY: u32 = 4;
        let mut pids = vec![0i32; 8192];
        let capacity = size_of_val(pids.as_slice()) as i32;
        // SAFETY: proc_listpids takes and returns byte counts.
        let bytes =
            unsafe { libc::proc_listpids(PROC_UID_ONLY, uid, pids.as_mut_ptr().cast(), capacity) };
        if bytes <= 0 || bytes > capacity {
            return sample;
        }
        pids.truncate(bytes as usize / size_of::<i32>());
        pids.sort_unstable();
        pids.dedup();
        let mut owners = Vec::new();
        for pid in pids.into_iter().filter(|pid| *pid > 1) {
            let Some(id) = identity(pid, uid) else {
                continue;
            };
            // SAFETY: libproc declares an opaque rusage_info_t* and expects
            // the address of the structure corresponding to the given flavor.
            let mut usage: libc::rusage_info_v2 = unsafe { zeroed() };
            let rc = unsafe {
                libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V2, ptr::addr_of_mut!(usage).cast())
            };
            if rc == 0 && identity(pid, uid).as_ref() == Some(&id) {
                sample
                    .counters
                    .insert(pid, (id.clone(), usage.ri_diskio_byteswritten));
            }
            owners.push((pid, id));
        }
        sample.handles = handles(owners, uid);
        sample
    }

    pub(crate) fn writers(&self, dev: u64, ino: u64) -> Vec<String> {
        // Darwin dev_t is 32-bit. MetadataExt may sign-extend it to u64.
        self.handles
            .by_file
            .get(&(dev as u32 as u64, ino))
            .cloned()
            .unwrap_or_default()
    }

    pub(crate) fn changes(&self, earlier: &Self) -> Vec<Writer> {
        let mut changes = Vec::new();
        for (&pid, (id, total)) in &self.counters {
            let Some((old, before)) = earlier.counters.get(&pid) else {
                continue;
            };
            if id == old && total > before {
                changes.push(Writer {
                    name: id.name.clone(),
                    pid,
                    bytes: total - before,
                });
            }
        }
        changes.sort_by_key(|row| (std::cmp::Reverse(row.bytes), row.pid));
        changes.truncate(12);
        changes
    }

    /// The flag means at least one vnode query succeeded. Protected or
    /// short-lived descriptors can be missed even with a successful sample.
    pub(crate) fn coverage(&self) -> (usize, bool) {
        (self.counters.len(), self.handles.visible)
    }
}

fn identity(pid: i32, uid: u32) -> Option<Identity> {
    // SAFETY: fixed numeric fields and char arrays. Ignore short results.
    let mut b: libc::proc_bsdinfo = unsafe { zeroed() };
    let size = size_of_val(&b) as i32;
    let n = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            ptr::addr_of_mut!(b).cast(),
            size,
        )
    };
    if n != size
        || b.pbi_pid != pid as u32
        || b.pbi_status == libc::SZOMB
        || b.pbi_uid != uid
        || b.pbi_ruid != uid
        || b.pbi_svuid != uid
        || b.pbi_start_tvsec == 0
    {
        return None;
    }
    let raw: &[libc::c_char] = if b.pbi_name[0] != 0 {
        &b.pbi_name
    } else {
        &b.pbi_comm
    };
    let bytes = raw
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    let name = String::from_utf8(bytes).ok()?;
    if name.trim().is_empty() || name.contains('/') || name.chars().any(char::is_control) {
        return None;
    }
    Some(Identity {
        name,
        started: (b.pbi_start_tvsec, b.pbi_start_tvusec),
    })
}

// sys/proc_info.h: proc_fileinfo followed by vnode_info. The path-bearing
// variant is deliberately never requested. fi_openflags contains kernel F*
// bits, so FWRITE covers both write-only and read/write descriptors.
#[repr(C)]
struct VnodeFd {
    flags: u32,
    status: u32,
    offset: libc::off_t,
    kind: i32,
    guard: u32,
    info: libc::vnode_info,
}
const PROC_PIDFDVNODEINFO: i32 = 1;
const FWRITE: u32 = 2;

fn handles(owners: Vec<(i32, Identity)>, uid: u32) -> Handles {
    // vn_stat can stall on an unresponsive mount. Allow only one outstanding
    // worker and return PID counters independently if the deadline expires.
    static ACTIVE: Mutex<()> = Mutex::new(());
    let (tx, rx) = mpsc::sync_channel(1);
    let deadline = Instant::now() + Duration::from_millis(350);
    let worker = std::thread::Builder::new()
        .name("growth-fds".into())
        .spawn(move || {
            let Ok(_guard) = ACTIVE.try_lock() else {
                return;
            };
            let _ = tx.send(read_handles(owners, uid, deadline));
        });
    if worker.is_err() {
        return Handles::default();
    }
    rx.recv_timeout(Duration::from_millis(450))
        .unwrap_or_default()
}

fn read_handles(owners: Vec<(i32, Identity)>, uid: u32, deadline: Instant) -> Handles {
    let mut result = Handles::default();
    let mut fds = vec![
        libc::proc_fdinfo {
            proc_fd: -1,
            proc_fdtype: 0
        };
        4096
    ];
    let capacity = size_of_val(fds.as_slice()) as i32;
    let mut budget = 65_536;
    for (pid, id) in owners {
        if budget == 0 || Instant::now() >= deadline {
            break;
        }
        if identity(pid, uid).as_ref() != Some(&id) {
            continue;
        }
        // SAFETY: the buffer holds initialized proc_fdinfo records. Only
        // process complete entries within the returned byte count.
        let n = unsafe {
            libc::proc_pidinfo(
                pid,
                libc::PROC_PIDLISTFDS,
                0,
                fds.as_mut_ptr().cast(),
                capacity,
            )
        };
        if n <= 0 || n > capacity {
            continue;
        }
        let mut files = Vec::new();
        for fd in &fds[..n as usize / size_of::<libc::proc_fdinfo>()] {
            if fd.proc_fdtype != libc::PROX_FDTYPE_VNODE as u32 || fd.proc_fd < 0 {
                continue;
            }
            if budget == 0 || Instant::now() >= deadline {
                break;
            }
            budget -= 1;
            // SAFETY: fixed C layout above, all fields numeric. Discard
            // inaccessible, closed and reused non-vnode descriptors.
            let mut vnode: VnodeFd = unsafe { zeroed() };
            let size = size_of_val(&vnode) as i32;
            let got = unsafe {
                libc::proc_pidfdinfo(
                    pid,
                    fd.proc_fd,
                    PROC_PIDFDVNODEINFO,
                    ptr::addr_of_mut!(vnode).cast(),
                    size,
                )
            };
            if got != size {
                continue;
            }
            result.visible = true;
            let stat = vnode.info.vi_stat;
            if vnode.flags & FWRITE != 0
                && stat.vst_mode & libc::S_IFMT == libc::S_IFREG
                && stat.vst_ino != 0
            {
                files.push((u64::from(stat.vst_dev), stat.vst_ino));
            }
        }
        if files.is_empty() || identity(pid, uid).as_ref() != Some(&id) {
            continue;
        }
        files.sort_unstable();
        files.dedup();
        for key in files {
            let writers = result.by_file.entry(key).or_default();
            if writers.len() < 3 {
                writers.push(format!("{} (PID {})", id.name, pid));
            }
        }
    }
    result
}
