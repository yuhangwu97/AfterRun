# AfterRun 0.1.0 · Local release checks

Observed on 19 December 2026 on an Apple Silicon Mac, macOS 27.0, Xcode 27.3, Rust 1.95.0, Node 22.22 and pnpm 10.28.2. This is a record of manual checks and static compilation. No private user workspace was selected for cleanup. Samples used dedicated temporary home directories. System Trash remained shared, and only our own sample items were moved and recovered.

## Desktop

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

## Engine and CLI

- Reviewed a plan containing three old logs. Kept a sample descriptor open and modified another sample after the preview. Only the unchanged, idle file moved. Hard links, a symlink, a worktree and conversation data never entered the eligible list.
- Put another file at the original destination before restoring. The first attempt preserved the new file and reported a conflict. Moved the conflicting sample aside and restored the original file with its initial contents and inode.
- Used an isolated registry with an overdue schedule and a backdated finished task. The first due run moved the matching disposable file and excluded the hidden environment file. The second returned no work and the next due date was the following Monday. Reopened the task and restored its file. Repeated the overdue scenario and confirmed automatic selection skipped the restored inode.
- Checked that the process view backend read system memory, swap, pressure and process counts. No existing process received an exit request.
- Negotiated the stdio MCP session, listed tools, rejected an unrelated task ID, created a new task and marked it disposable on the same connection.
- Verified Rust formatting, release Clippy with warnings denied, Vue type checking, Vite production build, native linking and packaging. Checked the DMG container, CLI archive, local code signatures and the SHA-256 manifest. The local packaging builds use ad-hoc signing only.

## Limits

The minimum target is macOS 13. This session did not exercise Intel Macs, other OS versions, real account login startup, permission prompts for notifications, sustained background operation, multi-day growth on a production profile, intentional process termination or Apple notarization. These checks do not constitute a claim of universal compatibility or Apple distribution approval.
