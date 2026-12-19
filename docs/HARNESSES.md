# Coding tool inventory · AI 编程工具目录

Run `afterrun harnesses` to list 33 built-in presets and their default home-relative directories. This command only prints the catalog. Run `afterrun scan` to measure existing directories. A preset describes selected storage locations. It cannot tell you whether the app is installed, how much of an editor's data came from AI, or how much space deletion would free.

执行 `afterrun harnesses` 可查看 33 个预设的稳定 ID、名称和相对用户主目录的默认路径。列出预设不会访问工具目录。执行 `afterrun scan` 才会统计实际存在的文件。统计范围因工具而异，不能据此判定是否已安装、编辑器中有多少数据由 AI 生成，或能释放多少空间。

**Inventory reads file metadata.** It counts allocated blocks and regular files without reading chat text, loading databases, executing plugins or following symbolic links. Group totals and root paths can appear in local reports. Treat those reports as private. Each directory and hard-linked file is counted once. Antigravity's directories are counted before Gemini CLI's parent folder. Older Gemini totals may therefore differ after an upgrade.

**扫描只读取文件元数据。** 按普通文件和已分配磁盘块统计，不读取对话正文、加载数据库、执行插件或跟随符号链接。分组汇总与根目录可能出现在本机报告中，分享前请检查隐私。目录和硬链接按设备号与文件编号去重。Antigravity 子目录优先计入自己的分组，升级后 Gemini CLI 的汇总可能因此减少。

## Original presets · 原有预设

The [compiled catalog](../crates/core/src/harnesses.rs) supplies default roots to both the scanner and the desktop/CLI catalog. The original [YAML rules](../rules/) divide these roots into groups. Only specific old diagnostic log files in the default Codex desktop and Claude Code debug locations can enter cleanup under the [existing policy](RULES.md). The other locations here are read-only.

桌面、命令行和扫描器共用[内置目录表](../crates/core/src/harnesses.rs)。原有预设仍按 [YAML](../rules/) 分组。仅默认路径下符合[既有规则](RULES.md)的部分 Codex 桌面诊断日志和 Claude Code 调试日志可进入整理预览。其余位置只读。

| ID | Tool and source · 工具与依据 | Selected storage · 统计范围 |
| --- | --- | --- |
| `codex` | [Codex](https://learn.chatgpt.com/docs/reference/troubleshooting#feedback-and-logs) | `.codex`, desktop app data and diagnostic logs |
| `claude` | [Claude Code](https://code.claude.com/docs/en/claude-directory#application-data) | `.claude`, including sessions and file history |
| `cursor` | [Cursor community](https://forum.cursor.com/t/large-library-application-support-usage/169582) | `.cursor` and `Library/Application Support/Cursor` |
| `opencode` | [OpenCode](https://opencode.ai/docs/troubleshooting/) | `.local/share/opencode` and `.cache/opencode` |
| `gemini` | [Gemini CLI](https://geminicli.com/docs/cli/session-management/) | `.gemini`, including project session data under `tmp` |

`CODEX_HOME` and `CLAUDE_CONFIG_DIR` overrides are limited to known read-only children under an absolute path inside the user's home. The catalog always shows defaults.

对 `CODEX_HOME` 和 `CLAUDE_CONFIG_DIR` 的覆盖只统计用户主目录内绝对路径下已知的只读子目录，预设列表仍展示默认路径。

## Additional read-only presets · 新增只读预设

These 28 presets never supply files for manual or scheduled removal. Paths are relative to the user's home. VS Code refers only to the named extension's `tasks` directory below `Library/Application Support/Code/User/globalStorage`. Legacy paths are included only where known. Links to issue discussions document observed layouts in specific releases.

以下 28 个预设均不提供手动或定期整理候选。路径相对用户主目录。表中的 VS Code 仅统计 `Library/Application Support/Code/User/globalStorage` 下对应扩展的 `tasks` 子目录。部分旧版路径来自官方仓库的问题记录，实际位置可能随版本变化。

| ID | Tool and source · 工具与依据 | Selected storage · 统计范围 |
| --- | --- | --- |
| `aider` | [Aider](https://aider.chat/HISTORY.html) | `.aider/caches` |
| `cline` | [Cline CLI](https://github.com/cline/cline/blob/main/docs/getting-started/config.mdx), [legacy tasks](https://github.com/cline/cline/issues/7117), [VS Code](https://github.com/cline/cline/issues/6183) | `.cline/data` → logs, sessions, db, tasks. VS Code → `saoudrizwan.claude-dev` |
| `roo` | [Roo Code](https://github.com/RooCodeInc/Roo-Code/blob/main/apps/docs/docs/advanced-usage/available-tools/skill.md), [VS Code](https://github.com/RooCodeInc/Roo-Code/issues/3080) | `.roo/skills`. VS Code → `rooveterinaryinc.roo-cline` |
| `kilo` | [Kilo Code](https://kilo.ai/docs/getting-started/settings/sandboxing), [logs](https://kilo.ai/docs/getting-started/troubleshooting/troubleshooting-extension), [VS Code](https://github.com/Kilo-Org/kilocode/issues/5475) | `.local/share/kilo` → log, repos. VS Code → `kilocode.kilo-code` |
| `continue` | [Continue](https://docs.continue.dev/troubleshooting), [sessions](https://github.com/continuedev/continue/issues/2085), [index](https://github.com/continuedev/continue/issues/778) | `.continue` → logs, sessions, index |
| `windsurf` | [Windsurf](https://docs.devin.ai/desktop/cascade) | `.codeium/windsurf/global_workflows` only |
| `copilot` | [GitHub Copilot CLI](https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-config-dir-reference) | `.copilot` → session-state, logs |
| `amp` | [Amp](https://ampcode.com/docs/customize/skills) | `.config/amp/skills` only |
| `qwen` | [Qwen Code](https://qwenlm.github.io/qwen-code-docs/en/users/features/checkpointing/) | `.qwen/tmp`, including checkpoints |
| `goose` | [Goose](https://goose-docs.ai/docs/guides/logs/) | `.local/share/goose/sessions`, `.local/state/goose/logs`, `Library/Application Support/Goose/logs` |
| `droid` | [Droid](https://docs.factory.com/harness/skills), [legacy sessions](https://docs.factory.com/sdk/typescript-migration-0-12) | `.factory` → sessions, skills |
| `pi` | [Pi](https://docs.pi.dev/latest/sessions) | `.pi/agent/sessions` |
| `openclaw` | [OpenClaw](https://docs.openclaw.ai/sessions), [logs](https://docs.openclaw.ai/logging) | `.openclaw` → agents, logs |
| `kiro` | [Kiro](https://kiro.dev/docs/troubleshooting/), [agents](https://kiro.dev/docs/cli/custom-agents/creating/) | `Library/Application Support/Kiro/logs`, `.kiro/agents` |
| `antigravity` | [Antigravity](https://antigravity.google/docs/hooks/) | `.gemini` → antigravity, antigravity-cli, antigravity-ide |
| `trae` | [TRAE CLI](https://docs.trae.cn/cli_agent-client-protocol) | `.trae/cli/sessions` |
| `zed` | [Zed](https://zed.dev/docs/macos), [database](https://zed.dev/docs/troubleshooting) | `Library/Logs/Zed`, `Library/Caches/Zed`, `Library/Application Support/Zed/db` |
| `junie` | [Junie](https://junie.jetbrains.com/docs/parameters.html), [sessions](https://junie.jetbrains.com/docs/junie-cli-demo.html) | `.junie` → logs, sessions |
| `crush` | [Crush](https://github.com/charmbracelet/crush/blob/main/docs/configuration/index.md) | `.local/share/crush` |
| `hermes` | [Hermes Agent](https://github.com/NousResearch/hermes-agent/blob/main/hermes_cli/logs.py) | `.hermes/logs` |
| `kimi` | [Kimi CLI](https://moonshotai.github.io/kimi-cli/en/configuration/data-locations.html) | `.kimi` → sessions, imported_sessions, logs |
| `vibe` | [Mistral Vibe](https://docs.mistral.ai/vibe/code/cli/configuration-reference) | `.vibe/logs` |
| `codebuddy` | [CodeBuddy](https://www.codebuddy.cn/docs/cli/codebuddy-dir) | `.codebuddy` → projects, sessions, file-history, logs |
| `iflow` | [iFlow CLI](https://platform.iflow.cn/cli/configuration/settings) | `.iflow/tmp` |
| `qoder` | [Qoder](https://docs.qoder.com/extensions/hooks) | `.qoder/projects` |
| `devin` | [Devin](https://docs.devin.ai/desktop/changelog) | `.devin/plans` |
| `openhands` | [OpenHands](https://github.com/OpenHands/docs/blob/main/openhands/usage/cli/installation.mdx) | `.openhands/conversations` |
| `auggie` | [Auggie](https://docs.augmentcode.com/cli/v0/subagents) | `.augment/agents` |

## Track another tool · 自定义工具

Use a dedicated, existing folder under one of the permitted parents. For example, if your tool keeps its cache in `~/.cache/my-agent`, run:

```sh
afterrun track my-agent .cache/my-agent
afterrun scan
afterrun untrack my-agent
```

Use a unique lowercase ID. Register one direct child of `Library/Application Support`, `Library/Caches`, `Library/Logs`, `.config`, `.local/share` or `.cache` below your home. For command-line tools you can also choose `~/.<id>/logs`, `sessions`, `cache`, `tmp` or `worktrees` under the matching hidden directory. Registration checks ownership, links, the home volume and collisions with existing presets. Choose an application-specific directory. Shared locations, credential stores and general project folders should stay outside the inventory. Removing a custom entry leaves its files and historical totals intact.

用未占用的小写工具 ID 登记以上六个位置下的直接子目录。终端工具还可选对应 `~/.<id>/` 下的 logs、sessions、cache、tmp 或 worktrees，单个 ID 对应一个目录。注册时会检查目录归属、符号链接、所在卷及与预设路径的冲突。请选择工具专属目录，避开共享位置、凭据库和项目目录。取消跟踪会保留原文件和历史汇总。预设与自定义目录都不会自动增加费用解析、进程识别或整理权限。
