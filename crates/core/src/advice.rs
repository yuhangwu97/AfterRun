//! Read-only advice. Never accept a prompt, file name, URL path or action from
//! a model. Regenerate the reviewed aggregate locally before each request.
use crate::{costs, Point, Scan, Settings};
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, ffi::CString};

#[derive(Serialize)]
pub struct Preview {
    pub stamp: String,
    pub message: String,
    pub endpoint: String,
    pub model: String,
    #[serde(skip)]
    source_scan: Option<String>,
    #[serde(skip)]
    ranking: Option<Ranking>,
}

enum Ranking {
    Cleanup(ToolRanking),
    Checkup(Checkup),
    Archive(ArchiveRanking),
}

struct ToolRanking {
    zh: bool,
    candidates: BTreeMap<&'static str, u64>,
}

impl ToolRanking {
    // Only use the order of known tool names from the reply. Sizes, policy
    // and next steps always come from the reviewed local inventory.
    fn render(&self, reply: &str) -> Result<String> {
        let mut ordered = Vec::new();
        for line in reply.lines() {
            let line = line.to_ascii_lowercase();
            let mut mentions = Vec::new();
            for (&tool, &bytes) in &self.candidates {
                let token = tool.to_ascii_lowercase();
                if let Some((at, _)) = line.match_indices(&token).find(|(at, _)| {
                    !line[..*at].ends_with(char::is_alphanumeric)
                        && !line[*at + token.len()..].starts_with(char::is_alphanumeric)
                }) {
                    mentions.push((at, tool, bytes));
                }
            }
            mentions.sort_unstable();
            for (_, tool, bytes) in mentions {
                if !ordered.contains(&(tool, bytes)) {
                    ordered.push((tool, bytes));
                }
            }
        }
        ensure!(!ordered.is_empty(), "模型没有返回有效的候选工具，请直接查看本机清单 · No matching tool in reply. Review the local list.");
        let mut lines = vec![if self.zh {
            "模型建议的核对顺序 · 容量和操作说明来自本机扫描".to_string()
        } else {
            "Model review order · Sizes and guidance from AfterRun".to_string()
        }];
        for (index, (tool, bytes)) in ordered.into_iter().take(3).enumerate() {
            let (zh, en) = match tool {
                "Codex" | "Claude Code" => (
                    "核对旧诊断日志，保留仍在排障的记录。",
                    "Check old logs and retain any needed for diagnosis.",
                ),
                "AfterRun" => (
                    "核对已结束任务，保留仍需使用的中间文件。",
                    "Review finished tasks and keep any needed outputs.",
                ),
                "Playwright" | "Chromium" => (
                    "先退出浏览器，仅手动核对 HTTP 缓存。",
                    "Quit the browser and manually review HTTP cache entries.",
                ),
                _ => (
                    "仅手动核对缓存。离线构建时建议保留。",
                    "Review caches manually. Keep them for offline builds.",
                ),
            };
            let amount = if bytes < 10_000 {
                format!("{bytes} B")
            } else {
                format!("{:.2} MB", bytes as f64 / 1e6)
            };
            lines.push(format!(
                "{}. {tool} · {amount}\n{}",
                index + 1,
                if self.zh { zh } else { en }
            ));
        }
        Ok(lines.join("\n\n"))
    }
}

// Strip only list punctuation. A category must match a whole known code.
fn category_code(token: &str) -> &str {
    token
        .trim()
        .trim_start_matches(|c: char| {
            c.is_ascii_digit() || c.is_whitespace() || ".-、)•*".contains(c)
        })
        .trim_matches(['`', '*', ' ', '"'])
}

struct ArchiveCategory {
    code: &'static str,
    title: &'static str,
    guidance: &'static str,
    bytes: u64,
}

struct ArchiveRanking {
    zh: bool,
    rows: Vec<ArchiveCategory>,
    screened: bool,
}

/// Pair scan evidence with a freshly screened, seven-day batch. Neither
/// model input nor output includes free-form labels, file names or task IDs.
pub(crate) fn diagnose(
    scan: &Scan,
    report: &crate::diagnosis::Report,
    plan: &crate::archive::Preview,
    zh: bool,
) -> Result<Preview> {
    use crate::diagnosis::Kind;
    ensure!(
        !report.partial && plan.pending == 0,
        "请先完成扫描，检查未完成的归档 · Complete a fresh scan and check pending archives."
    );
    let t = |cn, en| if zh { cn } else { en };
    let mut message = t(
        "按收益和恢复风险为人工试压排序。先考虑可再生成的日志，慎重对待敏感会话。以下列出总占用、7 天未改动量、当前批次候选占用（字节）和文件数。候选量不能当作节省量。",
        "Rank for manual compression review by benefit and recovery risk. Prefer replaceable logs and be careful with chats. Columns: allocated bytes, unchanged for 7 days, screened batch bytes, file count. Savings unknown."
    ).to_owned();
    let mut rows = Vec::new();
    for (code, root, kind, parts, groups, title, guidance) in [
        (
            "generated",
            "harness-antigravity-app",
            "brain",
            &[Kind::Logs, Kind::Outputs][..],
            &["logs", "outputs", "small"][..],
            t("Antigravity 运行日志和输出", "Antigravity logs and output"),
            t(
                "先核对生成日志和步骤输出，跳过仍在写入的任务。",
                "Review generated files first. Skip active tasks.",
            ),
        ),
        (
            "transcript",
            "harness-antigravity-app",
            "brain",
            &[Kind::Transcript][..],
            &["transcripts", "chunks"][..],
            t("Antigravity 历史文字记录", "Antigravity transcripts"),
            t(
                "含会话正文。按闲置任务独立选择，保留数据库和交付物。",
                "Sensitive. Select idle tasks individually. Keep databases and deliverables.",
            ),
        ),
        (
            "catalog",
            "codex-cache",
            "cache",
            &[Kind::Catalog][..],
            &["catalog"][..],
            t("Codex 插件目录索引", "Codex catalog"),
            t(
                "仅核对可重建索引，保留插件。",
                "Review only the rebuildable index. Keep plugins.",
            ),
        ),
        (
            "archived",
            "codex-archive",
            "archive",
            &[Kind::Transcript][..],
            &["archived"][..],
            t("Codex 已归档会话", "Codex archived chats"),
            t(
                "含会话正文，仅核对已归档且不再编辑的记录。",
                "Sensitive. Review archived, idle chats only.",
            ),
        ),
    ] {
        let Some(source) = report
            .rows
            .iter()
            .find(|r| r.group_id == root && r.kind == kind && !r.protected)
        else {
            continue;
        };
        let (total, idle) = source
            .parts
            .iter()
            .filter(|p| parts.contains(&p.kind))
            .fold((0u64, 0u64), |(a, b), p| {
                (a.saturating_add(p.bytes), b.saturating_add(p.idle_bytes))
            });
        let (bytes, count) = groups
            .iter()
            .filter_map(|id| plan.groups.get(*id))
            .fold((0, 0), |(a, b), g| (a + g.bytes, b + g.files));
        if total == 0 || bytes == 0 {
            continue;
        }
        message.push_str(&format!(
            "\n{}. {title} · {total} / {idle} / {bytes} / {count}",
            char::from(b'A' + rows.len() as u8)
        ));
        rows.push(ArchiveCategory {
            code,
            title,
            guidance,
            bytes,
        });
    }
    ensure!(rows.len()>=2, "当前可比候选不足两类，直接核对归档清单即可 · Fewer than two screened groups. Review locally.");
    let n = rows.len();
    let letters = (0..n)
        .map(|i| char::from(b'A' + i as u8).to_string())
        .collect::<Vec<_>>();
    let list = letters.join(" ");
    if zh {
        message.push_str(&format!("\n按核对优先级对 {list} 做完整排序。答案必须恰好包含 {} 各一次，共 {n} 个字母。只输出这 {n} 个字母的全排列。", letters.join("、")));
    } else {
        message.push_str(&format!("\nRank {list} in full. Return only a permutation of these {n} letters, each exactly once."));
    }
    Ok(scan_preview(
        scan,
        "diagnosis",
        message,
        Some(Ranking::Archive(ArchiveRanking {
            zh,
            rows,
            screened: true,
        })),
    ))
}

impl ArchiveRanking {
    fn from_scan(scan: &Scan, cfg: &Settings) -> Result<Self> {
        // Match the same three parent directories as Smart archive. No
        // custom roots, private labels or database strings enter the prompt.
        let zh = cfg.language == "zh";
        let t = |cn, en| if zh { cn } else { en };
        let home = std::env::var_os("HOME").context("Missing HOME")?;
        let root = std::path::Path::new(&home);
        let protected = |id: &str| cfg.protected_groups.iter().any(|v| v == id);
        let mut rows = Vec::new();
        let mut add = |id: &str, tool: &str, rel: &str, kind: &str, code, title, guidance| {
            if protected(id) {
                return;
            }
            let path = root.join(rel);
            let bytes = scan
                .groups
                .iter()
                .find(|g| g.id == id && g.tool == tool && std::path::Path::new(&g.path) == path)
                .and_then(|g| g.usage.iter().find(|u| u.kind == kind))
                .map_or(0, |u| u.bytes);
            if bytes > 0 {
                rows.push(ArchiveCategory {
                    code,
                    title,
                    guidance,
                    bytes,
                });
            }
        };
        add(
            "harness-antigravity-app",
            "Antigravity",
            ".gemini/antigravity",
            "brain",
            "antigravity_brain",
            t("Antigravity 任务资料", "Antigravity task data"),
            t(
                "仅核对闲置任务的系统日志和步骤输出，保留其他任务资料。",
                "Review only system logs and step outputs from idle tasks. Keep other task data.",
            ),
        );
        let codex = root.join(".codex");
        if !protected("codex-state")
            && std::env::var_os("CODEX_HOME")
                .filter(|v| !v.is_empty())
                .is_none_or(|p| std::path::Path::new(&p) == codex)
        {
            add("codex-cache", "Codex", ".codex/cache", "cache", "codex_cache",
                t("Codex 缓存", "Codex cache"),
                t("只核对远程插件目录的缓存清单，保留已安装插件和其他缓存。", "Review only cached remote plugin catalogs. Keep installed plugins and other caches."));
            add("codex-archive", "Codex", ".codex/archived_sessions", "archive", "codex_archived",
                t("Codex 已归档会话", "Codex archived sessions"),
                t("仅限已归档会话。确认无需频繁使用后，手动选择并先试压。", "Archived sessions only. Manually select infrequently used records and try compression first."));
        }
        ensure!(rows.len() >= 2, "可核对的归档分类不足两类，请直接查看智能归档，未发送请求 · Fewer than two categories. Review Smart archive locally. Nothing sent.");
        Ok(Self {
            zh,
            rows,
            screened: false,
        })
    }

    fn message(&self) -> String {
        let mut text = if self.zh {
            "为 Mac 上的无损压缩安排人工核对顺序。兼顾容量、可重建性和恢复风险。任务资料只看旧日志和步骤输出，缓存只看可重建的插件目录，重要会话应谨慎处理。以下为分类总占用（字节），不能当成可释放量。"
        } else {
            "Prioritize categories for lossless compression review by size, rebuild cost and recovery risk. Only idle task logs and outputs, rebuildable plugin catalogs and sensitive archived chats may qualify. Sizes are total category bytes, not savings."
        }.to_owned();
        for (i, row) in self.rows.iter().enumerate() {
            text.push_str(&format!(
                "\n{}. {} · {}",
                char::from(b'A' + i as u8),
                row.title,
                row.bytes
            ));
        }
        text.push_str(if self.zh {"\n按优先级从高至低排序，仅回复每个编号字母一次，不要数字或解释。"} else {"\nReply in priority order with only the letters, each exactly once. No numbers or explanation."});
        text
    }

    fn render(&self, reply: &str) -> Result<String> {
        const INVALID: &str = "未收到完整有效的分类排序，请在智能归档中核对 · Invalid ranking. Review Smart archive locally.";
        let mut ordered = Vec::new();
        // Require a permutation of the exact previewed categories. Drop the
        // entire response on any unknown, repeated or missing entry.
        for token in reply
            .bytes()
            .filter(|b| !b.is_ascii_whitespace() && !b",->[]".contains(b))
        {
            let index = token
                .to_ascii_uppercase()
                .checked_sub(b'A')
                .context(INVALID)?;
            let row = self.rows.get(index as usize).context(INVALID)?;
            ensure!(!ordered.contains(&row.code), INVALID);
            ordered.push(row.code);
        }
        ensure!(ordered.len() == self.rows.len(), INVALID);
        let mut lines = vec![if self.screened {
            if self.zh {"模型核对顺序 · 仅统计 7 天方案本批候选。请先试压核对实际收益。"}
            else {"AI review order · Current seven-day batch only. Try compression to measure savings."}
        } else if self.zh {
            "模型建议的核对顺序 · 容量为本机分类总占用。请在智能归档中试压，核实可节省空间。数据库和活跃会话始终受保护。"
        } else {
            "Model review order · Sizes cover whole categories. Try compression in Smart archive to measure potential savings. Databases and active sessions remain protected."
        }.to_owned()];
        for (i, code) in ordered.iter().enumerate() {
            let row = self
                .rows
                .iter()
                .find(|r| r.code == *code)
                .context(INVALID)?;
            let amount = match row.bytes {
                0..10_000 => format!("{} B", row.bytes),
                10_000..1_000_000_000 => format!("{:.2} MB", row.bytes as f64 / 1e6),
                _ => format!("{:.2} GB", row.bytes as f64 / 1e9),
            };
            lines.push(format!(
                "{}. {} · {}\n{}",
                i + 1,
                row.title,
                amount,
                row.guidance
            ));
        }
        Ok(lines.join("\n\n"))
    }
}

// Each finding has a hardcoded code and guidance. The model only orders
// observed categories. Its prose, counts, actions and URLs never reach the UI.
struct Finding {
    code: &'static str,
    count: usize,
    title: &'static str,
    guidance: &'static str,
}

struct Checkup {
    zh: bool,
    findings: Vec<Finding>,
}

impl Checkup {
    fn render(&self, reply: &str) -> Result<String> {
        let mut ordered: Vec<&Finding> = Vec::new();
        for token in reply.split(['\n', ',', '，', '[', ']']) {
            let token = match token.split_once([':', '：', '|']) {
                Some((key, n)) if n.trim().parse::<usize>().is_ok() => key,
                _ => token,
            };
            let code = category_code(token);
            let Some(item) = self
                .findings
                .iter()
                .find(|item| item.count > 0 && item.code.eq_ignore_ascii_case(code))
            else {
                continue;
            };
            if !ordered.iter().any(|previous| previous.code == item.code) {
                ordered.push(item);
            }
            if ordered.len() == 3 {
                break;
            }
        }
        ensure!(!ordered.is_empty(), "模型未返回有效的体检项目，请在助手体检中核对 · No matching categories. Review Agent checkup locally.");
        let mut lines = vec![if self.zh {
            "模型建议的核对顺序 · 数量和建议来自本机助手体检"
        } else {
            "Model review order · Counts and guidance from Agent checkup"
        }
        .to_string()];
        if self
            .findings
            .iter()
            .any(|f| f.code == "partial" && f.count > 0)
        {
            lines.push(
                if self.zh {
                    "此次体检不完整，以下建议只覆盖已读取的项目。"
                } else {
                    "This checkup was partial. Suggestions cover observed items only."
                }
                .to_string(),
            );
        }
        for (i, item) in ordered.into_iter().enumerate() {
            lines.push(format!(
                "{}. {} · {}\n{}",
                i + 1,
                item.title,
                item.count,
                item.guidance
            ));
        }
        Ok(lines.join("\n\n"))
    }
}

// Count affected declarations rather than groups. An unclassified target
// cannot match another unclassified target.
fn repeated<K: Ord>(keys: impl Iterator<Item = K>) -> usize {
    let mut counts = BTreeMap::<K, usize>::new();
    for key in keys {
        *counts.entry(key).or_default() += 1;
    }
    counts.into_values().filter(|&n| n > 1).sum()
}

pub(crate) fn checkup(
    docs: &crate::memories::Report,
    mcp: &crate::connections::Report,
    cfg: &Settings,
) -> Result<Preview> {
    let zh = cfg.language == "zh";
    let count = |kind: &str| docs.items.iter().filter(|item| item.kind == kind).count();
    let cutoff = chrono::Utc::now().timestamp() - 90 * 86_400;
    let old = docs
        .items
        .iter()
        .filter(|item| item.modified > 0 && item.modified < cutoff)
        .count();
    let rows = &mcp.servers;
    let review = rows.iter().filter(|s| !s.issues.is_empty()).count();
    let flagged = |issue: &str| {
        rows.iter()
            .filter(|s| s.issues.iter().any(|i| i == issue))
            .count()
    };
    let partial = docs.skipped > 0 || mcp.skipped > 0 || docs.truncated || mcp.truncated;
    let finding = |code, count, title_zh, title_en, note_zh, note_en| Finding {
        code,
        count,
        title: if zh { title_zh } else { title_en },
        guidance: if zh { note_zh } else { note_en },
    };
    let findings = vec![
        finding("plain_http", flagged("plain_http"), "非回环明文 HTTP", "Non-loopback HTTP",
            "在 MCP 配置中核对服务来源和 HTTPS 支持，确认前避免发送敏感信息。",
            "Check the provider and HTTPS support in MCP configs before sending sensitive data."),
        finding("conflict", flagged("conflict"), "配置相互矛盾", "Conflicting settings",
            "在原工具中核对启停选项、传输方式和生效范围。",
            "Check enablement, transport and effective scope in the original client."),
        finding("invalid_url", flagged("invalid_url"), "地址格式异常", "Invalid addresses",
            "请在原工具中核对协议、主机和端口。收工未访问这些地址。",
            "Check the scheme, host and port in the client. AfterRun has not visited the addresses."),
        finding("invalid_format", flagged("invalid_format"), "字段格式需复核", "Field format",
            "对照来源工具当前版本，核对必填字段和类型。",
            "Check required fields and types for your version of the client."),
        finding("missing_command", flagged("missing_command"), "缺少启动命令", "Missing commands",
            "核对本地服务的启动项。仅有参数无法启动服务。",
            "Check the local launch settings. Arguments alone cannot start a service."),
        finding("missing_url", flagged("missing_url"), "缺少服务地址", "Missing addresses",
            "在来源工具中核对远程地址字段及传输方式。",
            "Check the remote address field and transport in the original client."),
        finding("same_name", repeated(rows.iter().map(|s| &s.name)), "同名声明", "Shared names",
            "在 MCP 配置的重复线索中核对目标和作用域。同名服务可以指向不同目标。",
            "Check targets and scopes under MCP overlap. Names can refer to different targets."),
        finding("same_target", repeated(rows.iter().filter_map(|s| s.target)), "相同目标声明", "Shared targets",
            "核对关联声明的账号与项目权限。多个客户端共用一个目标可能符合预期。",
            "Review accounts and project permissions. Sharing a target can be intentional."),
        finding("disabled", rows.iter().filter(|s| s.disabled).count(), "明确停用的声明", "Disabled declarations",
            "若缺少预期服务，请核对原工具的启停状态。其他已停用项可保持原样。",
            "If a service is missing, check its status in the original client. Other disabled entries can stay as they are."),
        finding("unchanged_90d", old, "超过 90 天未改动的文档", "Documents unchanged for over 90 days",
            "按修改时间筛选记忆、长期指令和技能。先核对是否仍适用，时间长短无法判断有效性。",
            "Review older memories, instructions and skills for relevance. Age alone does not indicate expiry."),
        finding("partial", usize::from(partial), "体检数据不完整", "Partial inventory",
            "部分内容被跳过或达到读取上限。请回到助手体检核对范围，未列出不代表不存在。",
            "Some items were skipped or a limit was reached. Check coverage before relying on missing entries."),
    ];
    // Only constants and integer counts can enter the message. Labels and
    // private per-report aliases are used for local counting only.
    let mut message = if zh {
        "以下是本机已经确认存在的体检线索及数量。请先看传输安全，再考虑配置问题。类别可能重叠，停用、重复和长期未改动可能符合预期。partial 表示体检不完整。"
    } else {
        "Prioritize these local findings by transport safety, then configuration impact. Counts may overlap. Sharing, disabling and old documents can be intentional. partial indicates incomplete coverage."
    }.to_owned();
    message.push_str(&format!(
        "\nmemories={} instructions={} skills={} mcp_files={} declarations={} with_issues={}",
        count("memory"),
        count("instructions"),
        count("skill"),
        mcp.files,
        rows.len(),
        review
    ));
    let mut choices = Vec::new();
    for item in findings.iter().filter(|item| item.count > 0) {
        message.push_str(&format!("\n{}: {}", item.code, item.count));
        choices.push(item.code);
    }
    match choices.len() {
        0 => bail!("暂无需要排序的体检线索，无需发送请求 · No checkup findings to prioritize. Nothing sent."),
        1 => bail!("只有一类线索，请直接在助手体检中查看，未发送请求 · Only one category. Review it in Agent checkup. Nothing sent."),
        _ => {}
    }
    let limit = choices.len().min(3);
    let codes = choices.join(", ");
    if zh {
        message.push_str(&format!("\n请按优先级从高到低直接输出 {limit} 个英文代码，每行一个，不要数字和说明。仅从这些代码里选 {codes}"));
    } else {
        message.push_str(&format!("\nReturn {limit} codes in priority order, one per line, without numbers or explanations. Choose only from {codes}"));
    }
    let mut digest = Sha256::new();
    digest.update(b"AfterRun:checkup:v1");
    digest.update(message.as_bytes());
    // Bind confirmation to the local inventories as well as the counts.
    // Only the opaque confirmation stamp leaves the backend, never this input.
    digest.update(docs.skipped.to_le_bytes());
    digest.update([u8::from(docs.truncated)]);
    for doc in &docs.items {
        digest.update(doc.id.as_bytes());
    }
    digest.update(serde_json::to_vec(mcp)?);
    digest.update(serde_json::to_vec(&mcp.revisions)?);
    Ok(Preview {
        stamp: format!("{:x}", digest.finalize()),
        message,
        source_scan: None,
        model: String::new(),
        endpoint: String::new(),
        ranking: Some(Ranking::Checkup(Checkup { zh, findings })),
    })
}

impl Preview {
    pub fn source_scan(&self) -> Option<&str> {
        self.source_scan.as_deref()
    }

    fn bound_stamp(&self, endpoint: &str, model: &str, time: i64) -> String {
        let mut digest = Sha256::new();
        digest.update(time.to_le_bytes());
        digest.update(self.stamp.as_bytes());
        digest.update(endpoint.as_bytes());
        digest.update([0]);
        digest.update(model.as_bytes());
        format!("{time}-{:x}", digest.finalize())
    }
    pub fn for_destination(mut self, endpoint: String, model: String) -> Result<Self> {
        ensure!(
            valid_endpoint(&endpoint),
            "请核对服务地址 · Invalid service URL"
        );
        self.stamp = self.bound_stamp(&endpoint, &model, chrono::Utc::now().timestamp());
        self.endpoint = endpoint;
        self.model = model;
        Ok(self)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub endpoint: String,
    pub model: String,
    pub key: String,
    pub stamp: String,
    pub focus: String,
    pub confirm: bool,
}

const TOOLS: &[&str] = &[
    "Codex",
    "Claude Code",
    "Cursor",
    "Gemini CLI",
    "OpenCode",
    "AfterRun",
    "npm",
    "Cargo",
    "Go",
    "pip",
    "Xcode",
    "Playwright",
    "Chromium",
];

pub(crate) fn preview(
    scan: &Scan,
    points: &[Point],
    cfg: &Settings,
    focus: &str,
) -> Result<Preview> {
    let zh = cfg.language == "zh";
    if focus == "archive" {
        let archive = ArchiveRanking::from_scan(scan, cfg)?;
        return Ok(scan_preview(
            scan,
            focus,
            archive.message(),
            Some(Ranking::Archive(archive)),
        ));
    }
    let objective = match (focus, zh) {
        ("space", true) => "根据下列候选容量和重建成本，选出最值得先核对的最多三个工具。优先旧日志，避免影响离线构建。每行仅输出一个原始工具名称，不要数字和解释。",
        ("growth", true) => "只解释有观测数据的变化，简短提出两个可能原因及核实办法。不得预测或把猜测当作事实。",
        ("schedule", true) => "请用简体中文给出一份仅扫描的计划。用三行分别建议扫描频率（每天或每周）、保留天数和可用空间提醒阈值（GB），每行简述理由。不列出工具，不建议删除。",
        ("space", false) => "Choose up to three tools for review by eligible size and rebuild cost. Favor old logs and preserve offline builds. Reply with exact tool names only, one per line. No numbers or explanations.",
        ("growth", false) => "Discuss only measured changes. Suggest two possible causes and how to check them. Do not forecast.",
        ("schedule", false) => "Suggest a scan-only plan in three lines, with brief reasons. Choose daily or weekly scans, retention in days, and a low-space threshold in GB. Do not list tools or recommend deletion.",
        _ => bail!("Unknown analysis type"),
    };
    let mut totals = BTreeMap::<&str, (u64, u64)>::new();
    let catalog = crate::harnesses::catalog();
    for group in &scan.groups {
        // This is deliberately a closed list even if local SQLite is modified.
        let Some(tool) = TOOLS
            .iter()
            .copied()
            .chain(catalog.iter().map(|h| h.label))
            .find(|&name| name == group.tool)
        else {
            continue;
        };
        let sum = totals.entry(tool).or_default();
        sum.0 = sum.0.saturating_add(group.bytes);
        sum.1 = sum.1.saturating_add(group.eligible);
    }
    let baseline = points
        .iter()
        .find(|p| p.at >= scan.at - 7 * 86400 && p.at < scan.at && scan.warnings.is_empty());
    let mut ranking = None;
    let mut text;
    if focus == "space" {
        let candidates = totals
            .iter()
            .filter(|(_, (_, bytes))| *bytes > 0)
            .map(|(&name, &(_, bytes))| (name, bytes))
            .collect::<BTreeMap<_, _>>();
        ensure!(
            !candidates.is_empty(),
            "没有可整理的文件，无需发送分析请求 · No eligible files to rank"
        );
        text = objective.to_string();
        text.push_str(if zh {
            "\n工具 | 本批可核对字节数"
        } else {
            "\nTool | Eligible bytes in this batch"
        });
        for (tool, bytes) in &candidates {
            text.push_str(&format!("\n{tool} | {bytes}"));
        }
        ranking = Some(Ranking::Cleanup(ToolRanking { zh, candidates }));
    } else if focus == "schedule" {
        let eligible = totals
            .values()
            .map(|&(_, bytes)| bytes as u128)
            .sum::<u128>();
        let free = scan.free as f64 / 1e9;
        let capacity = scan.total as f64 / 1e9;
        let days = cfg.retention_days;
        let alert = cfg.low_space_gb;
        let partial = !scan.warnings.is_empty() || scan.manual_truncated;
        let mb = eligible as f64 / 1e6;
        text = if zh {
            let quality = if partial { "不完整" } else { "完整" };
            format!("磁盘容量 {capacity:.1} GB，当前可用 {free:.1} GB。扫描{quality}，本批候选共 {mb:.2} MB。文件至少保留 {days} 天（不影响趋势历史），低空间提醒阈值 {alert} GB（0 表示关闭）。\n{objective}")
        } else {
            format!("Disk capacity {capacity:.1} GB, free {free:.1} GB. Partial scan: {partial}. Eligible batch: {mb:.2} MB. Minimum file age: {days} days (independent of trend history), alert: {alert} GB (0 means off).\n{objective}")
        };
    } else {
        let before = baseline.context("请在不同日期完成两次无警告扫描，间隔不超过 7 天。未发送请求 · Two complete scans on different days within a week are required. Nothing sent.")?;
        let hours = (scan.at - before.at) as f64 / 3600.0;
        text = if zh {
            format!(
                "下表为相隔 {hours:.1} 小时的两次本机扫描。\n占用增长的工具 | 上次 MB | 本次 MB | 增长 MB"
            )
        } else {
            format!(
                "Two local scans {hours:.1} hours apart.\nGrowing tool | Prior MB | Current MB | Increase MB"
            )
        };
        let mut compared = 0;
        for (name, (bytes, _)) in totals {
            let Some(&old) = before.tools.get(name) else {
                continue;
            };
            if old >= bytes {
                continue;
            }
            compared += 1;
            let old = old as f64 / 1e6;
            let now = bytes as f64 / 1e6;
            text.push_str(&format!(
                "\n{name} | {old:.2} | {now:.2} | {:+.2}",
                now - old
            ));
        }
        ensure!(
            compared > 0,
            "未观察到可比工具的占用增长，未发送请求 · No observed growth among comparable tools. Nothing sent."
        );
        text.push_str(if zh {
            "\n请用简体中文回答。只给建议，不提供命令。"
        } else {
            "\nAnswer briefly in English. No commands. "
        });
        text.push_str(objective);
    }
    Ok(scan_preview(scan, focus, text, ranking))
}

fn scan_preview(scan: &Scan, focus: &str, text: String, ranking: Option<Ranking>) -> Preview {
    let mut digest = Sha256::new();
    digest.update(scan.id.as_bytes());
    digest.update(focus.as_bytes());
    digest.update(text.as_bytes());
    Preview {
        stamp: format!("{:x}", digest.finalize()),
        message: text,
        source_scan: Some(scan.id.clone()),
        model: String::new(),
        endpoint: String::new(),
        ranking,
    }
}

extern "C" {
    fn ar_model_post(
        endpoint: *const libc::c_char,
        auth: *const libc::c_char,
        body: *const libc::c_char,
        output: *mut u8,
        capacity: usize,
        length: *mut usize,
    ) -> libc::c_long;
}

fn valid_endpoint(base: &str) -> bool {
    let Some(origin) = base.strip_suffix("/v1") else {
        return false;
    };
    if let Some(port) = origin.strip_prefix("http://127.0.0.1:") {
        return port
            .parse::<u16>()
            .is_ok_and(|v| v >= 1024 && v.to_string() == port);
    }
    // No query, credentials, ambiguous IP form or port in an HTTPS host.
    let Some(host) = origin.strip_prefix("https://") else {
        return false;
    };
    host.len() <= 253
        && host.contains('.')
        && host
            .rsplit('.')
            .next()
            .is_some_and(|s| s.len() >= 2 && s.bytes().all(|b| b.is_ascii_alphabetic()))
        && host.split('.').all(|s| {
            (1..=63).contains(&s.len())
                && !s.starts_with('-')
                && !s.ends_with('-')
                && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

/// Call after releasing the engine lock. The caller must rebuild the preview
/// using the current local report. No webview data enters the user message.
pub fn analyze(request: Request, current: Preview) -> Result<String> {
    let time = request
        .stamp
        .split_once('-')
        .and_then(|(time, _)| time.parse::<i64>().ok())
        .unwrap_or_default();
    ensure!(
        request.confirm
            && (0..=600).contains(&chrono::Utc::now().timestamp().saturating_sub(time))
            && request.stamp == current.bound_stamp(&request.endpoint, &request.model, time),
        "预览已过期或分析条件变化，请重新核对 · Report expired or changed. Preview again."
    );
    let base = &request.endpoint;
    ensure!(
        valid_endpoint(base),
        "仅支持 https://域名/v1 或 http://127.0.0.1:端口/v1 · Invalid service URL"
    );
    ensure!(
        (1..=160).contains(&request.model.len())
            && request
                .model
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.:/@".contains(&b)),
        "请检查模型名 · Invalid model ID"
    );
    ensure!(
        request.key.len() <= 2048 && request.key.bytes().all(|b| b.is_ascii_graphic()),
        "请检查密钥格式 · Invalid key format"
    );
    let local = base.starts_with("http://");
    ensure!(
        local == request.key.is_empty(),
        "本机连接不传密钥，云端连接需要密钥 · Use a key only for HTTPS"
    );
    let url = CString::new(format!("{base}/chat/completions"))?;
    let auth = CString::new(if local {
        String::new()
    } else {
        format!("Authorization: Bearer {}", request.key)
    })?;
    let mut payload = serde_json::json!({
        "model": request.model,
        "messages":[{"role":"user","content":current.message}],
        "stream":false
    });
    let limit_key = if base == "https://api.openai.com/v1" {
        "max_completion_tokens"
    } else {
        "max_tokens"
    };
    payload[limit_key] = 1024.into();
    if local
        && matches!(
            current.ranking,
            Some(Ranking::Checkup(_) | Ranking::Archive(_))
        )
    {
        payload["temperature"] = 0.into();
    }
    // Keep the short answer budget available for visible recommendations.
    if base == "https://api.deepseek.com/v1" {
        payload["thinking"] = serde_json::json!({"type":"disabled"});
    }
    let body = CString::new(serde_json::to_vec(&payload)?)?;
    let mut buffer = vec![0u8; 128 * 1024];
    let mut length = 0;
    // SAFETY: all input strings remain valid during this synchronous call,
    // and the callback enforces the actual length of the output allocation.
    let status = unsafe {
        ar_model_post(
            url.as_ptr(),
            auth.as_ptr(),
            body.as_ptr(),
            buffer.as_mut_ptr(),
            buffer.len(),
            &mut length,
        )
    };
    let raw = if status == 200 {
        serde_json::from_slice::<serde_json::Value>(&buffer[..length]).ok()
    } else {
        None
    };
    // Account once per confirmed HTTP attempt, even when the answer is
    // unusable. Never take the model ID or provider name from the response.
    let provider = match base.to_ascii_lowercase().as_str() {
        "https://api.openai.com/v1" => "openai",
        "https://api.deepseek.com/v1" => "deepseek",
        _ if local => "local",
        _ => "custom",
    };
    let model = ledger_model(&request);
    let saved = costs::record(provider, &model, raw.as_ref().and_then(|v| v.get("usage"))).is_ok();
    let result = finish(status, raw, current.ranking, &request.key);
    if saved {
        return result;
    }
    let warning =
        "本次用量未能保存，请勿为补记而重发 · Usage was not saved. Do not resend to record it.";
    match result {
        Ok(answer) => Ok(format!("{answer}\n\n{warning}")),
        Err(error) => bail!("{error} · {warning}"),
    }
}

fn ledger_model(request: &Request) -> String {
    let model = request.model.to_ascii_lowercase();
    let host = request
        .endpoint
        .strip_prefix("https://")
        .and_then(|s| s.strip_suffix("/v1"));
    if model.contains('@')
        || model.contains("..")
        || model.split('/').any(|slug| {
            slug.is_empty()
                || slug.starts_with('.')
                || ["sk-", "gsk_", "ghp_", "hf_"]
                    .iter()
                    .any(|prefix| slug.starts_with(*prefix))
        })
        || (!request.key.is_empty() && request.model.contains(&request.key))
        || host.is_some_and(|s| model.contains(&s.to_ascii_lowercase()))
    {
        return costs::PRIVATE.into();
    }
    // An org/model identifier can also be a relative path. Keep namespaced
    // models separately priceable without storing the literal string.
    match model.matches('/').count() {
        0 => request.model.clone(),
        1 => {
            let digest = format!("{:x}", Sha256::digest(request.model.as_bytes()));
            format!("#{}", &digest[..16])
        }
        _ => costs::PRIVATE.into(),
    }
}

fn finish(
    status: libc::c_long,
    raw: Option<serde_json::Value>,
    ranking: Option<Ranking>,
    key: &str,
) -> Result<String> {
    match status {
        200 => (),
        -2 => bail!("分析超时，未自动重试 · Timed out. No automatic retry."),
        -3 => bail!("模型响应过大 · Response exceeds the size limit"),
        401 | 403 => {
            bail!("服务拒绝授权，请核对密钥和模型权限 · Check the API key and model access")
        }
        404 => bail!("未找到接口或模型，请核对服务地址和模型名 · Check the service and model name"),
        429 => bail!("请求受限，请核对额度或稍后重试 · Check your quota or try later"),
        300..=399 => bail!("已拒绝重定向，请使用最终服务地址 · Redirect refused"),
        400..=599 => bail!("模型服务返回 HTTP {status} · Model service error"),
        _ => bail!("无法连接服务，请核对地址及服务状态 · Cannot connect to the service"),
    }
    let raw = raw.context("无法解析模型响应 · Invalid JSON response")?;
    let reply = raw["choices"][0]["message"]["content"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() < 32_768)
        .context("未收到有效分析内容 · No usable response from the model")?;
    ensure!(
        key.is_empty() || !reply.contains(key),
        "Unexpected response"
    );
    match ranking {
        Some(Ranking::Cleanup(tools)) => return tools.render(reply),
        Some(Ranking::Checkup(checkup)) => return checkup.render(reply),
        Some(Ranking::Archive(archive)) => {
            ensure!(raw["choices"][0]["finish_reason"] != "length", "模型输出不完整，请在智能归档中核对 · Incomplete response. Review Smart archive locally.");
            return archive.render(reply);
        }
        None => {}
    }
    // Small instruction models sometimes loop over a numbered list. Do not
    // present a repeated line as a usable plan or a trend explanation.
    let mut seen = BTreeMap::<&str, u32>::new();
    for line in reply.lines() {
        let body = line
            .trim_start_matches(|c: char| {
                c.is_ascii_digit() || c.is_whitespace() || ".-、)•*".contains(c)
            })
            .trim_end();
        if body.chars().count() >= 3 {
            let count = seen.entry(body).or_default();
            *count += 1;
            ensure!(*count < 5, "模型输出重复，未采纳这次建议。可换用其他模型 · Repetitive model output. Try a different model.");
        }
    }
    if raw["choices"][0]["finish_reason"] == "length" {
        return Ok(format!(
            "{reply}\n\n（已达到本次输出上限 · Output limit reached）"
        ));
    }
    Ok(reply.to_owned())
}
