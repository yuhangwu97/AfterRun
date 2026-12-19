# 本机记忆、规则与技能 · Local memories, instructions and skills

主动盘点只读取目录项和文件元数据。确认单项预览或批量分析后，收工才会读取所选文件开头的有限文本。此功能不发送内容给模型，不创建索引文件，不执行指令或脚本，不修改文件，也不给任何文件增加整理权限。

Inventory is on demand and reads metadata only. Confirming a preview or a batch analysis allows a bounded read from the start of each selected file. This module does not send content to a model, persist a content index, execute instructions, edit files or grant cleanup permission.

[智能分析](AI-ADVICE.md)的「助手体检」可在单独确认后让模型按汇总数字排序。文档只统计记忆、指令、技能文件数和超过 90 天未改动的文件总数。文件名、路径、正文、摘录和查重结果都不会发送。

Optional [AI insights](AI-ADVICE.md) ranking requires separate confirmation. For documents, it shares only counts by type and the total unchanged for over 90 days. Names, paths, text, excerpts and repeated lines stay local.

## 提取要点与查重 · Extract & compare

在「助手体检」点击「开始体检」，然后点「提取要点与查重」。勾选 1 至 32 个不同文件并确认。只选一个文件也能提取要点，重复行需要至少两个文件才会出现。

Choose **Agent checkup → Start checkup → Extract & compare**. Select 1 to 32 distinct files and confirm. A single file yields an excerpt and headings. Repeated lines require at least two files.

也可以先用命令行盘点，将下方的 `FIRST_ID` 和 `SECOND_ID` 换成要比较的文件 ID。每个文件单独传入一次 `--id`。`--confirm` 允许读取选定内容。

For the CLI, replace `FIRST_ID` and `SECOND_ID` with IDs from the inventory. Repeat `--id` once per selected file. The `--confirm` flag permits content reads.

```sh
afterrun memories
afterrun analyze-memories --id FIRST_ID --id SECOND_ID --confirm
```

### 如何理解结果 · Reading the results

- **收工只分析明确选定的文件。** 整批只重新盘点一次，先核对全部 ID。逐个读取前后和返回前复核所选文件。ID 重复、文件消失或变化、读取失败时，收工放弃整批结果，请重新盘点后再选。核对依据是元数据指纹，多个文件之间没有原子快照。
- **摘录来自文件开头。** 每份文件沿用单项预览的 16 KiB 上限和整行遮盖。摘录取首个符合长度条件的正文行，最多 180 字符。另列最多 5 个 Markdown 标题，每个最多 180 字符。只有标题、模板或已遮盖内容时，摘录可能为空。`lines` 是预览范围内的行数，含空行和遮盖行。`redacted` 是遮盖行数。单项 `truncated` 表示预览范围被截断。
- **查重比较完整长行。** 跳过能识别的标题、文件头元数据、代码围栏及其中的内容、注释、常见模板和遮盖行。候选行至少含 8 个汉字，或至少 4 个含英文字母的词且总计至少 20 个英文字母。比较时去掉首尾空白、合并连续空白，保留大小写、标点、数字和列表标记。同一行在一个文件内只计一次。按涉及文件数从多到少列出最多 100 组。任一预览截断或重复组超限时，总体 `truncated` 为真。
- **修改前请对照上下文。** 换行、改写、复杂 Markdown 或预览范围外的内容可能被遗漏。同一句话在不同位置也可能有不同含义。分析过程只在内存中处理文本。命令行会将摘录和完整重复行写到标准输出，终端、重定向或外部日志可能保留它们。遮盖仍可能遗漏敏感信息。

- **Only selected files are analyzed.** One fresh inventory resolves all IDs before any content read. Each selected file is checked before and after reading and again before returning. A duplicate ID, a missing or changed file, or an unsafe read cancels the entire result. Refresh and reselect. Metadata checks cannot provide an atomic snapshot across files.
- **Excerpts come from the start of the file.** Each file uses the same 16 KiB preview limit and whole-line masking. The first qualifying prose line supplies up to 180 characters. Up to five Markdown headings are shown, each capped at 180 characters. An excerpt can be empty. The `lines` field counts preview lines including blank and masked lines. The `redacted` field counts masked lines. Per-file `truncated` indicates a cut preview.
- **Matching uses complete lines.** The extractor skips recognized headings, front matter, fenced code, comments, common placeholders and masked lines. A candidate needs eight Han characters or at least four words containing a total of 20 or more English letters. Matching trims and collapses whitespace while preserving case, punctuation, numbers and list markers. Each file counts once per repeated line. Results show up to 100 groups, most files first. Overall `truncated` indicates any cut preview or omitted groups.
- **Review the surrounding text before editing.** Line wrapping, paraphrases, complex Markdown and later text can escape detection. Identical wording can have different meanings in different contexts. The analysis works in memory. The CLI prints excerpts and complete matching lines to stdout. Terminals, redirection and external logs may retain them. Masking can miss private information.

## 覆盖范围 · Supported locations

下表中的 `~` 代表当前用户的主目录，`*` 只匹配一级非隐藏名称。这里只列出可能存在的本机文件。工具可能使用不同的配置目录、优先级或加载规则。

Here `~` is the current user's home. Each `*` matches one non-hidden component. An entry indicates a local file exists. A tool may use another configuration root or load a different file.

| Tool | Kind | Locations | Reference |
| --- | --- | --- | --- |
| Codex | memory | `~/.codex/memories/{MEMORY.md,memory_summary.md,MEMORY_SUMMARY.md}` and the same names under `~/.codex/memories_v2/` | [Memory layout](https://github.com/openai/codex/blob/main/codex-rs/ext/memories/templates/memories/read_path.md) · [Versioned paths](https://github.com/openai/codex/blob/main/codex-rs/memories/read/src/usage.rs) |
| Codex | instructions | `~/.codex/AGENTS.md`, `~/.codex/AGENTS.override.md` | [AGENTS.md](https://developers.openai.com/codex/guides/agents-md/) |
| Claude Code | memory | `~/.claude/projects/*/memory/*.md` | [Auto memory](https://code.claude.com/docs/en/memory#auto-memory) |
| Claude Code | instructions | `~/.claude/CLAUDE.md`, `~/.claude/rules/*.md` | [Personal instructions and rules](https://code.claude.com/docs/en/memory) |
| Gemini CLI | instructions | `~/.gemini/GEMINI.md` | [GEMINI.md](https://geminicli.com/docs/cli/gemini-md/) |
| OpenCode | instructions | `~/.config/opencode/AGENTS.md` | [Global instructions](https://opencode.ai/docs/instructions/) |
| Shared | skill | `~/.agents/skills/*/SKILL.md` | [Codex user skills](https://developers.openai.com/codex/skills/) · [Gemini CLI skills](https://geminicli.com/docs/cli/skills/) |
| Codex | skill | `~/.codex/skills/*/SKILL.md` | [Compatibility location](https://github.com/openai/codex/issues/14337) |
| Claude Code | skill | `~/.claude/skills/*/SKILL.md` | [Personal skills](https://code.claude.com/docs/en/skills) |
| Gemini CLI | skill | `~/.gemini/skills/*/SKILL.md` | [User skills](https://geminicli.com/docs/cli/skills/) |
| OpenCode | skill | `~/.config/opencode/skills/*/SKILL.md` | [Global skills](https://opencode.ai/docs/skills/) |

Codex 记忆文件布局属于实现细节，可能随版本变化。收工兼容摘要文件的两种大小写拼法，按文件身份去重。共享技能只列在 Shared 下。Claude Code 项目记忆标为 project，其他位置标为 user。不会搜索项目工作区、会话、rollout、插件、技能附件或自定义路径，也不会跟随文档中的引用。

Codex memory paths are implementation details. AfterRun supports both summary spellings and deduplicates file identities. Shared skills are listed once under Shared. Only Claude Code project memories use project scope. No worktree search, transcripts, rollout directories, plugins, skill attachments, custom roots or referenced files are included.

## 核对与限额 · Verification and limits

- 仅普通用户可用。逐级打开目录并拒绝链接，主目录及下级目录和文件须属于当前用户。只接受单链接常规文件，最大 1 MiB。最多检查 4,096 个动态目录项，返回 512 条记录。达到上限时 `truncated` 为真。缺少可选目录属正常情况，无法读取或不符合条件的条目可能增加 `skipped`。
- 列表不返回绝对路径、项目名或动态记忆和规则文件名。技能只显示通过格式和敏感词筛选的短目录名，其余使用匿名标签。ID 由相对路径和文件身份、大小、权限、修改和状态变更时间等元数据生成。预览只接受当前清单内的 ID，打开前后和读取后复核，变化时请重新盘点。
- 预览最多返回 16 KiB 纯文本，只展示所读前缀内的完整行。单行过长时预览可能为空。含 NUL 或无法按 UTF-8 解码的内容不展示。`redacted` 统计被遮盖的行数。常见密钥、凭据、私钥块、绝对路径等会触发整行遮盖。检测可能误遮或漏遮，尤其是非标准写法、拆分字段、人名、客户名和内部项目名。预览及截图仍应视作私密信息，外发前请人工复核。

- A regular user must own the home, traversed subdirectories and files. Every path component rejects symlinks. Only regular files with one link and a maximum size of 1 MiB qualify. The inventory stops at 4,096 dynamic entries or 512 results and marks `truncated`. Missing optional roots are normal. Inaccessible or rejected entries can increase `skipped`.
- The inventory omits absolute paths, project names and dynamic memory or rule filenames. Only short skill names passing format and keyword filters are displayed. Other names get opaque labels. An ID covers the relative path, file identity, size, mode and timestamps. Preview accepts only a current inventory ID and rechecks the opened file and its directory entry. Refresh after changes.
- Previews contain up to 16 KiB of plain text. A cut line is omitted, which can leave an empty preview. NUL or invalid UTF-8 in the displayed prefix prevents preview. `redacted` counts masked lines. Common keys, credentials, private key blocks and absolute paths trigger whole-line masking. False positives and missed secrets are possible, particularly for unusual encodings, split values, names and confidential project details. Review previews and screenshots before sharing.
