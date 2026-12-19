# 模型成本 · Model costs

[中文](#中文) · [English](#english)

## 中文

### 工具用量日报

在 **模型成本 → 工具用量日报** 选择来源工具，或填写自定义工具 ID。ID 用小写英文字母开头，允许小写英文字母、数字和短横线，最多 40 个字符。保留名 `all` 和前缀 `sk-` 不可用。请勿把密钥、账号或路径当作 ID。自定义 ID 无需配置扫描目录。

点 **选择 JSON 并预览**，核对来源、日期、Token 数、美元估算、未定价和将替换的条数。点 **保存日报…**，再次确认才会写入。同一工具同一天的记录按新值覆盖，不累加。其他日期保持不变。可以按工具筛选。**清除全部工具日报…** 确认后会删除所有来源的日报，包括当前筛选未显示的记录。收工请求和单价、原始文件都保留。

收工仅在你选择文件或向命令行提供数据时读取日报，不自动采集其他工具的用量。每条只保存工具 ID、日期、Token 总数和可选的美元估算。不会保存日报原文、模型列表或会话内容。请提供单工具的汇总文件，避免选择原始会话。

#### 通用 JSON

每个 UTF-8 文件不超过 4,000,000 字节，`daily` 数组包含 1 至 3,660 个不同日期。例如，第二天的金额未知。

```json
{
  "source": "codex",
  "currency": "USD",
  "daily": [
    { "date": "2025-05-01", "totalTokens": 1200, "totalCost": 0.01 },
    { "date": "2025-05-02", "totalTokens": 800 }
  ]
}
```

- 日期用 `date` 或 `period`，格式为 `YYYY-MM-DD`，范围从 2020-01-01 到本机明天。每行的 `totalTokens` 必须是非负整数。若声明来源，须与选择的工具一致。仅支持 USD。
- 金额用 `totalCost` 或 `costUSD`。金额缺失、为 null、有用量却报零金额或该行的 `unpricedModels` 非空时，当天标为未定价。若 `totals.unpricedModels` 非空，整份日报的金额均标为未知。仅部分日期有金额时显示部分估算，收工的自设单价不参与日报计算。

#### ccusage 和命令行

已安装 ccusage 的用户可以参考 [ccusage JSON 输出说明](https://github.com/ccusage/ccusage/blob/main/docs/guide/json-output.md) 导出单一工具的日报。请在空目录使用新文件名，避免覆盖已有文件。使用其他工具时，也可以直接按上方格式准备 `daily.json`。

```sh
ccusage codex daily --json > daily.json
afterrun import-costs --source codex < daily.json
```

上面的导入命令只预览。确认后用同一份文件保存并回读。每次执行命令都会重新读取文件。

```sh
afterrun import-costs --source codex --confirm < daily.json
afterrun daily-costs
```

Claude Code 对应 `ccusage claude daily --json` 和 `--source claude`。不支持多工具混合或按项目分组的报表。ccusage 是独立工具，请单独核对其读取范围与联网设置。

### 收工请求

在 **模型成本 → 收工请求** 选择近 7 天、近 30 天或全部，点刷新可读到最新的命令行记录。命令行查看同一份本机统计。

```sh
afterrun costs --days 7
afterrun costs --days 30
afterrun costs --days 0
```

默认 30 天，以读取时刻往前推算，每天按 24 小时计。0 表示全部。命令仅输出 JSON，不调用模型。查看 `estimated_requests` 和 `requests` 可以核对时段内有多少请求纳入了估算。`total_requests` 是本机全部时段的记录数。`rows` 按服务类别和请求时填写的模型 ID 分组，`estimates` 按币种列出已覆盖部分的估算。

### 记录范围

仅记录本版本收工桌面端和命令行通过[智能分析](AI-ADVICE.md)发起的请求。预览、扫描、取消发送都不记录。不会导入 Codex、Claude Code 等其他工具的会话、日志或账单，也不追溯旧版请求。

- 每次完成网络调用后记录一次尝试。即使回答无法采用，也可能已经消耗 Token。失败、超时、未返回有效用量的请求会计入请求次数，费用留空。服务商仍可能计费。
- 本机端口、OpenAI、DeepSeek、其他兼容服务分开记录。同类别下的同名模型共用单价。多个本机端口或多个自定义域名的同名模型会合并，价格有差异时请保留未定价状态。本机服务也可能把请求转发到云端。
- 请避免在模型 ID 中填写私密信息。一般记录请求时填写的模型 ID。`组织/模型` 形式的名称使用 `#` 开头的固定代号（原 ID 的 SHA-256 前 16 位十六进制字符），可按最近请求时间核对后分别定价。含多层路径、`@` 或部分敏感标记的名称会合并显示为“已隐藏模型名”，不能设置单价。

### 如何估算

选择一个已记录的模型，点 **设置单价**。填写三个字母的币种代码和每百万 Token 的普通输入、缓存命中、输出单价。单价须在 0 到 10 亿之间。免费项目需显式填 0。没有内置报价。编辑单价会重新估算该服务和模型的全部历史。不同币种分别汇总，不换算汇率。

普通输入为返回的总输入减去缓存命中。各类 Token 数分别乘以对应单价，求和后除以一百万。输出仅计一次。没有可用单价或用量时显示“—”或未定价。缺少缓存拆分时，输入显示在“未区分输入”，仅当两种输入同价时才计入整次请求的费用。计数冲突或含单独缓存写入用量的请求不计价。部分覆盖会标注实际纳入的请求数，不能据此推算整张账单。折扣、阶梯价、税费等请查服务商账单。

### 本机存储和清除

时间、服务类别、模型 ID、用量及自设单价保存在本机私有数据库 `~/Library/Application Support/AfterRun/costs.sqlite3`，直至手动清除。成本记录不保存自定义域名、端口、密钥、文件路径、问题或回答。记录写入失败会在本次结果中提示，不会因此重试请求。

点 **清除收工请求与单价…** 后再次确认，会清除所有时段的收工请求用量与报价，不影响工具日报、整理记录、扫描数据或服务商账单。正在执行的请求完成后仍会写入新记录。已有备份、终端输出以及网关或服务商保留的数据不受影响。

## English

### Harness reports

Open **Model costs → Harness reports** and choose a tool or enter a custom ID. Use up to 40 lowercase ASCII letters, digits or hyphens, starting with a letter. The ID `all` and prefix `sk-` are reserved. Do not use credentials or paths as IDs. No tracked folder is required.

Select **Choose JSON to preview** and check the dates, tokens, USD estimate, unpriced rows and replacements. Choose **Save report…** and confirm. A matching tool and date replaces the previous row without adding its tokens twice. Other dates remain unchanged. Filter the results by tool. Confirming **Clear all reports…** removes every imported row, even those hidden by filters. AfterRun requests, custom rates and original files remain intact.

Import is manual. AfterRun keeps only the tool ID, date, token count and optional USD estimate. Supply a single tool’s daily aggregates. Keep raw conversations out of the import. The original JSON, model lists and chat content are never stored in the ledger.

See the [generic JSON example](#通用-json) above. The limit is 4,000,000 UTF-8 bytes and 1–3,660 unique rows in `daily`. Use `date` or `period` in `YYYY-MM-DD` format, from 2020-01-01 through tomorrow in local time, with a nonnegative integer `totalTokens`. Any declared source must match the selected tool. Only USD estimates are accepted.

Use `totalCost` or `costUSD`. Missing or null costs, zero cost with positive tokens and rows with nonempty `unpricedModels` are unpriced. If `totals.unpricedModels` is nonempty, all days are treated as unpriced. Partial amounts cover priced rows only. AfterRun’s custom model rates never apply to imported reports.

The [ccusage JSON guide](https://github.com/ccusage/ccusage/blob/main/docs/guide/json-output.md) describes daily exports. With ccusage installed, use `ccusage codex daily --json` or `ccusage claude daily --json` and save the output as a new `daily.json`. Review that tool’s own data and network settings. Use single-tool exports without project grouping.

Run `afterrun import-costs --source codex < daily.json` to preview and `afterrun import-costs --source codex --confirm < daily.json` to save. Both commands read the file independently. Replace `codex` with `claude` for Claude Code. Run `afterrun daily-costs` to check the saved rows.

### AfterRun requests

In **Model costs → AfterRun requests**, select 7 days, 30 days or all time. Refresh to include new CLI requests. The same local report is available with `afterrun costs --days 7`, `afterrun costs --days 30` or `afterrun costs --days 0`. The default window is 30 days. Windows use rolling 24-hour periods. Zero selects all time.

The command prints JSON without contacting a model. Compare `estimated_requests` with `requests` for coverage in the selected period. The `total_requests` count spans all time. Each entry in `rows` represents one service category and requested model ID. The `estimates` object contains the covered amount in each currency.

### What counts

Only confirmed [AI insights](AI-ADVICE.md) requests from this version of AfterRun and its CLI are recorded. Previews, scans and cancellations generate no entries. AfterRun never imports other apps’ chats, logs or bills, or backfills earlier versions’ requests.

- Each network attempt is recorded once on return. An unusable answer may still have consumed tokens. Failed calls, timeouts and responses without valid usage count as attempts with unknown cost. Providers may still charge for them.
- Loopback, OpenAI, DeepSeek and custom services are separate categories. A model ID shares a rate across all loopback ports or all custom hosts in its category. Leave it unpriced if charges vary. A loopback service may forward traffic to a paid service.
- Use a model ID without sensitive information. The requested ID normally identifies the model. Names in the form `organization/model` use a stable alias beginning with `#` and the first 16 hexadecimal characters of the ID’s SHA-256 digest. Check the last request time before setting a rate for an alias. Multiple path separators, `@` or certain sensitive patterns cause IDs to be grouped as hidden without pricing.

### Set rates

Choose **Set rates** on a recorded model. Enter a three-letter currency code and the uncached input, cache hit and output rates per million tokens. Each rate must be between zero and one billion. Enter 0 explicitly for free usage. No prices are built in. Changing a rate recalculates the model’s entire history for that service. Each currency has a separate subtotal.

Uncached input equals total input minus cache hits. Multiply each count by its rate, add the results and divide by one million. Output is counted once. A missing rate or missing usage leaves the cost unknown. If the service reports input without a cache breakdown, the request appears under **Unsplit input**. Its full cost is included only if both input rates match. Conflicting counts and separate cache-write usage are excluded. Check the coverage count before using a partial estimate. Provider bills account for discounts, tiers, taxes and other charges.

### Privacy and removal

The private local database at `~/Library/Application Support/AfterRun/costs.sqlite3` keeps the time, service category, requested model ID, token counts and rates until cleared. The ledger excludes custom hostnames, ports, keys, file paths, prompts and answers. A failed ledger write adds a warning to the original result and never causes another model request.

Choose **Clear history and rates…** under **AfterRun requests** and confirm to remove usage and prices across all periods. This leaves imported harness reports, cleanup records, scans and provider billing unchanged. Requests already in flight can create new records on completion. Backups, terminal output, gateways and provider records are outside this action.

### Usage fields · 用量字段

The [OpenAI Chat Completions reference](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create/) shows `usage.prompt_tokens`, `usage.completion_tokens` and `usage.prompt_tokens_details.cached_tokens`. The [DeepSeek Chat Completions reference](https://api-docs.deepseek.com/api/create-chat-completion/) also defines `prompt_cache_hit_tokens` and `prompt_cache_miss_tokens`. AfterRun checks overlapping fields for consistency and counts each hit once.
