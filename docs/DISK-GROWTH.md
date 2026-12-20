# Disk changes · 磁盘增长归因

## Quick start

Choose **Disk changes** from the menu bar or click the free space figure in Storage. Run a baseline scan before a build or a long coding task. When the work finishes, scan again. Start with the free space reading, inspect the biggest folder changes, then check individual files and process activity.

The first scan can show current size and process activity. It cannot reconstruct a prior loss of free space. This view runs only on demand. It does not change ordinary inventory, cloud model requests, cleanup rules or scheduled jobs.

```sh
afterrun disk-growth --scan
# Work on a project, then compare
afterrun disk-growth --scan
# Read the latest result without scanning
afterrun disk-growth
# Forget this profile's disk baseline and last comparison
afterrun disk-growth --clear --confirm
```

## What the numbers mean

| Signal | What it can establish |
| --- | --- |
| Free space | Available bytes on the startup Data volume at completion compared with the last completed reading. The separate scan interval uses the start of this scan. |
| Projects and folders | Change in observed allocated blocks across matching directory groups. Git checkouts are identified by a local `.git` entry. New groups show their current size only. A group missing from the new scan is not treated as deleted. |
| Files | Growth since the last sample for the same device, inode and creation time. A new file with a creation time after the previous scan is shown at current size. A previously unsampled older file has no measured delta. |
| Process writes | A separate pair of process counter readings at the start and end of this scan. Only visible processes of the current account with matching PID, name and start time qualify. Short-lived processes can be missed. A writable handle at the end indicates a possible writer. There is no attribution of all its writes to any single file. |

These are live samples taken over time. Writers may overwrite, truncate, rotate or remove files during a scan. Other accounts, unobservable folders, APFS shared blocks, snapshots and volume metadata can all affect available space. Do not sum these columns to predict how much deletion will recover.

## Scope and privacy

- Built-in startup volumes include Data, system, VM, Preboot and Update when accessible. The walk includes the current home, Shared, applications, caches, build directories and temporary storage. It skips other account homes, external and network mounts, symbolic links, cloud placeholders, AfterRun's own state folder and subtrees marked with `.afterrun-keep`. No file contents are opened for analysis. Process arguments are not collected.
- Directory identities prevent duplicate traversal of macOS firmlinks. Hard-linked files count once in the first observed directory. Changes to permissions, names or hard-link order can move bytes between groups. An identical count of skipped entries cannot prove identical access.
- A scan keeps up to 60,000 of the largest file identity samples at least 1 MiB or recently modified and at least 64 KiB. The report shows up to 40 areas, 40 file examples, 12 active writers and three writable handles per example. Sampling and traversal have limits. Counts and examples of missed areas appear in Coverage.
- One private, unencrypted `~/Library/Application Support/AfterRun/growth.json` holds the current baseline and the latest report. It includes directory labels, selected paths, process names and PIDs. Do not publish raw reports. Only a completed scan replaces the file. Clearing the baseline cannot remove the files it describes.

## 中文

从菜单栏或「空间概览」的可用空间数字进入 **磁盘增长归因**。构建前扫描一次，任务结束后再扫一次。首次只显示现状和本次扫描期间的写入，无法回推上次清理之前的情况。此功能只在手动操作时运行，独立于定时整理、普通扫描和模型请求。

1. **整盘可用空间** 取自启动数据卷。与上次完成时的变化、本次从开始到完成的变化分别统计。
2. **项目与目录** 按已观察到的已分配块汇总，包含识别出 `.git` 的项目。只有两次都出现的分组才计算差额。新出现的组只展示当前大小，未再次看到的目录不会被误报为已删除。
3. **文件** 按设备、文件编号和创建时间配对。新建文件显示当前占用，未采样的旧文件不推算增量。每次最多保留 6 万个较大的样本，候选为至少 1 MiB 的文件或一周内修改且至少 64 KiB 的文件。
4. **进程写入** 按本次扫描前后都存在的当前用户进程统计，核对 PID、名称和启动时间。短时进程可能漏计。可写句柄表示扫描结束时有写入条件，无法证明该进程写了这个文件的全部增量。

范围包括可读取的系统卷、数据卷、交换卷、预启动和更新卷。跳过其他账号主目录、外挂与网络卷、符号链接、云端占位文件、收工自身的状态目录和带有 `.afterrun-keep` 的子树。目录按设备和编号去重，同一硬链接文件只在最先遇到的目录记一次。扫描期间持续变化、权限、硬链接、APFS 共享块和快照都会影响结果。目录增量、进程写入量、可用空间不能直接相加。

仅本机保留一份基线与最近报告，含部分路径和进程信息，未额外加密。页面可清除，取消或失败会保留原记录。报告最多列出 40 个分组、40 个文件样本和 12 个写入进程。覆盖范围中可查看跳过项和目录示例。请勿公开含有个人信息的命令行输出。
