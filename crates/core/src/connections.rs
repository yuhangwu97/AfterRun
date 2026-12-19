//! Explicit, offline MCP inventory. No discovery requests, configuration
//! expansion, command execution, persistence, or raw parser errors.
use crate::scan;
use anyhow::{ensure, Result};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::{hash_map::RandomState, HashMap},
    ffi::CString,
    fs::File,
    hash::BuildHasher,
    io::{self, Read},
    os::unix::{
        fs::MetadataExt,
        io::{AsRawFd, FromRawFd},
    },
    path::Path,
};

#[derive(Default, Serialize)]
pub struct Report {
    pub servers: Vec<Server>,
    pub files: usize,
    pub skipped: usize,
    pub truncated: bool,
}

#[derive(Serialize)]
pub struct Server {
    pub tool: String,
    pub name: String,
    pub scope: String,
    pub transport: String,
    pub disabled: bool,
    pub env: bool,
    pub headers: bool,
}

const FILE_LIMIT: u64 = 1024 * 1024;
const SERVER_LIMIT: usize = 256;
const PROJECT_LIMIT: usize = 512;
const FILES: &[(&str, &str)] = &[
    ("Codex", ".codex/config.toml"),
    ("Claude Code", ".claude.json"),
    ("Cursor", ".cursor/mcp.json"),
    ("Gemini CLI", ".gemini/settings.json"),
    ("OpenCode", ".config/opencode/opencode.json"),
    ("OpenCode", ".config/opencode/opencode.jsonc"),
    ("Cline", ".cline/data/settings/cline_mcp_settings.json"),
    ("GitHub Copilot CLI", ".copilot/mcp-config.json"),
    ("Qwen Code", ".qwen/settings.json"),
    ("Droid", ".factory/mcp.json"),
    ("Kiro", ".kiro/settings/mcp.json"),
    ("Antigravity", ".gemini/config/mcp_config.json"),
    ("Kimi CLI", ".kimi/mcp.json"),
    ("CodeBuddy", ".codebuddy/.mcp.json"),
    ("CodeBuddy", ".codebuddy/mcp.json"),
    ("TRAE", ".trae/traecli.toml"),
];

// Every component is a literal from FILES. Verify the opened inode against
// the pre-open stat so that a replaced file, device or FIFO cannot be read.
fn read_config(home: &File, relative: &str, truncated: &mut bool) -> io::Result<Vec<u8>> {
    let uid = unsafe { libc::geteuid() };
    let dev = home.metadata()?.dev();
    let mut dir = home.try_clone()?;
    let mut parts = relative.rsplitn(2, '/');
    let leaf = CString::new(parts.next().ok_or(io::ErrorKind::InvalidInput)?)?;
    if let Some(parent) = parts.next() {
        for part in parent.split('/') {
            dir = scan::child_dir(dir.as_raw_fd(), &CString::new(part)?)?;
            let meta = dir.metadata()?;
            if meta.uid() != uid || meta.dev() != dev {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
        }
    }
    let parent = dir.as_raw_fd();
    let before = scan::stat_child(parent, &leaf)?;
    const SF_DATALESS: u32 = 0x4000_0000;
    if before.st_mode & libc::S_IFMT != libc::S_IFREG
        || before.st_uid != uid
        || before.st_dev as u64 != dev
        || before.st_nlink != 1
        || before.st_flags & SF_DATALESS != 0
        || before.st_mode & 0o022 != 0
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    if before.st_size as u64 > FILE_LIMIT {
        *truncated = true;
        return Err(io::ErrorKind::InvalidData.into());
    }
    let flags =
        libc::O_RDONLY | libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY;
    // SAFETY: dir remains open and leaf is NUL-terminated during openat.
    let fd = unsafe { libc::openat(parent, leaf.as_ptr(), flags) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: openat returned a new descriptor owned by this File.
    let file = unsafe { File::from_raw_fd(fd) };
    let unchanged = || -> io::Result<()> {
        let meta = file.metadata()?;
        if !meta.is_file()
            || meta.uid() != uid
            || meta.dev() != dev
            || meta.ino() != before.st_ino
            || meta.nlink() != 1
            || meta.len() != before.st_size as u64
            || meta.ctime() != before.st_ctime
            || meta.ctime_nsec() != before.st_ctime_nsec
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(())
    };
    unchanged()?;
    let mut buf = Vec::new();
    (&file).take(FILE_LIMIT + 1).read_to_end(&mut buf)?;
    unchanged()?;
    if buf.len() as u64 != before.st_size as u64 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(buf)
}

// OpenCode accepts comments and trailing commas. Strip them only outside
// quoted JSON strings, preserving escapes and URLs for the JSON parser.
fn jsonc(bytes: &mut [u8]) -> Option<()> {
    let mut i = 0;
    let mut comma = None;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                comma = None;
                i += 1;
                loop {
                    match bytes.get(i)? {
                        b'"' => break,
                        b'\\' => i += 2,
                        _ => i += 1,
                    }
                }
            }
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && !matches!(bytes[i], b'\r' | b'\n') {
                    bytes[i] = b' ';
                    i += 1;
                }
                continue;
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                let start = i;
                i += 2;
                while bytes.get(i..i + 2)? != b"*/" {
                    i += 1;
                }
                bytes[start..i + 2].fill(b' ');
                i += 1;
            }
            b',' => comma = Some(i),
            b']' | b'}' => {
                if let Some(index) = comma.take() {
                    bytes[index] = b' ';
                }
            }
            ch if ch.is_ascii_whitespace() => (),
            _ => comma = None,
        }
        i += 1;
    }
    Some(())
}

fn bounded(value: &Value, depth: usize, remaining: &mut usize) -> bool {
    if depth > 32 || *remaining == 0 {
        return false;
    }
    *remaining -= 1;
    match value {
        Value::Array(items) => items.iter().all(|v| bounded(v, depth + 1, remaining)),
        Value::Object(items) => items.values().all(|v| bounded(v, depth + 1, remaining)),
        _ => true,
    }
}

fn parse(path: &str, mut bytes: Vec<u8>, truncated: &mut bool) -> Option<Value> {
    if path.ends_with(".jsonc") {
        jsonc(&mut bytes)?;
    }
    let text = std::str::from_utf8(&bytes)
        .ok()?
        .trim_start_matches('\u{feff}');
    // Parser errors can contain unredacted input. Discard them here.
    let value: Value = if path.ends_with(".toml") {
        toml::from_str(text).ok()?
    } else {
        serde_json::from_str(text).ok()?
    };
    if !bounded(&value, 0, &mut 32_768) {
        *truncated = true;
        return None;
    }
    value.is_object().then_some(value)
}

// One inspection only. Equal custom names share a label, even across
// tools. No raw custom keys or stable fingerprints enter the report.
#[derive(Default)]
struct Aliases {
    salt: RandomState,
    labels: HashMap<u64, usize>,
}

impl Aliases {
    fn public_name(&mut self, key: &str) -> String {
        const COMMON: &[&str] = &[
            "afterrun",
            "github",
            "gitlab",
            "filesystem",
            "memory",
            "context7",
            "playwright",
            "puppeteer",
            "chrome-devtools",
            "figma",
            "notion",
            "linear",
            "slack",
            "sentry",
            "supabase",
            "postgres",
            "sqlite",
            "fetch",
            "time",
            "git",
            "docker",
            "sequential-thinking",
            "openaiDeveloperDocs",
            "vercel",
            "cloudflare",
            "atlassian",
            "brave-search",
            "browser-tools",
            "exa",
            "firecrawl",
            "stripe",
            "jira",
            "confluence",
        ];
        if let Some(&known) = COMMON.iter().find(|s| s.eq_ignore_ascii_case(key)) {
            return known.into();
        }
        let next = self.labels.len() + 1;
        let index = self.labels.entry(self.salt.hash_one(key)).or_insert(next);
        format!("Server {index}")
    }
}

fn present(v: &Value) -> bool {
    match v {
        Value::Object(map) => !map.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::String(text) => !text.trim().is_empty(),
        _ => false,
    }
}

fn transport(tool: &str, cfg: &Value) -> &'static str {
    let command = present(&cfg["command"]);
    let url = present(&cfg["url"]);
    let http = present(&cfg["httpUrl"]) || present(&cfg["serverUrl"]);
    if command && (url || http) || url && http {
        return "unknown";
    }
    match cfg["type"].as_str() {
        Some("stdio" | "local") if command => "stdio",
        Some("http" | "streamableHttp" | "streamable-http" | "remote") if url || http => "http",
        Some("sse") if url => "sse",
        Some(_) => "unknown",
        None if command => "stdio",
        None if http => "http",
        None if url => match tool {
            "Gemini CLI" | "Qwen Code" | "Cline" => "sse",
            "Codex" | "Antigravity" | "Kimi CLI" => "http",
            _ => "unknown",
        },
        None => "unknown",
    }
}

fn listed(list: &Value, name: &str) -> bool {
    list.as_array()
        .is_some_and(|items| items.iter().any(|v| v.as_str() == Some(name)))
}

// Qwen also permits globs. Without evaluating patterns or a runtime's
// policy layers, only a nonempty list of literal names proves exclusion.
fn excluded(mcp: &Value, name: &str) -> bool {
    listed(&mcp["excluded"], name)
        || mcp["allowed"].as_array().is_some_and(|allowed| {
            !allowed.is_empty()
                && allowed.iter().all(|entry| {
                    entry
                        .as_str()
                        .is_some_and(|s| !s.contains(['*', '?']) && s != name)
                })
        })
}

impl Report {
    fn collect(&mut self, tool: &str, scope: &str, data: &Value, aliases: &mut Aliases) {
        let mcp = &data["mcp"];
        let rows = match tool {
            "Codex" | "TRAE" => &data["mcp_servers"],
            "OpenCode" => mcp.get("servers").unwrap_or(mcp),
            _ => &data["mcpServers"],
        };
        let Some(entries) = rows.as_object() else {
            return;
        };
        for (key, cfg) in entries {
            if self.servers.len() >= SERVER_LIMIT {
                self.truncated = true;
                break;
            }
            if !cfg.is_object() || key.trim().is_empty() {
                continue;
            }
            let disabled = cfg["disabled"] == true
                || cfg["enabled"] == false
                || (tool == "Claude Code" && listed(&data["disabledMcpServers"], key))
                || (matches!(tool, "Gemini CLI" | "Qwen Code") && excluded(mcp, key));
            let env = [
                "env",
                "env_vars",
                "environment",
                "envFile",
                "env_http_headers",
                "bearer_token_env_var",
            ]
            .iter()
            .any(|k| present(&cfg[*k]));
            let headers = [
                "headers",
                "headersHelper",
                "http_headers",
                "http_headers_helper",
                "env_http_headers",
            ]
            .iter()
            .any(|k| present(&cfg[*k]));
            self.servers.push(Server {
                tool: tool.into(),
                name: aliases.public_name(key),
                scope: scope.into(),
                transport: transport(tool, cfg).into(),
                disabled,
                env,
                headers,
            });
        }
    }
}

pub fn inspect(home: &Path) -> Result<Report> {
    const BAD_HOME: &str = "无法核对用户目录 · Could not verify home directory";
    ensure!(home.is_absolute() && home.parent().is_some(), BAD_HOME);
    let dir = scan::directory(home).map_err(|_| anyhow::anyhow!(BAD_HOME))?;
    let owner = unsafe { libc::geteuid() };
    ensure!(
        owner != 0 && dir.metadata().is_ok_and(|m| m.uid() == owner),
        BAD_HOME
    );
    let mut report = Report::default();
    let mut aliases = Aliases::default();
    for &(tool, path) in FILES {
        if report.servers.len() >= SERVER_LIMIT {
            report.truncated = true;
            break;
        }
        let bytes = match read_config(&dir, path, &mut report.truncated) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => {
                report.skipped += 1;
                continue;
            }
        };
        let Some(data) = parse(path, bytes, &mut report.truncated) else {
            report.skipped += 1;
            continue;
        };
        report.files += 1;
        report.collect(tool, "user", &data, &mut aliases);
        if tool == "Claude Code" {
            if let Some(projects) = data["projects"].as_object() {
                report.truncated |= projects.len() > PROJECT_LIMIT;
                for project in projects.values().take(PROJECT_LIMIT) {
                    report.collect(tool, "project", project, &mut aliases);
                }
            }
        }
    }
    Ok(report)
}
