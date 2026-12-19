# AI 编程分析 · Coding context

打开「AI 编程分析」，点击「分析本机配置」。这是独立的本机读取操作。普通磁盘扫描、定期计划、自动整理和模型分析均不会触发。离开页面或清空本页即可丢弃结果。确认查看正文后请避免共享屏幕。

| 页面 | 数字代表什么 | 怎样核对 |
| --- | --- | --- |
| 记忆文件 | 已识别的记忆文档数 | 文件可能包含多条记录。选择来源后按修改时间查看，可只看 90 天未改动的文件。 |
| 长期指令 | 已识别的用户指令与规则文件数 | 单项确认后在本机查看、筛选预览行。内容仅作参考，不能证明本次任务已加载该指令。 |
| 技能 | 在支持位置发现的 SKILL.md 数量 | 只统计具备可访问说明文件的技能。不会运行配套命令。 |
| MCP 配置 | 识别出的服务声明数 | 用户与项目作用域分别统计。查看待核对项、重复线索、明确停用项及本机收工会话。 |

[记忆和技能](MEMORIES.md)与 [MCP 配置](MCP-INVENTORY.md)的读取范围各自独立。[33 个空间预设](HARNESSES.md)不代表每个工具都有相同的记忆或配置格式。所选文件的预览仅显示有限的纯文本。常见凭据会被遮盖，仍可能出现个人信息或敏感业务内容。窗口失焦会收起预览。收工不会把正文、服务配置或本页结果存入数据库或发给模型。

## 两个常见问题

**同一条约定写进了哪些工具？** 进入「提取要点与查重」，选中想核对的记忆、指令或技能。可先点「核对已选」检查被筛选条件隐藏的文件。确认后，在「要点概览」看标题和首条有效摘录，在「跨文件重复行」点来源回看摘录。选中 1 到 32 份，每份只读开头 16 KiB。仅合并空白后比对符合条件的整行，不识别改写或语义冲突。窗口失焦会清除批量选择、搜索和结果，取消未确认的读取。已经开始的本机读取可能继续完成，界面会丢弃迟到结果。

**为什么两个工具里的同名服务表现不同？** 打开「MCP 配置」，按服务名筛选，展开「重复线索」。相同名称可能指向不同地址。收工只在少量能安全比对的声明之间显示目标关系。带鉴权、其他参数或无法识别的配置可能显示为不可比较。「待核对」按命中检查的声明数统计，一条声明可有多个提示。启停状态、待核对和重复线索可以重叠。搜索或选择工具会更新各项计数，展开后仍可查看本次盘点中其他工具的关联声明。

## 如何理解连接状态

第三方服务只显示配置，不执行命令、打开网络连接或尝试鉴权。活跃数仅覆盖支持会话登记、共享当前本机资料目录的 `afterrun mcp` 标准输入输出会话。客户端发送初始化请求并确认完成后，收工持有一个本用户独占的空文件锁。MCP 子页约每 10 秒刷新。进程结束时系统释放锁，残留空文件不计入连接数。最多观察 64 个会话。登记时正忙、使用不支持登记的客户端或不同本机资料目录时可能漏计。不要据此判断其他服务器是否可用。

```sh
afterrun memories
afterrun mcp-inventory
afterrun mcp-sessions
```

## English

Open **Coding context** and choose **Inspect local configuration**. The first three counts are [files](MEMORIES.md), not individual facts, loaded instructions or executed skills. Choose an item to confirm a limited local text preview. Masking is incomplete. Keep the screen private. Losing window focus closes the text. The inventory and text stay out of persisted reports and AI requests.

Choose **Extract & compare** and review the selection before reading. Select 1–32 files. The app compares qualified whole lines within the first 16 KiB per file and shows each source. Wording changes can go undetected. Focus loss clears the batch selection, search and results. A read already in progress can finish, but the page discards the response.

[MCP declarations](MCP-INVENTORY.md) show supported configurations only. The page never starts or contacts external servers. **Review** counts declarations with one or more issues. **Overlap** shows repeated names and matching targets where comparison is possible. Filters change the counts while expanded details still reference the full inventory. Review, overlap and disabled counts can intersect.

**Live AfterRun MCP sessions** counts local AfterRun stdio sessions using the same profile that registered after the [MCP initialization exchange](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle). A session holds one reusable empty lock file until process exit. The page refreshes the count about every ten seconds. The cap is 64. Busy profiles and unregistered clients may be missing. The commands above return file metadata, configuration summaries and an observed session count respectively.
