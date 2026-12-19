<p align="center">
  <img src="src-tauri/icons/128x128.png" width="92" alt="AfterRun">
</p>

<h1 align="center">AfterRun · 收工</h1>
<p align="center">See where your coding agents leave files. Keep the work you care about.</p>
<p align="center">macOS 13+ · Rust + Tauri + Vue · Apache-2.0 · <a href="README.zh-CN.md">简体中文</a></p>

AfterRun is a local Mac utility for people who code with agents. It separates storage usage from cleanup eligibility, tracks changes over time and gives each disposable task its own folder. The first scan moves nothing. Scheduling, login launch and notifications are opt-in.

![AfterRun comparing repeated lines across sample memory files](docs/images/digest.png)

*Packaged desktop app with isolated sample files. [Memory preview](docs/images/coding.png) · [MCP review](docs/images/review.png) · [Service comparison](docs/images/overlap.png) · [Space forecast](docs/images/forecast.png) · [Developer caches](docs/images/development.png) · [Duplicate comparison](docs/images/duplicates.png)*

## Get started

This is the 0.4.0 preview. Build from source on a Mac with Xcode command-line tools, Rust and Cargo (built with 1.95), Node.js 22.12+ and Corepack. Use a regular account. Do not run AfterRun with sudo.

```sh
git clone https://github.com/yuhangwu97/AfterRun.git
cd AfterRun
corepack enable
pnpm install --frozen-lockfile
pnpm package
```

Open the disk image in `target/packages`, drag **AfterRun** to Applications and launch it. The local packaging script builds for the host architecture and applies an ad-hoc signature. It does not produce Apple-notarized downloads. For development use `pnpm desktop`. Running the web server alone does not provide filesystem or process access.

**Update the app and CLI together.** Version 0.4.0 uses the same local storage format as 0.3.0. Scan again to include new tools. Saving preferences, protecting a group or registering a custom folder upgrades 0.2.0 state to schema 3. Older binaries then refuse to open it. An upgrade from 0.1.0 clears that version’s preview, keeps preferences, trends, recovery records and tasks, and prevents the 0.1.0 binary from opening the upgraded profile. Tasks finished with 0.1.0 remain protected. Review, reopen and finish one again to enable cleanup.

1. **Scan** the supported directories, select a tool in the legend and inspect its folders. Gray locks mean the row has no selectable files.
2. **Review** the eligible list and confirm the exact files. Items move to the system Trash. Storage is still in use until the items are removed from Trash. AfterRun never empties it.
3. **Recover** individual files or whole batches from History before emptying Trash. Existing destinations are never replaced. Restore can fail if the original parent is missing, the item was changed or moved, or macOS denies access.
4. **[Schedule](docs/SCHEDULING.md)** daily or weekly scans at your preferred local time. Preview the impact before saving. An optional per-user LaunchAgent runs the plan silently after you quit while signed in. Missed runs coalesce into a single check. Automatic moves require a second opt-in and skip scans with warnings.

## Connect a harness

Open **Task folders → Harnesses** to search the [33 built-in inventory presets](docs/HARNESSES.md), check their coverage and register additional read-only tool folders. The catalog lists selected data locations. A preset does not imply a full installation scan, automatic cost collection or permission to remove files.

```sh
afterrun harnesses
afterrun wrap my-task -- codex
afterrun task archives
```

Use [wrap, MCP or a dedicated task folder](docs/AGENT-INTEGRATION.md). The wrapper keeps the original working directory and [archives metadata](docs/ARCHIVES.md) for eligible files written to `$AFTERRUN_TASK_DIR` when the foreground process exits. Cleanup requires both an explicit `--disposable` and a successful exit. Existing sessions stay outside the archive.

## What can change

| Source | Inventory | Eligible for Trash |
| --- | --- | --- |
| Codex | Worktrees, chats, extensions, local data, caches and diagnostic logs | Recognized dated desktop diagnostic logs |
| Claude Code | Projects, transcripts, checkpoints, plugin data, caches and debug logs | UUID-named debug logs |
| Other harnesses and custom folders | Known data and cache locations | None |
| npm, Cargo, Go, pip, Xcode | Package and build caches | Manual review of eligible cache entries only |
| Chromium, Playwright | Browser caches and Playwright downloads | Manual review of selected HTTP cache formats only |
| AfterRun | Registered task folders | Eligible regular files in tasks marked disposable |

**Scheduled moves cover only eligible logs and finished tasks.** [Developer and browser caches](docs/CACHES.md) always require manual selection. Keep them if you plan to work offline. Browser installations, cookies and login state stay out of the cleanup list.

The default minimum age is 14 days. A task's completion and its files must both meet the limit. The engine rechecks the category, ownership, identity, age, file type and activity before moving anything. Files restored through AfterRun are excluded from future automatic moves by volume and inode. Manual selection remains possible. See the [rule catalog and its limitations](docs/RULES.md).

## Beyond cleanup

- **[Coding context](docs/CODING-INSIGHTS.md)** counts memory files, instructions and skills. Choose **Extract & compare** to review headings, excerpts and repeated lines in up to 32 selected files. The first 16 KiB of each stays local. Masking may miss private details. Review six kinds of MCP issues, matching names and comparable targets across 14 clients. Only AfterRun sessions can register a live connection count.
- **Trends** retain the last warning-free scan of each local day for up to 90 days. Compare tools and free disk space, inspect individual dates and identify folders that shrank and grew again. The [local forecast](docs/FORECAST.md) needs at least five complete observation dates. Unstable trends suppress predictions.
- **Processes** groups recognizable local processes by ancestry. Inspect resident memory, average CPU, age, system pressure and swap. An exit request is available only for a small set of verifiable helpers after confirmation. The app never purges RAM or automatically kills processes.
- **[Large & duplicate files](docs/ANALYZER.md)** ranks files in Downloads, Movies or AfterRun scratch. Only a confirmed comparison reads file contents, using hashes and a byte comparison. Results are read-only.
- **[Docker & models](docs/RESOURCES.md)** identifies unreferenced images, estimates idle build cache and shows shared model weights for Ollama, LM Studio and Hugging Face. Separate manual actions support [permanent removal of verified old dangling Docker images](docs/DOCKER-RECOVERY.md) and [recoverable moves of eligible standalone LM Studio GGUF files](docs/MODEL-TRASH.md). Neither runs on a schedule.
- **[AI insights](docs/AI-ADVICE.md)** can use an installed local model, OpenAI, DeepSeek or a compatible service. Review the message and destination before each request. The model can rank tools for review, discuss growth or suggest a schedule. It cannot trigger actions.
- **Tasks** create a private directory for each job. Only the files recorded at finish can qualify. New or changed items stay protected. A `.git`, `.hg`, `.svn` or `.afterrun-keep` marker protects the whole subtree. Keep source, credentials and deliverables outside scratch. Connect the [CLI, MCP server or coding-agent skill](docs/AGENT-INTEGRATION.md) to register disposable downloads and build products.
- **[Model costs](docs/COSTS.md)** groups AfterRun requests by provider and model, uses your prices and keeps currencies separate. Single-harness daily JSON reports are imported separately. Missing prices remain explicit.
- **Controls** include per-tool storage thresholds, low-space alerts, optional notifications, English and Simplified Chinese, automatic or fixed appearance, and a menu bar shortcut. Press ⌘1–9 to switch pages, ⌘0 for model costs and ⌘R to scan on Storage or Trends.

## Local data

AfterRun has no account, telemetry or model dependency. Standard scans use filesystem metadata. Only optional AI requests share a summary with the service you choose. Model keys and answers are never written to the AfterRun database. The private directory `~/Library/Application Support/AfterRun` stores the latest inventory, local settings, up to 90 days of aggregates, the last 90 schedule attempts, the task registry and manifests, cost records, scratch files and recovery journal. Local databases are not encrypted by the app. Paths and task names may be sensitive. Do not upload these databases or unredacted CLI output.

Before uninstalling, disable background scheduling and launch at login, recover any wanted items and export needed scratch files. Removing the data directory loses recovery mappings and scratch data. The stored app data is intentionally left in place when the app is removed.

See [security and recovery](SECURITY.md), [contributing](CONTRIBUTING.md) and [manual verification](docs/VERIFICATION.md). Source code and artwork are under the [Apache License 2.0](LICENSE).
