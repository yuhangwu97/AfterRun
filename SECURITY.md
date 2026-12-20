# Security and recovery / 安全与恢复

[English](#english) · [中文](#中文)

## English

AfterRun runs with the current user's permissions. It never needs root or a privileged helper. Do not grant broader access just to make a warning disappear. A skipped file or a partial inventory is preferable to acting on an unknown path.

### Local access and cleanup

- [Disk changes](docs/DISK-GROWTH.md) is a separate, manual startup disk inventory. It saves directory labels, file identities, selected paths and process samples in a private, unencrypted `growth.json` on this Mac. Use **Clear records** to forget them. Treat CLI output as private. No disk report goes to model review or grants cleanup rights.
- [Session review](docs/SESSION-LIFECYCLE.md) uses metadata and stores opaque labels locally. [Project costs](docs/PROJECT-COSTS.md) stores imported aggregates separately. Only an explicitly approved session estimate reads local primary logs for usage fields. The estimate is kept in memory. Paths, chat text and estimates are never sent to a model by these views.

Usage profile counts the last update of supported primary session files per local date and hour over 30 calendar days. The latest scan stores these counts on this Mac. This can reveal activity patterns. The profile does not extract session text, save session identities or send the counts to a model.

- The desktop ships bundled local assets. The webview has event and window-drag permissions. It has no generic filesystem, shell or remote-content plugin. The backend accepts scan and item identifiers for moves, validates each stored candidate against the current built-in roots, then checks ownership, links, file identity, modification time and observable usage.
- A directory name, YAML entry, file age or amount of storage used never grants cleanup authority by itself. The [compiled rules](docs/RULES.md) restrict supported logs to exact paths. Finishing a registered task saves a manifest of file identities. Later additions and changed files require a new approval. Browser profile markers protect entire task subtrees.
- [Developer and browser caches](docs/CACHES.md) are **manual only**. The two preview switches are enabled by default and can be turned off independently. Selecting a schedule never authorizes moving these files. Automatic moves require a separate opt-in and apply only to qualifying logs and finished task files. A `.afterrun-keep` marker protects its directory and descendants.
- System usage checks are limited to processes the OS permits AfterRun to observe. A file can change after a check. Keep live work and important data outside scratch folders. Age and name filtering cannot identify all valuable files.
- The cleanup inventory reads directory entries and metadata. The process view uses executable identity and parentage without collecting command-line arguments. Labels are estimates. A termination request needs a current ticket and a matching audit identity. It sends SIGTERM to one eligible helper. If the system cannot prove identity, no signal is sent.
- The optional [MCP integration](docs/AGENT-INTEGRATION.md) returns a task ID and local path to the connected client. That client may send them to its own provider. Only connect trusted clients. The server can mark a task as disposable only if the same connection created it. It exposes no move or restore command.
- The private SQLite files under `~/Library/Application Support/AfterRun` contain sensitive local information such as original paths, task names and cleanup history. They are not encrypted by AfterRun. Programs running as the same user can access that user's files. Keep account access and backups private.

### Protection, schedule previews and upgrades

- [Persistent protection](docs/RULES.md#persistent-group-protection) excludes one group ID from manual and scheduled moves. The group remains visible in usage totals. Related groups, including groups nested under the same path, remain independent. Changing protection replaces any existing inventory and invalidates its old scan ID. The mover rechecks the saved list. Protection never blocks restoration from Trash. Smart archive rechecks protections for both compression and expansion.
- Use **Preview impact** or `afterrun schedule-preview` to check today's potential automatic scope. The preview saves no preferences or scan record and never moves files. It cannot authorize a later move. A positive estimate can appear even when automatic cleanup is disabled or a warning would block it. Actual runs check again. The separate `run-due` command can move files.
- AfterRun 0.3.0 through 0.10.1 read 0.2.0 state with an empty protection list. The first successful preferences write, including a new protection, upgrades the state database from schema 2 to 3. Opening or previewing a schema 2 profile alone does not perform this upgrade. Update both the desktop app and CLI before saving. Older versions refuse schema 3. Do not lower the database version to bypass that check.

### Optional read-only reports

The following reports run on demand. None can create a cleanup candidate, authorize a move or enter a scheduled job. CLI output may contain local paths, image tags, model names or other identifying information.

| Feature | Access and limits |
| --- | --- |
| [Docker](docs/RESOURCES.md#docker) | Reads local context configuration and checks the selected Unix socket. The system curl client requests the engine version and disk usage for images, containers and build cache. Unsupported or conflicting endpoints are rejected. No remote fallback, volume request, registry lookup or prune. An unused image may still be a rollback requirement. |
| [Local models](docs/RESOURCES.md) | Reads file metadata, snapshot link text and small Ollama manifests for supported local stores. It does not follow snapshot links, read model weight contents, run inference or remove models. Shared or unmatched files may still be in use. |
| [Disk analyzer](docs/ANALYZER.md) | Limited to the selected Downloads, Movies or AfterRun scratch folder. Large-file mode reads metadata only. Duplicate mode requires explicit permission for each run, or `--duplicates` on the CLI. It reads matching files locally to compare hashes and bytes. Matches cover the main data fork and can differ in other metadata. Results and hashes are not written to scan history. |

### Manual operations and coding data

- [Smart archive](docs/ARCHIVE.md) reads file contents locally only after you confirm a trial, compression or expansion. This can include private text in old logs, step output and archived conversations. A trial leaves originals unchanged. Compression and expansion swap in verified copies at the original path. File identity and creation time can change. Back up important data independently.
- Expansion requires the original path, recorded compressed file identity, matching content and a fresh idle check. Keep `archives.sqlite3` for identity and content digests. This ledger omits raw paths. If an operation stops, preserve any `archive-stage` copies privately. They may contain originals. The Trash journal cannot undo compression.
- The AI daily report reads local aggregates and task events. Saving a checkup requires confirmation to inspect document metadata and parse MCP settings. Only counts, coverage and time enter `checkup_counts` in `costs.sqlite3`. Opening the report trims these rows to 90 days. Clear these counts from the report independently of costs. Plain text can still reveal activity and spending.
- The menu bar exposes aggregate storage and task counts. Opt-in desktop notifications can appear on the lock screen. They omit file names, task names, custom tool labels and model data.
- [Image removal](docs/DOCKER-RECOVERY.md) is a separate, permanent, desktop-only action. Pause builds and tag changes and confirm external rollback needs. [Model moves](docs/MODEL-TRASH.md) require a separate header check and revalidation of an individual local file. Neither action runs on a schedule.
- [Agent checkup](docs/CODING-INSIGHTS.md) parses local MCP configuration and lists memory, instruction and skill files on demand. A confirmed preview reads one file. Extract & compare reads up to 32 selected files with the same 16 KiB limit per file. CLI output may persist in terminal logs. Masking can miss private details. Only display this page on a private screen. Neither the text nor the configuration report enters model prompts or the stored inventory.
- [Model costs](docs/COSTS.md) stores usage counts, service type, a model identifier, prices and imported daily totals locally. The two ledgers have separate removal controls. Never enter secrets as identifiers.
- [Background scheduling](docs/SCHEDULING.md) requires explicit opt-in. Disable it before moving or uninstalling the app. Stop existing runs before changing a retention or cleanup policy.

### Optional model requests

**AI insights can send data off the Mac.** Inventory, ordinary reports, the local summary and scheduled cleanup do not call a model. Before sending, review the [message preview](docs/AI-ADVICE.md), service address, model ID, fees and provider retention terms. Aggregated usage can reveal which tools you use and how much storage they occupy.

- Agent checkup runs locally by default. **Prioritize with AI** and `afterrun advice --focus checkup` offer a separate preview. After confirmation, the message includes only a fixed prompt, counts of document types and MCP findings, and a coverage flag. These numbers can reveal setup details. No file names, excerpts, MCP names, endpoints, commands or credentials enter the message. Only up to three observed categories from the reply are used. AfterRun generates the review guidance locally.
- Cleanup recommendations send a fixed request, the names of tools with eligible files and their eligible byte counts. AfterRun uses at most three matching tool names from the reply and supplies sizes and guidance locally.
- Archive ranking sends fixed instructions, fixed category labels and total bytes from the scan. Seven-day review also includes aggregate unchanged bytes, screened allocation and batch counts. Task IDs stay local. AfterRun accepts only a complete ordering of the previewed categories. No file names, contents, digests or trial measurements enter that prompt. The model cannot select files, compress or expand them.
- Growth reports include only comparable tools with positive growth, their sizes, change and elapsed hours. Schedule requests include disk capacity and free space, candidate totals, retention, alert settings and scan coverage. Both include fixed instructions. No analysis message includes file and task names, paths, file contents, chat histories, process arguments, Docker reports, model inventories or duplicate comparisons.
- Desktop requests require confirmation for each send. The application checks that the preview matches the current report, focus, destination and model and is no more than ten minutes old. The native client sends the model ID and message to the selected endpoint, disables redirects and does not automatically retry. A timed-out request can still be processed or billed.
- The desktop accepts a loopback service or a supported HTTPS endpoint, including a custom provider. The selected HTTPS service receives the key entered for that request in the authorization header. Use a key intended for that exact provider. For each request attempt, [Model costs](docs/COSTS.md) records the time, provider category, model identifier and available usage counters locally. AfterRun does not save prompts, keys or model answers to disk. The latest answer can remain in the app's memory until cleared or quit.
- The CLI defaults to loopback. It also accepts the official OpenAI and DeepSeek services with an explicit selection and a key piped into `--key-stdin`. Keys are refused on interactive terminals and loopback. A plain `afterrun advice` requests a local preview. To contact a model, the user must supply a model and explicitly confirm the preview stamp. No key is sent over loopback. A local service may forward the request elsewhere or retain logs. Verify its configuration before sending.
- Treat model responses as untrusted text. They cannot invoke commands, select files, alter schedules or stop processes. Check suggestions against local evidence before acting.

### Recovery

Stop automatic moves before investigating a problem. Do not empty Trash, delete the journal, or remove the original parent directory. In **History → Files**, note the batch, exact item and any error. A batch can include moved, skipped and interrupted items.

Choose the **Restore** button on a file row to recover only that item. Search and filters preserve the original one-based batch numbers. With the CLI, replace `BATCH_ID` with the actual ID. Check the original list and path before restoring, for example, the third entry.

```sh
afterrun history --batch BATCH_ID
afterrun restore BATCH_ID --item 3
afterrun history --batch BATCH_ID
```

An invalid, already restored, skipped or unavailable selection never falls back to the entire batch. Other entries remain untouched. **Restore batch** or `afterrun restore BATCH_ID` attempts the remaining files, including those hidden by a search. Check the per-file states and errors afterward. The receipt totals cover the entire batch.

Restore uses exclusive, same-volume moves. If another file now exists at the destination, first preserve it elsewhere. Recreate any missing original directory only after confirming its correct path and ownership. Use AfterRun's Restore action to retry. If macOS denies access, use the recorded Trash name to locate the exact item in Finder. Because recovery operations use private staging names, Finder's Put Back action may point at the staging directory. Prefer the in-app action. Emptying Trash or modifying an item may make recovery impossible.

If a crash occurs during a move, the application can recognize matching items still in its private staging directory or Trash. Open History and recover the batch before attempting a new cleanup.

### Reporting

Please use a private security report on GitHub when available. Otherwise ask the maintainer for a private contact channel without publishing exploit details. Share only a minimal description and version information. Do not attach real histories, passwords, raw process listings, database files, model requests, provider replies or credentials.

## 中文

### 本机权限与整理范围

- [磁盘增长归因](docs/DISK-GROWTH.md)单独手动运行，目录名、文件身份、部分路径和进程样本保存在本机私有目录下的 `growth.json` 中，未额外加密。可在页面清除。命令行输出也可能包含隐私。报告不发送给模型，不产生整理授权。
- [会话管理](docs/SESSION-LIFECYCLE.md)仅核对元数据，按本机编号保存标签。[项目成本](docs/PROJECT-COSTS.md)另存导入的汇总。只有另行确认单次估算后才会读取本机主会话日志中的用量字段，估算结果只在内存保留。上述功能不会把路径、聊天正文或估算结果发送给模型。

使用画像按本地日期和小时汇总近 30 个自然日内已识别的主会话文件最后修改次数。最近一次扫描会在本机保留分时计数，可能反映使用习惯。画像不读取会话正文，不保存会话标识，也不把分时计数发送给模型。

收工使用当前用户权限，无需管理员权限或特权助手。遇到访问拒绝时可保留跳过状态，无需为消除警告扩大授权。应用会在 `~/Library/Application Support/AfterRun` 保存任务名、原始路径、扫描和整理记录等信息。应用自身不加密这些数据库，请保护账号和备份。

[整理规则](docs/RULES.md)只接受已登记的对象。定期扫描和自动移动需要分别启用，自动移动仅适用于合规的旧诊断日志和已确认结束、文件身份仍与清单一致的任务文件。[开发和浏览器缓存](docs/CACHES.md)默认可预览，移动前必须手动选择并确认。放置 `.afterrun-keep` 可保护所在目录及其子目录。文件名、时间和占用检查有局限，重要资料请放在任务临时区之外。

进程页通过可执行文件和父子关系推断归属，不收集命令行参数。只有身份复核成功且符合条件的单个辅助进程才可收到退出请求。

可选的 [MCP 接口](docs/AGENT-INTEGRATION.md)会把任务编号和本机路径返回给客户端。客户端可能自行转发，请仅连接可信客户端。MCP 只能标记当前连接创建的任务，不提供移动或恢复命令。

### 分组保护、试算与升级

- [持久分组保护](docs/RULES.md#持久分组保护)按分组编号排除手动与自动移动，继续统计占用。路径嵌套的不同分组各自生效。保护变更保存后，已有清单会被替换，旧扫描编号作废。执行时再次检查保护名单。历史恢复仍可使用。
- “试算影响”或 `afterrun schedule-preview` 仅估算当前符合条件的范围，不保存偏好、不写扫描记录、不移动文件，也不授权未来操作。关闭自动整理或出现扫描警告时仍可能看到非零估算。实际执行前会重新检查。另一个命令 `afterrun run-due` 可能移动文件。
- 0.3.0 至 0.10.1 读取 0.2.0 数据时，分组保护名单默认为空。首次成功写入偏好（包括添加保护）会将状态库从 schema 2 升级到 schema 3。仅打开或试算不会触发这次升级。请先同步更新桌面应用与命令行。旧版程序拒绝打开 schema 3，切勿手动降低数据库版本绕过检查。

### 按需操作与模型外发

- [智能归档](docs/ARCHIVE.md#中文)的试压、压缩和还原需要分别确认。确认后会在本机读取文件正文，可能包含日志、步骤输出和已归档会话中的隐私。试压保留原件。压缩和还原在原路径交换校验过的副本，文件标识和创建时间可能变化。重要数据请另行备份。
- 还原需要原路径、压缩后登记的文件身份、相同内容，并重新核对保护规则和空闲状态。`archives.sqlite3` 保存身份、内容摘要及操作记录，不留原始路径。操作中断时请保留 `archive-stage` 内的副本，可能含原件。废纸篓恢复功能无法撤销压缩。
- AI 开发日报读取本机汇总和任务事件。确认「记录体检」后才会检查文档元数据、解析 MCP 配置，仅把时间、计数与覆盖状态写入 `costs.sqlite3` 中的 `checkup_counts`。打开日报时保留近 90 天的计数，可在日报内单独清空。文字版仍可能反映活动与开销。
- 菜单栏会显示占用和任务数量。手动开启的系统通知可能显示在锁屏上，通知不含文件名、任务名、自定义工具名或模型信息。
- [Docker 单镜像删除](docs/DOCKER-RECOVERY.md)需另行确认，无法撤销。请先暂停构建和标签变更，确认无回滚需要。[本地模型回收](docs/MODEL-TRASH.md)单独核对所选文件的头部和占用。两者均不参与定期计划。
- [助手体检](docs/CODING-INSIGHTS.md)解析本机 MCP 配置，可确认读取单份记忆、规则或技能文件，也可选择最多 32 份批量比对，每份最多读取开头 16 KiB。遮挡可能遗漏敏感内容。终端日志可能保留命令行输出。正文和配置报告不进入模型请求和持久化清单。
- [模型成本](docs/COSTS.md)单独保留本机用量、服务类别、模型标识、单价和已导入日报。请勿将敏感信息填作标识。两类记录可分别清除。[后台计划](docs/SCHEDULING.md)须主动启用，移动或卸载应用前请先停用。

- [Docker 和模型库](docs/RESOURCES.md)仅按需读取。Docker 核验本机上下文和套接字后，查询引擎版本及镜像、容器与构建缓存占用，不请求卷、不清理资源。模型库会查看文件属性、链接文本和小型 Ollama 清单，不读权重正文。无引用、未匹配或共享状态不能单独作为删除依据。
- [磁盘分析](docs/ANALYZER.md)仅限所选的下载、影片或任务临时目录。大文件模式只读属性。重复比对每次都要授权读取内容，命令行通过 `--duplicates` 明确同意。比对在本机执行，主数据相同的文件仍可能具有不同的扩展属性。这些报告都不会进入整理计划或模型消息。
- **[智能分析](docs/AI-ADVICE.md)可能将汇总数据发到外部。** 普通扫描、本机概览和定期整理不调用模型。每次发送前请核对消息、服务地址、模型、费用及数据保留政策。预览有效期十分钟。
- 助手体检默认在本机完成。「用 AI 排优先级」或 `afterrun advice --focus checkup` 提供独立预览。确认后，消息仅含固定提示、文档和 MCP 统计数字及完整性标记。这些数字仍可能反映配置情况。消息中不含文件名、摘录、服务名、地址、命令或凭据。模型最多排列三类已有线索，具体提示由本机生成。
- 归档建议仅发送固定指令、固定分类名及扫描得到的分类总字节数。7 天诊断还含未修改量、本批候选占用和数量。任务编号仅留在本机。只接收预览类别的完整排序，不发送文件名、内容、摘要或试压结果。模型无权选择文件、压缩或还原。
- 整理建议仅发送固定指令、候选工具名和本批可核对的字节数。应用从回复中提取至多三个候选工具名，容量和提示由本机提供。增长分析只发送可比且占用增长的工具名、容量对比和间隔。计划分析只发送磁盘容量和可用量、候选总量、保留期、低空间提醒和扫描完整性。两者均含固定分析指令。以上消息都不附带文件路径、文件内容、任务名称、聊天记录或独立分析报告。
- 桌面端可选择本机回环服务或外部 HTTPS 服务。HTTPS 服务会收到本次鉴权密钥，请务必核对接收方。命令行默认使用回环地址，另支持显式指定 OpenAI 或 DeepSeek 官方服务，须通过管道传入一次密钥并显式确认。回环请求不携带密钥，但本机服务仍可能转发或记录数据。每次请求尝试仅在本机记录时间、服务类别、模型标识和可用的用量数据。应用不将消息、密钥或回复写入磁盘。超时仍可能产生费用。回复仅供参考，模型无权执行命令、移动文件、修改计划或停止进程。

### 恢复与问题报告

出现异常时先关闭自动移动，保留废纸篓、原目录和整理记录。打开文件清单，核对批次、原始路径和错误。单击文件行的“恢复”只处理该项。序号从 1 开始，筛选和搜索不会改变原批次序号。

命令行先用 `afterrun history --batch BATCH_ID` 查看原始清单，将 `BATCH_ID` 换成真实批次编号。例如确认第 3 项后，执行 `afterrun restore BATCH_ID --item 3`，再查看清单。无效、已恢复、已跳过或不可用的序号都不会触发整批恢复。其他文件保持原状。之后仍可用“恢复整批”或 `afterrun restore BATCH_ID` 恢复剩余文件，包括被搜索隐藏的项目。回执为批次累计值，请同时核对各项状态和错误。

若原位置已有同名文件，先另行保留它。原目录缺失时，确认路径和归属后再重建并重试。访达的“放回原处”可能指向暂存目录。优先使用应用内恢复。清空废纸篓或修改文件可能导致无法恢复。

如仓库支持私密安全报告，请优先使用该渠道。否则请先向维护者索取私密联系渠道。公开内容仅保留最少的版本与现象说明，勿上传个人路径、数据库、进程明细、模型请求与回复、账号或密钥。
