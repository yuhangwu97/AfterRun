# AfterRun 0.10.1 · Architecture review / 架构复核

### Disk changes and project activity / 整盘变化与项目活动

- [Disk changes](DISK-GROWTH.md) has a private lock and one atomically replaced baseline. The descriptor walk reuses the scanner's no-follow helpers and the analyzer's thread-local cloud policy. It leaves the cleanup engine available. Process I/O counters and write-capable file handles are sampled separately from allocated blocks. No disk change data reaches the scheduler or advice API.
- [Project costs](PROJECT-COSTS.md) stores validated daily aggregates in a separate costs table. An explicit, bounded local session read produces transient counters. Neither dataset is added to the existing daily usage report. [Session review](SESSION-LIFECYCLE.md) joins primary session metadata to companion files, persisting only local review decisions. The profile comparison uses the most recent inventory's existing activity histogram.

整盘扫描单独加锁，成功后原子替换一份本机基线，不占用整理引擎。文件分配量、进程写入和可写句柄三类证据分开记录。项目成本的导入账本与单次估算相互独立。会话管理按元数据关联主记录与产物，标签不影响归档或清理资格。使用画像复用最近一次扫描的分时统计。

### Usage profile / 使用画像

The file inventory supplies modification times to `usage::record`. For recognized primary session files, the latest scan stores a maximum of 30 local dates with 24 hourly counts per source. Older scans omit this field. An empty map means a supported source was observed without a recent matching file. The desktop filters this snapshot, then reads the existing digest to show the latest saved checkup and the selected period's archive savings. No new scheduler, model request, or cleanup permission is involved.

画像只统计 Codex 的标准会话文件、Antigravity 的会话主库和 Claude Code 项目下的主会话文件。每个文件按最后修改时间计一次。最近一次扫描按本地日期和小时保存 30 个自然日的计数，不记录会话标识或正文。旧扫描需要刷新。工具筛选只改变日期和小时分布，归档回执与助手体检单独汇总。

**What does a finished coding task leave behind?** The storage report measures what grew, Agent checkup flags configuration that needs attention, and a task manifest records which temporary files belong to a run. A forecast, a model response or an unreferenced resource cannot authorize cleanup.

**一次编程任务结束后，留下了什么？** 空间概览解释增长，助手体检找出配置线索，归档清单记录临时文件归属。空间预测、模型建议和“暂无引用”都不会授予清理权限。

## Data flow / 数据流

| Entry point | Reads and decisions | Result |
| --- | --- | --- |
| [Desktop](../src-tauri/src/main.rs), [CLI](../crates/cli/src/main.rs), [schedule](SCHEDULING.md) | The Rust [engine](../crates/core/src/engine.rs) coordinates access to the profile. The [scanner](../crates/core/src/scan.rs) distinguishes measurement, manual review and automatic eligibility. | A warning-free reading can contribute to a [forecast](FORECAST.md). A partial scan can be reviewed but blocks scheduled moves. |
| [Agent checkup](CODING-INSIGHTS.md) | Inspect recognized documents and declarations on demand. Confirm a limited document read separately. Check local flags, shared names and comparable targets without starting MCP servers. | Follow a finding to the matching entries. A matching line cannot establish a semantic conflict. A configured server need not be running. |
| [AI insights](AI-ADVICE.md) | [Native code](../crates/core/src/advice.rs) constructs an aggregate, binds the preview to the destination and model, and regenerates it on confirmation. Checkup needs no storage scan. | Checkup and cleanup accept up to three observed findings or tools. Archive advice requires a permutation of the previewed categories. Counts and guidance come from local data. Growth and schedule answers are unverified text with no action permissions. |
| [Smart archive](ARCHIVE.md) | The [engine](../crates/core/src/archive.rs) rechecks a separate, short-lived category preview. Each trial, compression or expansion needs approval. Approved copies undergo content and [attribute checks](../crates/core/src/archive_metadata.rs). | Only compression and expansion exchange files. The ledger stores hashes for identity and contents. File allocation and changes to free space on the volume are measured separately. |
| [AI daily report](../src/DailyDigest.vue) | The [local report](../crates/core/src/digest.rs) groups task events and priced requests by local day. Imported daily totals remain separate. [Storage comparison](../src/digest.ts) uses groups present on both complete scans. | A user can save counts from an explicit document and MCP inventory. Incomplete categories suppress count changes. A plain-text summary omits paths and custom labels. No model call. |
| [Menu bar](../src-tauri/src/tray.rs) | The desktop observes saved scan and task records. Its minute tick checks for database changes. Navigation uses the existing window and confirmation guards. | Task completion and storage notifications require opt-in. Growth alerts compare consecutive complete days with the same group keys and require increases of both 1 GB and 25% or more. |
| [Task folders](AGENT-INTEGRATION.md) | A foreground wrapper or an explicit finish creates a [manifest](ARCHIVES.md). Only a disposable task with a qualifying outcome can contribute eligible files. | File identities and policy are checked again before moving. New or changed files stay protected. |
| [Recovery](../crates/core/src/cleanup.rs) | Journal individual moves. Compare the original file identity with staging, Trash and the authorized destination when reconciling an interrupted restore. | A committed receipt remains visible if the next refresh fails. Trash still consumes space. No overwrite on restore. |
| [Resources](RESOURCES.md) | Separate, manual preflight and confirmation for a qualifying single GGUF file or dangling local Docker image. | Model recovery uses Trash. Docker deletion is permanent. There is no scheduled Docker prune or model removal. |

## 发布前处理了什么

- **清理范围**　从用户主目录到候选文件逐级检查 `.afterrun-keep`。扫描后新加的标记也会在移动前复核。普通日志、缓存和已登记任务共用这项保护。占用统计仍能看见受保护文件。
- **独立压缩**　智能归档按固定路径筛选，试压只处理副本。压缩和还原分别确认，核验内容摘要、文件属性和占用状态后逐个交换。任务结束时的清单归档只登记元数据。AI 只根据固定类别、占用与候选数排序，不能批准操作。
- **本机日报**　按自然日汇总任务结束及重开事件、收工请求、工具用量，分别标注缺失值。扫描只比较两次完整记录共有的分组。体检计数由用户确认后写入，打开日报时保留近 90 天。某类体检不完整时不计算该类变化。
- **菜单栏**　根据已保存的扫描、任务状态和归档记录更新。命令行生成新扫描后，桌面端会同步读取结果。归档页已有勾选时保留选择并提示重新核对。连续两天完整扫描且分组一致时，增长同时达到 1 GB 和前一天的 25% 才显示增长提醒。桌面端通知需要用户启用并允许 macOS 通知。单独后台计划静默执行。
- **建议时效**　桌面端核对当前扫描与实际预览的来源。确认时重新盘点，内容、服务、模型或有效期不符就拒绝发送。助手体检只分享统计和预设提示。模型给出的数字、解释和命令不能替换本机体检证据。
- **恢复一致性**　中断后仅在原文件身份与授权路径都匹配、暂存和废纸篓中均无匹配时，读取界面才将恢复中记录计为已恢复。该判断不改写历史。普通整理、恢复和模型回收共用刷新失败时的回执处理。
- **隐私**　用户目录下的 `Library/Application Support/AfterRun` 保存扫描与计划、任务、成本、恢复日志和任务文件。SQLite 文件未由应用额外加密。体检原文、模型密钥和模型回答不进入这些数据库。终端输出和第三方模型服务另有各自的数据保留策略。

## Limits and release decisions / 发布取舍

1. **Coverage.** [33 storage presets](HARNESSES.md) and [14 MCP readers](MCP-INVENTORY.md) have separate scopes. Unlisted tools can use a read-only directory, the wrapper or an explicit integration. 新工具先接只读统计。开放清理要单独确认文件归属、使用状态、保留期和恢复方式。
2. **Evidence.** The desktop computes overview counts for interactive filtering. The native preview recomputes counts independently. Keep the [six diagnostic codes](MCP-INVENTORY.md) aligned when extending either side. 后续扩充体检类型时，优先将汇总口径集中到 Rust，界面保留筛选交互。外部工具用量日报需要用户主动导入，不能据此推算未覆盖工具的总账单。
3. **Distribution.** The preview targets source builds. [Local verification](VERIFICATION.md) covers Apple Silicon. 发布通用下载版前仍需 Developer ID 签名、Apple 公证，以及在干净设备上复核首次启动和升级。使用单独的应用标识、样本主目录和进程验证桌面界面。仅改变 HOME 无法隔离同一应用的单实例转发。
