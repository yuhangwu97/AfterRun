# Smart archive · 智能归档

[English](#english) · [中文](#中文) · [Task manifests / 任务清单](ARCHIVES.md)

## English

Keep older agent output at its original path and use macOS transparent compression to reduce its allocation. **Smart archive** is manual. A cleanup schedule, a [task manifest](ARCHIVES.md) or an AI suggestion gives no permission to compress anything. Keep an independent backup of important data.

### Which files can qualify?

Only these patterns under the current user's home are considered. The group IDs also work with the CLI.

| ID | Category | Pattern |
| --- | --- | --- |
| `logs` | Antigravity generated task logs | `.gemini/antigravity/brain/<uuid>/.system_generated/tasks/task-<number>.log` |
| `outputs` | Antigravity generated step output | `.gemini/antigravity/brain/<uuid>/.system_generated/steps/<number>/output.txt` |
| `small` | Generated logs and outputs from 64 KiB to below 128 KiB | The same two patterns above |
| `transcripts` | Antigravity task text, 7+ idle days | `.system_generated/logs/transcript.jsonl` or `transcript_full.jsonl` under the task |
| `chunks` | Antigravity transcript fragments, 7+ idle days | `.system_generated/logs/chunks/{transcript,transcript_full}/<eight digits>.jsonl` under the task |
| `catalog` | Codex remote plugin catalog cache | `.codex/cache/remote_plugin_catalog/<16 lowercase hex digits>.json` |
| `archived` | Already archived Codex conversations, including chat text | `.codex/archived_sessions/rollout-<YYYY-MM-DDTHH-MM-SS>-<uuid>.jsonl` |

The [native allowlist](../crates/core/src/archive.rs) excludes active chats, databases, project folders, images, installed plugins and custom roots. A non-default `CODEX_HOME` disables the Codex categories. Antigravity also requires an old matching conversation database without SQLite sidecars, and checks the task tree for recent writes. The database stays in place.

### Try, review, then decide

1. Quit the relevant tool first. Open **Smart archive → Compress**. Choose 2, 7, 14 or 30 days since modification (default 7). The preview reads metadata and lists counts and current allocations by category. The total includes all screened files. A selectable batch holds up to 2,000 across categories, largest first within each. A category covers its full batch unless you limit the selection to individual Antigravity tasks.
2. Confirm **Try first** to read contents locally, compress temporary copies and verify them. The trial estimates savings. Originals stay in place and the trial frees no space.
3. Confirm **Compress selected** separately. AfterRun rechecks the preview, then works file by file. Keep the app running. Changed, busy or unsuitable items may be skipped. Choose **Stop** to finish the current file and leave earlier changes in place.
4. Check **Allocation reduced** for the difference in allocated blocks on successful files. **Volume free change** is a separate before/after reading of the whole volume. Snapshots, shared blocks and unrelated writes can reduce, erase or reverse that change.

From 0.7.1, AfterRun samples file allocation again after closing the files and rescanning. It keeps the verified measurement if a file changed or became unavailable. Older receipts retain their original figures. The menu shows the last recorded file allocation change. **Expand** shows the current eligible count, allocated space and logical size. A file with too little benefit can remain in the next compression preview.

**AI priorities** is optional. With at least two recognized categories, preview and confirm a request to rank Antigravity task data, the Codex cache or archived Codex sessions. Its prompt contains fixed instructions, category names and total bytes from the scan. The totals can include files outside this allowlist. AfterRun accepts only a review order. Selection, trial and compression stay local.

### Working with large collections

Both **Compress** and **Expand** let you browse batches without changing files in earlier batches. The header on **Expand** shows the full eligible collection. Selection and confirmation apply to one batch. Changing batches clears the selection. A single task can span multiple batches. After writing files, AfterRun refreshes the list from batch 1, so look up the task again before continuing.

The time estimate uses the rate of completed files and can change with file sizes and system activity. After the last file, keep AfterRun open for verification and the inventory refresh. Before exchanging an Antigravity file, AfterRun checks the task tree again for recent writes, including small files outside the selected categories.

### Verification and expansion

- Files must be regular, single-link, owned by the current user, on the home volume and 128 KiB–256 MiB in logical size, with a 64 KiB minimum for small logs, small output and chunks. The same lower limits apply to allocation before compression. Directory protections such as `.afterrun-keep` apply. Each step needs free space of at least twice the file's logical size plus 512 MiB.
- AfterRun stages copies privately and compares SHA-256 content digests, length, owner, group, permissions, modification time and [supported attributes](../crates/core/src/archive_metadata.rs). ACLs and unsupported attributes can prevent processing. Compression must save more than 4 KiB per file. After a verified copy is swapped into place, AfterRun checks again before removing the redundant copy. File identity, creation, access and status-change times can change.
- **Expand** also needs confirmation and free space. It applies only to files compressed by AfterRun that still match the saved path and identity token, content digest, protection and idle checks. The modification cutoff is two days. Moving, rewriting or replacing a file can remove it from this workflow. Expansion keeps the current contents and cannot recover deleted data or older versions.
- Under `~/Library/Application Support/AfterRun`, `archives.sqlite3` holds identity and content digests, exchange records and operation summaries. Original paths are hashed in the identity token. Keep this database for expansion. If interrupted, preserve `archive-stage` and the database for inspection. Pending copies block another run and may contain private originals. Avoid deleting or publishing them.

### CLI

Use `afterrun archive-preview --days 7 --page 2` to browse another batch. Check the returned `page` and `pages` before selecting. A preview beyond the last batch shows the last available one. Pass that same `--page` and its stamp to `afterrun archive`. A mismatched page is rejected. Omit `--page` for batch 1. The `all_groups` totals cover all batches, while `groups` and `tasks` describe only the selected batch.

Start with `afterrun archive-preview --days 7`. Check the groups and replace `STAMP` below with the returned stamp. This example requests a trial only for the catalog cache.

```sh
afterrun archive --days 7 --stamp STAMP --group catalog --operation trial --confirm
```

The local `tasks` object groups Antigravity candidates by opaque ID. Add `--task ID` once per selected task to narrow an Antigravity-only request. Omit it to cover all tasks in the selected batch categories. Both transcript groups can contain conversation text. An idle window cannot guarantee a finished task. Quit the source tool and keep independent backups.

For compression, review the preview again and explicitly select `--operation pack`. For expansion, first run `afterrun archive-preview --restore` and use its matching stamp with `--operation restore`. Keep the same day setting as the preview. Stamps expire after 15 minutes. Refresh if files, protections or the candidate set change.

To preview the separate [AI request](AI-ADVICE.md), run `afterrun advice --focus archive` after an inventory scan. Its confirmation stamp cannot authorize compression.

## 中文

「智能归档」使用 macOS 透明压缩，减少旧文件占用，保留原路径和内容。每次操作都要手动确认。定期整理、[任务结束时的清单归档](ARCHIVES.md)和 AI 排序都不能授权压缩。重要资料请另行备份。

### 处理范围

上表列出精确路径。Antigravity 可处理系统生成的任务日志和步骤输出。7 天及以上方案另列历史任务文字记录及分块，可能包含对话正文。闲置时间不能证明任务已结束。收工还会核查任务目录近期写入、对应会话数据库的修改时间及其辅助文件。Codex 仅处理远程插件目录缓存和已归档会话，后者含聊天正文。若 `CODEX_HOME` 指向非默认位置，跳过两类 Codex 文件。数据库、活跃会话、图片、项目、已安装插件和自定义目录均不参与压缩。

### 文件较多时如何分批操作？

压缩和还原都可以翻批查看，不需要先处理前面的文件。「还原文件」顶部显示全量可还原统计。勾选和确认仅对本批有效，翻批会清空勾选。同一个任务可能跨批。写入后清单回到第 1 批，继续前请重新核对任务。剩余时间按已处理文件的平均速度估算，最后还要等待核验和复扫。替换每个 Antigravity 文件前，收工会再次检查同一任务目录内是否有新写入，包括未勾选的小文件。

命令行用 `afterrun archive-preview --days 7 --page 2` 查看第 2 批。超出范围时预览会返回最后一批。请核对返回的 `page` 和 `pages`，执行时用相同的 `--page` 和该批确认凭据。页码不符会拒绝执行。默认第 1 批。`all_groups` 统计全部候选，`groups` 与 `tasks` 只列本批。

### 怎么看节省量？

1. 建议先退出相关工具。打开「智能归档 → 压缩归档」，选择 2、7、14 或 30 天未改动，默认 7 天。预览只读元数据，同时显示总候选与本批候选。各类优先取大文件，每批最多 2,000 个。只选 Antigravity 类别后，可勾选「仅处理指定的 Antigravity 任务」。命令行可按预览中 `tasks` 返回的编号重复传入 `--task ID`。未指定任务时会处理本批勾选类别的所有候选。
2. 确认「先试压」后在本机读取内容，压缩并校验临时副本。试压只估算潜力，原件不变，尚未释放空间。
3. 另行确认「压缩所选」才会逐个复核、替换文件。请保持收工运行。文件变更、占用中或不适合压缩时会跳过。点「停止处理」会在当前文件完成后停下，保留已完成的更改。
4. 「文件占用减少」按成功处理文件的前后磁盘块差计算。「整盘可用空间变化」还受快照、共享块和其他程序写入影响，可能更少、为零或为负数。

从 0.7.1 起，收工在关闭文件并重新扫描后复核磁盘块数。如果文件已变化或无法读取，就保留校验时的读数。旧记录保留原值。菜单栏显示上次实际操作的文件占用变化。「还原文件」单独显示当前符合条件的数量、实际占用和逻辑大小。节省不足的文件会保留原件，以后仍可能出现在候选中。

「AI 排序」可选。至少有两类可比较时，先预览再确认发送。提示仅含固定指令、固定分类名和扫描时的分类总字节数。Antigravity 任务资料、Codex 缓存和已归档会话的总量包含不符合压缩条件的文件。模型只排列核对顺序，文件选择、试压和压缩均在本机进行。

### 校验和还原

- 仅处理当前用户拥有、与主目录同卷的单链接普通文件，逻辑大小为 128 KiB 至 256 MiB。小型日志与输出、历史分块的下限为 64 KiB。压缩前分配量也必须达到对应下限。遵守 `.afterrun-keep` 等保护标记。每处理一个文件，需要至少两倍逻辑大小另加 512 MiB 的可用空间。
- 在私有目录创建副本，核对 SHA-256 内容摘要、长度、所有者、组、权限、修改时间及[支持的扩展属性](../crates/core/src/archive_metadata.rs)。ACL 或不支持的属性可能阻止操作。单个文件压缩要节省超过 4 KiB 才会替换。交换后再次核验，才移除冗余副本。文件标识、创建时间、访问时间和状态变更时间可能改变。
- 「还原文件」需要单独确认并留出空间。仅对收工压缩过、路径和身份仍匹配、内容摘要一致、至少两天未修改且通过保护与空闲检查的文件生效。移动、改写、替换文件可能让它失去还原资格。还原只解除压缩，无法找回已删除的数据或旧版本。
- `~/Library/Application Support/AfterRun/archives.sqlite3` 保存身份和内容摘要、交换记录及操作统计。原路径只参与计算身份摘要。还原需要保留此库。若操作中断，请保留同目录的 `archive-stage` 和数据库以便核查。未处理副本会阻止下一次操作，可能含敏感原件，请勿直接删除或公开。

命令行示例见上方 [CLI](#cli)。试压、压缩、还原分别指定 `trial`、`pack`、`restore`，还原要使用带 `--restore` 的专属预览。预览有效期 15 分钟，文件、保护或候选集合变化后请重新分析。扫描后运行 `afterrun advice --focus archive` 可另行预览 [AI 请求](AI-ADVICE.md)，该预览不能用于授权压缩。
