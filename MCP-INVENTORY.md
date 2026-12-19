# MCP configuration inventory · MCP 配置盘点

Choose **Agent checkup → Start checkup → MCP configs**, or run `afterrun mcp-inventory` for JSON. **This is a manual, read-only inventory of local declarations.** AfterRun does not start an MCP server, invoke a command or header helper, read an environment file, contact an endpoint, request tools or data, or verify a connection. A separate count of live AfterRun sessions covers local AfterRun handshakes only.

打开「助手体检 → 开始体检 → MCP 配置」，或执行 `afterrun mcp-inventory` 查看 JSON。**此功能只读本机配置，未验证连接。** 不启动 MCP 服务，不执行命令或请求头辅助程序，不读取外部环境变量文件，不联网，不请求工具清单或服务数据。页面另列的收工 MCP 活跃会话只覆盖本机收工已登记的握手。

Optional [AI ranking](AI-ADVICE.md) uses a fresh inventory and requires confirmation. Only counts and a fixed prompt are shared. Server names, comparison numbers, commands, addresses and credentials stay out of the message.

另选[智能分析](AI-ADVICE.md)排序时会重新盘点。确认后只发送计数和固定提示，消息中不含服务名、比对编号、命令、地址或凭据。

## Reading the results · 如何读结果

- Each row represents a declaration. The same server can appear in several tools or projects. Matching names do not establish that two servers use the same endpoint. The report does not merge configuration layers or check precedence, sign-in, permissions or availability.
- `user` identifies user-level declarations. `project` identifies local entries in Claude Code's per-project maps. The inventory never opens the projects themselves. Paths and project names are omitted.
- The transport is `stdio`, `http`, `sse` or `unknown`. A generic URL alone can be ambiguous. An unsupported or ambiguous transport is left unknown. The inventory never infers transport from the URL's text.
- `disabled` indicates an explicit flag, a matching Claude Code opt-out in the same scope, or a literal setting that excludes the server in Gemini CLI or Qwen Code. The report does not expand wildcard rules or apply organization policy. A false value means no such marker was detected.
- `env` and `headers` indicate recognized, nonempty configuration fields only. Values, variable names, arguments, URLs, credentials and raw errors never enter the report. Interpolation inside other fields is not evaluated. Only a small set of public names is displayed verbatim. Other keys receive report-local aliases such as `Server 1`. Repeated private keys share an alias within the report. Aliases can change between inspections.

每行是一处配置声明。同名只提示进一步核对，不能判定为同一服务。用户级与 Claude Code 的项目局部声明分开统计。仅读取用户配置内的项目映射，不进入项目目录，不输出项目名或路径。无法从声明可靠判断的传输方式标为未知。

“已停用”来自明确的禁用字段、同一范围内的 Claude Code 禁用列表，或 Gemini CLI 和 Qwen Code 中明确排除该项的名称列表。其余显示“已配置”。不推算多层覆盖、通配符、企业策略、登录、权限和在线状态。环境变量与请求头仅标记是否存在已识别的非空配置字段，不展开插值。不输出参数、变量名、配置值、地址、凭据和错误原文。除少量公开服务名称外，统一显示本次报告内的编号别名，同名可在本次报告中对照。

## Offline checks · 离线配置检查

Each row has an `issues` array. Review these hints in the client that owns the declaration. An empty array means the checks found no recognized issue. It does not establish that the client accepts the configuration, an executable exists or a service is reachable.

每行的 `issues` 列出可在原客户端核对的线索。空数组仅表示未命中已知规则，无法据此确认配置有效、程序已安装或服务在线。

| Code · 代码 | What to check | 核对内容 |
| --- | --- | --- |
| `missing_command` | A local declaration lacks a command or the executable is blank. | 本地声明缺启动命令，或可执行程序名为空。 |
| `missing_url` | A remote declaration lacks an address or its address is blank. | 远程声明缺地址，或地址为空。 |
| `invalid_url` | An HTTP endpoint has an obvious syntax problem, such as a missing host or invalid port. | HTTP 地址存在明显格式错误，例如主机名缺失或端口越界。 |
| `plain_http` | A literal HTTP address uses a non-loopback host. Review transport security before connecting. | 明文 HTTP 地址指向非回环主机，连接前请核对传输安全。 |
| `conflict` | Competing transports, multiple address fields or contradictory enablement flags. | 启动方式、地址字段或启停标记相互冲突。 |
| `invalid_format` | A recognized field has the wrong shape or a required transport declaration is missing. | 已识别字段的类型不符，或缺少必要的传输声明。 |

The checks follow the client formats linked below. For example, [OpenCode](https://opencode.ai/docs/mcp-servers/) uses an array for a local command. A lone OpenCode enablement flag can represent a layered override and is left alone. Unknown transports and interpolated addresses receive limited checks. Loopback recognition covers literal IPv4 loopback, IPv6 loopback, IPv4-mapped loopback and [localhost names](https://www.rfc-editor.org/rfc/rfc6761.html#section-6.3). No DNS, environment lookup or variable substitution is involved.

检查依据见下方各客户端文档。例如 OpenCode 的本地命令使用数组，单独的启停标记可能用于覆盖继承配置，因此不提示缺命令或地址。未知传输和含变量的地址只作有限检查。回环识别覆盖常规 IPv4、IPv6 回环地址、映射到 IPv6 的 IPv4 回环地址及 localhost 域名。不解析 DNS，不查询进程环境变量，也不展开占位符。

## Comparing declarations · 对照重复线索

`target` is a positive group number assigned within one report across clients and scopes. Two rows with the same number have identical recognized transport and literal URL or identical executable and ordered arguments. The names may differ. A shared name with **two different numbers** indicates different declarations. A lone number provides no evidence of duplication. `null` means the declaration cannot be compared, including with another `null`. Never join reports by number.

The comparison admits only a short list of public or loopback endpoints with standard paths and a few exact launcher forms. It excludes unknown options, credentials, header or environment fields even when empty, custom scripts, arbitrary arguments, URL user information, query strings and fragments. The report contains no target text, hashes or stable identifiers. The comparison cannot tell which account, program version or process a client will use. Check the original client before changing a declaration. AfterRun never edits or removes entries.

`target` 是单次报告内跨工具、跨作用域分配的正整数。两行编号相同，表示识别到相同的传输方式和完全一致的地址，或相同的启动程序与有序参数，即使名称不同也可对照。同名且**两个有效编号不同**，表示目标声明不同。只有一行的编号不提示重复。`null` 表示无法比较，两个 `null` 也无法互相比较。编号不可跨次使用。

只比较少量已知公开端点或回环地址的常规路径，以及少数明确的启动方式。含额外选项、凭据、请求头或环境字段（即使为空）、自定义脚本、任意实参、地址中的用户信息、查询串或片段的声明均不分组。报告不包含目标原文、哈希或稳定标识。重复线索无法确认实际账号、程序版本或进程相同。变更前请在原客户端核对，收工不会修改或删除配置。

## Supported default files · 固定配置位置

These 16 paths for 14 tools are relative to the current user's home. The MCP inventory is independent of the [disk inventory presets](HARNESSES.md). It ignores custom roots, environment overrides, plugin discovery, cloud settings and project-local files.

下列 14 个工具的 16 个固定路径均相对当前用户主目录。此范围独立于[磁盘统计预设](HARNESSES.md)，不读取自定义目录、环境变量指定的位置、插件目录、云端配置或项目中的文件。

| Tool and source · 工具与依据 | Path · 路径 | Declaration · 配置字段 |
| --- | --- | --- |
| [Codex](https://learn.chatgpt.com/docs/extend/mcp) | `.codex/config.toml` | `mcp_servers` |
| [Claude Code](https://code.claude.com/docs/en/mcp) | `.claude.json` | `mcpServers`, `projects.*.mcpServers` |
| [Cursor](https://cursor.com/docs/context/mcp) | `.cursor/mcp.json` | `mcpServers` |
| [Gemini CLI](https://geminicli.com/docs/tools/mcp-server/) | `.gemini/settings.json` | `mcpServers` |
| [OpenCode](https://opencode.ai/docs/mcp-servers/) · [JSON and JSONC](https://opencode.ai/docs/config/) | `.config/opencode/opencode.json`, `.config/opencode/opencode.jsonc` | `mcp.servers`, legacy `mcp` |
| [Cline](https://docs.cline.bot/mcp/mcp-overview) | `.cline/data/settings/cline_mcp_settings.json` | `mcpServers` |
| [GitHub Copilot CLI](https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-mcp-servers) | `.copilot/mcp-config.json` | `mcpServers` |
| [Qwen Code](https://qwenlm.github.io/qwen-code-docs/en/users/features/mcp/) | `.qwen/settings.json` | `mcpServers` |
| [Droid](https://docs.factory.com/harness/mcp) | `.factory/mcp.json` | `mcpServers` |
| [Kiro](https://kiro.dev/docs/mcp/configuration/) | `.kiro/settings/mcp.json` | `mcpServers` |
| [Antigravity](https://antigravity.google/docs/mcp/) | `.gemini/config/mcp_config.json` | `mcpServers` |
| [Kimi CLI](https://moonshotai.github.io/kimi-cli/en/customization/mcp.html) | `.kimi/mcp.json` | `mcpServers` |
| [CodeBuddy](https://www.codebuddy.cn/docs/cli/mcp) | `.codebuddy/.mcp.json`, `.codebuddy/mcp.json` | `mcpServers` |
| [TRAE](https://docs.trae.cn/cli_config-file) | `.trae/traecli.toml` | `mcp_servers` |

## Limits · 读取边界

The reader opens each path component without following symlinks. It checks owner and device, rejects hard-linked, dataless, group-writable or world-writable files, and checks the opened file's identity and timestamps before and after reading. Each file is parsed locally in memory. The inventory has no storage or network backend.

Reports accept at most 1 MiB per file, 32 nesting levels and 32,768 nodes per document, 512 Claude Code project entries and 256 server rows. `files` counts parsed configuration objects even when they have no servers. Missing files are normal. Unsafe, unreadable and unparseable files count toward `skipped`. `truncated` indicates a known limit was reached. An empty result can also reflect a different client version or storage location.

逐级打开目录并拒绝符号链接，核对属主与所在卷，跳过硬链接、尚未下载或允许组内及其他用户写入的文件。读取前后检查文件身份和时间，仅在内存中解析。本功能不持久化配置或报告。

每份文件上限 1 MiB、32 层、32,768 个节点。最多检查 512 个 Claude Code 项目条目，返回 256 行服务声明。`files` 包含已解析但没有服务的配置文件。不存在的文件正常略过，安全检查、读取或解析失败只累计 `skipped`。达到已知上限时标记 `truncated`。结果为空也可能源于客户端版本或存储位置不同。
