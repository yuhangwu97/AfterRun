# AfterRun 0.5.1 · Architecture review / 架构复核

**What does a finished coding task leave behind?** The storage report measures what grew, Agent checkup flags configuration that needs attention, and a task manifest records which temporary files belong to a run. A forecast, a model response or an unreferenced resource cannot authorize cleanup.

**一次编程任务结束后，留下了什么？** 空间概览解释增长，助手体检找出配置线索，归档清单记录临时文件归属。空间预测、模型建议和“暂无引用”都不会授予清理权限。

## Data flow / 数据流

| Entry point | Reads and decisions | Result |
| --- | --- | --- |
| [Desktop](../src-tauri/src/main.rs), [CLI](../crates/cli/src/main.rs), [schedule](SCHEDULING.md) | The Rust [engine](../crates/core/src/engine.rs) coordinates access to the profile. The [scanner](../crates/core/src/scan.rs) distinguishes measurement, manual review and automatic eligibility. | A warning-free reading can contribute to a [forecast](FORECAST.md). A partial scan can be reviewed but blocks scheduled moves. |
| [Agent checkup](CODING-INSIGHTS.md) | Inspect recognized documents and declarations on demand. Confirm a limited document read separately. Check local flags, shared names and comparable targets without starting MCP servers. | Follow a finding to the matching entries. A matching line cannot establish a semantic conflict. A configured server need not be running. |
| [AI insights](AI-ADVICE.md) | [Native code](../crates/core/src/advice.rs) constructs an aggregate, binds the preview to the destination and model, and regenerates it on confirmation. Checkup needs no storage scan. | In checkup and cleanup, the model selects at most three observed categories or tools. Local code supplies counts and instructions. Growth and schedule answers are unverified text with no action permissions. |
| [Task folders](AGENT-INTEGRATION.md) | A foreground wrapper or an explicit finish creates a [manifest](ARCHIVES.md). Only a disposable task with a qualifying outcome can contribute eligible files. | File identities and policy are checked again before moving. New or changed files stay protected. |
| [Recovery](../crates/core/src/cleanup.rs) | Journal individual moves. Compare the original file identity with staging, Trash and the authorized destination when reconciling an interrupted restore. | A committed receipt remains visible if the next refresh fails. Trash still consumes space. No overwrite on restore. |
| [Resources](RESOURCES.md) | Separate, manual preflight and confirmation for a qualifying single GGUF file or dangling local Docker image. | Model recovery uses Trash. Docker deletion is permanent. There is no scheduled Docker prune or model removal. |

## 发布前处理了什么

- **清理范围**　从用户主目录到候选文件逐级检查 `.afterrun-keep`。扫描后新加的标记也会在移动前复核。普通日志、缓存和已登记任务共用这项保护。占用统计仍能看见受保护文件。
- **建议时效**　桌面端核对当前扫描与实际预览的来源。确认时重新盘点，内容、服务、模型或有效期不符就拒绝发送。助手体检只分享统计和预设提示。模型给出的数字、解释和命令不能替换本机体检证据。
- **恢复一致性**　中断后仅在原文件身份与授权路径都匹配、暂存和废纸篓中均无匹配时，读取界面才将恢复中记录计为已恢复。该判断不改写历史。普通整理、恢复和模型回收共用刷新失败时的回执处理。
- **隐私**　用户目录下的 `Library/Application Support/AfterRun` 保存扫描与计划、任务、成本、恢复日志和任务文件。SQLite 文件未由应用额外加密。体检原文、模型密钥和模型回答不进入这些数据库。终端输出和第三方模型服务另有各自的数据保留策略。

## Limits and release decisions / 发布取舍

1. **Coverage.** [33 storage presets](HARNESSES.md) and [14 MCP readers](MCP-INVENTORY.md) have separate scopes. Unlisted tools can use a read-only directory, the wrapper or an explicit integration. 新工具先接只读统计。开放清理要单独确认文件归属、使用状态、保留期和恢复方式。
2. **Evidence.** The desktop computes overview counts for interactive filtering. The native preview recomputes counts independently. Keep the [six diagnostic codes](MCP-INVENTORY.md) aligned when extending either side. 后续扩充体检类型时，优先将汇总口径集中到 Rust，界面保留筛选交互。当前通用日报需要用户主动导入，不能据此推算未覆盖工具的总账单。
3. **Distribution.** The preview targets source builds. [Local verification](VERIFICATION.md) covers Apple Silicon. 发布通用下载版前仍需 Developer ID 签名、Apple 公证，以及在干净设备上复核首次启动和升级。使用单独的应用标识、样本主目录和进程验证桌面界面。仅改变 HOME 无法隔离同一应用的单实例转发。
