# AfterRun · Local release checks

Observed on 19 December 2026 on an Apple Silicon Mac, macOS 27.0, Xcode 27.3, Rust 1.95.0, Node 22.22 and pnpm 10.28.2. This is a record of manual checks and static compilation. No private user workspace was selected for cleanup. Samples used dedicated temporary home directories. System Trash remained shared, and only our own sample items were moved and recovered.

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
