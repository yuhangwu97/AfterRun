# Session review

Open **AI workspace → Session review** to find the sessions occupying the most space. The page reads file metadata when opened or refreshed. It does not read session text, query conversation databases, or send identifiers to a model. The review list is independent of the last storage scan.

1. Choose a tool, then filter by last write, review label, compression, or local ID. Choose **Most linked space** to look for large generated outputs first. Totals follow the current filters.
2. Expand a row to see the primary record, linked files, and the allocation of files with the macOS compression flag. Linked and compressed files can overlap. All these figures are current allocations. How much can be reclaimed depends on the files and the volume.
3. **Mark to keep** records a preference. It does not prevent cleanup, change protection settings, or exclude anything from an archive preview. **Review in 7 days** returns that item to the due list when this view is opened or refreshed seven days later. No notification is scheduled. **Clear label** removes the preference or reminder.
4. For idle Antigravity tasks or archived Codex records, **View Smart archive** opens a separate [review](ARCHIVE.md). No files are preselected. For Antigravity, compare the local ID with the tasks listed for a selected category and batch. Codex archive candidates are reviewed by category. The age, open-file, protection and batch checks still apply.

## What counts

| Tool | Primary record in its default home | Linked allocation |
| --- | --- | --- |
| Codex | A rollout under `sessions/YYYY/MM/DD` or directly under `archived_sessions` | Matching UUID directories in `artifacts`, `generated_images`, and `visualizations/YYYY/MM/DD` using the rollout date |
| Claude Code | A UUID-named JSONL file directly in a project folder under `projects` | The matching sibling UUID directory, including subagent data |
| Antigravity | A UUID-named database directly under `conversations` | Its database sidecars and matching `brain` task directory |

Stages use the most recent observed write across the primary and linked files. Age bands start at 24 hours and 7 days. An old timestamp cannot establish that a task has finished. **Archived** means the record resides in the Codex archive folder. The compression flag alone cannot tell which program compressed it or whether AfterRun can expand it.

The view covers the default roots only. It excludes symlinks, multiply linked files, off-volume entries, protected task trees and files owned by another user. A matching task directory contributes once, with active Codex records visited before archived copies. The scan is bounded to 300,000 directory entries, 10,000 session rows and 24 nested levels per linked directory. A partial report cannot establish complete totals. [Usage profile](../README.md) covers a different time window and excludes archived copies.

## Local labels

AfterRun stores only the path-derived local ID and a review time or keep marker in its private `sessions.sqlite3` database. Moving a primary record changes its ID. A reminder can only surface while that ID is still visible in the inventory. The ID is a lookup hint, never permission to act on a file.

The CLI uses the same labels. Run `afterrun sessions` to get the list. Choose one action and replace `LOCAL_ID` with the 16-character ID from a row.

```sh
afterrun sessions --id LOCAL_ID --review later
afterrun sessions --id LOCAL_ID --review keep
afterrun sessions --id LOCAL_ID --review clear
```

Each change verifies the ID against a fresh inventory and returns the updated list. `review_at` is a Unix time in seconds for a deferred or due review. A missing timestamp means no reminder.
