# 智能分析 · AI insights

## 在收工中使用

1. 先做一次空间扫描，再打开「智能分析」。本机概览不需要模型。可选「整理建议」「增长原因」或「计划建议」。
2. 本机模式填写服务的端口和已经安装的模型 ID。服务需要提供兼容 Chat Completions 的接口，例如 [Ollama](https://docs.ollama.com/api/openai-compatibility)。收工只请求本机回环地址，不会替你下载模型、启动服务或向本机发送 API 密钥。请核对服务是否自行转发请求。
3. 云端可选 [OpenAI](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create)、[DeepSeek](https://api-docs.deepseek.com/api/create-chat-completion/) 或提供相同请求格式的 HTTPS 服务。自定义地址仅接受 `https://域名/v1`。选择 DeepSeek 时预填 `deepseek-flash`，可改为你有权限的其他模型 ID。DeepSeek 请求关闭[思考模式](https://api-docs.deepseek.com/guides/thinking_mode/)，保留简短回答的输出空间。请核对目标服务、费用和数据保留规则。
4. 点击「预览数据」，核对将发送的完整消息。仅在云端模式下输入本次密钥。点击「确认并分析」后，再确认目标地址和模型。每次界面操作只发起一次请求，不自动重试。请求失败或超时也可能已计费。
5. 结果以纯文本显示，可随时清除，最近一次建议在退出应用前保留在内存中。模型没有命令执行、文件移动、进程控制或偏好设置权限。模型可能误判，请回到对应页面核实，勿直接执行模型返回的命令。

![使用隔离样本与本机 Ollama 的实际结果](images/advice.png)

[查看 DeepSeek 发送前的预览](images/deepseek.png)

## 发送内容与限制

- **整理建议**只发送固定指令、候选工具名和本批可核对字节数。只提取模型回复中出现的候选工具名，最多三项。容量与操作提示来自本机。没有候选文件时无需调用模型。
- **增长原因**需要 7 天内两个不同日期的完整扫描记录。只发送两次都出现且占用增长的已知工具名、前后占用、增长量、记录间隔与固定指令。没有可对比的增长时不发起请求。模型无法确定具体是哪个进程写入了文件。
- **计划建议**仅发送磁盘容量和可用量、当前批次候选总量、保留天数、低空间阈值、扫描完整性和固定指令，不附工具清单。增长与计划回答以纯文本展示，明显重复的列表会被拦截。
- 不发送本机路径、用户名、文件名、文件内容、凭据文件、任务名称、进程参数、镜像标签、模型清单或聊天记录。大文件比对、Docker 和模型库的独立报告也不会进入此消息。选择的模型 ID 会进入协议请求，云端密钥只用于认证。
- 预览只对当前扫描、汇总、目标服务、模型和分析类型有效，十分钟后请重新预览。密钥不写入磁盘，离开窗口时清空输入。浏览器视图没有通用联网权限。原生客户端拒绝重定向，限制 75 秒、128 KiB 响应、1,024 个输出 token，服务也可能提前截断。配置和结果不会写入扫描历史。
- 定期整理只执行本机规则，永远不会调用模型。关闭窗口前注意，已发出的请求可能仍在目标服务上完成。

## Desktop and CLI

The desktop's **AI insights** page works without a model for the local overview. Select a focus and enter a service and model ID to preview the exact message. Cloud keys are requested after preview. Check the destination before sending. The optional model receives only aggregated tool usage, disk totals, a limited set of policy values and comparison data, never raw paths or item contents. A local gateway can forward requests on its own. Check its configuration.

The CLI defaults to a loopback service on a port from 1024 through 65535. Supply the actual installed model ID. A bare `afterrun advice` previews eligible tools without contacting a provider. No candidates means there is nothing to rank. For a model request, first obtain the preview bound to that model and port. Replace `STAMP` with its returned value, then confirm explicitly within ten minutes.

```sh
afterrun scan
afterrun advice --focus space --model MODEL_ID --port 11434
afterrun advice --focus space --model MODEL_ID --port 11434 --confirm STAMP
```

For a cloud review, the CLI accepts only `--service deepseek` or `--service openai`. Confirm the exact model, destination and summary before sending. Pipe a single key from a trusted secret manager. The example assumes an existing macOS Keychain generic password with a matching service name. Nothing creates a Keychain entry automatically. Never paste a secret into a shell command.

命令行连接云端只支持 DeepSeek 和 OpenAI 官方地址。先预览，再把本次密钥从受信任的密钥管理器通过管道交给 `--key-stdin`。请把 `STAMP` 换成预览中返回的值。示例假设你已在 macOS 钥匙串中保存相应条目，收工不会自动添加密钥。不要把密钥作为命令行参数。

```sh
afterrun advice --service deepseek --model deepseek-flash --focus space
security find-generic-password -s AfterRun-DeepSeek -w |
  afterrun advice --service deepseek --model deepseek-flash --focus space --confirm STAMP --key-stdin
```

Other focus values are `growth` and `schedule`. The stamp guards against a changed report or destination. It is neither a password nor permission to reuse a confirmation. Each confirmed CLI invocation makes a separate request. For cleanup recommendations only eligible tool names and byte counts accompany the fixed prompt. AfterRun extracts up to three matching tool names in order and fills in amounts and guidance locally. Growth requires complete scans on two different days within a week. Only tools present on both dates that grew are included, with amounts and elapsed hours. Schedule advice uses disk and batch totals, scan coverage, retention and the alert threshold without a tool list. Growth and schedule replies are unverified plain text. The desktop retains the last result in memory until cleared or the app quits. Neither client writes answers to disk. Your terminal, local server or cloud service may retain data. No response is passed to a shell or a cleanup operation.


See [Model costs](COSTS.md) for locally stored usage, provider category, model IDs and prices. Custom folder labels, imported daily reports, [coding context](CODING-INSIGHTS.md) previews and MCP declarations are excluded from requests.

请求用量、服务类别、模型标识和单价的本机记录详见[模型成本](COSTS.md)。自定义目录标识、已导入日报、[编程分析](CODING-INSIGHTS.md)中的记忆预览和 MCP 配置不会发给模型。
