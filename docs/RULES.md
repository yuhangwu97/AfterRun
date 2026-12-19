# Inventory and cleanup rules / 扫描与整理规则

[English](#english) · [中文](#中文)

## English

AfterRun embeds the versioned [YAML catalog](../rules/) at build time. Each group maps a known tool directory to a stable history key. YAML cannot run commands, provide a shell pattern, or authorize file removal. No rule is downloaded at runtime.

### Inventory

- A group counts allocated blocks of regular files, in 512-byte units. Directories, symlinks, devices and sockets do not contribute. Shared hard links count once and are ineligible. APFS clones, snapshots and compression can make the volume's available-space delta differ from the per-file sum. Moving to Trash generally preserves allocation.
- More specific directories are scanned first. The parent group reports the remainder. Unknown files contribute to totals without becoming cleanup candidates. Group size does not imply recoverable space.
- The cleanup inventory reads directory entries and file metadata only. It opens each component without following symlinks, skips nested mount points during traversal and stops descending at depth 80. Inaccessible entries can lead to a partial scan. Separate, on-demand reports have different read permissions.
- When the process inherits an absolute `CODEX_HOME` or `CLAUDE_CONFIG_DIR` inside the home directory, only listed subdirectories of the override are inspected, read-only. A custom root outside the home directory is skipped. GUI apps and shell sessions can inherit different variables. Other tools use their listed default macOS locations.
- At most 5,000 candidates are offered at a time. Logs and completed tasks have priority. Manual cache groups share the remaining slots. The engine checks current file identity and activity at execution. If a tool's layout changes, unmatched names are left alone.

### Restricted eligibility

| Location or type | Eligible pattern | Sources and limits |
| --- | --- | --- |
| Codex desktop | `~/Library/Logs/com.openai.codex/YYYY/MM/DD/codex-desktop-<id>.log` | [Official log path](https://learn.chatgpt.com/docs/reference/troubleshooting), [observed file name](https://github.com/openai/codex/issues/49622). The ID accepts ASCII letters, digits, underscores and hyphens. |
| Claude Code | `~/.claude/debug/<lowercase-uuid>.txt` | [Directory guide](https://code.claude.com/docs/en/claude-directory), [debug log example](https://github.com/anthropics/claude-code/issues/102573). Removing old logs can limit troubleshooting. |
| AfterRun scratch | `scratch/<registered-uuid>/…` inside the application's data directory | The registry must mark the task finished. Both completion time and file modification time must meet the retention period. Do not put credentials, source code or deliverables in this area. |
| Developer caches (`dev`) | Selected npm cache blobs and temporary files, extracted Cargo packages' download archives, Go build artifacts, pip HTTP entries and Clang module caches | **Manual only.** [Exact locations and formats](CACHES.md). Installed dependencies, source trees and locally built pip wheels stay protected. |
| Browser caches (`browser`) | Recognized HTTP cache streams under Chromium or Playwright MCP workspaces | **Manual only.** [Profile and lock checks](CACHES.md). Browser installations, cookies, user settings and profile databases stay protected. |
| Other inventory | None | Includes archived sessions, worktrees, checkpoints, database state and unrecognized layouts. |

Each candidate must be a single-link regular file owned by the current effective user, old enough under the selected retention policy and enabled by category. For caches, both the modification and reported access times must meet the retention period. Closing the relevant tools before moving files reduces the chance of interrupting a build or reload. Future work may need another download or compilation.

### Manual selection and schedules

The `dev_cache` and `browser_cache` settings enable preview by default. Turning either off removes those candidates while retaining usage totals. Moving cache files requires manual selection and confirmation. The command line requires a current scan ID, individual candidate IDs and `--confirm`.

Automatic moves are off by default. When enabled, the scheduler accepts only `log` and `task` groups. The mover independently rejects any scheduled batch containing a cache item. Inventory warnings block automatic moves. Truncating only the manual cache preview sets `manual_truncated` and leaves the schedule intact. The scheduler also skips device and inode pairs already recorded in the move journal, except entries confirmed as skipped. Restoring a file does not opt it back into automatic cleanup.

### Task approvals and exclusions

Finishing freezes a manifest of eligible file identities in a private database outside scratch. It records a digest of metadata, including the full path, device, inode, size, mode, modification and status-change timestamps. No file contents are read. The manifest and the finish time commit together. A task stays active if enumeration fails or the manifest would exceed 100,000 files.

The task policy excludes hidden path components, common key and credential names, database suffixes and selected configuration names. A directory containing `Local State`, `Preferences` or `Default/Preferences` protects the entire marked tree as a possible browser profile. Name checks cannot recognize all sensitive data. Keep source, evidence, credentials and deliverables outside scratch.

After finish, additions, replacements and changes are excluded even if they preserve old modification dates. Review the contents, reopen the task and finish again to make a fresh manifest. A task completed before manifests were introduced has no approval for any file.

Place an empty `.afterrun-keep` file in a task folder, supported log or cache directory to exclude that folder and its descendants from cleanup. A `.git` file or directory, `.hg` or `.svn` has the same effect. The inventory still counts the files. A marker added after preview cancels the affected moves. Files excluded at task finish need a new approval even if the marker is later removed.

### Reports outside the cleanup catalog

- [Docker and local models](RESOURCES.md) have read-only reports. They inspect the selected supported local Docker socket or known model locations. The model inventory may read Ollama manifests. It does not read model weights. Neither report creates candidates.
- [Disk analysis](ANALYZER.md) checks a selected local folder. Large-file ranking uses metadata. Duplicate comparison requires separate permission to read matching files locally, including `--duplicates` on the CLI. A match grants no cleanup authority.
- [AI insights](AI-ADVICE.md) previews a tool-level summary locally. A confirmed request can send that summary to a local service or a selected external HTTPS provider. The independent reports above stay out of the message. Advice cannot schedule or perform a move. See [Security and recovery](../SECURITY.md) for the data boundary.

### Contributing

1. Specify a stable unique group ID, a known `base`, one direct child name or `.`, and an existing category in a schema version 1 YAML file. Do not rename existing IDs. Add a primary source link and explain what is stored there.
2. New bases require explicit review in [scan.rs](../crates/core/src/scan.rs). New files also need registration in its `RULES` list. Use only scoped directories belonging to the tool.
3. New inventory groups must be read-only by default. Propose any cleanup change separately with the affected tool versions, file name patterns, ownership, activity checks, restoration plan and user impact. Never accept a caller-supplied arbitrary cleanup path.
4. Review on an isolated home with disposable examples, old and recent files, protected content, links, nested groups and restored files. Check that a stale preview cannot move a different file. Never use a real user's home for destructive verification.

## 中文

[规则库](../rules/)随应用编译，不远程下载。每个分组由已知工具目录、稳定编号和类别组成。YAML 没有命令执行或删除权限。新增目录先以只读方式纳入统计，放开整理范围须另行评审核心代码。

统计以普通文件实际分配的磁盘块为准，先算子目录，父目录只算剩余项目。硬链接去重且禁止清理，扫描不跟随符号链接。APFS 克隆、压缩、快照和废纸篓会影响真实可用容量。自定义 Codex 或 Claude 主目录只识别当前用户目录内的绝对路径，仅统计已知子目录。图形应用和终端收到的环境变量可能不同。

### 手动与定期整理

- **默认手动扫描。** 启用定期扫描后，自动移动仍须单独开启，且仅处理符合规则的旧诊断日志和已明确结束的专属任务临时文件。临时文件的修改时间和任务结束时间均须超过保留期。扫描出现警告会阻止本次自动移动。已移动并恢复的同一文件不会再次自动移走。
- **开发与浏览器缓存仅可手动整理。** `dev_cache` 和 `browser_cache` 默认允许预览，关闭后仍统计占用。仅精确匹配的 npm、Cargo、Go、pip、Xcode、Chromium 和 Playwright MCP 缓存可进入候选，修改和访问时间都须超过保留期。请先退出相关工具，核对[具体路径和文件格式](CACHES.md)，再选择并确认。后续可能需要重新下载或编译。浏览器安装包、账号配置、Cookie 和本地构建的 wheel 不会入选。
- 每次最多预览 5,000 项，日志与任务优先，其余名额分配给手动缓存。仅缓存预览达到上限不影响定期整理。正式移动前再次核对文件身份、保护标记和占用。

### 任务确认与保护

临时区跳过隐藏路径、常见密钥、数据库和部分配置名。发现 `Local State`、`Preferences` 或 `Default/Preferences` 时，整个标记目录按浏览器配置保护。文件名无法识别所有敏感内容，请将代码、凭据、交付物和留档证据保存在临时区之外。

结束任务时，收工将当时符合条件的文件路径、卷、inode、大小、权限、修改和状态变更时间等元数据合成指纹。指纹清单与结束时间一并保存，不读取文件内容。无法遍历完整目录或清单超过 10 万项时任务仍为进行中。后续新增、替换、改过的文件即使沿用旧修改时间也不会入选。需重新核对、撤回标记并再次结束才会生成新清单。

在登记的任务目录、受支持的日志或缓存目录及其子目录中放置空文件 `.afterrun-keep`，可以保护所在目录及其下全部文件。`.git` 文件或目录、`.hg` 和 `.svn` 同样有效。受保护的文件仍计入占用。预览后添加标记也会阻止移动。结束时被排除的文件即使移除标记也需要重新确认。

### 独立报告与智能分析

[Docker 和本地模型](RESOURCES.md)只生成只读报告。Docker 仅连接已核验的本机套接字，模型清单可能读取 Ollama 的小型清单文件，不读取权重正文。[磁盘分析](ANALYZER.md)按所选目录查找大文件，重复比对需要另行同意读取文件内容。以上报告都不会生成整理候选或进入模型请求。

[智能分析](AI-ADVICE.md)先在本机预览汇总。用户确认后才会发给指定服务，桌面端可选外部 HTTPS 服务。本机服务也可能自行转发。模型无权执行操作，定期整理不会调用模型。详见[安全和恢复说明](../SECURITY.md)。

### 贡献规则

提交规则时请保留历史编号，注明目录用途、适配的工具版本及来源。变更整理权限须说明精确文件模式、风险、恢复方案，并在隔离环境核查链接、活跃文件及过期预览。
