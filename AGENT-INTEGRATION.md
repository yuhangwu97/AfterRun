# Task folders · 任务目录

The optional CLI and app share a private per-user registry. Each new task gets a fresh UUID and a new directory. Neither the CLI nor MCP registration accepts an arbitrary directory path.

命令行与桌面端共用本机任务清单。创建任务时由收工生成独立目录，不能指定现有项目文件夹。下列示例中的 ID 需要替换为命令返回的真实值。

## Pick an integration · 选择接入方式

Build with `pnpm cli` for a development executable at `target/release/afterrun`, or extract the CLI archive made by `pnpm package` and put its `afterrun` binary on your PATH. Use the same ordinary account for both interfaces.

| Available interface | How to use AfterRun | 接入方式 |
| --- | --- | --- |
| Foreground CLI or script | Run it with `afterrun wrap`. The child's exit closes the task. | 用包装命令启动，前台程序退出时自动归档。 |
| IDE with external tasks | Run the wrapper in its terminal or as an executable with separate arguments. | 用集成终端或可配置的外部任务运行。 |
| Extension with local stdio MCP | Add the server below and use `scratch_create` and `scratch_finish`. | 同一次连接内申请目录、明确结束。 |
| GUI, remote agent or other workflow | Create a task in the Mac app or CLI. Point a local writer at its directory and finish explicitly. | 为本机写入程序单独分配目录。远端文件不会自动同步到 Mac。 |

The local harness catalog lists inventory presets. A foreground program does not need a preset to use the wrapper. A preset alone does not redirect files or start a task.

工具预设用于统计本机目录。未列入预设的前台程序也可以使用包装命令。选择预设不会自动重定向文件或启动任务。

## Foreground CLI · 通用包装命令

```text
afterrun wrap [--disposable] <label> -- <program> [args...]
```

Run one installed executable at a time. These examples show how to place the separator and pass arguments.

```sh
afterrun wrap "Code review" -- codex
afterrun wrap "Fix layout" -- claude
afterrun wrap "Refactor" -- opencode
afterrun wrap "Local agent" -- ./my-agent --interactive
```

The child inherits the terminal, working directory and environment. AfterRun adds `AFTERRUN_TASK_ID` and the absolute path `AFTERRUN_TASK_DIR` to the child environment. It passes arguments directly without shell evaluation. It leaves `TMPDIR`, the project and global configuration unchanged. Wrapper diagnostics go to stderr. AfterRun does not log the command, arguments or child output. Your terminal and the program itself may have their own history.

**Only eligible files written under the task directory appear in the archive.** Tell the agent to use the environment variable, for example “Use the directory from AFTERRUN_TASK_DIR for disposable intermediate files. Keep code, deliverables and credentials outside it.” An agent may ignore that instruction or lack permission to write there. An empty manifest is possible. Do not pass `"$AFTERRUN_TASK_DIR"` as an argument in the calling shell, which expands it before the wrapper runs.

前台程序继承当前终端、工作目录和原环境。收工为它设置任务编号 `AFTERRUN_TASK_ID` 和临时目录绝对路径 `AFTERRUN_TASK_DIR`。参数直接传给程序，收工不会执行命令拼接、接管 `TMPDIR`、改写项目或全局配置。收工的提示写入标准错误，不记录命令、参数或程序输出。终端和工具本身可能保留历史。

**只有写进专属临时目录且符合规则的文件才会出现在清单。** 可以告诉助手「请把可重建的中间产物写到环境变量 AFTERRUN_TASK_DIR 指向的目录，源码、交付物和凭据仍放在外面」。工具若未采用该目录或无写入权限，清单可能为空。不要在启动收工的那一层命令行传入 `"$AFTERRUN_TASK_DIR"`，那时变量还没有设置。

For a concrete file-writing example, the following explicitly requests a child shell. Single quotes defer expansion until that shell starts. The default keeps the file protected.

以下示例明确启动子 shell，在临时目录内写入一个文件。单引号使变量在子程序中展开。默认归档后文件仍受保护。

```sh
afterrun wrap "Scratch example" -- /bin/sh -c 'printf "%s\n" "example" > "$AFTERRUN_TASK_DIR/step.txt"'
afterrun task archives
```

**Cleanup is opt-in.** Use `afterrun wrap --disposable "Rebuild" -- ./build-intermediates` only if all outputs under that directory are disposable and the foreground program waits for all writers. Cleanup still requires a successful, uninterrupted exit, the retention period, and normal safety checks. See [archive outcomes](ARCHIVES.md) for failure handling. The wrapper never moves files on exit.

只有确认临时目录内的文件全部可丢弃，且前台程序会等待所有写入结束时，才加 `--disposable`。正常退出后仍需满足保留期和安全检查，退出时不会移动文件。失败或中断的处理见[归档记录](ARCHIVES.md)。

## IDEs and background work · 编辑器与后台任务

For a configurable IDE task, set the executable to the absolute path of `afterrun`, use an argument list such as `["wrap", "IDE review", "--", "/absolute/path/to/agent"]`, and keep the project working directory. For an already running GUI, detached launcher, persistent server or background worker, use the explicit lifecycle below. The wrapper waits only for its direct child. An app launcher may exit long before the work is complete.

编辑器的外部任务可将可执行程序设为 `afterrun` 的绝对路径，参数分开填写，如 `["wrap", "IDE review", "--", "/absolute/path/to/agent"]`，工作目录保留为项目目录。收工只等待直接启动的子进程。对于已打开的图形界面、启动后立即返回的程序、常驻服务或后台任务，请按下方方式手动结束，或通过 MCP 明确结束。

## Explicit lifecycle · 手动管理任务

```sh
afterrun task create "Build intermediates"
afterrun task list
afterrun task finish TASK_ID --disposable
afterrun task reopen TASK_ID
```

Use the returned folder only for disposable files. Explicit finish declares eligible files disposable and starts the retention clock. Reopen cancels eligibility for files still in the folder. Use History for anything already moved. An open task stays protected even when its files are old.

```sh
afterrun scan
afterrun status
afterrun processes
afterrun history
afterrun history --batch BATCH_ID
```

`scan` produces a preview. The CLI never selects items by a user-supplied file path. A move needs the latest scan ID, one or more explicit candidate IDs and a confirmation. The preview expires after an hour. Read the receipt, including per-item errors, before acting again.

```sh
afterrun clean --scan SCAN_ID --id ITEM_ID --confirm
afterrun restore BATCH_ID
```

`afterrun run-due` processes at most one due occurrence of the plan saved in the app. **If automatic moves are enabled this command can move files.** A system scheduler is optional. The app itself checks once per minute while running.

## Review coding context · 核对编程助手配置

Use the CLI locally. The [inventory commands](CODING-INSIGHTS.md) show file metadata, MCP configuration hints and registered AfterRun sessions. The optional last command reads selected text. Replace the two IDs with values from the first command. Terminal logs can retain excerpts and repeated lines. Keep the output private.

以下命令在本机使用。前三条查看文件元数据、MCP 配置提示和已登记的收工会话。最后一条会读取选中文件的内容，需将示例编号替换为第一条返回的文件 ID。终端可能保留摘录和重复行，请勿直接转发输出。MCP 客户端没有调用这些分析功能的入口。

```sh
afterrun memories
afterrun mcp-inventory
afterrun mcp-sessions
afterrun analyze-memories --id FIRST_ID --id SECOND_ID --confirm
```

## MCP over stdio · 本机标准输入输出

A client supporting the [2025-06-18 lifecycle](https://modelcontextprotocol.io/specification/2025-06-18/basic/lifecycle) can start the local executable using these fields. Replace the example path with your installed executable. No network listener is opened.

```json
{
  "mcpServers": {
    "afterrun": {
      "command": "/absolute/path/to/afterrun",
      "args": ["mcp"]
    }
  }
}
```

Only two tools are exposed.

- `scratch_create` takes a short `name` and returns a new task ID and path.
- `scratch_finish` accepts an ID created by this connection and `disposable: true`. It marks the job for future consideration. It cannot clean or restore files, change preferences or stop processes.

If the server connection ends before completion, the task stays active. Finish it in the desktop app after reviewing its contents. The client receives a local absolute path, so only enable this integration for clients you trust. The [optional skill](../skills/afterrun/SKILL.md) explains how to separate preserved work from disposable files.

支持本地标准输入输出的 MCP 客户端可按上方示例接入，请依照客户端格式填写可执行程序和参数。先调用 `scratch_create` 获取新任务的 ID 和目录。确认文件可丢弃后，在同一次连接中调用 `scratch_finish` 并传入该 ID 和 `disposable: true`。MCP 只提供这两个工具，无权触发清理、恢复、改设置或停止进程。

## 安全使用

临时目录里只放可以重建的文件。完成后先移走交付物和要保留的证据，关闭写入程序，再标记结束。撤回标记不会自动恢复已移动的文件。MCP 只能结束当前连接自己创建的目录，重连后请在桌面端核对。使用模型客户端时，客户端可能会把本机路径发送给其服务商。终端输出可能含本机路径，请在分享前脱敏。
