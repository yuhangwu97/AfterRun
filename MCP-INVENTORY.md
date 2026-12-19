# MCP configuration inventory · MCP 配置盘点

Open Coding context and request an analysis, or run `afterrun mcp-inventory` for JSON. **This is a manual, read-only inventory of local declarations.** AfterRun does not start an MCP server, invoke a command or header helper, read an environment file, contact an endpoint, request tools or data, or verify a connection. A separate count of live AfterRun sessions covers local AfterRun handshakes only.

在 AI 编程分析中手动读取，或执行 `afterrun mcp-inventory` 查看 JSON。**此功能只读本机配置，未验证连接。** 不启动 MCP 服务，不执行命令或请求头辅助程序，不读取外部环境变量文件，不联网，不请求工具清单或服务数据。页面另列的收工 MCP 活跃会话只覆盖本机收工已登记的握手。

## Reading the results · 如何读结果

- Each row represents a declaration. The same server can appear in several tools or projects. Matching names do not establish that two servers use the same endpoint. The report does not merge configuration layers or check precedence, sign-in, permissions or availability.
- `user` identifies user-level declarations. `project` identifies local entries in Claude Code's per-project maps. The inventory never opens the projects themselves. Paths and project names are omitted.
- The transport is `stdio`, `http`, `sse` or `unknown`. A generic URL alone can be ambiguous. An unsupported or ambiguous transport is left unknown. The inventory never infers transport from the URL's text.
- `disabled` indicates an explicit flag, a matching Claude Code opt-out in the same scope, or a literal setting that excludes the server in Gemini CLI or Qwen Code. The report does not expand wildcard rules or apply organization policy. A false value means no such marker was detected.
- `env` and `headers` indicate recognized, nonempty configuration fields only. Values, variable names, arguments, URLs, credentials and raw errors never enter the report. Interpolation inside other fields is not evaluated. Only a small set of public names is displayed verbatim. Other keys receive report-local aliases such as `Server 1`. Repeated private keys share an alias within the report. Aliases can change between inspections.

每行是一处配置声明。同名只提示进一步核对，不能判定为同一服务。用户级与 Claude Code 的项目局部声明分开统计。仅读取用户配置内的项目映射，不进入项目目录，不输出项目名或路径。无法从声明可靠判断的传输方式标为未知。

“已停用”来自明确的禁用字段、同一范围内的 Claude Code 禁用列表，或 Gemini CLI 和 Qwen Code 中明确排除该项的名称列表。其余显示“已配置”。不推算多层覆盖、通配符、企业策略、登录、权限和在线状态。环境变量与请求头仅标记是否存在已识别的非空配置字段，不展开插值。不输出参数、变量名、配置值、地址、凭据和错误原文。除少量公开服务名称外，统一显示本次报告内的编号别名，同名可在本次报告中对照。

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
