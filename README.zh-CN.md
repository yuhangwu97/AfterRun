<p align="center">
  <img src="src-tauri/icons/128x128.png" width="80" alt="收工应用图标">
</p>

<h1 align="center">AfterRun · 收工</h1>
<p align="center"><strong>AI 写完了代码，Mac 上还留下了什么？</strong></p>
<p align="center">
  <a href="https://yuhangwu97.github.io/AfterRun/?lang=zh">产品导览</a> ·
  <a href="https://github.com/yuhangwu97/AfterRun/releases/download/v0.9.0/AfterRun-0.9.0-macOS-arm64.dmg">下载 DMG</a> ·
  <a href="#在-mac-上安装">在 Mac 上安装</a> ·
  <a href="docs/HARNESSES.md">支持的工具</a> ·
  <a href="README.md">English</a>
</p>

Codex、Claude Code、Cursor 在 Mac 上留下了什么？收工帮你找出持续增长的目录，核对能移入废纸篓的文件，还能试压旧任务产物，看看能省多少空间。首次扫描只读文件元数据，不移动文件。

<p align="center">
  <a href="docs/images/forecast-zh.png"><img src="docs/images/forecast-zh.png" width="860" alt="收工根据八天的空间记录推算距离提醒线还有五天，并列出各工具的增长情况"></a>
  <br>
  <sub>Mac 实机截图，使用样本数据。磁盘还剩 30 GB，每天减少 2 GB，预计 5 天后就会碰到 20 GB 的提醒线。</sub>
</p>

<p align="center">macOS 13 及以上 · 简体中文和英文 · 无需账号 · 无遥测 · <a href="LICENSE">Apache 2.0 开源</a></p>

## 明明占了几 GB，为什么没有可整理文件？

点 **空间概览 → 占用分析**。例如，Codex 的数据库、会话、图片和可视化文件可能都很大。收工会按目录和用途分别统计，列出最大文件的大小和 30 天未改动的容量。点 **查看大文件**，可在本机查看该分类的前 20 个文件名并在访达中定位。即使没有可整理文件，也能找到占用来源。[查看样本截图](docs/images/usage-zh.png) · [了解统计与保护范围](docs/RULES.md#中文)

**保留历史，也能省空间。** 打开[智能归档](docs/ARCHIVE.md#中文)，按类别勾选后点「先试压」。收工只在本机压缩临时副本，展示预计节省量，原件保持不变。另行确认「压缩所选」后，再对照文件实际减少的占用和整盘可用空间变化。

**先看空间诊断。** 展开 Antigravity 或 Codex，分别查看任务文字记录、日志、模型输出、数据库和媒体等占用。7 天没改动的文件里也有必需的历史库。每一类都会提示保留、人工复核、评估归档或可整理的依据。命令行可在扫描后运行 `afterrun diagnose`。

**按任务选择。** 闲置满 7 天的 Antigravity 文字记录和分块可单独勾选，支持按任务缩小范围。运行日志、步骤输出、Codex 目录索引和已归档会话各有独立规则。数据库、活跃会话和项目始终排除。[7 天诊断](docs/AI-ADVICE.md)可以让模型根据固定类别、容量和本批候选数安排核对顺序。它无法读取正文或勾选文件。

**看回收后有没有再增长。** 在「AI 开发日报 → 空间收益追踪」切换近 7 天或 30 天，分别看压缩减少、还原增加和净变化。最近一次压缩后，需要至少两个不同日期的完整扫描才能比较共有目录的变化。

## 今天写代码，用了多少资源？

从侧栏或菜单栏打开 **AI 开发日报**，看可比分组的空间变化、任务结束与重开次数，分别核对收工请求和[导入的工具用量](docs/COSTS.md#中文)。手动「记录体检」后，还能跨日比较记忆、长期指令、技能和 MCP 声明数量。日报在本机生成，不调用模型。「文字版日报」便于复制，不含文件名和路径。日报分别显示压缩减少和还原增加的文件占用，仅统计最近 90 条实际操作。运行 `afterrun digest` 可读取汇总，`afterrun digest --capture --confirm` 会另行保存今天的体检计数。

菜单栏显示上次扫描时间、工具占用、可整理容量、磁盘可用空间和任务数量。「智能归档」旁显示上次压缩或还原的文件占用变化，点开可对照整盘可用空间的变化。「立即扫描」会打开空间概览并刷新数据。在「定期与偏好」开启系统通知后，桌面端运行期间可收到任务结束、空间预警和计划执行提醒。

## 哪个助手最近更新的会话最多？

从菜单栏打开「使用画像」，切换近 7 天和 30 天。点选 Codex、Antigravity 或 Claude Code，对照会话文件更新的日期和时段，再看占用最大的工具、归档收益和最近的助手体检。升级后请先重新扫描。

每份受支持的主会话文件只统计最后一次修改。后台写入也会计入，不能从中推算消息数量或工时。统计只在本机生成，无需提供模型密钥。

## 先给助手做次体检

[查看助手体检实机截图](docs/images/checkup-zh.png) · [了解体检范围](docs/CODING-INSIGHTS.md)

按 **⌘K** 搜索 **MCP**，选择「助手体检」并点「开始体检」。配置冲突、同名服务、长期未更新的文档会分别列出。点一条建议，就能看到对应的文件或声明。

有多类线索时，可以选择**用 AI 排优先级**。先预览、再确认发送，模型最多排列三类已有线索。具体证据和处理提示由收工在本机生成。记忆正文、服务名和地址都留在 Mac 上。

## 从三个常见问题开始

**上周刚整理过，怎么又快满了？** 在「空间概览」按工具筛选，点访达图标查看文件。收工为 [33 种工具](docs/HARNESSES.md)预设了统计目录，也可以在「任务临时区 → 工具接入」添加只读目录。「增长趋势」保留近 90 天记录。至少有 5 天完整扫描，且趋势稳定时，收工就能[估算何时达到提醒值](docs/FORECAST.md)。

**同一条约定，我给几个助手写过？** 打开[「助手体检」](docs/CODING-INSIGHTS.md)，看记忆、长期指令和技能文件各有多少份。选中文件并确认[提取要点与查重](docs/MEMORIES.md)，点重复行下方的来源回看摘录。每次最多选 32 份，每份只读开头 16 KiB。比对全程离线，窗口失焦会清除批量结果。遮挡后仍可能有隐私内容。

**两个编辑器里的同名 MCP 服务，连的是同一个地址吗？** 收工可以[检查 14 种工具的配置](docs/MCP-INVENTORY.md)。打开「重复线索」对照可比的服务目标，到「待核对」排查缺少命令、地址异常等问题。检查时不会启动或连接第三方服务，活跃数仅统计收工自己的已登记会话。

| [跨工具记忆查重](docs/images/digest.png) | [同名 MCP 服务比对](docs/images/overlap.png) |
| :---: | :---: |
| [![样本记忆和指令文件中发现三组跨文件重复行](docs/images/digest.png)](docs/images/digest.png) | [![Claude Code 和 Cursor 中同名的服务指向了不同目标](docs/images/overlap.png)](docs/images/overlap.png) |

## 在 Mac 上安装

[下载 Apple Silicon DMG](https://github.com/yuhangwu97/AfterRun/releases/download/v0.9.0/AfterRun-0.9.0-macOS-arm64.dmg) · [命令行包、SHA-256 与发行说明](https://github.com/yuhangwu97/AfterRun/releases/tag/v0.9.0)

打开 DMG，将 AfterRun 拖入「应用程序」。适用于 macOS 13 及以上，采用本地临时签名，未经 Apple 公证。macOS 可能阻止首次启动。Intel Mac 可从源码构建。

### 从源码构建

当前为 **0.9.0 预览版**。使用 macOS 13 或更高版本，准备好 Xcode 命令行工具、Rust 和 Cargo、Node.js 22.12+ 及 Corepack。请用普通账号构建。[查看本机构建记录](docs/VERIFICATION.md)

```sh
git clone https://github.com/yuhangwu97/AfterRun.git
cd AfterRun
corepack enable
pnpm install --frozen-lockfile
pnpm package
open target/packages
```

打开 DMG，把 **AfterRun** 拖进「应用程序」。安装包按本机架构构建，采用临时签名，未经 Apple 公证。同目录还有独立的命令行工具压缩包。开发时可在仓库根目录运行 `pnpm desktop`。

<details>
<summary>从旧版本升级</summary>

请同步更新桌面端和命令行工具，再重新扫描。0.9.0 的扫描状态沿用 schema 3，压缩记录单独保存。从 0.2.0 升级时，首次成功保存偏好、保护分组或添加目录会将本机状态库升级到 schema 3，旧版将无法打开。

从 0.1.0 升级会清除旧扫描预览，保留任务、趋势、偏好和恢复记录。升级后 0.1.0 无法再打开该数据目录。旧版已结束的任务仍受保护，如需开放整理，请核对文件、撤回标记并重新结束任务。

</details>

## 哪些文件可以整理？

跨工具勾选文件后，点「查看已选」就能一起复核。取消勾选会保留文件，确认整理前还可以再勾回来。

点「开始扫描」，对照总占用和可整理容量，逐项勾选，再点「核对并整理」查看完整清单。移动前，收工会复核文件身份、所有者、修改时间和占用状态。

| [整理规则](docs/RULES.md#中文) | 文件范围 |
| --- | --- |
| 可手动或定期整理 | 符合规则的 Codex 桌面旧日志、Claude Code 旧调试日志，以及已明确标记可丢弃的已结束任务中登记的文件。 |
| 只能手动勾选 | npm、Cargo、Go、pip、Xcode、Chromium 和 Playwright MCP 的[特定缓存](docs/CACHES.md#中文)。整理后可能需要重新下载或编译。 |
| 禁止移入废纸篓 | 历史对话、工作树、检查点、浏览器个人资料、自定义工具目录和无法识别的文件。智能归档使用独立的[手动压缩规则](docs/ARCHIVE.md#中文)。 |

**建议先试一周「只记录」。** 在「定期与偏好」选择[每天或每周扫描](docs/SCHEDULING.md)，选「只记录」，点「试算影响」再保存。退出后继续运行和自动整理需要分别开启。默认保留 14 天，扫描出现警告时会跳过自动移动。

**移入废纸篓仍然占空间。** 收工不会替你清空废纸篓。清空前可在「整理记录」按文件或整批恢复。原目录丢失、文件已变更、重名或权限不足都可能导致恢复失败，收工不会覆盖已有文件。

## 给下一次任务单独留个临时目录

解压命令行工具，确保终端能通过 PATH 找到 `afterrun`。在项目目录里，使用[包装命令](docs/AGENT-INTEGRATION.md)启动已安装的编程工具，例如 Codex。

```sh
afterrun wrap "代码审查" -- codex
afterrun digest
afterrun archive-preview --days 7
afterrun task archives
```

告诉助手「把可重建的中间产物放进环境变量 AFTERRUN_TASK_DIR 指向的目录。源码、密钥和交付物放在外面。」收工保留当前工作目录。前台命令退出后，收工自动[归档临时目录的文件清单](docs/ARCHIVES.md)，文件仍留在原处。

上面的命令默认保护文件。若确认临时目录内的产物全部可丢弃，可在任务名前加上 `--disposable`。前台程序需正常退出，任务结束时间和文件修改时间都要满足保留期。之后新增或改动的文件仍受保护。放置空文件 `.afterrun-keep` 可保护所在目录和子目录。

## 还能查什么？

- **Mac 为什么变慢了？** 在「后台进程」查看进程树、常驻内存、CPU、系统内存压力和交换空间。仅部分可核实身份的辅助进程支持手动确认退出。
- **下载目录里有几份相同的文件？** [大文件与重复项](docs/ANALYZER.md#中文)支持按大小排序，确认后在本机逐字节复核重复文件。结果只读。
- **哪些镜像和模型仍有引用？** 检查 [Docker 镜像、构建缓存和本地模型共享权重](docs/RESOURCES.md)。手动回收前单独预检。[符合条件的 LM Studio 独立 GGUF](docs/MODEL-TRASH.md)逐个移入废纸篓。**[旧悬空 Docker 镜像](docs/DOCKER-RECOVERY.md)经两次确认后永久删除，无法从废纸篓恢复。**
- **模型调用花了多少钱？** [模型成本](docs/COSTS.md#中文)按自设单价估算收工的请求费用。其他工具可导入单工具 JSON 日报，缺少价格时显示未定价。
- **想听听模型的建议？** [智能分析](docs/AI-ADVICE.md)支持 Ollama、DeepSeek、OpenAI 或兼容接口。先预览汇总并核对服务地址，确认后才发送。模型无法移动文件或修改计划。

<details>
<summary>本机数据、隐私与卸载</summary>

收工在 `~/Library/Application Support/AfterRun` 保存偏好、扫描清单、最多 90 天的趋势、最近 90 次计划执行记录、任务文件与归档清单、成本和恢复记录。应用自身不加密数据库，路径、任务名和命令行输出可能包含隐私。模型密钥和回答不会写入收工数据库。

卸载前请关闭后台计划和登录启动，恢复需要保留的文件，按需还原压缩文件，并移出重要任务数据。若操作曾中断，请保留 `archive-stage` 中的副本以便核查。删除应用后本机数据目录仍会保留。删除该目录会丢失任务文件、恢复依据和还原压缩文件所需的身份记录。

</details>

[架构复核](docs/ARCHITECTURE.md) · [安全与恢复](SECURITY.md) · [手工验收记录](docs/VERIFICATION.md) · [贡献指南](CONTRIBUTING.md) · [开源协议](LICENSE)
