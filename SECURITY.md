# Security and recovery / 安全与恢复

[English](#english) · [中文](#中文)

## English

AfterRun runs with the current user's permissions. It never needs root or a privileged helper. Do not grant broader access just to make a warning disappear. A skipped file or a partial inventory is preferable to acting on an unknown path.

### Local access and cleanup

- The desktop ships bundled local assets. The webview has event and window-drag permissions. It has no generic filesystem, shell or remote-content plugin. The backend accepts scan and item identifiers for moves, validates each stored candidate against the current built-in roots, then checks ownership, links, file identity, modification time and observable usage.
- A directory name, YAML entry, file age or amount of storage used never grants cleanup authority by itself. The [compiled rules](docs/RULES.md) restrict supported logs to exact paths. Finishing a registered task saves a manifest of file identities. Later additions and changed files require a new approval. Browser profile markers protect entire task subtrees.
- [Developer and browser caches](docs/CACHES.md) are **manual only**. The two preview switches are enabled by default and can be turned off independently. Selecting a schedule never authorizes moving these files. Automatic moves require a separate opt-in and apply only to qualifying logs and finished task files. A `.afterrun-keep` marker protects its directory and descendants.
- System usage checks are limited to processes the OS permits AfterRun to observe. A file can change after a check. Keep live work and important data outside scratch folders. Age and name filtering cannot identify all valuable files.
- The cleanup inventory reads directory entries and metadata. The process view uses executable identity and parentage without collecting command-line arguments. Labels are estimates. A termination request needs a current ticket and a matching audit identity. It sends SIGTERM to one eligible helper. If the system cannot prove identity, no signal is sent.
- The optional [MCP integration](docs/AGENT-INTEGRATION.md) returns a task ID and local path to the connected client. That client may send them to its own provider. Only connect trusted clients. The server can mark a task as disposable only if the same connection created it. It exposes no move or restore command.
- The private SQLite files under `~/Library/Application Support/AfterRun` contain sensitive local information such as original paths, task names and cleanup history. They are not encrypted by AfterRun. Programs running as the same user can access that user's files. Keep account access and backups private.

### Optional read-only reports

The following reports run on demand. None can create a cleanup candidate, authorize a move or enter a scheduled job. CLI output may contain local paths, image tags, model names or other identifying information.

| Feature | Access and limits |
| --- | --- |
| [Docker](docs/RESOURCES.md#docker) | Reads local context configuration and checks the selected Unix socket. The system curl client requests the engine version and disk usage for images, containers and build cache. Unsupported or conflicting endpoints are rejected. No remote fallback, volume request, registry lookup or prune. An unused image may still be a rollback requirement. |
| [Local models](docs/RESOURCES.md) | Reads file metadata, snapshot link text and small Ollama manifests for supported local stores. It does not follow snapshot links, read model weight contents, run inference or remove models. Shared or unmatched files may still be in use. |
| [Disk analyzer](docs/ANALYZER.md) | Limited to the selected Downloads, Movies or AfterRun scratch folder. Large-file mode reads metadata only. Duplicate mode requires explicit permission for each run, or `--duplicates` on the CLI. It reads matching files locally to compare hashes and bytes. Matches cover the main data fork and can differ in other metadata. Results and hashes are not written to scan history. |

### Optional model requests

**AI insights can send data off the Mac.** Inventory, ordinary reports, the local summary and scheduled cleanup do not call a model. Before sending, review the [message preview](docs/AI-ADVICE.md), service address, model ID, fees and provider retention terms. Aggregated usage can reveal which tools you use and how much storage they occupy.

- Cleanup recommendations send a fixed request, the names of tools with eligible files and their eligible byte counts. AfterRun uses at most three matching tool names from the reply and supplies sizes and guidance locally.
- Growth reports include only comparable tools with positive growth, their sizes, change and elapsed hours. Schedule requests include disk capacity and free space, candidate totals, retention, alert settings and scan coverage. Both include fixed instructions. No analysis message includes file and task names, paths, file contents, chat histories, process arguments, Docker reports, model inventories or duplicate comparisons.
- Desktop requests require confirmation for each send. The application checks that the preview matches the current report, focus, destination and model and is no more than ten minutes old. The native client sends the model ID and message to the selected endpoint, disables redirects and does not automatically retry. A timed-out request can still be processed or billed.
- The desktop accepts a loopback service or a supported HTTPS endpoint, including a custom provider. The selected HTTPS service receives the key entered for that request in the authorization header. Use a key intended for that exact provider. AfterRun does not save keys or model answers to disk. The latest answer can remain in the app's memory until cleared or quit.
- The CLI defaults to loopback. It also accepts the official OpenAI and DeepSeek services with an explicit selection and a key piped into `--key-stdin`. Keys are refused on interactive terminals and loopback. A plain `afterrun advice` requests a local preview. To contact a model, the user must supply a model and explicitly confirm the preview stamp. No key is sent over loopback. A local service may forward the request elsewhere or retain logs. Verify its configuration before sending.
- Treat model responses as untrusted text. They cannot invoke commands, select files, alter schedules or stop processes. Check suggestions against local evidence before acting.

### Recovery

Stop automatic moves before investigating a problem. Do not empty Trash, delete the journal, or remove the original parent directory. In **History → Files**, note the batch, exact item and any error. A batch can include moved, skipped and interrupted items.

Restore uses exclusive, same-volume moves. If another file now exists at the destination, first preserve it elsewhere. Recreate any missing original directory only after confirming its correct path and ownership. Use AfterRun's Restore action to retry. If macOS denies access, use the recorded Trash name to locate the exact item in Finder. Because recovery operations use private staging names, Finder's Put Back action may point at the staging directory. Prefer the in-app action. Emptying Trash or modifying an item may make recovery impossible.

If a crash occurs during a move, the application can recognize matching items still in its private staging directory or Trash. Open History and recover the batch before attempting a new cleanup.

### Reporting

Please use a private security report on GitHub when available. Otherwise ask the maintainer for a private contact channel without publishing exploit details. Share only a minimal description and version information. Do not attach real histories, passwords, raw process listings, database files, model requests, provider replies or credentials.

## 中文

### 本机权限与整理范围

收工使用当前用户权限，无需管理员权限或特权助手。遇到访问拒绝时可保留跳过状态，无需为消除警告扩大授权。应用会在 `~/Library/Application Support/AfterRun` 保存任务名、原始路径、扫描和整理记录等信息。应用自身不加密这些数据库，请保护账号和备份。

[整理规则](docs/RULES.md)只接受已登记的对象。定期扫描和自动移动需要分别启用，自动移动仅适用于合规的旧诊断日志和已确认结束、文件身份仍与清单一致的任务文件。[开发和浏览器缓存](docs/CACHES.md)默认可预览，移动前必须手动选择并确认。放置 `.afterrun-keep` 可保护所在目录及其子目录。文件名、时间和占用检查有局限，重要资料请放在任务临时区之外。

进程页通过可执行文件和父子关系推断归属，不收集命令行参数。只有身份复核成功且符合条件的单个辅助进程才可收到退出请求。

可选的 [MCP 接口](docs/AGENT-INTEGRATION.md)会把任务编号和本机路径返回给客户端。客户端可能自行转发，请仅连接可信客户端。MCP 只能标记当前连接创建的任务，不提供移动或恢复命令。

### 只读报告与模型外发

- [Docker 和模型库](docs/RESOURCES.md)仅按需读取。Docker 核验本机上下文和套接字后，查询引擎版本及镜像、容器与构建缓存占用，不请求卷、不清理资源。模型库会查看文件属性、链接文本和小型 Ollama 清单，不读权重正文。无引用、未匹配或共享状态不能单独作为删除依据。
- [磁盘分析](docs/ANALYZER.md)仅限所选的下载、影片或任务临时目录。大文件模式只读属性。重复比对每次都要授权读取内容，命令行通过 `--duplicates` 明确同意。比对在本机执行，主数据相同的文件仍可能具有不同的扩展属性。这些报告都不会进入整理计划或模型消息。
- **[智能分析](docs/AI-ADVICE.md)可能将汇总数据发到外部。** 普通扫描、本机概览和定期整理不调用模型。每次发送前请核对消息、服务地址、模型、费用及数据保留政策。预览有效期十分钟。
- 整理建议仅发送固定指令、候选工具名和本批可核对的字节数。应用从回复中提取至多三个候选工具名，容量和提示由本机提供。增长分析只发送可比且占用增长的工具名、容量对比和间隔。计划分析只发送磁盘容量和可用量、候选总量、保留期、低空间提醒和扫描完整性。两者均含固定分析指令。以上消息都不附带文件路径、文件内容、任务名称、聊天记录或独立分析报告。
- 桌面端可选择本机回环服务或外部 HTTPS 服务。HTTPS 服务会收到本次鉴权密钥，请务必核对接收方。命令行默认使用回环地址，另支持显式指定 OpenAI 或 DeepSeek 官方服务，须通过管道传入一次密钥并显式确认。回环请求不携带密钥，但本机服务仍可能转发或记录数据。应用不将密钥和回复写入磁盘。超时仍可能产生费用。回复仅供参考，模型无权执行命令、移动文件、修改计划或停止进程。

### 恢复与问题报告

出现异常时先关闭自动移动，保留废纸篓、原目录和整理记录。打开历史记录中的文件清单，核对批次、路径和错误。优先使用应用内恢复。若原位置已有同名文件，先另行保留它。原目录缺失时，确认路径和归属后再重建并重试。访达的“放回原处”可能指向暂存目录。清空废纸篓或修改文件可能导致无法恢复。

如仓库支持私密安全报告，请优先使用该渠道。否则请先向维护者索取私密联系渠道。公开内容仅保留最少的版本与现象说明，勿上传个人路径、数据库、进程明细、模型请求与回复、账号或密钥。
