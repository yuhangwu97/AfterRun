# Docker and local models · Docker 与本地模型

Choose **Docker** or **Local models** and request a report. Each tab reads its own data on demand. Switching tabs keeps the last result until you refresh or leave the page. Reports stay in memory. These readers do not register cleanup candidates, run on a schedule, send model data to an API, or modify Docker state.

选择 Docker 或本地模型后点击读取。两个页签各自按需扫描，切换页签保留页面内上次的结果，离开页面即清空。资源报告不写入趋势数据库，不参与自动整理。

```sh
afterrun docker
afterrun models
```

CLI output is JSON and can include local image tags, container names and model paths. Review it before sharing.

命令行输出含镜像标签、容器名称和模型路径，分享前请检查隐私信息。

## Separate manual actions · 手动回收

- [Docker image removal](DOCKER-RECOVERY.md) is permanent. Only a strictly verified single dangling image can proceed. No build cache, containers or volumes can be removed. 仅对符合严格条件的单个悬空镜像开放永久删除，不回收缓存、容器或卷。
- [LM Studio model recovery](MODEL-TRASH.md) explicitly reads a GGUF header before a possible move to Trash. 单独预检会读取 GGUF 头部，仅允许逐个确认合格文件，移入废纸篓后可从整理记录尝试恢复。

## Docker

AfterRun checks the selected [Docker context](https://docs.docker.com/engine/manage-resources/contexts/) and resolves its Unix socket. It accepts the standard local sockets for Docker Desktop, OrbStack and the default Colima profile, plus the system Docker socket if it resolves to a permitted endpoint. Unknown contexts, sockets owned by another regular user, network endpoints, custom Docker configuration directories and conflicting environment overrides are rejected. The GUI inherits the environment of its launcher. A shell can therefore select a different context from Finder.

The system curl executable has its configuration and proxy environment disabled. It uses local GETs to check the version, daemon identity and the [disk usage report](https://docs.docker.com/reference/cli/docker/system/df/), negotiating Docker Engine API 1.44 through 1.50. No volumes are requested. There is no automatic fallback to another context, no Docker CLI plugin execution, no registry lookup and no prune operation.

- An image appears as unreferenced only if Docker reports zero references and the [all-container list](https://github.com/moby/moby/blob/v28.3.0/daemon/disk_usage.go) has no matching image ID. Stopped, paused, and created containers count. Expand a row to inspect all tags and the matching container states. Unknown or disagreeing counts need review.
- Unique image space sums the known size minus known shared layers for those unreferenced images. Unknown sizes contribute nothing to the estimate. Multiple tags do not multiply the image total.
- The build cache estimate only counts entries reported as both idle and unshared by the current engine. It does not inspect external builders. Image and cache figures should not be added together to predict free space on macOS. Rollback images, hot caches and sparse VM disks can change the actual benefit.

仅支持能验证的本机 Unix 套接字。若被拒绝，请在同一用户下检查当前 Docker 上下文、环境变量和本机引擎。不会回退到其他连接。仅在引擎报告零引用且所有容器（含停止状态）均未匹配该镜像时标为无引用。展开可核对标签、容器与状态。独占空间排除共享层及未知大小，构建缓存估算只含闲置且未共享的条目。两项均不可直接当作 Mac 能释放的容量，尤其要保留回滚版本。

## Local models · 本地模型

| Provider | Locations checked under the current user's home |
| --- | --- |
| [Ollama](https://github.com/ollama/ollama/blob/main/manifest/manifest.go) | `~/.ollama/models/manifests`, `~/.ollama/models/blobs` |
| [LM Studio](https://lmstudio.ai/docs/app/advanced/import-model) | `~/.lmstudio/models`, `~/.cache/lm-studio/models` |
| [Hugging Face Hub](https://huggingface.co/docs/huggingface_hub/guides/manage-cache) | `~/.cache/huggingface/hub/models--*` |

The scan counts allocated blocks for regular files, including local metadata. Totals identify files by device and inode, so a hard link or a blob referenced by multiple models is counted once. An individual model row includes the full cost of its referenced files. Shared bytes are a subset of the total. APFS clones and compression can make the numbers differ from physically reclaimable space.

Ollama grouping reads small manifest files, never the contents of weight blobs. Unmatched blobs can belong to partial downloads or unsupported manifest formats. LM Studio files are grouped by publisher and model folder. Hub revisions are grouped within each repository. Snapshot links are inspected by link text and never followed. Other symlinks and custom model roots are outside this scan.

Expand a row to see up to 12 of its largest files. Hover over a size for the logical file length. Finder actions rebuild the inventory and only reveal freshly validated result paths. For unsupported models, use the originating model manager. An unmatched or shared blob is never an instruction to delete it.

按已分配磁盘块统计，包含本地元数据。硬链接和多个模型共用的权重按设备与文件编号去重，单行显示模型所引用的完整文件，不能直接相加。APFS 克隆和压缩也可能影响实际回收量。不会读取权重正文，不跟随快照链接，不扫描自定义模型根目录。未匹配文件可能仍在下载，或属于尚未解析的清单格式。

展开每组可查看最大的 12 个文件，在大小上悬停可查看逻辑长度。访达定位前会重新核对清单。其他模型请在原工具中管理，勿直接删除共用权重。
