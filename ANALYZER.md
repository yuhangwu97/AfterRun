# Disk analyzer / 磁盘分析

[English](#english) · [中文](#中文)

## English

Choose **Large files** to rank files by logical size using only directory entries and metadata. Choose **Duplicates** to compare content. Each comparison requires explicit permission in the app. Both actions run on demand, independently of cleanup schedules, task approvals and the storage dashboard.

| Scope | Directory |
| --- | --- |
| `downloads` | `~/Downloads` |
| `movies` | `~/Movies` |
| `scratch` | `~/Library/Application Support/AfterRun/scratch` |

The CLI accepts one of these scope names. The default threshold is 100 MB. Set an integer from 1 to 100,000 MB, with one MB equal to 1,000,000 bytes. Passing `--duplicates` grants permission to read matching files for that invocation.

```sh
afterrun analyze downloads --min-mb 1
afterrun analyze movies --min-mb 100
afterrun analyze scratch --min-mb 1 --duplicates
```

The selected folder must already exist on the user's local home volume. For scratch, create a task first. macOS may request access to Downloads. If you prefer to decline, select another scope. There is no need to grant Full Disk Access.

### How to read a report

- Large-file mode lists the largest matches first. Duplicate mode considers same-size files, streams SHA-256 locally and checks each match against its group's first file byte by byte. Files with a changed identity, size or modification metadata are excluded from verified matches.
- Matches refer only to the ordinary file data fork. Names, extended attributes, resource forks and embedded filesystem metadata can differ. A result does not indicate which file to keep. Compression, sparse files and shared APFS blocks make logical size a poor estimate of space that could be recovered.
- The Finder action requires a path in the latest in-memory results and rechecks file identity. Run the analysis again if a file changed or moved. The analyzer cannot delete, move or schedule files.
- AfterRun does not save analysis results, digests or file contents. CLI output includes local paths. Keep it out of public logs.

### Limits and exclusions

Each run visits at most 50,000 entries, descends up to 32 levels and lists up to 200 files. Content comparisons process up to 2,048 files and budget 8 GB of reads including verification. Verifying two identical files takes at least four file lengths of reads, so a pair larger than 2 GB per file cannot be verified within that budget. A short read may be charged for its entire requested block. Larger candidates take priority.

The CLI reports `entry_limit`, `read_limit`, `result_limit` and the count of `unavailable` entries. A limited or interrupted comparison can miss matches. `skipped` counts excluded entries, including excluded directories without enumerating their children.

The scanner skips symlinks, other volumes, files belonging to other users, hidden items and recognized [dataless files](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/sys/stat.h). It requests the [macOS thread policy](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/sys/resource.h) that blocks dataless file materialization. Hard links are counted once in metadata mode and excluded in comparison mode. Directories with version-control markers, browser profile markers or `.afterrun-keep` are skipped. Additional filename checks exclude common credential and database names, application bundles and certain media libraries. These heuristics cannot recognize all private files. Only authorize comparisons in a folder you are willing to inspect.

## 中文

“大文件”仅读取目录项和文件属性，按逻辑大小降序显示。“重复文件”每次都需要明确同意，先按大小分组，再在本机计算 SHA-256 并逐字节复核。上表列出了可选目录。命令行使用 `--duplicates` 即表示同意本次读取。默认阈值为 100 MB，可填 1 到 100000 之间的整数，每 MB 按 100 万字节计算。

选定目录须位于用户主目录所在的本地卷。若任务临时区尚不存在，请先创建任务。macOS 可能会询问是否允许访问“下载”，可以拒绝并选择其他目录。无需开启完全磁盘访问权限。

每次最多检查 5 万个条目，向下遍历 32 层，列出 200 个文件。重复比对最多读取 2048 个文件、共 8 GB 数据，包含复核读取量。确认一对相同文件需要分别读取两遍，因此单个文件超过 2 GB 的文件对无法在本次额度内确认。遇到读取上限、文件变化或访问失败时，报告可能不完整。

收工跳过符号链接、跨卷挂载、其他用户的文件、隐藏项、云占位、已识别的仓库、浏览器配置和常见敏感文件。大文件模式下，同一硬链接文件只计一次，内容比对时则跳过所有多链接文件。可以在希望排除的子目录放置 `.afterrun-keep`。名称规则无法识别所有隐私内容，请自行判断是否允许比对。

同组表示文件主数据一致。扩展属性、资源分支等仍可能不同。APFS 共享块、压缩、稀疏文件等会影响实际磁盘占用。通过访达定位前会再次核对文件身份。分析功能只读，不会把结果加入定时整理，也不会保存内容、摘要或分析记录。命令行输出含本机路径，请勿直接公开。
