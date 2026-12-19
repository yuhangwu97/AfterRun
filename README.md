<p align="center">
  <img src="src-tauri/icons/128x128.png" width="92" alt="AfterRun">
</p>

<h1 align="center">AfterRun · 收工</h1>
<p align="center">See where your coding agents leave files. Keep the work you care about.</p>
<p align="center">macOS 13+ · Rust + Tauri + Vue · Apache-2.0 · <a href="README.zh-CN.md">简体中文</a></p>

AfterRun is a local Mac utility for people who code with agents. It separates storage usage from cleanup eligibility, tracks changes over time and gives each disposable task its own folder. The first scan moves nothing. Scheduling, login launch and notifications are opt-in.

![AfterRun developer cache overview with an isolated sample home directory](docs/images/development.png)

*Real desktop window with sample files. The volume’s free space is a point-in-time measurement. [See a duplicate comparison](docs/images/duplicates.png).*

## Get started

This is the 0.2.0 preview. Build from source on a Mac with Xcode command-line tools, Rust and Cargo (built with 1.95), Node.js 22.12+ and Corepack. Use a regular account. Do not run AfterRun with sudo.

```sh
git clone https://github.com/yuhangwu97/AfterRun.git
cd AfterRun
corepack enable
pnpm install --frozen-lockfile
pnpm package
```

Open the disk image in `target/packages`, drag **AfterRun** to Applications and launch it. The local packaging script builds for the host architecture and applies an ad-hoc signature. It does not produce Apple-notarized downloads. For development use `pnpm desktop`. Running the web server alone does not provide filesystem or process access.

**Update the app and CLI together.** Scan again to include new tools. An upgrade from 0.1.0 clears that version’s preview, keeps preferences, trends, recovery records and tasks, and prevents the 0.1.0 binary from opening the upgraded profile. Tasks finished with 0.1.0 remain protected. Review, reopen and finish one again to enable cleanup.

1. **Scan** the supported directories, select a tool in the legend and inspect its folders. Gray locks mean the row has no selectable files.
2. **Review** the eligible list and confirm the exact files. Items move to the system Trash. Storage is still in use until the items are removed from Trash. AfterRun never empties it.
3. **Recover** from History before emptying Trash. Existing destinations are never replaced. Restore can fail if the original parent is missing, the item was changed or moved, or macOS denies access.
4. **Schedule** daily scans at 09:00 or weekly scans on Mondays at 09:00 local time. Keep AfterRun running in the menu bar or enable launch at login. The next launch catches up once after missed runs. Automatic moves require a second opt-in and skip scans with warnings.

## What can change

| Source | Inventory | Eligible for Trash |
| --- | --- | --- |
| Codex | Worktrees, chats, extensions, local data, caches and diagnostic logs | Recognized dated desktop diagnostic logs |
| Claude Code | Projects, transcripts, checkpoints, plugin data, caches and debug logs | UUID-named debug logs |
| Cursor, OpenCode, Gemini CLI | Known data and cache locations | None |
| npm, Cargo, Go, pip, Xcode | Package and build caches | Manual review of eligible cache entries only |
| Chromium, Playwright | Browser caches and Playwright downloads | Manual review of selected HTTP cache formats only |
| AfterRun | Registered task folders | Eligible regular files in tasks marked disposable |

**Scheduled moves cover only eligible logs and finished tasks.** [Developer and browser caches](docs/CACHES.md) always require manual selection. Keep them if you plan to work offline. Browser installations, cookies and login state stay out of the cleanup list.

The default minimum age is 14 days. A task's completion and its files must both meet the limit. The engine rechecks the category, ownership, identity, age, file type and activity before moving anything. Files restored through AfterRun are excluded from future automatic moves by volume and inode. Manual selection remains possible. See the [rule catalog and its limitations](docs/RULES.md).

## Beyond cleanup

- **Trends** retain the last warning-free scan of each local day for up to 90 days. Compare tools and free disk space, inspect individual dates and identify folders that shrank and grew again. More than one observed day is needed.
- **Processes** groups recognizable local processes by ancestry. Inspect resident memory, average CPU, age, system pressure and swap. An exit request is available only for a small set of verifiable helpers after confirmation. The app never purges RAM or automatically kills processes.
- **[Large & duplicate files](docs/ANALYZER.md)** ranks files in Downloads, Movies or AfterRun scratch. Only a confirmed comparison reads file contents, using hashes and a byte comparison. Results are read-only.
- **[Docker & models](docs/RESOURCES.md)** identifies unreferenced images, estimates idle build cache and shows shared model weights for Ollama, LM Studio and Hugging Face. Both reports are on demand and read-only.
- **[AI insights](docs/AI-ADVICE.md)** can use an installed local model, OpenAI, DeepSeek or a compatible service. Review the message and destination before each request. The model can rank tools for review, discuss growth or suggest a schedule. It cannot trigger actions.
- **Tasks** create a private directory for each job. Only the files recorded at finish can qualify. New or changed items stay protected. A `.git`, `.hg`, `.svn` or `.afterrun-keep` marker protects the whole subtree. Keep source, credentials and deliverables outside scratch. Connect the [CLI, MCP server or coding-agent skill](docs/AGENT-INTEGRATION.md) to register disposable downloads and build products.
- **Controls** include per-tool storage thresholds, low-space alerts, optional notifications, English and Simplified Chinese, automatic or fixed appearance, and a menu bar shortcut. Press ⌘1–9 to switch pages and ⌘R to scan on Storage or Trends.

## Local data

AfterRun has no account, telemetry or model dependency. Standard scans use filesystem metadata. Only optional AI requests share a summary with the service you choose. Model keys and answers are never written to the AfterRun database. The private directory `~/Library/Application Support/AfterRun` stores the latest inventory, local settings, daily aggregates, task registry, scratch files and recovery journal. Paths and task names may be sensitive. Do not upload these databases or unredacted CLI output.

Before uninstalling, turn off launch at login, recover any wanted items and export needed scratch files. Removing the data directory loses recovery mappings and scratch data. The stored app data is intentionally left in place when the app is removed.

See [security and recovery](SECURITY.md), [contributing](CONTRIBUTING.md) and [manual verification](docs/VERIFICATION.md). Source code and artwork are under the [Apache License 2.0](LICENSE).
