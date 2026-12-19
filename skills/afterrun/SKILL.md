---
name: afterrun
description: Organize disposable AI coding intermediates in a private AfterRun task directory and preserve deliverables outside it.
---

Use when AfterRun is installed and the user wants disposable scratch management.

1. Prefer the connected AfterRun MCP tool scratch_create with a short, non-sensitive task name. Alternatively run `afterrun task create "short task name"`. Record the returned path and ID. The CLI and desktop use the same macOS user profile.
2. Put only rebuildable downloads, temporary conversions and throwaway outputs in that directory. Keep credentials, source trees, user data, deliverables, accepted screenshots and failure evidence outside it. Do not link other paths into it. Never change a shared cache location.
3. Verify final exports and close the task's writers. Only if the entire directory is disposable, call scratch_finish with the returned id and disposable=true over the same connection, or run `afterrun task finish ID --disposable` for a CLI task. This starts the retention interval.
4. If interrupted or unsure, leave the task open and report its location to the user. Do not approve other tasks or perform any cleanup on the user's behalf.
