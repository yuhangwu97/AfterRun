# AI 编程分析 · Coding context

打开「AI 编程分析」，点击「分析本机配置」。这是独立的本机读取操作。普通磁盘扫描、定期计划、自动整理和模型分析均不会触发。离开页面或清空本页即可丢弃结果。确认查看正文后请避免共享屏幕。

| 页面 | 数字代表什么 | 怎样核对 |
| --- | --- | --- |
| 记忆文件 | 已识别的记忆文档数 | 文件可能包含多条记录。选择来源后按修改时间查看，可只看 90 天未改动的文件。 |
| 长期指令 | 已识别的用户指令与规则文件数 | 单项确认后在本机查看、筛选预览行。内容仅作参考，不能证明本次任务已加载该指令。 |
| 技能 | 在支持位置发现的 SKILL.md 数量 | 只统计具备可访问说明文件的技能。不会运行配套命令。 |
| MCP 配置 | 识别出的服务声明数 | 用户与项目作用域分别统计，显示传输、明确停用、是否有请求头或环境设置。相同公开名称仅提示核对。 |

[记忆和技能](MEMORIES.md)与 [MCP 配置](MCP-INVENTORY.md)的读取范围各自独立。[33 个空间预设](HARNESSES.md)不代表每个工具都有相同的记忆或配置格式。所选文件的预览仅显示有限的纯文本。常见凭据会被遮盖，仍可能出现个人信息或敏感业务内容。窗口失焦会收起预览。收工不会把正文、服务配置或本页结果存入数据库或发给模型。

## 如何理解连接状态

第三方服务只显示配置，不执行命令、打开网络连接或尝试鉴权。只有运行本版本 `afterrun mcp` 的本地标准输入输出会话可以登记。客户端发送初始化请求并确认完成后，收工持有一个本用户独占的空文件锁。MCP 子页约每 10 秒刷新。进程结束时系统释放锁，残留空文件不计入连接数。最多观察 64 个会话。登记时正忙、使用旧版客户端或不同本机资料目录时可能漏计。不要据此判断其他服务器是否可用。

```sh
afterrun memories
afterrun mcp-inventory
afterrun mcp-sessions
```

## English

Open **Coding context** and choose **Inspect local configuration**. The first three counts are [files](MEMORIES.md), not individual facts, loaded instructions or executed skills. Choose an item to confirm a limited local text preview. Masking is incomplete. Keep the screen private. Losing window focus closes the text. The inventory and text stay out of persisted reports and AI requests.

[MCP declarations](MCP-INVENTORY.md) show supported configurations only. The page never starts or contacts external servers. Repeated public names may be intentional. **Live AfterRun MCP sessions** counts this version's own local stdio sessions that registered after the [MCP initialization exchange](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle). A session holds one reusable empty lock file until process exit. The page refreshes the count about every ten seconds. The cap is 64. Busy profiles, other versions and unregistered clients may be missing. The commands above return file metadata, configuration summaries and an observed session count respectively.
