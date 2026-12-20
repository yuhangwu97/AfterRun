# 智能分析 · AI insights

## 在收工中使用

1. 打开「智能分析」。选择「助手体检」无需先扫描磁盘。也可从[助手体检](CODING-INSIGHTS.md)的「复核建议」点「用 AI 排优先级」。若需「整理建议」「归档建议」「增长原因」或「计划建议」，请先扫描空间。
2. 本机模式填写服务的端口和已经安装的模型 ID。服务需要提供兼容 Chat Completions 的接口，例如 [Ollama](https://docs.ollama.com/api/openai-compatibility)。收工只请求本机回环地址，不会替你下载模型、启动服务或向本机发送 API 密钥。请核对服务是否自行转发请求。
3. 云端可选 [OpenAI](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create)、[DeepSeek](https://api-docs.deepseek.com/api/create-chat-completion/) 或提供相同请求格式的 HTTPS 服务。自定义地址仅接受 `https://域名/v1`。选择 DeepSeek 时预填 `deepseek-flash`，可改为你有权限的其他模型 ID。DeepSeek 请求关闭[思考模式](https://api-docs.deepseek.com/guides/thinking_mode/)，保留简短回答的输出空间。请核对目标服务、费用和数据保留规则。
4. 点击「预览数据」，核对将发送的完整消息。仅在云端模式下输入本次密钥。点击「确认并分析」，核对目标地址和模型，点「仅发送这次」才会发出请求。每次界面操作只发起一次请求，不自动重试。请求失败或超时也可能已计费。
5. 结果以纯文本显示，可随时清除，最近一次建议在退出应用前保留在内存中。模型没有命令执行、文件移动、进程控制或偏好设置权限。模型可能误判，请回到对应页面核实，勿直接执行模型返回的命令。

![使用隔离样本与本机 Ollama 的实际结果](images/advice.png)

[查看 DeepSeek 发送前的预览](images/deepseek.png)

## 7 天诊断 · Seven-day review

在「空间诊断」中点「AI 排序预览」，或扫描后运行 `afterrun advice --focus diagnosis --model MODEL_ID`。每次预览和确认都在本机重新核对 7 天方案。模型看到固定分类、本机扫描的分类总占用、7 天未修改量、本批候选占用与文件数。没有路径、任务编号、对话正文或内容摘要。至少两类可比较才会发送。模型仅返回排序，试压、压缩和还原要分别确认。初筛仍可能包含不值得压缩的文件。

Open **Space diagnosis → Preview AI ranking** or run `afterrun advice --focus diagnosis --model MODEL_ID` after a new scan. Preview and confirmation recheck the seven-day batch. Only fixed labels and instructions, category bytes, unchanged bytes, screened allocation and candidate counts are shared. No task IDs, file names, messages or digests are sent. Only complete permutations of two or more available categories are accepted. File actions require separate review.

## 归档建议 · Archive review

扫描空间后，可从[智能归档](ARCHIVE.md#中文)点 **AI 排序**。模型只看到固定问题、分类名和分类总占用。它可以调整核对顺序，不能决定具体文件。模型输出缺项、重复或夹带解释时，收工会拒绝整份排序。核对实际压缩效果请在本机手动试压。

After a scan, select **AI priorities** in [Smart archive](ARCHIVE.md) or preview with `afterrun advice --focus archive --model MODEL_ID`. A valid response contains each category letter once. Only the order is used. The model cannot see the file list or initiate a trial. With fewer than two supported categories there is no request.

## 助手体检 · Agent checkup

体检默认在本机完成。预览时收工重新统计支持位置的文档元数据和 MCP 配置。确认时会再次盘点，若识别出的清单或汇总变化，需重新预览。无需读取记忆正文，也不会复用页面筛选或本次查重结果。

**发送的消息只有固定提示和以下计数。** 文档按记忆、指令、技能分类，另列超过 90 天未改动的文件总数。MCP 统计配置文件、声明、待核对项、[六类提示](MCP-INVENTORY.md)、同名、同目标及停用声明。提示、同名、同目标和停用均按涉及的声明数统计，可能重叠。`partial` 为 1 表示有跳过项或达到上限。少于两类线索时直接在本机核对，不调用模型。

**模型只排列复核顺序。** 收工只接受最多三个命中类别的代码，数量和建议由本机提供。文档正文、文件名、配置名称、服务地址、命令和凭据不会出现在提示中。建议以当时的统计为准，请在「助手体检」重新检查。

For an optional ranking, choose **AI insights → Agent checkup** or **Prioritize with AI** in the [local checkup](CODING-INSIGHTS.md). No disk scan is required. Preview and confirmation each inspect file metadata and MCP settings again. Changes to the recognized inventory or summary invalidate the preview. With fewer than two categories there is no model call.

After confirmation the message contains a fixed prompt and counts only. These cover document types, files unchanged for over 90 days, MCP files, declarations, flagged entries, [six diagnostic categories](MCP-INVENTORY.md), shared names, shared targets and disabled entries. Counts can overlap. A partial report sets `partial` to 1. The model can rank up to three observed categories. AfterRun supplies the figures and guidance locally. Names, text, addresses, credentials and commands stay out of the message.

## 其他分析与通用限制

- **整理建议**只发送固定指令、候选工具名和本批可核对字节数。只提取模型回复中出现的候选工具名，最多三项。容量与操作提示来自本机。没有候选文件时无需调用模型。
- **增长原因**需要 7 天内两个不同日期的完整扫描记录。只发送两次都出现且占用增长的已知工具名、前后占用、增长量、记录间隔与固定指令。没有可对比的增长时不发起请求。模型无法确定具体是哪个进程写入了文件。
- **计划建议**仅发送磁盘容量和可用量、当前批次候选总量、保留天数、低空间阈值、扫描完整性和固定指令，不附工具清单。增长与计划回答以纯文本展示，明显重复的列表会被拦截。
- 不发送本机路径、用户名、文件名、文件内容、凭据文件、任务名称、进程参数、镜像标签、模型清单或聊天记录。大文件比对、Docker 和模型库的独立报告也不会进入此消息。选择的模型 ID 会进入协议请求，云端密钥只用于认证。
- 预览只对当前报告、汇总、目标服务、模型和分析类型有效，十分钟后请重新预览。密钥不写入磁盘，离开窗口时清空输入。浏览器视图没有通用联网权限。原生客户端拒绝重定向，限制 75 秒、128 KiB 响应、1,024 个输出 token，服务也可能提前截断。配置和结果不会写入扫描历史。
- 定期整理只执行本机规则，永远不会调用模型。关闭窗口前注意，已发出的请求可能仍在目标服务上完成。

## Desktop and CLI

The desktop's **AI insights** page works without a model for the local overview. Select a focus and enter a service and model ID to preview the exact message. Cloud keys are requested after preview. Check the destination before sending. Depending on the focus, the model receives checkup counts or selected storage and policy totals. Paths and file contents stay local. A local gateway can forward requests on its own. Check its configuration.

The CLI defaults to a loopback service on a port from 1024 through 65535. Supply the actual installed model ID. After a storage scan, a bare `afterrun advice` previews eligible tools without contacting a provider. No candidates means there is nothing to rank. For a model request, first obtain the preview bound to that model and port. Replace `STAMP` with its returned value, then confirm explicitly within ten minutes.

命令行体检无需先扫描磁盘。整理、归档、增长和计划建议请先运行 `afterrun scan`，再把 `--focus` 改为 `space`、`archive`、`growth` 或 `schedule`。请将 `MODEL_ID` 换成实际模型标识。第一条只预览，核对后把返回的 `stamp` 值填入第二条的 `STAMP`。仅在决定发送时才执行第二条。

```sh
afterrun advice --focus checkup --model MODEL_ID --port 11434
afterrun advice --focus checkup --model MODEL_ID --port 11434 --confirm STAMP
```

For a cloud review, the CLI accepts only `--service deepseek` or `--service openai`. Confirm the exact model, destination and summary before sending. Pipe a single key from a trusted secret manager. The example assumes an existing macOS Keychain generic password with a matching service name. Nothing creates a Keychain entry automatically. Never paste a secret into a shell command.

命令行连接云端只支持 DeepSeek 和 OpenAI 官方地址。先预览，再把本次密钥从受信任的密钥管理器通过管道交给 `--key-stdin`。请把 `STAMP` 换成预览中返回的值。示例假设你已在 macOS 钥匙串中保存相应条目，收工不会自动添加密钥。不要把密钥作为命令行参数。

```sh
afterrun advice --service deepseek --model deepseek-flash --focus checkup
security find-generic-password -s AfterRun-DeepSeek -w |
  afterrun advice --service deepseek --model deepseek-flash --focus checkup --confirm STAMP --key-stdin
```

For storage advice, run `afterrun scan` first and use `--focus space`, `growth` or `schedule`. Preview the chosen focus before confirming. Each confirmed CLI invocation makes a separate request. For cleanup recommendations only eligible tool names and byte counts accompany the fixed prompt. AfterRun extracts up to three matching tool names in order and fills in amounts and guidance locally. Growth requires complete scans on two different days within a week. Only tools present on both dates that grew are included, with amounts and elapsed hours. Schedule advice uses disk and batch totals, scan coverage, retention and the alert threshold without a tool list. Growth and schedule replies are unverified plain text. The desktop retains the last result in memory until cleared or the app quits. Neither client writes answers to disk. Your terminal, local server or cloud service may retain data. No response is passed to a shell or a cleanup operation.

[Model costs](COSTS.md) records the time, provider category, model identifier and available usage counters for each attempt. Previews do not create a usage entry. You can clear the ledger locally.

[模型成本](COSTS.md)按请求尝试记录时间、服务类别、模型标识和可用的用量数据，可在本机清除。仅预览不会产生用量记录。
