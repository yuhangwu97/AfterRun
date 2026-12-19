# Inventory and cleanup rules / 扫描与整理规则

[English](#english) · [中文](#中文)

## English

AfterRun embeds the versioned [YAML catalog](../rules/) at build time. Each group maps a known tool directory to a stable history key. YAML cannot run commands, provide a shell pattern, or authorize file removal. No rule is downloaded at runtime.

### Inventory

- A group counts allocated blocks of regular files, in 512-byte units. Directories, symlinks, devices and sockets do not contribute. Shared hard links count once and are ineligible. APFS clones, snapshots and compression can make the volume's available-space delta differ from the per-file sum. Moving to Trash generally preserves allocation.
- More specific directories are scanned first. The parent group reports the remainder. Unknown files contribute to totals without becoming cleanup candidates. Group size does not imply recoverable space.
- The scanner reads directory entries and metadata only. It opens each component without following symlinks, skips nested mount points during traversal and stops descending at depth 80. Inaccessible entries can lead to a partial scan.
- When the process inherits an absolute `CODEX_HOME` or `CLAUDE_CONFIG_DIR` inside the home directory, only listed subdirectories of the override are inspected, read-only. A custom root outside the home directory is skipped. GUI apps and shell sessions can inherit different variables. Other tools use their listed default macOS locations.
- At most 5,000 candidates are offered at a time. The engine checks current file identity and activity at execution. If a tool's layout changes, unmatched names are left alone. The layout version is not a guarantee for every application release.

### Restricted eligibility

| Location or type | Eligible pattern | Sources and limits |
| --- | --- | --- |
| Codex desktop | `~/Library/Logs/com.openai.codex/YYYY/MM/DD/codex-desktop-<id>.log` | [Official log path](https://learn.chatgpt.com/docs/reference/troubleshooting), [observed file name](https://github.com/openai/codex/issues/49622). The ID accepts ASCII letters, digits, underscores and hyphens. |
| Claude Code | `~/.claude/debug/<lowercase-uuid>.txt` | [Directory guide](https://code.claude.com/docs/en/claude-directory), [debug log example](https://github.com/anthropics/claude-code/issues/102573). Removing old logs can limit troubleshooting. |
| AfterRun scratch | `scratch/<registered-uuid>/…` inside the application's data directory | The registry must mark the task finished. Both completion time and file modification time must meet the retention period. Do not put credentials, source code or deliverables in this area. |
| Everything else | None | Includes archived sessions, worktrees, checkpoints, database state, other tools and browser binaries. |

Each candidate must be a single-link regular file owned by the current effective user, old enough under the selected retention policy and enabled by category. The scratch check also excludes hidden path components, common key names, credential names, database suffixes and selected configuration names. This filename safeguard cannot recognize all sensitive data. Reopening a task prevents cleanup while preserving the option to restore previously moved files.

### Task approvals and exclusions

Finishing freezes a manifest of eligible file identities in a private database outside scratch. It records a digest of metadata, including the full path, device, inode, size, mode, modification and status-change timestamps. No file contents are read. The manifest and the finish time commit together. A task stays active if enumeration fails or the manifest would exceed 100,000 files.

After finish, additions, replacements and changes are excluded even if they preserve old modification dates. Review the contents, reopen the task and finish again to make a fresh manifest. A task completed before manifests were introduced has no approval for any file.

Place an empty `.afterrun-keep` file in a task folder or a supported log directory to exclude that folder and its descendants from cleanup. A `.git` file or directory, `.hg` or `.svn` has the same effect. The scanner still counts the files. The mover checks again, starting at the registered task or log root. A marker added after preview cancels the affected moves. Files excluded at finish need a new approval even if the marker is later removed.

### Contributing

1. Specify a stable unique group ID, a known `base`, one direct child name or `.`, and an existing category in a schema version 1 YAML file. Do not rename existing IDs. Add a primary source link and explain what is stored there.
2. New bases require explicit review in [scan.rs](../crates/core/src/scan.rs). New files also need registration in its `RULES` list. Use only scoped directories belonging to the tool.
3. New inventory groups must be read-only by default. Propose any cleanup change separately with the affected tool versions, file name patterns, ownership, activity checks, restoration plan and user impact. Never accept a caller-supplied arbitrary cleanup path.
4. Review on an isolated home with disposable examples, old and recent files, protected content, links, nested groups and restored files. Check that a stale preview cannot move a different file. Never use a real user's home for destructive verification.

## 中文

[规则库](../rules/)随应用编译，不远程下载。每个分组由已知工具目录、稳定编号和类别组成。YAML 没有命令执行或删除权限。新增目录先以只读方式纳入统计，放开整理范围须另行评审核心代码。

统计以普通文件实际分配的磁盘块为准，先算子目录，父目录只算剩余项目。硬链接去重且禁止清理，扫描不跟随符号链接。APFS 克隆、压缩、快照和废纸篓会影响真实可用容量。自定义 Codex 或 Claude 主目录只识别当前用户目录内的绝对路径，仅统计已知子目录。图形应用和终端收到的环境变量可能不同。

仅上表列出的旧诊断日志和用户明确标记为已结束的专属任务临时文件可进入候选。临时文件的修改时间和任务结束时间均须超过保留期。程序跳过隐藏路径、常见密钥、数据库和部分配置名，但不能靠文件名识别所有敏感内容。请将代码、凭据、交付物和留档证据保存在临时区之外。每次最多预览 5,000 项，执行前再次核对身份与占用。

结束任务时，收工将当时符合条件的文件路径、卷、inode、大小、权限、修改和状态变更时间等元数据合成指纹。指纹清单与结束时间一并保存，不读取文件内容。无法遍历完整目录或清单超过 10 万项时任务仍为进行中。后续新增、替换、改过的文件即使沿用旧修改时间也不会入选。需重新核对、撤回标记并再次结束才会生成新清单。

在登记的任务目录、受支持的日志目录或其子目录中放置空文件 `.afterrun-keep`，可以保护所在目录及其下全部文件。`.git` 文件或目录、`.hg` 和 `.svn` 同样有效。受保护的文件仍计入占用。预览后添加标记也会阻止移动。结束时被排除的文件即使移除标记也需要重新确认。

提交规则时请保留历史编号，注明目录用途、适配的工具版本及来源。变更整理权限须说明精确文件模式、风险、恢复方案，并在隔离环境核查链接、活跃文件及过期预览。
