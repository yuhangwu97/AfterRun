# 本机记忆、规则与技能 · Local memories, instructions and skills

主动盘点只读取目录项和文件元数据。点击单项预览后，收工才会重新核对该项并读取有限的纯文本。此功能不发送内容给模型，不创建索引文件，不执行指令或脚本，不修改文件，也不给任何文件增加整理权限。

Inventory is on demand and reads metadata only. Selecting one preview revalidates the entry and reads a bounded text prefix. This module does not send content to a model, persist a content index, execute instructions, edit files or grant cleanup permission.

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
