# Task folders · 任务目录

The optional CLI and app share a private per-user registry. Each new task gets a fresh UUID and a new directory. Neither the CLI nor MCP registration accepts an arbitrary directory path.

命令行与桌面端共用本机任务清单。创建任务时由收工生成独立目录，不能指定现有项目文件夹。下列示例中的 ID 需要替换为命令返回的真实值。

## CLI

Build with `pnpm cli` for a development executable at `target/release/afterrun`, or extract the CLI archive made by `pnpm package` and put its `afterrun` binary on your PATH. Use the same ordinary account for both interfaces.

```sh
afterrun task create "Build intermediates"
afterrun task list
afterrun task finish TASK_ID --disposable
afterrun task reopen TASK_ID
```

Use the returned folder only for disposable files. Finish starts the retention clock. Reopen cancels eligibility for files still in the folder. Use History for anything already moved. An open task stays protected even when its files are old.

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

## MCP over stdio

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

## 安全使用

临时目录里只放可以重建的文件。完成后先移走交付物和要保留的证据，关闭写入程序，再标记结束。撤回标记不会自动恢复已移动的文件。MCP 只能结束当前连接自己创建的目录，重连后请在桌面端核对。使用模型客户端时，客户端可能会把本机路径发送给其服务商。终端输出可能含本机路径，请在分享前脱敏。
