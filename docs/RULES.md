# Inventory and cleanup rules / 扫描与整理规则

[English](#english) · [中文](#中文)

## English

AfterRun uses [built-in harnesses and optional read-only folders](HARNESSES.md) alongside the versioned [YAML catalog](../rules/) at build time. Each group maps a known tool directory to a stable history key. YAML cannot run commands, provide a shell pattern, or authorize file removal. No rule is downloaded at runtime.

### Inventory

- A group counts allocated blocks of regular files, in 512-byte units. Directories, symlinks, devices and sockets do not contribute. Shared hard links count once and are ineligible. APFS clones, snapshots and compression can make the volume's available-space delta differ from the per-file sum. Moving to Trash generally preserves allocation.
- More specific directories are scanned first. The parent group reports the remainder. Unknown files contribute to totals without becoming cleanup candidates. Group size does not imply recoverable space.
- The cleanup inventory reads directory entries and file metadata only. It opens each component without following symlinks, skips nested mount points during traversal and stops descending at depth 80. Inaccessible entries can lead to a partial scan. Separate, on-demand reports have different read permissions.
- When the process inherits an absolute `CODEX_HOME` or `CLAUDE_CONFIG_DIR` inside the home directory, only listed subdirectories of the override are inspected, read-only. A custom root outside the home directory is skipped. GUI apps and shell sessions can inherit different variables. Other tools use their listed default macOS locations.
- At most 5,000 candidates are offered at a time. Logs and completed tasks have priority. Manual cache groups share the remaining slots. The engine checks current file identity and activity at execution. If a tool's layout changes, unmatched names are left alone.

### Storage breakdown

After rescanning, **Storage → Breakdown** shows metadata summaries per directory and file category. The largest item is one category in one source directory. A category may appear in multiple locations. Recognized directory names take precedence over filename extensions. The 30-day figure counts allocations with a known modification time at least 30 days before the scan. It says nothing about last use. A zero-block file contributes to file counts and can remain in a task manifest, but is never offered for cleanup.

**View largest files** reads the selected category again. Up to 20 allocated, single-link regular files are shown by name. Inaccessible or changed files may be missing. Leaving the window hides these names. The native process retains the latest selection in memory to recheck identity before revealing a file in Finder. These file lists are separate from the saved inventory and AI messages. Reviewing a directory filters the existing cleanup candidates to that directory, with earlier selections elsewhere still visible in the selection count.

### Restricted eligibility

This table covers moves to Trash.

| Location or type | Eligible pattern | Sources and limits |
| --- | --- | --- |
| Codex desktop | `~/Library/Logs/com.openai.codex/YYYY/MM/DD/codex-desktop-<id>.log` | [Official log path](https://learn.chatgpt.com/docs/reference/troubleshooting), [observed file name](https://github.com/openai/codex/issues/49622). The ID accepts ASCII letters, digits, underscores and hyphens. |
| Claude Code | `~/.claude/debug/<lowercase-uuid>.txt` | [Directory guide](https://code.claude.com/docs/en/claude-directory), [debug log example](https://github.com/anthropics/claude-code/issues/102573). Removing old logs can limit troubleshooting. |
| AfterRun scratch | `scratch/<registered-uuid>/…` inside the application's data directory | The registry must mark the task finished. Both completion time and file modification time must meet the retention period. Do not put credentials, source code or deliverables in this area. |
| Developer caches (`dev`) | Selected npm cache blobs and temporary files, extracted Cargo packages' download archives, Go build artifacts, pip HTTP entries and Clang module caches | **Manual only.** [Exact locations and formats](CACHES.md). Installed dependencies, source trees and locally built pip wheels stay protected. |
| Browser caches (`browser`) | Recognized HTTP cache streams under Chromium or Playwright MCP workspaces | **Manual only.** [Profile and lock checks](CACHES.md). Browser installations, cookies, user settings and profile databases stay protected. |
| Other inventory | None | Includes archived sessions, worktrees, checkpoints, database state and unrecognized layouts. |

Each candidate must be a single-link regular file owned by the current effective user, old enough under the selected retention policy and enabled by category. For caches, both the modification and reported access times must meet the retention period. Closing the relevant tools before moving files reduces the chance of interrupting a build or reload. Future work may need another download or compilation.

### Separate compression rules

[Smart archive](ARCHIVE.md) cannot add files to this Trash list. It has its own fixed allowlist for specific Antigravity task logs and step outputs, Codex catalog caches and already archived sessions. Manual approval is required for each trial, compression and expansion. Schedules and task completion never run these operations.

A trial reads contents and measures temporary copies locally. Compression can replace verified files in place. The file allocation delta and the volume free-space delta may differ. Expansion rechecks identity at the same path, content, protections and activity. The archive ledger stores digests without raw paths. Preserve any interrupted staging copies.

### Persistent group protection

Protecting a group keeps it in the storage totals while excluding its files from manual and automatic moves. The preference persists across launches. It matches the exact group ID in `protected_groups`. For example, npm content (`dev-npm-cache`) and temporary files (`dev-npm-temp`) are separate groups even though their directories overlap. To protect both with a filesystem marker, place `.afterrun-keep` in `~/.npm/_cacache/`.

Use a current scan ID and a group ID from that scan. Replace the placeholders below. The last command shows the updated preferences and inventory.

```sh
afterrun scan
afterrun protect --scan SCAN_ID --group GROUP_ID
afterrun status
```

To remove protection, review **Settings → Protected groups**, unprotect the group and save. Saving a change to protection replaces any existing inventory with a fresh scan. The previous scan ID is invalid for cleanup. The mover also checks the current protection before moving each file. Removing protection leaves retention, category switches, task manifests, keep markers and all other checks in effect. It does not restore files or change a task's approval.

### Manual selection and schedules

The `dev_cache` and `browser_cache` settings enable preview by default. Turning either off removes those candidates while retaining usage totals. Moving cache files requires manual selection and confirmation. The command line requires a current scan ID, individual candidate IDs and `--confirm`.

Automatic moves are off by default. When enabled, the scheduler accepts only `log` and `task` groups. The mover independently rejects any scheduled batch containing a cache item. Inventory warnings block automatic moves. Truncating only the manual cache preview sets `manual_truncated` and leaves the schedule intact. The scheduler also skips device and inode pairs already recorded in the move journal, except entries confirmed as skipped. Restoring a file does not opt it back into automatic cleanup.

**Preview impact** in Settings runs a fresh local check with the draft policy. The command line starts with saved preferences and accepts optional overrides for retention (1–365 days) and cadence (`manual`, `daily` or `weekly`).

```sh
afterrun schedule-preview --days 30 --cadence weekly
```

The preview does not save preferences, replace the current inventory, add a scan record, advance the schedule or move files. It never contacts a model. `afterrun run-due` can execute a saved plan and should not be used to preview one.

- `files` and `bytes` estimate eligible logs and task files **now**. `manual_bytes` shows cache candidates separately. `protected` counts saved or proposed group IDs, even if the corresponding directory is absent.
- `skipped_restored` counts files excluded by the journal's repeat-move check. This can include interrupted moves as well as restored files.
- These counts can be nonzero with automatic moves off, manual cadence or scan warnings. No automatic move occurs under those conditions. A due run rescans and checks actual file state and usage. The estimated next run and byte count guarantee neither an operation nor a gain in free space.

### Recovery and upgrades

In **History → Files**, search by name, path or the original number, such as `#3`. A single-item restore only attempts that entry. Filtering never renumbers the original batch. **Restore batch** includes recoverable files outside the visible results and skips previously restored items. For CLI examples and conflict handling, see [Recovery](../SECURITY.md#recovery).

AfterRun versions 0.3.0 through 0.10.0 read a schema 2 profile from 0.2.0 with an empty initial protection list. The first successful preference write, including adding a protection, upgrades `state.sqlite3` to schema 3. An ordinary scan or schedule preview alone does not upgrade schema 2. Older binaries reject schema 3. Use the same app and CLI version. New profiles start at schema 3. Schema 1 upgrades on open and discards its outdated inventory while retaining preferences and history.

### Task approvals and exclusions

Finishing freezes a manifest of eligible file identities in a private database outside scratch. It records a digest of metadata, including the full path, device, inode, size, mode, modification and status-change timestamps. No file contents are read. The manifest and the finish time commit together. A task stays active if enumeration fails or the manifest would exceed 100,000 files.

The task policy excludes hidden path components, common key and credential names, database suffixes and selected configuration names. A directory containing `Local State`, `Preferences` or `Default/Preferences` protects the entire marked tree as a possible browser profile. Name checks cannot recognize all sensitive data. Keep source, evidence, credentials and deliverables outside scratch.

After finish, additions, replacements and changes are excluded even if they preserve old modification dates. Review the contents, reopen the task and finish again to make a fresh manifest. A task completed before manifests were introduced has no approval for any file.

Place an empty `.afterrun-keep` file in a task folder, supported log or cache directory to exclude that folder and its descendants from cleanup. A `.git` file or directory, `.hg` or `.svn` has the same effect. The inventory still counts the files. A marker added after preview cancels the affected moves. Files excluded at task finish need a new approval even if the marker is later removed.

### Reports outside the cleanup catalog

- [Docker and local models](RESOURCES.md) have read-only reports. They inspect the selected supported local Docker socket or known model locations. The model inventory may read Ollama manifests. It does not read model weights. Neither report creates candidates. Separate [image removal](DOCKER-RECOVERY.md) and [model moves](MODEL-TRASH.md) have their own checks and confirmations.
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

### 占用分析

重新扫描后，进入「空间概览 → 占用分析」。各目录分别按用途统计，目录分类优先于文件后缀。最大单项指某个目录中最占空间的一类数据，同一类别可出现在多个目录。30 天未改动指修改时间已知、距扫描时间至少 30 天的文件占用，无法判断最后使用时间。磁盘分配量为零的文件仍计入文件总数和任务清单，不进入整理候选。

「查看大文件」按需重新读取当前分类，在本机列出最多 20 个占用磁盘空间的单链接普通文件。已变化或不可访问的文件可能未列出。切出窗口隐藏文件名。原生进程在内存中保留最近一次明细，用于访达定位前复核文件身份。明细不会额外写入扫描历史或发给模型。从分析页进入某个目录的整理清单时，只筛选该目录已有的候选文件，其他位置先前的勾选仍保留在已选计数中。

### 持久分组保护

受保护分组仍计入占用，手动和自动整理都不会移动其中的文件。保护设置会在重启后保留，按 `protected_groups` 中的分组编号精确匹配。例如 npm 内容缓存 `dev-npm-cache` 和临时文件 `dev-npm-temp` 的路径有嵌套，但分组相互独立。如需一并保护，可在 `~/.npm/_cacache/` 放置 `.afterrun-keep`。

命令行先执行 `afterrun scan`，再用该次扫描和分组的实际编号执行 `afterrun protect --scan SCAN_ID --group GROUP_ID`。可通过 `afterrun status` 核对保护设置和最新清单。解除时在设置的“受保护的分组”中选择相应项目并保存。

保护名单变更保存后，已有扫描清单会被重新扫描的结果替换。旧扫描编号不能继续整理，移动时还会复核当前保护。解除保护不会取消保留期、类别开关、任务指纹、目录标记等其他限制，也不会自动恢复文件或更改任务确认。

### 独立的压缩规则

[智能归档](ARCHIVE.md#中文)不会扩大移入废纸篓的范围。它只匹配特定的 Antigravity 任务日志和步骤输出、Codex 插件目录缓存及已归档会话。试压、压缩、还原每次均需另行确认，定期计划和任务结束都不会触发这些操作。

试压在本机读取正文并测量临时副本。正式压缩可原位替换校验过的文件。文件分配量减少与整盘可用量变化可能不同。还原要重新核验原路径、文件身份、内容、保护和空闲状态。压缩登记库仅留身份与内容摘要，不存原始路径。若操作中断，请保留暂存副本。

### 手动与定期整理

- **默认手动扫描。** 启用定期扫描后，自动移动仍须单独开启，且仅处理符合规则的旧诊断日志和已明确结束的专属任务临时文件。临时文件的修改时间和任务结束时间均须超过保留期。扫描出现警告会阻止本次自动移动。已移动并恢复的同一文件不会再次自动移走。
- **开发与浏览器缓存仅可手动整理。** `dev_cache` 和 `browser_cache` 默认允许预览，关闭后仍统计占用。仅精确匹配的 npm、Cargo、Go、pip、Xcode、Chromium 和 Playwright MCP 缓存可进入候选，修改和访问时间都须超过保留期。请先退出相关工具，核对[具体路径和文件格式](CACHES.md)，再选择并确认。后续可能需要重新下载或编译。浏览器安装包、账号配置、Cookie 和本地构建的 wheel 不会入选。
- 每次最多预览 5,000 项，日志与任务优先，其余名额分配给手动缓存。仅缓存预览达到上限不影响定期整理。正式移动前再次核对文件身份、保护标记和占用。

在设置中点击“试算影响”，按当前草稿在本机重新检查。命令行可执行 `afterrun schedule-preview --days 30 --cadence weekly`，在已保存的规则上临时改用 30 天保留期和每周一次的频率。试算不保存偏好、不替换当前清单、不写扫描记录、不推进计划、不移动文件，也不调用模型。请勿用 `afterrun run-due` 代替试算，该命令可能实际执行到期计划。

试算显示当前符合条件的日志和任务文件，另列手动缓存容量。受保护分组数包含本次未发现目录的保护项。跳过数按历史移动记录核对，也可能包含中断后尚未确认的文件。即使自动整理关闭、仅手动扫描或存在扫描警告，符合条件的数量仍可能大于零，此时不会自动移动。到期时会重新扫描和核对占用，预计时间和容量都不保证实际移动或释放空间。

### 恢复与升级

整理记录中的文件清单支持按名称、路径或原批次序号（如 `#3`）查找。筛选不会重排序号。单项恢复只尝试该文件，之后仍可恢复整批。整批操作包括搜索结果以外的可恢复文件，跳过已经恢复的项目。命令行示例和冲突处理见[安全与恢复](../SECURITY.md#恢复与问题报告)。

0.3.0 至 0.10.0 可以读取 0.2.0 的 schema 2 数据，分组保护名单初始为空。首次成功写入偏好（包括添加保护）时，`state.sqlite3` 升级到 schema 3。单独扫描或试算不会升级 schema 2。旧版程序拒绝打开 schema 3，请同步更新桌面应用与命令行。新建数据直接采用 schema 3。更早的 schema 1 在首次打开时升级，清除过期扫描清单，保留偏好与历史。

### 任务确认与保护

临时区跳过隐藏路径、常见密钥、数据库和部分配置名。发现 `Local State`、`Preferences` 或 `Default/Preferences` 时，整个标记目录按浏览器配置保护。文件名无法识别所有敏感内容，请将代码、凭据、交付物和留档证据保存在临时区之外。

结束任务时，收工将当时符合条件的文件路径、卷、inode、大小、权限、修改和状态变更时间等元数据合成指纹。指纹清单与结束时间一并保存，不读取文件内容。无法遍历完整目录或清单超过 10 万项时任务仍为进行中。后续新增、替换、改过的文件即使沿用旧修改时间也不会入选。需重新核对、撤回标记并再次结束才会生成新清单。

在登记的任务目录、受支持的日志或缓存目录及其子目录中放置空文件 `.afterrun-keep`，可以保护所在目录及其下全部文件。`.git` 文件或目录、`.hg` 和 `.svn` 同样有效。受保护的文件仍计入占用。预览后添加标记也会阻止移动。结束时被排除的文件即使移除标记也需要重新确认。

### 独立报告与智能分析

[Docker 和本地模型](RESOURCES.md)的盘点结果只读。Docker 仅连接已核验的本机套接字，模型清单可能读取 Ollama 的小型清单文件，不读取权重正文。[磁盘分析](ANALYZER.md)按所选目录查找大文件，重复比对需要另行同意读取文件内容。以上报告都不会生成整理候选或进入模型请求。[镜像回收](DOCKER-RECOVERY.md)和[模型回收](MODEL-TRASH.md)各自有独立预检与确认流程。

[智能分析](AI-ADVICE.md)先在本机预览汇总。用户确认后才会发给指定服务，桌面端可选外部 HTTPS 服务。本机服务也可能自行转发。模型无权执行操作，定期整理不会调用模型。详见[安全和恢复说明](../SECURITY.md)。

### 贡献规则

提交规则时请保留历史编号，注明目录用途、适配的工具版本及来源。变更整理权限须说明精确文件模式、风险、恢复方案，并在隔离环境核查链接、活跃文件及过期预览。
