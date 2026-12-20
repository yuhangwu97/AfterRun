<p align="center">
  <img src="src-tauri/icons/128x128.png" width="80" alt="AfterRun app icon">
</p>

<h1 align="center">AfterRun · 收工</h1>
<p align="center"><strong>Your coding agent finished. What stayed on your Mac?</strong></p>
<p align="center">
  <a href="https://yuhangwu97.github.io/AfterRun/">Product tour</a> ·
  <a href="https://github.com/yuhangwu97/AfterRun/releases/download/v0.10.1/AfterRun-0.10.1-macOS-arm64.dmg">Download DMG</a> ·
  <a href="#build-on-macos">Build on macOS</a> ·
  <a href="docs/HARNESSES.md">Supported tools</a> ·
  <a href="README.zh-CN.md">简体中文</a>
</p>

AfterRun shows what Codex, Claude Code, Cursor and other coding tools leave on your Mac. Find growing folders, review eligible files for Trash, or try lossless compression on older agent output. The first scan reads only metadata and moves nothing.

[Preview 0.10.1](https://github.com/yuhangwu97/AfterRun/releases/tag/v0.10.1) groups 18 pages into six sidebar sections. Press **⌘K** to jump straight to any page.

<p align="center">
  <a href="docs/images/forecast-en.png"><img src="docs/images/forecast-en.png" width="860" alt="AfterRun showing eight days of disk readings, a five-day forecast and a breakdown of growth by tool"></a>
  <br>
  <sub>Earlier preview with sample data · 30 GB free, down 2 GB a day. At that pace, a 20 GB alert is five days away.</sub>
</p>

<p align="center">macOS 13+ · English and Simplified Chinese · No account or telemetry · <a href="LICENSE">Apache 2.0</a></p>

## Why did free space drop after a cleanup?

Open **Disk space → Disk changes** or choose **Disk changes** from the menu bar. Scan before a build and again when it finishes. Compare free space across your startup disk, then find the project, session database or log that grew. Check process writes during the scan and see which processes still hold a writable handle to a growing file. Rewriting the same blocks can generate considerable I/O without taking much extra space.

The first run establishes a baseline. Coverage includes accessible system, app, project, temporary and swap data on the startup disk. One local baseline and the last report include selected paths. Clear both from the same page. [Coverage and CLI](docs/DISK-GROWTH.md)

| Question | Where to look |
| --- | --- |
| Which agents updated more sessions lately? | **Usage profile** compares two full weeks of last updates and shows tools active on the same dates. |
| Which project used the most tokens? | **Usage & costs →** [Project costs](docs/PROJECT-COSTS.md) separates priced and unpriced usage. Import totals or approve a one-time local read of Codex and Claude Code usage. |
| Which sessions need another look? | [Session review](docs/SESSION-LIFECYCLE.md) filters by activity, linked outputs and archive status. Mark an item to keep in mind or snooze it for seven days. Labels leave cleanup rules unchanged. |

## Gigabytes on disk and nothing to clean?

Open **Storage → Breakdown**. Separate Codex databases from conversations and visualizations, or compare Antigravity task data with its history. Check the largest item and how many bytes have been unchanged for 30 days. **View largest files** lists up to 20 names in a category and lets you reveal a file in Finder. You can investigate [protected data](docs/RULES.md#inventory) without granting permission to remove it.

**Keep the history. Measure the savings.** Open **Cleanup →** [Smart archive](docs/ARCHIVE.md), choose a category and click **Try first**. AfterRun compresses temporary copies on this Mac. The trial estimates savings without replacing originals. **Compress selected** needs a separate confirmation. Compare the reduction in file allocation with the change in free space across the volume.

**Start with Space diagnosis.** Expand Codex or Antigravity to see which databases, transcripts, generated logs, outputs and media account for the most space. Each row explains what to preserve, review, try compressing or check for cleanup. Run `afterrun diagnose` after a scan for the same breakdown.

**Choose individual tasks.** Antigravity transcripts and their chunks require at least seven idle days and separate selection. Generated logs, step outputs, Codex catalog caches and archived conversations have independent rules. Databases, active sessions and projects stay excluded. Optional [7-day review](docs/AI-ADVICE.md) shares only fixed prompts, category labels, byte totals and candidate counts. The model cannot pick files.

**Track what grows back.** In the daily report, compare compression, expansion and the net allocation change over 7 or 30 days. Growth across shared folders needs two complete scan days after the last compression.

## A day of coding at a glance

Open **AI workspace → AI daily report**. Compare storage across common folders, see task finishes and reopenings, and review AfterRun requests alongside [imported tool usage](docs/COSTS.md). Save checkup counts explicitly to compare memories, instructions, skills and MCP declarations over time. The report runs locally without a model call. **Plain text** gives you a summary to copy without file names or paths.

The menu bar lets you open AfterRun, scan now, view disk changes, open Smart archive or Settings, and quit. Alerts appear together when needed. Enable desktop notifications in **Settings** for task completions, storage warnings and scheduled results.

## Which assistant updated the most sessions?

After scanning, open **AI workspace → Usage profile**. Choose 7 or 30 days, then select Codex, Antigravity or Claude Code to see the dates and hours of its session file updates. Compare that view with disk usage, archive savings and your latest checkup. Rescan after upgrading.

Each supported primary session file contributes its last modification time once. Background writes count too. These local counts cannot measure hours worked or messages sent. No model key is required.

## Meet Agent checkup

[See a sample checkup](docs/images/checkup-en.png) · [What AfterRun checks](docs/CODING-INSIGHTS.md)

Press **⌘K**, search for **MCP**, then choose **Agent checkup**. Start a local review to spot conflicting settings, repeated service names and documents worth revisiting. Open a finding to see the matching entries.

With multiple categories, you can choose **Prioritize with AI**. You see the exact counts before sending. The model can rank up to three observed findings. AfterRun supplies the evidence and next steps locally. Memory text, server names and URLs stay on your Mac.

## Start with a question

**What grew since last week?** Filter Storage by tool and reveal folders in Finder. Explore [33 presets](docs/HARNESSES.md) or add a read-only folder in **Dev resources → Task folders → Harnesses**. Trends keeps 90 days of history and can [forecast when you’ll reach a limit](docs/FORECAST.md) after five complete observation days. Unstable trends get no date.

**Did I give two assistants the same instructions?** In [Agent checkup](docs/CODING-INSIGHTS.md), count memory files, instructions and skills. Select up to 32 files and confirm **Extract & compare**. The [local comparison](docs/MEMORIES.md) shows headings, excerpts and repeated lines from the first 16 KiB of each file. Masking can miss sensitive details. Losing focus clears batch results.

**Do both editors use the same MCP server?** [Check declarations across 14 clients](docs/MCP-INVENTORY.md). Compare targets where possible and spot missing commands or malformed URLs. AfterRun never contacts third-party servers during inspection. Only its own registered MCP sessions count as live.

| [Compare memory files](docs/images/digest-en.png) | [Compare MCP targets](docs/images/overlap-en.png) |
| :---: | :---: |
| [![Three lines repeated across sample memory and instruction files](docs/images/digest-en.png)](docs/images/digest-en.png) | [![Claude Code and Cursor declare the same service name with different targets](docs/images/overlap-en.png)](docs/images/overlap-en.png) |

Run `afterrun digest` to read local daily activity. The report lists file allocation reductions and expansion costs separately for up to 90 recent operations. To record today’s checkup counts, use `afterrun digest --capture --confirm`.

## Build on macOS

[Download the Apple Silicon DMG](https://github.com/yuhangwu97/AfterRun/releases/download/v0.10.1/AfterRun-0.10.1-macOS-arm64.dmg) · [CLI, checksums and release notes](https://github.com/yuhangwu97/AfterRun/releases/tag/v0.10.1)

Open the DMG and drag AfterRun to Applications. This preview requires macOS 13+ and is signed ad hoc without Apple notarization. macOS may block first launch. On Intel Macs, build from source.

### From source

**0.10.1 preview.** Use a regular account on macOS 13 or later with Xcode Command Line Tools, Rust and Cargo, Node.js 22.12+ and Corepack. See [local build notes](docs/VERIFICATION.md).

```sh
git clone https://github.com/yuhangwu97/AfterRun.git
cd AfterRun
corepack enable
pnpm install --frozen-lockfile
pnpm package
open target/packages
```

Open the DMG and drag **AfterRun** to Applications. The build targets your Mac's architecture, uses an ad-hoc signature and has no Apple notarization. The CLI ships in a separate archive in the same folder. For development, run `pnpm desktop` from the repository.

<details>
<summary>Upgrading an existing installation</summary>

Update the app and CLI together and rescan. Version 0.10.1 retains schema 3 for scan state and keeps compression records in a separate database. Saving preferences, protecting a group or adding a folder upgrades a 0.2.0 database to schema 3. Older binaries cannot open it.

Upgrading from 0.1.0 preserves preferences, history and tasks, clears the scan preview and prevents downgrade. To allow cleanup on a task finished with 0.1.0, review, reopen and finish it again.

</details>

## Choose what can move

Click **Scan**, compare total and eligible space, then choose files. Use **View selected** to check picks across filters and undo a selection. **Review cleanup** shows the full list before confirmation. Before each move, AfterRun rechecks identity, ownership, age and activity.

| [Cleanup rules](docs/RULES.md) | What can move |
| --- | --- |
| Manual or scheduled | Recognized old Codex desktop logs, Claude Code debug logs and recorded files from completed tasks explicitly marked disposable. |
| Manual selection only | [Specific caches](docs/CACHES.md) for npm, Cargo, Go, pip, Xcode, Chromium and Playwright MCP. Removing them may require another download or build. |
| Excluded from Trash | Chats, worktrees, checkpoints, browser profiles, custom tool folders and unrecognized files. Smart archive has a separate, manual [allowlist](docs/ARCHIVE.md). |

**Try a week of [scheduled scans](docs/SCHEDULING.md).** Choose daily or weekly scans in Settings, select **Record** and preview the impact. Background checks after quitting and automatic moves require separate opt-ins. Retention defaults to 14 days. Scan warnings block automatic moves.

**Trash still uses space.** AfterRun never empties it. Restore files or batches from **Cleanup → History** before emptying Trash. Changed files, missing folders, denied access or name conflicts may prevent recovery. Existing files are never overwritten.

## Give the next run its own folder

Extract the CLI archive and place `afterrun` on your PATH. From your project, launch an installed CLI such as Codex through the [wrapper](docs/AGENT-INTEGRATION.md).

```sh
afterrun wrap "Review a change" -- codex
afterrun digest
afterrun archive-preview --days 7
afterrun task archives
```

Tell the agent *“Put rebuildable files in the directory named by AFTERRUN_TASK_DIR. Keep code, credentials and deliverables outside it.”* The working directory stays the same. When the foreground command exits, AfterRun [archives the task’s file list](docs/ARCHIVES.md) and leaves the files in place.

The example protects files. Add `--disposable` before the task name only if all outputs can go. Cleanup still requires an uninterrupted success and the retention period. New or changed files stay protected. An empty `.afterrun-keep` protects its folder and descendants.

## More ways to investigate

- **A slow Mac** · Inspect process trees, resident memory, CPU, swap and memory pressure. Exit requests need confirmation and are limited to recognized helpers.
- **Large downloads** · Find [large files and exact duplicates](docs/ANALYZER.md). Comparing file contents requires permission. Results are read-only.
- **Docker and models** · Inspect [image references, build cache and shared model weights](docs/RESOURCES.md). Manual actions have separate checks. [Eligible standalone LM Studio GGUF files](docs/MODEL-TRASH.md) move to Trash. **[Deleting an eligible dangling Docker image](docs/DOCKER-RECOVERY.md) is permanent** and requires two confirmations.
- **Model spending** · [Track usage](docs/COSTS.md) for AfterRun requests with your own prices, or import a daily JSON report from one tool. Missing prices stay visible.
- **A second opinion** · [AI insights](docs/AI-ADVICE.md) lets you preview a summary and choose Ollama, DeepSeek, OpenAI or a compatible service. Sending requires confirmation. The model cannot move files or change settings.

<details>
<summary>Local data, privacy and uninstalling</summary>

Settings, inventory, 90 days of trends, the last 90 schedule attempts, task files, manifests, costs and recovery records live in `~/Library/Application Support/AfterRun`. Databases are unencrypted. Keep paths, task names and CLI output private. Model keys and answers stay out of the database.

Disable background scheduling and launch at login before uninstalling. Restore wanted files, expand any archives you want uncompressed and copy out task data. Keep interrupted copies in `archive-stage` for inspection. Removing the app leaves its data directory intact. Deleting that directory removes scratch files, recovery mappings and the identity records required by **Expand**.

</details>

[Architecture](docs/ARCHITECTURE.md) · [Security and recovery](SECURITY.md) · [Manual verification](docs/VERIFICATION.md) · [Contribute a tool preset](CONTRIBUTING.md) · [License](LICENSE)
