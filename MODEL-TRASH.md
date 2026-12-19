# 单个模型回收 · Move one model to Trash

在「Docker 与模型 → 本地模型」扫描，展开一个 LM Studio 模型，点击「预检模型回收」。核对文件路径、占用、修改日期和其他项目的依赖，退出使用它的应用，再确认移入废纸篓。**修改日期不能说明上次使用时间。** 清空废纸篓前仍会占用磁盘空间。打开「整理记录」可恢复到原处。若原目录已不存在，请先按清单重建目录。若已有同名文件，先核对并处理冲突，收工不会覆盖。清空废纸篓后可能需要重新下载。

In **Docker & models → Local models**, scan and expand an LM Studio model. Choose **Review model removal**. Check the file, its size and modification date. A model may still be needed even if it hasn't changed for months. Quit any apps using it and check other projects before confirming. **Trash still uses disk space.** Use History to restore the file before emptying Trash. Recreate a missing parent folder or resolve a name conflict first. AfterRun never overwrites a destination.

## 适用范围 · Eligibility

- 仅手动回收。每次只处理一个模型文件，保留目录。普通清理和定时任务都不会选择模型。
- 仅支持下列两个默认目录中的 `发布者/模型名/文件名.gguf`。模型目录必须只有这一个文件，包括隐藏项在内。文件至少 14 天未修改，设置的保留天数更长时按设置执行。
- 文件清单存在跳过项或缺失引用、同名目录含配套文件、分片、共享权重、链接、权限异常、跨卷、在用或无法确认占用状态时停止。主目录至模型目录任一级含 `.afterrun-keep`、`.git`、`.hg` 或 `.svn` 都受保护。Ollama、Hugging Face、自定义目录及不支持的格式请用原应用管理。
- 普通模型扫描不打开 GGUF。主动预检与确认执行会在本机读取有限的文件头，检查模型类型、分片标记和张量列表，不推理、不上传。预检凭据限同一路径和文件身份，有效期 5 分钟，使用一次后失效。同一路径再次成功预检会替换旧凭据。

| Default LM Studio root | Required relative layout |
| --- | --- |
| `~/.lmstudio/models` | `publisher/model/file.gguf` |
| `~/.cache/lm-studio/models` | `publisher/model/file.gguf` |

Only one explicitly selected file can move. Its folder must contain no other entries, including hidden items. Names use ASCII letters, digits and `._+-` without a leading or trailing dot. Retention uses the greater of 14 days and the configured retention period. Links, shared files, other volumes, unsafe permissions, active files and incomplete inventories are blocked. An ancestor with `.afterrun-keep`, `.git`, `.hg` or `.svn` is protected. Use the source app for other layouts, Ollama, Hugging Face or custom storage. Ordinary and scheduled cleanup never receive model candidates.

Inventory does not open GGUF files. Explicit preview and confirmation check a bounded header locally, without inference or uploading. The reader accepts a conservative subset of little-endian [GGUF v3](https://github.com/ggml-org/ggml/blob/master/docs/gguf.md) with recognized language-model architectures, a token embedding and common floating-point or [quantized tensor formats](https://github.com/ggml-org/llama.cpp/blob/master/gguf-py/gguf/constants.py). It walks up to 16 MiB of metadata and descriptors, skips long values, checks tensor extents and rejects [split markers](https://github.com/ggml-org/llama.cpp/blob/master/src/llama-arch.cpp). This cannot verify model quality or detect every external dependency. Open-file checks depend on process visibility in macOS. A model held entirely in memory may have no open handle.

## 命令行 · CLI

```sh
afterrun models
afterrun model-trash-preview "/absolute/path/from/the/report.gguf"
```

先核对预检返回的 `path`、`bytes`、`modified`、`expires_at`。如确定回收，将下方 `STAMP` 替换为本次预检返回的凭据。检查回执中的 `moved`、`recoverable` 与 `errors`，恢复时使用回执中的 `id`。

Check the preview path, allocated bytes, modification time and expiry. Only if you intend to move this file, use the returned `stamp` in the next command. It expires after five minutes and is consumed by one confirmed attempt. A new successful preview for that path invalidates the previous one. The command rechecks the inventory, file identity, permissions and activity under the shared application lock.

```sh
afterrun model-trash --stamp STAMP --confirm
```

Review the receipt's `moved`, `recoverable` and `errors`. To inspect or recover the original file, use the receipt's `id` as `BATCH`.

```sh
afterrun history --batch BATCH
afterrun restore BATCH
```

The private preview database holds hashes of the path and random stamp, a file fingerprint, retention and issue time. Expired rows are pruned on the next successful preview. Movement uses the existing local journal, which records the file path and recovery state. Keep CLI output private.
