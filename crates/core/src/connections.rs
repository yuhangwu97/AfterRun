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
    net::{Ipv4Addr, Ipv6Addr},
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
    // Bind a preview to the files behind the per-report aliases. Changing a
    // private target can leave the same alias and all public counts intact.
    #[serde(skip)]
    pub(crate) revisions: Vec<(usize, u64, i64, i64)>,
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
    pub issues: Vec<String>,
    pub target: Option<usize>,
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
fn read_config(
    home: &File,
    relative: &str,
    truncated: &mut bool,
) -> io::Result<(Vec<u8>, libc::stat)> {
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
    Ok((buf, before))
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
    targets: HashMap<(&'static str, Vec<String>), usize>,
}

impl Aliases {
    // Equality uses full, pre-approved literals, never a digest of an
    // arbitrary string. Only a report-local ordinal leaves this module.
    fn target(&mut self, tool: &str, transport: &'static str, cfg: &Value) -> Option<usize> {
        let fields = cfg.as_object()?;
        // Reject even empty credential fields and unrecognized options.
        // Never compare environment, headers, auth, cwd or other settings.
        if !fields.keys().all(|field| match field.as_str() {
            "enabled" | "disabled" | "type" => true,
            "command" | "args" => transport == "stdio",
            "url" => match tool {
                "Gemini CLI" | "Qwen Code" => transport == "sse",
                "Codex" | "OpenCode" | "Antigravity" => transport == "http",
                _ => matches!(transport, "http" | "sse"),
            },
            "httpUrl" => matches!(tool, "Gemini CLI" | "Qwen Code") && transport == "http",
            "serverUrl" => tool == "Antigravity" && transport == "http",
            _ => false,
        }) {
            return None;
        }
        let target = match transport {
            "stdio" => public_command(cfg)?,
            "http" | "sse" => {
                let url = URL_FIELDS.iter().find_map(|&key| cfg[key].as_str())?;
                if !endpoint(url).comparable {
                    return None;
                }
                vec![url.to_owned()]
            }
            _ => return None,
        };
        let next = self.targets.len() + 1;
        Some(*self.targets.entry((transport, target)).or_insert(next))
    }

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

// Accept only known launcher forms with no user-provided file names,
// positional data or arbitrary flags. The exact argv still has to match.
fn public_command(cfg: &Value) -> Option<Vec<String>> {
    let argv: Vec<&str> = if let Some(command) = cfg["command"].as_str() {
        let mut argv = vec![command];
        if let Some(args) = cfg.get("args") {
            for arg in args.as_array()? {
                argv.push(arg.as_str()?);
            }
        }
        argv
    } else {
        if cfg.get("args").is_some() {
            return None;
        }
        cfg["command"]
            .as_array()?
            .iter()
            .map(Value::as_str)
            .collect::<Option<_>>()?
    };
    let accepted = match argv.as_slice() {
        ["afterrun", "mcp"] | ["mcp-server-memory" | "mcp-server-fetch" | "mcp-server-time"] => {
            true
        }
        ["npx", package] | ["npx", "-y" | "--yes", package] => matches!(
            package.strip_suffix("@latest").unwrap_or(package),
            "@playwright/mcp"
                | "@upstash/context7-mcp"
                | "chrome-devtools-mcp"
                | "@modelcontextprotocol/server-memory"
                | "@modelcontextprotocol/server-sequential-thinking"
                | "@modelcontextprotocol/server-everything"
                | "@modelcontextprotocol/server-github"
        ),
        ["uvx", "mcp-server-fetch" | "mcp-server-time" | "mcp-server-git"] => true,
        _ => false,
    };
    accepted.then(|| argv.into_iter().map(str::to_owned).collect())
}

const URL_FIELDS: [&str; 3] = ["url", "httpUrl", "serverUrl"];

#[derive(Default)]
struct Endpoint {
    issue: Option<&'static str>,
    comparable: bool,
}

// A narrow syntax check, never a DNS lookup. Unknown address syntax and
// variable references stay unclassified. No authority is returned.
fn endpoint(url: &str) -> Endpoint {
    let invalid = Endpoint {
        issue: Some("invalid_url"),
        comparable: false,
    };
    // A placeholder in the path or query does not hide a literal HTTP
    // authority. Only defer the decision if the scheme or host is dynamic.
    if url.starts_with(['%', '$', '{']) {
        return Endpoint::default();
    }
    let Some((scheme, rest)) = url.split_once("://") else {
        return invalid;
    };
    let clear = scheme.eq_ignore_ascii_case("http");
    if (!clear && !scheme.eq_ignore_ascii_case("https"))
        || url
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
    {
        return invalid;
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, path) = rest.split_at(end);
    if scheme.contains(['$', '{', '}']) || authority.contains(['$', '{', '}']) {
        return Endpoint::default();
    }
    let server = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    if server.contains('%') || !server.is_ascii() {
        return Endpoint::default();
    }
    let (loopback, known, port) = if let Some(inner) = server.strip_prefix('[') {
        let Some((literal, tail)) = inner.split_once(']') else {
            return invalid;
        };
        let Ok(addr) = literal.parse::<Ipv6Addr>() else {
            return invalid;
        };
        let loopback = addr.is_loopback() || addr.to_ipv4_mapped().is_some_and(|v| v.is_loopback());
        (loopback, literal == "::1", tail)
    } else {
        let (host, port) = server.split_at(server.find(':').unwrap_or(server.len()));
        let host = host.strip_suffix('.').unwrap_or(host);
        if host.is_empty() || host.contains(['[', ']']) || host.split('.').any(str::is_empty) {
            return invalid;
        }
        let host = host.to_ascii_lowercase();
        if let Ok(addr) = host.parse::<Ipv4Addr>() {
            (addr.is_loopback(), addr.is_loopback(), port)
        } else if host
            .split('.')
            .all(|s| s.bytes().all(|b| b.is_ascii_digit()) || s.starts_with("0x"))
        {
            // Some clients allow shorthand, octal or hexadecimal IPv4.
            // Avoid guessing whether those refer to loopback.
            if host.split('.').count() == 4
                && host.split('.').all(|s| !s.starts_with("0x"))
                && host.split('.').any(|s| s.parse::<u8>().is_err())
            {
                return invalid;
            }
            return Endpoint::default();
        } else {
            let loopback = host == "localhost" || host.ends_with(".localhost");
            let known = matches!(
                host.as_str(),
                "localhost"
                    | "mcp.context7.com"
                    | "api.githubcopilot.com"
                    | "mcp.figma.com"
                    | "mcp.notion.com"
                    | "mcp.linear.app"
                    | "mcp.atlassian.com"
                    | "mcp.vercel.com"
                    | "mcp.sentry.dev"
                    | "mcp.supabase.com"
                    | "mcp.stripe.com"
                    | "mcp.exa.ai"
                    | "developers.openai.com"
                    | "example.com"
                    | "mcp.example.com"
            );
            (loopback, known, port)
        }
    };
    if !port.is_empty()
        && !port.strip_prefix(':').is_some_and(|s| {
            s.bytes().all(|b| b.is_ascii_digit()) && s.parse::<u16>().is_ok_and(|n| n > 0)
        })
    {
        return invalid;
    }
    Endpoint {
        issue: (clear && !loopback).then_some("plain_http"),
        comparable: known
            && authority == server
            && matches!(
                path,
                "" | "/" | "/mcp" | "/mcp/" | "/sse" | "/v1/mcp" | "/v1/sse"
            ),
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

fn command_status(tool: &str, cfg: &Value) -> (bool, bool) {
    // (present, malformed). OpenCode packs the executable and all
    // arguments in one array. The other supported clients use a string.
    match cfg.get("command") {
        None => (false, false),
        Some(Value::String(s)) => (!s.trim().is_empty(), tool == "OpenCode"),
        Some(Value::Array(args)) if tool == "OpenCode" => (
            args.first().is_some_and(present),
            args.iter().any(|arg| !arg.is_string()) || cfg.get("args").is_some(),
        ),
        Some(_) => (false, true),
    }
}

fn quality(tool: &str, cfg: &Value) -> Vec<String> {
    let mut issues = Vec::new();
    let Some(fields) = cfg.as_object() else {
        return vec!["invalid_format".into()];
    };
    let kind = cfg["type"].as_str();
    let local = matches!(kind, Some("local" | "stdio"));
    let remote = matches!(
        kind,
        Some("http" | "streamableHttp" | "streamable-http" | "sse" | "remote")
    );
    let (command, bad_command) = command_status(tool, cfg);
    let mut urls = URL_FIELDS.iter().filter_map(|&key| fields.get(key));
    let raw_url = urls.next();
    let multiple = urls.next().is_some();
    let url = raw_url
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty());
    let toggles = fields
        .get("enabled")
        .and_then(Value::as_bool)
        .zip(fields.get("disabled").and_then(Value::as_bool));
    if multiple
        || ((command || local) && url.is_some())
        || (remote && command)
        || toggles.is_some_and(|(enabled, disabled)| enabled == disabled)
    {
        issues.push("conflict".into());
    }
    let inherited = tool == "OpenCode"
        && !fields.is_empty()
        && fields
            .keys()
            .all(|k| matches!(k.as_str(), "disabled" | "enabled"));
    let args_only = kind.is_none() && fields.contains_key("args") && raw_url.is_none();
    let bad_format = bad_command
        || raw_url.is_some_and(|v| !v.is_string())
        || ["disabled", "enabled"]
            .iter()
            .any(|&k| fields.get(k).is_some_and(|v| !v.is_boolean()))
        || fields
            .get("type")
            .is_some_and(|v| !v.is_string() || !present(v))
        || fields.get("args").is_some_and(|v| {
            !v.as_array()
                .is_some_and(|args| args.iter().all(Value::is_string))
        })
        || [
            "env",
            "environment",
            "headers",
            "http_headers",
            "env_http_headers",
        ]
        .iter()
        .any(|&k| fields.get(k).is_some_and(|v| !v.is_object()))
        || (tool == "Claude Code" && raw_url.is_some() && kind.is_none())
        || (tool == "OpenCode" && !inherited && !matches!(kind, Some("local" | "remote")))
        || (tool == "Antigravity"
            && (fields.contains_key("httpUrl") || fields.contains_key("sseUrl")))
        || (!inherited
            && !args_only
            && kind.is_none()
            && !fields.contains_key("command")
            && raw_url.is_none());
    if bad_format {
        issues.push("invalid_format".into());
    }
    if !command
        && !bad_command
        && (local || args_only || (fields.contains_key("command") && !remote))
    {
        issues.push("missing_command".into());
    }
    if url.is_none() && (remote || raw_url.is_some()) && raw_url.is_none_or(Value::is_string) {
        issues.push("missing_url".into());
    }
    // A client may support an additional transport such as WebSocket.
    // Never apply HTTP-only syntax or security rules to such a declaration.
    if remote || kind.is_none() {
        if let Some(issue) = url.and_then(|s| endpoint(s).issue) {
            issues.push(issue.into());
        }
    }
    issues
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
            if key.trim().is_empty()
                || (tool == "OpenCode" && !cfg.is_object() && mcp.get("servers").is_none())
            {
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
            let issues = quality(tool, cfg);
            let transport = transport(tool, cfg);
            let target = if issues.iter().all(|s| s == "plain_http") {
                aliases.target(tool, transport, cfg)
            } else {
                None
            };
            self.servers.push(Server {
                tool: tool.into(),
                name: aliases.public_name(key),
                scope: scope.into(),
                transport: transport.into(),
                disabled,
                env,
                headers,
                issues,
                target,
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
    for (index, &(tool, path)) in FILES.iter().enumerate() {
        if report.servers.len() >= SERVER_LIMIT {
            report.truncated = true;
            break;
        }
        let (bytes, stat) = match read_config(&dir, path, &mut report.truncated) {
            Ok(read) => read,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => {
                report.skipped += 1;
                continue;
            }
        };
        report
            .revisions
            .push((index, stat.st_ino, stat.st_ctime, stat.st_ctime_nsec));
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
