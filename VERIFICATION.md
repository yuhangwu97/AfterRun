# AfterRun · Local release checks

Observed on 19–20 December 2026 on an Apple Silicon Mac, macOS 27.0, Xcode 27.3, Rust 1.95.0, Node 22.22 and pnpm 10.28.2. This is a record of manual checks and static compilation. Synthetic samples used dedicated temporary home directories. System Trash remained shared, and only our own sample items were moved and recovered.

## 0.10.1 · Compact navigation

- Opened all six sidebar sections and used ⌘K with the English search term `profile` in the Chinese interface. At 830 × 600, the AI workspace displayed all five tabs. Switched between the profile and daily report and checked that the local storage hint fit on one line.
- Checked the six actions in the macOS menu bar with no pending alerts. Selecting Disk changes opened the saved report in the Disk space section.
- With the scan writer lock held in a disposable profile, the packaged CLI could still read the previously completed report. The installed app also displayed the saved startup disk scan.
- Rust formatting, release Clippy with warnings denied, Vue type checking and packaging passed. Verified the arm64 checksums, DMG integrity and ad-hoc signatures, and compared the installed bundle with the mounted image.

## 0.10.0 · Disk changes, project costs and session review

- Compared two manual startup disk scans on Apple Silicon. Checked sample coverage, matched file changes against writable handles, and compared process write intervals with free-space readings. The packaged CLI read back the saved report unchanged. The installed app opened the result, displayed both detail tabs and preserved the previous report after cancelling a new scan.
- Used a disposable profile for project accounting. An import of 2,000 tokens covered 1,500 priced tokens. Reimporting replaced both rows without duplication. Clearing removed the imported totals. A repeated cumulative Codex snapshot counted once, and separate Claude Code usage included cache creation and reads. With a protection marker at the Codex root the packaged CLI skipped that tool.
- Reviewed metadata for three supported tools in a disposable profile. A seven-day review persisted across CLI invocations and could be removed. On the installed app, inspected profile insights, filtered and expanded a session, and dismissed the local usage consent dialog without parsing personal logs.
- Rust formatting, release Clippy with warnings denied, Vue type checking and local packaging passed. Verified the arm64 checksums, DMG integrity, mounted application and strict ad-hoc signatures. The installed executable matched the image.

## 0.9.1 · Background archive contention

During a two-minute CLI trial on 780 synthetic files in a private profile, the installed app showed a background task at startup and after the next scheduler tick. No schedule error appeared. The overview loaded without manual intervention after the lock was released. The separate due-only entry point exhausted its bounded retries during contention and exited successfully on a later invocation after release. The sample had no compressed-file records, exchanges, archive writes or schedule attempts. The regular profile reopened on the usage view.

## 0.9.0 · Usage profile and Apple Silicon preview

- On a disposable home directory, the packaged CLI counted one Codex rollout, one Antigravity conversation database and one Claude Code primary session. The archived copy, compressed copy, database sidecar and nested subagent file did not add to the counts. Local dates and hours matched the sample metadata.
- Opened the installed desktop app against that isolated profile. The seven-day view showed two files and the 30-day view showed three. Selecting Codex narrowed the chart to one day. Clearing the filter restored the three-day distribution.
- Started the installed app against the regular local profile during a separate CLI archive. It showed a background operation message instead of the operating system's lock error. No write was retried.
- Checked Rust formatting, release Clippy with warnings denied, Vue types, production packaging, checksums, the mounted image and ad-hoc signatures. The installed executable matched the arm64 DMG. The English download page at 1280 pixels and Chinese page at 390 pixels showed the architecture, Apple notarization notice and release links.

## 0.8.1 · Large archive batches

- Opened a disposable profile containing 2,003 synthetic transcript chunks with the packaged CLI. The first and second batches contained 2,000 and 3 files. A trial pairing the first batch with the second batch's stamp was refused. Only the second batch was compressed. Expanding those three files restored their allocation and left no pending exchange or expansion candidates.
- In the app installed from the arm64 DMG, selected a category on the first batch, advanced to the second and returned. The selection was cleared, the notification appeared and the action bar showed zero selected both ways. Inspected the expansion preview against the ledger without expanding the user's files.
- Rust formatting, release Clippy with warnings denied, Vue type checking, production packaging, SHA-256 checks and ad-hoc signature verification passed. The installed application matched the mounted image. The active executable was mapped from Applications.

## 0.8.0 · Diagnosis, task archives and savings

- Opened Storage Diagnosis from the menu bar on the installed arm64 build. Inspected the combined view and tool filters, expanded the Antigravity breakdown at 830 × 600, and opened the seven-day ranking preview. A temporary local model received category totals only. The app rejected an incomplete ranking and accepted a complete one.
- Reviewed seven-day history candidates without changing real conversations. Selecting a single idle task narrowed the archive preview to its files. Clearing that selection brought the count back to zero. The preview distinguished the full candidate count from the batch limit.
- With the packaged CLI and a disposable profile, checked the seven-day minimum, a database with a live sidecar, unrelated JSONL files and a single selected task. Packed and expanded a synthetic transcript and its chunk. All sample hashes matched afterward and the exchange queue was empty.
- On this Mac, rechecked the allocated blocks and SHA-256 of every newly compressed generated log and step output. The expansion preview matched the combined ledger after restart. Verified separate file savings and whole-volume change. Switched between 7 and 30 days on the daily report and confirmed growth was withheld with only one comparable day.
- Rust formatting, release Clippy with warnings denied, Vue type checking, production packaging, checksums and deep strict ad-hoc signature verification passed. The running executable matched the app installed from the mounted DMG.

## 0.7.1 · Installed desktop and menu bar

- The local arm64 DMG and CLI archive passed checksum checks. The app copied from the mounted DMG matched the build and installed bundle. The active process mapped the installed executable. The app was signed ad hoc. Rust formatting, release Clippy with warnings denied, Vue type checking and the production build passed.
- The desktop loaded an existing 0.7.0 receipt. The earlier, explicitly approved seven-day compression covered generated task logs, step output and catalog cache. All recorded files were readable and matched their stored SHA-256 digests. Archived conversations were excluded. The **Expand** preview matched the count in the ledger. The user's files stayed compressed.
- On this Mac the allocation read after closing the files differed from the sum captured on open descriptors. Version 0.7.1 rechecks the allocation after the rescan for new operations. In a separate disposable profile, the packaged CLI compressed a synthetic catalog from 7,372,800 allocated bytes to 385,024. The file block count, receipt and expansion preview agreed. Expanding it restored the original allocation, SHA-256 and modification time. No exchange or compressed-file records remained in that profile.
- At the original window size and at 830 × 600, inspected archive sizes, low-benefit files and expansion totals. Closed the window and reopened it on the daily report via the status item. The same process stayed active.
- Canceled both **Quit AfterRun** and **Scan now** from the menu with a pending settings edit. The draft survived, the scan time stayed unchanged, and reverting the edit preserved the saved preferences. A subsequent scan opened Storage and refreshed the time, totals and threshold warning in the menu. Clicking that warning opened Trends.

## 0.7.0 · Smart archive, daily report and menu bar

The arm64 DMG mounted read-only. Both the app and its copy passed deep strict ad-hoc signature checks. The CLI extracted from the package matched the executable used for local checks, SHA-256 `60b653efd071f31bb450a05ddd4f2be37eacc275f1c8f980ea62c7b03bfb8cf7`. The packaged app exited cleanly in headless due-only mode with a disposable manual profile. Rust formatting, release Clippy with warnings denied, Vue type checking, the Vite production build and the package checksums passed.

| Manual check | Result |
| --- | --- |
| Try all four categories in a disposable profile | Four 12 MiB synthetic inputs were measured on private copies. A separate transcript stayed outside the plan. |
| Keep a sample step output open in another process | The operation skipped it. Adding a directory protection marker invalidated an existing preview. |
| Compress one 192 MiB repeated-text fixture on a dedicated APFS volume | Allocation fell from 201,326,592 to 1,753,088 bytes. The app and the volume's free block count both showed 199,573,504 bytes gained. This deliberately compressible sample does not predict savings on other files. |
| Read and expand the file through a fresh CLI process | The SHA-256, modification time and a custom extended attribute matched the original. The restored file used 201,326,592 bytes. |
| Compare ordinary and shared storage | With clones or concurrent writes, free space could move differently from allocated file size. Both numbers are shown separately. |
| Review categories with a local Qwen2.5 0.5B model | An answer echoing sizes was rejected. Short category letters produced a complete ranking. No file details were included, and the model could not initiate compression. |
| Record and reopen the daily report | A synthetic instruction and an MCP declaration remained counted after restart. Compression and expansion totals were reported separately. Trial work contributed neither. |
| Read the Chinese product page | Desktop and mobile layouts were inspected at 1280 and 390 pixels. The archive and daily report help sections opened. |

## 0.6.0 · Storage breakdown

On Apple Silicon, the 0.6.0 DMG mounted read-only. Both the application and its copy passed deep strict ad-hoc signature checks. The CLI from the archive matched the built executable, SHA-256 `4ffb07cc025764a39e73e9cc33b50b7179b21f0738f4140b8ac5947ad67a37d5`. Archive checksums, Rust formatting, release Clippy with warnings denied, Vue type checking, Vite bundling and native linking passed.

| Manual check | Result |
| --- | --- |
| Open a 0.5.1 sample inventory with an empty log and a 6 MiB log | The old scan contained both files. The new reader showed only the allocated log at the same timestamp. Schedule preview counted one file and 6,291,456 bytes. |
| Open another old profile with just one eligible, zero-block log | No files were offered on upgrade, schedule preview or rescan. The file still counted in the inventory. Cleanup advice declined the empty batch and the model ledger stayed at zero requests. |
| Open the desktop breakdown with synthetic tool folders | The Antigravity sample showed 40 MiB in task data and 8 MiB in conversations. The Codex sample separated a database sidecar, visualizations, archives, diagnostic logs and other outputs. The log review opened with nothing selected. |
| List the largest files in the sample task category | The [local sample](images/usage-zh.png) showed a 40 MiB file. Its allocation also appeared under 30 days unchanged. File contents were not read. |
| Reveal a sample file in Finder | AfterRun hid the names when the window lost focus. The final selection in Finder was not inspected. |
| Follow local advice and review duplicate MCP names | Returning from storage details restored the advice view. The shared-name filter showed exactly two of three sample declarations. |
| Upgrade the installed 0.5.1 app and rescan on this Mac | The zero-byte suggestion disappeared before the rescan. The new breakdown matched both the file count and allocated bytes of the inventory. The schedule stayed manual. No personal files were moved and no model was contacted. |

## 0.5.1 · Agent checkup and safer cleanup

The Apple Silicon disk image mounted read-only and identified itself as 0.5.1. Both the mounted app and its copy passed deep strict ad-hoc signature checks. Both distribution archives matched the checksum manifest. The extracted CLI signature verified and its SHA-256 matched the release binary, `9d8cd6da9537e7966d2f5d934b71903ba2a863fbe1d10b7a1626e3847cbf4642`. Rust formatting, release Clippy with warnings denied, Vue type checking, Vite bundling and the native build passed.

| Manual check | Observed result |
| --- | --- |
| Read [Storage](images/storage-en.png) and the [forecast](images/forecast-zh.png) | The sample profile showed 125 MB of tool data and 27.3 MB eligible. With eight synthetic free-space readings, 30 GB left and a daily decline of 2 GB, the 20 GB boundary appeared five days out. |
| Select a sample log, switch to Browsers, then open View selected | One file remained selected outside the filter. Clearing and reselecting it changed the count between zero and one. After clearing it, Review cleanup was disabled. No files were moved. |
| Open [Agent checkup](images/checkup-en.png) with seven sample declarations | Two memory files, one instruction, one plain HTTP warning, four declarations with overlap and one disabled declaration. Opening the HTTP finding filtered to one of seven. Prioritize with AI opened the form without sending. [Chinese view](images/checkup-zh.png) |
| Confirm a CLI checkup against local Ollama with Qwen2.5 0.5B | With four candidate categories, the model selected non-loopback HTTP, shared names and shared targets. The app supplied counts of 1, 4 and 2. The usage ledger increased by one request, with 164 input and 9 output tokens. |
| Change only a private MCP address between preview and confirmation | Despite unchanged category counts the CLI rejected the old preview. The usage ledger stayed at three entries in this separate profile. A fresh preview and confirmation succeeded with two categories and no disk scan. An empty profile and a single category do not need an AI ranking. |
| Add a keep marker above an eligible directory, including after a scan | An ancestor marker excluded a Claude Code log. A dangling keep marker excluded a Codex log. The old preview moved zero files and the sample stayed in place. A protected task directory contributed no eligible manifest entries. |
| Simulate an interrupted restore in a temporary journal | A row marked as restoring with the original file back in place showed restored in history and detail. A same-name replacement with a different identity showed unavailable. This simulated a journal state, not a forced crash. |

The UI screenshots use an isolated desktop build with its own identifier, a sample home guard, no singleton forwarding and no scheduler. The packaged CLI was checked separately. An earlier 0.5.0 desktop verification attempt forwarded to the normal profile and started one read-only metadata scan. It may have updated local scan history. No real files were moved or deleted, no model was contacted and no screenshot from that profile was used. Always verify the process and profile before interacting. A different HOME alone does not isolate a running desktop instance.

The 0.5.1 package is locally signed. Apple notarization, Intel execution and a fresh-machine install remain unverified. There was no live Docker removal, model deletion, cloud request or background registration in this round.

## 0.4.0 · Local file comparisons and MCP review

On 20 December the arm64 disk image verified and mounted read-only. Its application reported 0.4.0 and passed deep, strict ad-hoc signature verification both on the image and after copying. The CLI extracted from the archive passed signature verification and matched the release binary, SHA-256 `1b92d6f64b212d76c551a8ebc5c889f8bd9a202f0cdaaa497ae50a8d16c2176f`. Both archives matched the build manifest. Rust formatting, release Clippy with warnings denied, Vue type checking, Vite bundling and desktop linking passed.

| Manual action in an isolated profile | Observed result |
| --- | --- |
| Open the packaged Mac app, inspect configuration and confirm five files | Two memory files, two instructions and one skill. The [overview](images/overview.png) showed headings, one masked line in the Codex memory and no excerpt for a title-only skill. |
| Compare the five files, open one source and return | [Three matching lines](images/digest.png) across pairs of files. Source navigation returned to the comparison. A bullet and plain prose with the same wording stayed separate. |
| Review four MCP files in the desktop app | Eleven declarations, [three to review](images/review.png), ten with overlapping names or targets, one disabled and zero registered sessions. Filtering for `time` showed [two declarations with different targets](images/overlap.png). |
| Compare CLI output for six configuration files | 21 declarations exercised all six diagnostic codes. Matching public addresses and launch commands shared comparison numbers. A header-bearing entry had none. HTTP to a literal external host was flagged even with a variable in the query. A dynamic host was left undecided. |
| Request file reads with missing confirmation, repeated IDs or a modified file | Missing confirmation exited with code 2. Either invalid selection exited with code 1, returning no excerpts. 32 distinct files worked. A selection of 33 was rejected. |
| Read two documents with mock multiline credentials in YAML and Markdown | Eight lines per document were masked. Only the public final line appeared in excerpts and matches. Other formats may escape masking. |
| Check limits and file identity | Symbolic and hard links stayed out of the inventory. A 17,063-byte sample returned its first complete line and a truncation flag. Two files containing 105 distinct matching long lines produced 100 matches and a partial-results flag. |
| Open a profile created with the packaged 0.3.0 CLI using the 0.4.0 CLI | Latest scan ID, existing task ID and manual cadence were unchanged. The state schema remained at version 3. |

These observations used sample documents and configurations. No third-party MCP service, real memory collection, live cleanup or installed schedule was used for this release check. This build is locally signed and has no Apple notarization.

## 0.3.0 · Coding context, automation and recovery

The disk image mounted read-only and reported version 0.3.0. The app passed a deep strict ad-hoc signature check. The extracted CLI matched the signed release executable, SHA-256 `c2ec248f7113db17561a8bef60afe7ededf47b1b2c93c088eee5ba8212057a9a`. DMG and CLI archive checksums matched the manifest. Rust formatting, release Clippy with warnings denied, TypeScript checking, web bundling and native linking completed. These are local observations, with no automated tests.

| Manual action | Observation |
| --- | --- |
| Open an isolated 0.2.0 profile and preview policy changes | The existing inventory ID survived. The 14-day preview counted 20,971,520 bytes of logs, the 7-day version 24,117,248 bytes. The 23,068,672 manual-only bytes stayed separate. Saving Claude debug protection preserved its 12,582,912 bytes in the report and removed its candidates. The prior preview and old binary were rejected. |
| Move two logs, recover only item 2 and try again | Item 1 remained recoverable. The repeated restore was refused. Recovering item 1 left zero pending. A later automatic preview skipped a restored log. |
| Select Thursday at 14:35 with a seven-day retention override | The clock resolved to the next Thursday at 14:35 local time. Repeated CLI due checks on an overdue daily plan produced one attempt. |
| Run the extracted app with `--run-due-only` in a separate profile | With background disabled, an overdue plan stayed untouched. With permission set in the sample database and automatic moves disabled, two successive invocations produced one new background record and zero moves. Disabling it again prevented another overdue run. This simulated the launch entry point without installing a real login job. |
| Create a task, finish, reopen and finish again | Two registered files totalling 3,145,728 bytes. A hidden environment file stayed out. The original archive remained available and the next completion had sequence 2. |
| Run foreground commands with and without disposal permission | A normal success, a failure returning 17, a missing executable returning 127 and a terminated child returning 143 all remained protected. Only an explicitly disposable successful command registered a member for later cleanup. |
| Inspect 33 tool presets and a custom tool | The Copilot CLI, Pi, OpenClaw, Gemini CLI, Antigravity and custom sample groups counted 2,097,152 bytes each and zero eligible bytes. Nested Gemini directories counted once. Traversal and symlink registrations failed. Untracking preserved the original file. |
| Read the local memory and MCP inventory | Four memory files, three instruction files, one skill and six declarations from four sample configurations. One declaration was marked disabled. A private name shared across two other sample clients received the same alias. Links did not yield previews or parsed configuration. The local stdio server registered zero sessions after the initialize reply, one after the client notification and zero after disconnect. |
| Inspect a confirmed DeepSeek request using synthetic inventory | 84 uncached input, 0 cache hits and 7 output tokens. The estimate stayed unknown without prices. Temporary sample rates of USD 2, 1 and 8 per million tokens produced 0.000224 USD. This is arithmetic validation only. The rates were removed. |
| Import two synthetic daily rows twice | Preview left the report empty. The second confirmed import replaced two rows. Total stayed 300 tokens and USD 3.25. Missing price stayed null. Mixed-agent and explicitly non-USD reports were rejected. |
| Inspect local Docker without modifying resources | The final OrbStack API 1.50 observation found four images and zero removal candidates. A protected image could not proceed. A TCP override failed. No Docker images, volumes or containers were created or removed. Permanent deletion remains unexercised. |
| Inspect a small synthetic GGUF v3 fixture | A keep marker blocked confirmation. Changing the file's timestamp blocked another attempt. After a fresh preview one file moved to Trash and was restored. Token reuse was refused. No user model was modified. |

The [local preview](images/coding.png) displayed a fixture's plain text and masked the sample API key line. The [MCP configuration screen](images/mcp.png) showed a repeated name across two tools, one disabled declaration and one initialized local AfterRun session. The sample configurations contained placeholders. No external servers were contacted.

The [schedule preview](images/schedule.png) showed two 14-day logs totalling 21.0 MB, 23.1 MB of separate manual caches, automatic moves off and a draft Monday 09:00 occurrence. The draft was discarded. The desktop also showed 33 tool presets, two task archives, the unpriced DeepSeek request and three imported daily rows with 388 tokens, one unpriced row and a partial USD 3.25 estimate.

The [forecast screen](images/forecast.png) used eight explicitly constructed daily observations. Free space fell from 44 GB to 30 GB. The displayed pace was −2 GB per day, reaching 20 GB in five days. A Codex series at 7.60 GB growing by 800 MB per day reached its 10 GB threshold in three days. These are illustrative observations, unrelated to the actual free space on the test machine.

## 0.2.0 · Tools, analysis and opt-in AI

The mounted DMG reported version 0.2.0. Its application and the extracted arm64 CLI passed local signature verification. Both archives matched the build manifest. The packaged CLI matched the signed release executable, SHA-256 `78205d66dbd00ab3a7990a2d2c7b45a71f1112454a098a1d49544f94fffee992`. The build completed Rust formatting and release Clippy with warnings denied, Vue type checking, Vite bundling and native linking.

| Manual check | Observation |
| --- | --- |
| Scan a dedicated home with seven cache types and two diagnostic logs | Nine selectable files, 37,748,736 bytes out of 61,865,984 bytes tracked. Worktrees, browser downloads, pip wheels and unrecognized entries stayed out of the selection. |
| Make the sample schedule overdue, run twice, then restore | Only two logs moved, 12,582,912 bytes. No second batch was due. Both files were restored. No developer or browser cache moved. |
| Explicitly select a Go build entry and a Chromium HTTP entry | Both moved, 5,242,880 bytes. Both restored. Zero outstanding items across the two successful batches. |
| After a fresh preview, add a Go directory keep marker, a Chromium singleton lock and an Xcode module lock | All three requested moves were refused. A new preview excluded the three entries. |
| Inspect Downloads at 100 MB, then allow comparison | Large-file inventory returned four entries and read zero content bytes. Duplicate mode read 529,530,880 bytes and returned exactly the identical pair. A different file of the same length, a hard link and protected paths did not join that group. |
| Inspect the local OrbStack engine | Engine API 1.50 reported four images, three running containers, one unreferenced image and eight cache records at observation time. A TCP override was rejected. No Docker state changed. |
| List a local GGUF and two sample Ollama manifests pointing at one blob | Three model rows, 495,603,712 allocated bytes total. Shared 4,194,304 bytes counted once. No missing entries. |
| Confirm a local Chat Completions request to a dedicated Ollama service | Qwen2.5 0.5B Instruct returned real output. An earlier free-text answer misread the disk size. Cleanup now accepts only recognized candidate names in the returned order and fills amounts and rules locally. A changed port invalidated confirmation. Growth analysis was also exercised. |
| Read the process report | System memory, pressure, swap and process rows were available. No exit request was sent. |

The packaged desktop showed all five tools in [Developer caches](images/development.png). Its [duplicate report](images/duplicates.png) correctly showed two pairs. In this separate sample home the copies of the hard-linked pair were independent files with different inodes. The CLI home retained the original hard link, so it reported one pair.

The desktop returned [a local recommendation](images/advice.png) via Ollama. It reported 19.9 MB eligible for developer caches and 5.24 MB for browser caches. The local model tab showed 496 MB total, including 4.19 MB shared by two model rows.

With explicit permission, the CLI used the same native advice path as the desktop for four live DeepSeek Flash requests. Only synthetic data was used, including a simulated 24-hour baseline and a sample disk of 256 GB with 40 GB free. Growth reported +8.39 MB for Codex and +2.10 MB for Go. Cleanup ranked Codex, Cargo and npm. Schedule returned a daily scan, 14-day file retention and 20 GB alert. The reply confused file retention with trend history, so the final prompt distinguishes them. The packaged CLI then requested the revised plan. It suggested weekly scans, 14 days and 20 GB. The isolated schedule remained daily before and after the request. No model setting was applied. The final [desktop preview](images/deepseek.png) showed the DeepSeek endpoint, prefilled Flash model and exact tool summary with an empty key field and disabled send button. Cloud key entry in the desktop, OpenAI and arbitrary compatible providers were not exercised. Missing cloud input and a key flag on loopback were refused. A growth request without history was blocked before sending.

Ranking quality and free-text growth and schedule advice depend on the chosen model. Sample measurements indicate scope and observed behavior, not a guaranteed amount of reclaimed space.

## 0.1.1 · Upgrade, cleanup and recovery

The release archive contained the same arm64 CLI used for these manual checks. Its SHA-256 digest was `f70a182f0a6ea11ab7f59218a3be6a8c04aed15173309a0bf5277c667e2ef983`. The DMG and CLI matched the package manifest. The mounted app reported 0.1.1 and passed local signature verification. Both binaries use ad-hoc signing.

The desktop picked up a new CLI task when the window returned to the foreground, without a new scan. An initial click on Finish was inconclusive. On the rebuilt DMG copy, the [task](images/task-finished.png) showed an abbreviated home path and moved to Finished after the confirmation dialog.

The isolated desktop scan found 55,574,528 bytes of tracked storage, including 13,631,488 eligible bytes. Only one Codex sample was selected. The [move receipt](images/history-0.1.1.png) and [restored receipt](images/history-restored.png) matched the CLI journal. The file returned to its original path with the original inode and 8,388,608 bytes. One item moved, one was restored, zero were outstanding and no errors were reported. The measured volume free space changed by −40,960 bytes during the move.

| Manual action in a disposable profile | Observed result |
| --- | --- |
| Open a profile created with 0.1.0 and one previously eligible scratch file | Preserved its task and daily point, invalidated the preview and kept the original file ineligible. The old CLI declined to open the upgraded database. |
| Reopen and finish that task, then simulate an elapsed retention period in the isolated registry | One candidate appeared. Reopening withdrew it and changed the preview identifier. |
| Finish a folder with a Git directory, a worktree-style Git file, a keep marker, a hidden file and three disposable files | Three file identities were registered. Changing one file without changing its length or final modification date and copying another with an old date left two eligible out of ten files counted. |
| Add a keep marker after preview, then explicitly request that item | Zero moved. The five-byte original stayed in place. |
| Set a past due date with automatic moves enabled in the isolated profile | Only the remaining unchanged file moved. A second due check returned no work. Restore returned the 13-byte file. |
| Move a Claude log, change the shell's config directory and temporarily remove the original parent | Recovery reported the missing directory and preserved the Trash item. Restoring the parent allowed recovery to the default path with the original inode and size. The next scheduled scan saw the log and left it alone. |
| Scan with an out-of-scope Codex home override | The preview included a warning and the prior complete daily reading was retained. |
| Make the isolated task registry unavailable during a due scan, then put it back | The due date stayed unchanged. A fresh CLI process saw the interrupted attempt. Retrying advanced the schedule once and cleared the warning. |
| Create an MCP task and mark it disposable after adding one file | The task registered one identity. The server rejected an unrelated task ID. |

Past dates were set only in disposable profiles. These checks do not simulate long-term operation or an actual period of sleep.

## 0.1.0 · Desktop

- Started the real Tauri application with a clean profile. The [welcome screen](images/welcome.png) remained idle until the user selected Scan.
- The [storage screen](images/storage.png) reported 98.6 MB, including 13.6 MB eligible. Only the two matching log files were selectable. The worktree, conversations, browser and editor data were read-only.
- Opened Trends, Tasks, History and Settings. The first snapshot appeared, empty pages offered guidance, and schedules and automatic cleanup were off. Saved English and Dark, checked the resulting storage page, then restored Simplified Chinese and system appearance. Canceled the single-file review without a move.
- Rebuilt after unifying home-directory display, then mounted the final DMG read-only. Verified the app's local signature, copied it off the volume and ejected the disk image. Reopened the copy with the isolated profile, rescanned, selected only the 8.39 MB Codex diagnostic sample, checked its abbreviated path and confirmed the move. Opened [History and Files](images/history.png) and restored the item through the application. The CLI read the same receipt from the registry.

| Observation | Result |
| --- | --- |
| Selected sample | 8,388,608 bytes |
| Moved / restored / still recoverable | 1 / 1 / 0 |
| Receipt errors | 0 |
| Volume availability change during move | −36,864 bytes, including unrelated system activity |
| Original path after recovery | Same inode, size and path |
| Final inventory | 98.6 MB tracked, 13.6 MB manually eligible |

## 0.1.0 · Engine and CLI

- Reviewed a plan containing three old logs. Kept a sample descriptor open and modified another sample after the preview. Only the unchanged, idle file moved. Hard links, a symlink, a worktree and conversation data never entered the eligible list.
- Put another file at the original destination before restoring. The first attempt preserved the new file and reported a conflict. Moved the conflicting sample aside and restored the original file with its initial contents and inode.
- Used an isolated registry with an overdue schedule and a backdated finished task. The first due run moved the matching disposable file and excluded the hidden environment file. The second returned no work and the next due date was the following Monday. Reopened the task and restored its file. Repeated the overdue scenario and confirmed automatic selection skipped the restored inode.
- Checked that the process view backend read system memory, swap, pressure and process counts. No existing process received an exit request.
- Negotiated the stdio MCP session, listed tools, rejected an unrelated task ID, created a new task and marked it disposable on the same connection.
- Verified Rust formatting, release Clippy with warnings denied, Vue type checking, Vite production build, native linking and packaging. Checked the DMG container, CLI archive, local code signatures and the SHA-256 manifest. The local packaging builds use ad-hoc signing only.

## Limits

The minimum target is macOS 13. This session did not exercise Intel Macs, other OS versions, real account login startup, permission prompts for notifications, sustained background operation, multi-day growth on a production profile, intentional process termination or Apple notarization. These checks do not constitute a claim of universal compatibility or Apple distribution approval.
