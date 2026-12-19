//! A separate, manual-only LM Studio action. The engine holds its cross-process
//! lock throughout each call. Only the journal can move the approved inode.
use crate::{cleanup, resources, scan, storage, Candidate, Receipt, Settings};
use anyhow::{bail, ensure, Context, Result};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    ffi::CString,
    fs::File,
    os::unix::{
        ffi::OsStrExt,
        fs::{FileExt, MetadataExt},
        io::AsRawFd,
    },
    path::{Path, PathBuf},
};
use uuid::Uuid;

const TTL: i64 = 300;
const EXPIRED: &str = "预检已失效，请重新预检 · Preview expired or already used. Check again.";
const CHANGED: &str =
    "文件或保护条件已改变，请重新预检 · File or protections changed. Check again.";
const NOT_SINGLE: &str = "仅支持 LM Studio 默认目录中的独立单文件 GGUF · Requires a standalone GGUF in a default LM Studio folder";
const UNSAFE: &str = "目录有保护标记、链接、跨卷或权限不符 · Protected folder, link, different volume or unsafe permissions";
const BAD_HEADER: &str =
    "无法确认是完整的独立 GGUF 模型，已保留 · Unsupported, split or incomplete GGUF. File kept.";

#[derive(Serialize)]
pub struct Preview {
    pub stamp: String,
    pub path: String,
    pub bytes: u64,
    pub logical: u64,
    pub modified: i64,
    pub retention_days: u32,
    pub expires_at: i64,
}

// Lexical check also used for recovery, when the original file is absent.
pub(crate) fn authorized(relative: &str) -> bool {
    let mut parts = relative.split('/');
    let (Some(publisher), Some(model), Some(file), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let Some(stem) = file.strip_suffix(".gguf") else {
        return false;
    };
    let lower = stem.to_ascii_lowercase();
    [publisher, model, stem].iter().all(|part| {
        !part.is_empty()
            && !part.starts_with('.')
            && !part.ends_with('.')
            && part
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._+-".contains(&c))
    }) && ![
        "-of-",
        "_of_",
        ".of.",
        "shard",
        "split",
        "part",
        "mmproj",
        "adapter",
        "lora",
        "projector",
        "incomplete",
        "download",
        ".tmp",
        ".gguf",
    ]
    .iter()
    .any(|&word| lower.contains(word))
}

fn days(settings: &Settings) -> u32 {
    settings.retention_days.max(14)
}

// Darwin SF_DATALESS: avoid materializing a cloud placeholder on open.
const BLOCKED_FLAGS: u32 = 0x4000_0000
    | libc::UF_HIDDEN
    | libc::UF_APPEND
    | libc::UF_IMMUTABLE
    | libc::SF_APPEND
    | libc::SF_IMMUTABLE;

pub(crate) fn parent_dir(home: &Path, parent: &Path, dev: u64) -> Result<File> {
    let uid = unsafe { libc::geteuid() };
    let mut dir = scan::directory(home).context(UNSAFE)?;
    let meta = dir.metadata()?;
    ensure!(
        uid != 0
            && meta.uid() == uid
            && meta.dev() == dev
            && meta.mode() & 0o022 == 0
            && !scan::protected(dir.as_raw_fd()),
        UNSAFE
    );
    for part in parent.strip_prefix(home).context(UNSAFE)?.iter() {
        let name = CString::new(part.as_bytes())?;
        let s = scan::stat_child(dir.as_raw_fd(), &name).context(UNSAFE)?;
        ensure!(
            s.st_mode & libc::S_IFMT == libc::S_IFDIR
                && s.st_uid == uid
                && s.st_mode & 0o022 == 0
                && s.st_flags & BLOCKED_FLAGS == 0
                && s.st_dev as u64 == dev,
            UNSAFE
        );
        dir = scan::child_dir(dir.as_raw_fd(), &name).context(UNSAFE)?;
        let meta = dir.metadata()?;
        ensure!(
            meta.ino() == s.st_ino
                && meta.dev() == dev
                && meta.uid() == uid
                && meta.mode() & 0o022 == 0
                && !scan::protected(dir.as_raw_fd()),
            UNSAFE
        );
    }
    Ok(dir)
}

fn inspect(home: &Path, path: &Path, dev: u64, settings: &Settings) -> Result<Candidate> {
    let root = scan::model_roots(home)
        .into_iter()
        .find(|r| scan::authorized(r, path))
        .context(NOT_SINGLE)?;
    ensure!(!settings.protected_groups.contains(&root.id), UNSAFE);
    let dir = parent_dir(home, path.parent().context(NOT_SINGLE)?, dev)?;
    let name = CString::new(path.file_name().context(NOT_SINGLE)?.as_bytes())?;
    let fd = dir.as_raw_fd();
    let mut listing = scan::Listing::new(dir)?;
    let mut found = false;
    while let Some(entry) = listing.next()? {
        if entry == c"." || entry == c".." {
            continue;
        }
        ensure!(!found && entry == name.as_c_str(), NOT_SINGLE);
        found = true;
    }
    ensure!(found, CHANGED);
    let s = scan::stat_child(fd, &name)?;
    ensure!(
        s.st_mode & libc::S_IFMT == libc::S_IFREG
            && s.st_nlink == 1
            && s.st_uid == unsafe { libc::geteuid() }
            && s.st_dev as u64 == dev
            && s.st_mode & 0o7133 == 0
            && s.st_flags & BLOCKED_FLAGS == 0,
        UNSAFE
    );
    let threshold = days(settings);
    ensure!(s.st_mtime > 0 && s.st_mtime <= Utc::now().timestamp() - i64::from(threshold) * 86_400,
        "仅可回收至少 {threshold} 天未修改的模型 · Model must be unchanged for at least {threshold} days");
    let bytes = (s.st_blocks.max(0) as u64).saturating_mul(512);
    ensure!(s.st_size >= 4096 && bytes >= s.st_size as u64, BAD_HEADER);
    let mut item = Candidate {
        id: String::new(),
        path: path.to_str().context(NOT_SINGLE)?.into(),
        group_id: root.id,
        bytes,
        dev,
        ino: s.st_ino,
        modified: s.st_mtime,
        size: s.st_size as u64,
        mtime_nsec: s.st_mtime_nsec,
    };
    item.id = scan::fingerprint(&item, u32::from(s.st_mode), s.st_ctime, s.st_ctime_nsec);
    Ok(item)
}

// The client selects an existing report row only. Use the path from a new
// inventory for every filesystem operation, including the initial preview.
fn check(
    home: &Path,
    data: &Path,
    settings: &Settings,
    select: impl Fn(&str) -> bool,
    expected: Option<&str>,
) -> Result<Candidate> {
    let report = resources::model_report()?;
    ensure!(
        report.skipped == 0 && report.missing == 0,
        "模型扫描不完整，暂不能回收 · Resolve skipped files or missing references first"
    );
    let mut found = None;
    for model in report.models {
        if model.provider != "LM Studio" || model.files != 1 || model.shared_bytes != 0 {
            continue;
        }
        let [weight] = model.largest.as_slice() else {
            continue;
        };
        if weight.shared
            || weight.path.parent() != Some(&model.path)
            || !weight.path.to_str().is_some_and(&select)
        {
            continue;
        }
        ensure!(found.is_none(), NOT_SINGLE);
        found = Some((weight.path.clone(), weight.bytes, weight.logical));
    }
    let (path, bytes, logical) = found.context(NOT_SINGLE)?;
    let dev = scan::directory(data)?.metadata()?.dev();
    let item = inspect(home, &path, dev, settings)?;
    ensure!(
        item.bytes == bytes
            && item.size == logical
            && expected.is_none_or(|id| id == identity(&item)),
        CHANGED
    );
    let held = cleanup::pin(&path, &item)
        .context("模型在用或无法确认占用状态 · Model busy or activity cannot be verified")?;
    ensure!(scan::matches_id(&item, &held.metadata()?), CHANGED);
    check_header(&held, item.size).context(BAD_HEADER)?;
    ensure!(
        scan::matches_id(&item, &held.metadata()?) && inspect(home, &path, dev, settings)? == item,
        CHANGED
    );
    Ok(item)
}

// Persist only hashes and expiry data for the desktop/CLI handoff. Re-checking
// the same path invalidates its old stamp, without invalidating other cards.
fn previews(data: &Path) -> Result<Connection> {
    let db = storage::database(data, "model-previews.sqlite3")?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS previews(
        location TEXT PRIMARY KEY, stamp TEXT UNIQUE NOT NULL, issued INTEGER NOT NULL,
        identity TEXT NOT NULL, retention INTEGER NOT NULL)",
    )?;
    Ok(db)
}

fn digest(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}

// Include the allocation displayed on the confirmation screen as well as
// the standard inode, path, size, mode, mtime and ctime fingerprint.
fn identity(item: &Candidate) -> String {
    digest(&format!("{}:{}", item.id, item.bytes))
}

pub(crate) fn preview(
    home: &Path,
    data: &Path,
    settings: &Settings,
    path: &str,
) -> Result<Preview> {
    let item = check(home, data, settings, |p| p == path, None)?;
    let issued = Utc::now().timestamp();
    let stamp = Uuid::new_v4().to_string();
    let db = previews(data)?;
    db.execute(
        "DELETE FROM previews WHERE issued <= ?1 OR issued > ?2",
        (issued - TTL, issued),
    )?;
    db.execute("INSERT OR REPLACE INTO previews(location,stamp,issued,identity,retention) VALUES(?1,?2,?3,?4,?5)",
        params![digest(&item.path), digest(&stamp), issued, identity(&item), settings.retention_days])?;
    Ok(Preview {
        stamp,
        path: item.path,
        bytes: item.bytes,
        logical: item.size,
        modified: item.modified,
        retention_days: days(settings),
        expires_at: issued + TTL,
    })
}

fn valid(issued: i64) -> bool {
    (0..TTL).contains(&Utc::now().timestamp().saturating_sub(issued))
}

// Private fields prevent ordinary cleanup from constructing this capability.
pub(crate) struct Approval {
    home: PathBuf,
    item: Candidate,
    issued: i64,
}

impl Approval {
    pub(crate) fn item(&self) -> &Candidate {
        &self.item
    }

    pub(crate) fn recheck(&self, item: &Candidate, settings: &Settings) -> Result<()> {
        ensure!(
            item == &self.item
                && inspect(&self.home, Path::new(&item.path), item.dev, settings)? == *item,
            CHANGED
        );
        ensure!(valid(self.issued), EXPIRED);
        Ok(())
    }
}

pub(crate) fn apply(
    home: &Path,
    data: &Path,
    settings: &Settings,
    stamp: &str,
    confirm: bool,
) -> Result<Receipt> {
    ensure!(confirm, "请明确确认回收此文件 · Confirm this file first");
    ensure!(stamp.len() == 36 && Uuid::parse_str(stamp).is_ok(), EXPIRED);
    // Consume once before touching any model, even if a later check fails.
    let (location, issued, identity, retention): (String, i64, String, u32) = previews(data)?
        .query_row(
            "DELETE FROM previews WHERE stamp=?1 RETURNING location,issued,identity,retention",
            [digest(stamp)],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?
        .context(EXPIRED)?;
    ensure!(
        valid(issued) && retention == settings.retention_days,
        EXPIRED
    );
    let item = check(
        home,
        data,
        settings,
        |p| digest(p) == location,
        Some(&identity),
    )?;
    ensure!(valid(issued), EXPIRED);
    cleanup::move_model(
        home,
        data,
        settings,
        &Approval {
            home: home.into(),
            item,
            issued,
        },
    )
}

// Read exactly the little-endian GGUF v3 metadata and tensor descriptors
// needed to identify a single model. Never allocate by file size or load
// tensor data. Skip long metadata values (including tokenizer vocabulary).
struct Header<'a> {
    file: &'a File,
    offset: u64,
    limit: u64,
}

impl Header<'_> {
    fn advance(&mut self, n: u64) -> Result<u64> {
        ensure!(n <= self.limit - self.offset, BAD_HEADER);
        let start = self.offset;
        self.offset += n;
        Ok(start)
    }

    fn read<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut data = [0; N];
        let at = self.advance(N as u64)?;
        self.file.read_exact_at(&mut data, at)?;
        Ok(data)
    }

    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.read()?))
    }
    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.read()?))
    }

    fn name(&mut self, max: u64) -> Result<String> {
        let n = self.u64()?;
        ensure!((1..=max).contains(&n), BAD_HEADER);
        let mut bytes = vec![0; n as usize];
        let at = self.advance(n)?;
        self.file.read_exact_at(&mut bytes, at)?;
        ensure!(bytes.iter().all(u8::is_ascii_graphic), BAD_HEADER);
        Ok(String::from_utf8(bytes)?)
    }

    fn skip_value(&mut self, kind: u32) -> Result<()> {
        let (kind, count) = if kind == 9 {
            (self.u32()?, self.u64()?)
        } else {
            (kind, 1)
        };
        ensure!(count <= 524_288, BAD_HEADER);
        let width = match kind {
            0 | 1 | 7 => 1,
            2 | 3 => 2,
            4..=6 => 4,
            10..=12 => 8,
            8 => {
                for _ in 0..count {
                    let n = self.u64()?;
                    self.advance(n)?;
                }
                return Ok(());
            }
            _ => bail!(BAD_HEADER), // Nested arrays and unknown types stay read-only.
        };
        self.advance(count * width)?;
        Ok(())
    }
}

// Block dimensions for the supported subset of GGML scalar and quantized
// formats. Reject unknown layouts rather than guessing the end of a weight.
fn tensor_size(kind: u32, columns: u64, elements: u64) -> Result<u64> {
    let (block, bytes) = match kind {
        0 => (1, 4),
        1 | 30 => (1, 2),
        2 => (32, 18),
        3 => (32, 20),
        6 => (32, 22),
        7 => (32, 24),
        8 => (32, 34),
        9 => (32, 36),
        10 => (256, 84),
        11 => (256, 110),
        12 => (256, 144),
        13 => (256, 176),
        14 => (256, 210),
        15 => (256, 292),
        _ => bail!(BAD_HEADER),
    };
    ensure!(columns.is_multiple_of(block), BAD_HEADER);
    (elements / block).checked_mul(bytes).context(BAD_HEADER)
}

fn check_header(file: &File, size: u64) -> Result<()> {
    let mut h = Header {
        file,
        offset: 0,
        limit: size.min(16 * 1024 * 1024),
    };
    ensure!(&h.read::<4>()? == b"GGUF" && h.u32()? == 3, BAD_HEADER);
    let (tensors, keys) = (h.u64()?, h.u64()?);
    ensure!(
        (1..=65_536).contains(&tensors) && (1..=4096).contains(&keys),
        BAD_HEADER
    );
    let mut seen = HashSet::new();
    let mut alignment = 32u64;
    for _ in 0..keys {
        let key = h.name(256)?;
        let kind = h.u32()?;
        ensure!(
            key.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._".contains(&b))
                && !key.starts_with("split.")
                && !key.starts_with("adapter.")
                && !key.starts_with("clip."),
            BAD_HEADER
        );
        match key.as_str() {
            "general.architecture" => {
                ensure!(
                    kind == 8
                        && matches!(
                            h.name(64)?.as_str(),
                            "llama"
                                | "qwen2"
                                | "qwen2moe"
                                | "qwen3"
                                | "qwen3moe"
                                | "gemma"
                                | "gemma2"
                                | "gemma3"
                                | "phi3"
                                | "mistral3"
                                | "deepseek2"
                        ),
                    BAD_HEADER
                );
            }
            "general.type" => ensure!(kind == 8 && h.name(64)? == "model", BAD_HEADER),
            "general.alignment" => {
                ensure!(kind == 4, BAD_HEADER);
                alignment = h.u32()?.into();
                ensure!(
                    (8..=4096).contains(&alignment) && alignment.is_power_of_two(),
                    BAD_HEADER
                );
            }
            _ => h.skip_value(kind)?,
        }
        ensure!(seen.insert(key), BAD_HEADER);
    }
    ensure!(seen.contains("general.architecture"), BAD_HEADER);
    seen.clear();
    let mut ranges = Vec::with_capacity(tensors as usize);
    for _ in 0..tensors {
        ensure!(seen.insert(h.name(64)?), BAD_HEADER);
        let dims = h.u32()?;
        ensure!((1..=4).contains(&dims), BAD_HEADER);
        let columns = h.u64()?;
        let mut elements = columns;
        for _ in 1..dims {
            elements = elements.checked_mul(h.u64()?).context(BAD_HEADER)?;
        }
        ensure!(elements != 0, BAD_HEADER);
        let len = tensor_size(h.u32()?, columns, elements)?;
        let offset = h.u64()?;
        ensure!(offset.is_multiple_of(alignment), BAD_HEADER);
        ranges.push((offset, offset.checked_add(len).context(BAD_HEADER)?));
    }
    ensure!(seen.contains("token_embd.weight"), BAD_HEADER);
    ranges.sort_unstable();
    let payload = size
        .checked_sub(h.offset.next_multiple_of(alignment))
        .context(BAD_HEADER)?;
    let mut last: u64 = 0;
    for (start, end) in ranges {
        ensure!(
            end <= payload && start == last.next_multiple_of(alignment),
            BAD_HEADER
        );
        last = end;
    }
    ensure!(payload - last < alignment, BAD_HEADER);
    Ok(())
}
