# Task completion archives · 任务完成归档

Each successful finish of a registered AfterRun task creates one local archive. Use **Task folders → Finish**, the CLI, or the MCP tool `scratch_finish`. The [foreground wrapper](AGENT-INTEGRATION.md) also starts a new task and automatically closes it when its direct child exits. Other process exits, client disconnections and idle folders do not close tasks.

每次在桌面端、CLI 或 MCP 明确结束已登记的任务，收工都会自动创建一条本地归档。使用[通用包装命令](AGENT-INTEGRATION.md)时，收工会为该次运行新建任务，并在直接启动的子进程退出时自动结束。其他进程退出、客户端断线或目录闲置不会触发归档。

## Completion status · 结束状态

The list includes `outcome`, `exit_code` and `disposable`. The last flag records permission given **at finish**. Reopening withdraws that permission without changing the historical flag.

归档列表中的 `outcome`、`exit_code` 和 `disposable` 分别记录结束方式、退出码和当次是否允许到期整理。重开任务会撤销当次授权，历史标记保持原值。

| `outcome` | Meaning · 含义 | `exit_code` | Cleanup permission at finish · 当次授权 |
| --- | --- | --- | --- |
| `manual` | Explicit finish in the app, CLI or MCP · 显式结束 | `null` | Yes · 有 |
| `success` | Child finished normally · 正常退出 | 0 | Only with `--disposable` · 仅显式指定时 |
| `failed` | Child returned an error · 非零退出 | Child code · 原退出码 | No · 无 |
| `signaled` | Signal terminated the child · 子进程被信号终止 | 128 + signal number | No · 无 |
| `interrupted` | Wrapper observed an interrupt · 包装命令收到中断 | Child code if available · 尽量保持原退出码 | No · 无 |
| `launch_failed` | Executable could not start · 无法启动 | 127 for missing, otherwise 126 · 找不到为 127，其他为 126 | No · 无 |

Even if a child handles an interrupt and exits with 0, an observed interrupt keeps its files protected. A failed launch normally leaves an empty archive. If the wrapper itself is forcibly killed, it may leave a protected active task. If the exit cannot be determined, the wrapper returns 125 and leaves the task open. If the directory was replaced, the scan was incomplete, the registry was busy too long or someone already finished or reopened the task, automatic completion stops and reports a warning on stderr. The child exit code is preserved. Check the task ID in the app or with `afterrun task list` before taking further action.

即使程序处理中断后返回 0，收工观察到中断时仍会保护文件。启动失败通常会留下空归档。若包装命令本身被强制终止，任务可能仍处于受保护的进行中状态。无法确认程序退出时返回 125 并保留任务。目录被替换、扫描不完整、任务库长时间占用，或他人已结束或重开任务时，收工会停止自动归档，在标准错误中提示，并保留子进程退出码。请在桌面端或通过 `afterrun task list` 核对对应任务 ID。

## Review a completion · 核对清单

1. In **Task folders → Archives**, search for the task name, task ID or archive ID. On an active or finished task with previous records, select **Archives** on its row to see just that task.
2. Expand a completion to see the task ID, archive ID, creation time, finish time, and any reopening time. Search its registered files by relative path. Logical size and allocated storage are measured at finish.
3. Reopen the task to revoke the current cleanup authorization. A later finish creates a new sequence number, even when the two finishes occur in the same second. The earlier lists remain available after reopening, moving files, or restarting the app.

在「任务临时区 → 归档」按名称、任务 ID 或归档 ID 检索，也可以直接选任务行内的「归档」查看该任务的全部记录。展开后可按相对路径查找文件，核对完成时的逻辑大小、磁盘占用及修改时间。撤回标记后原记录显示重开时间，下一次完成会产生新的序号。

The CLI reads the same records. Replace `ARCHIVE_UUID` with an archive's `id` from the first command. A task's `task_id` identifies the folder across completions.

```sh
afterrun task archives
afterrun task archives --id ARCHIVE_UUID
```

## What an archive contains · 记录范围

- **Metadata only.** The private task registry stores the task name, identifiers, times, file count, allocated bytes and the registered file list. Names and relative paths may be sensitive. No file bodies, prompts, conversation files or credentials are copied. Keep deliverables, source and secrets outside the scratch folder. Protect CLI output before sharing.
- **One snapshot per finish.** A single scan produces the historical list. It creates active cleanup fingerprints only for an authorized finish. Protected paths such as Git trees and folders containing `.afterrun-keep` do not appear in the list. A task with no registrable files still gets an empty receipt. Older completions without archives are not reconstructed from the present directory.
- **Independent of cleanup.** The task's status, active fingerprints and the archive are committed together. Repeating Finish on an already finished task cannot create another archive. The archive never grants permission to clean. Existing retention thresholds, current preferences and execution-time checks still apply. Historical archive sizes may overlap. They are not a measurement of reclaimed space.
- **No file recovery from metadata.** Archive records remain in the local profile when the registered files are moved or removed. To restore an item still available in Trash, use **History**. An archive cannot recreate a missing file or prove that its contents have not changed.

归档仅保存本机元数据。任务名和文件相对路径仍可能敏感，分享前请先脱敏。请将项目源码、凭据和交付物放在临时目录之外。

归档只列出本次完成时登记的文件。受保护的目录和未登记的文件不会列出。若没有可登记文件，仍会生成空清单。仅在明确授权时，才会为这些文件登记整理指纹。旧版本已经结束的任务不会从当前目录倒推补建清单。

每次完成的任务状态、当前整理授权与归档在同一事务中写入。重复结束不会重复归档。撤回标记会取消当前整理授权，历史清单仍保留。归档不会改变保留期限、受保护项目或执行前检查。历史占用可能重复，不代表释放空间。归档无法恢复文件正文，恢复废纸篓中尚可用的文件请前往「整理记录」。
