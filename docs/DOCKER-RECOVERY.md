# Manual Docker image removal · 手动移除 Docker 镜像

**A deleted image bypasses Trash. AfterRun cannot restore it.** Keep any image you may need for a rollback, an offline rebuild, or a pending task. Preserve a verified copy independently before removal if needed.

**镜像删除后不会进入废纸篓，AfterRun 无法恢复。** 如果回滚、离线重建或后续任务可能用到它，请保留镜像。需要备份时先在其他位置独立备份并验证。

## Review one image

1. In Resources, select Docker and read the [local inventory](RESOURCES.md#docker). Expand an image. An unreferenced image can still be protected. The build cache is always read-only.
2. Choose **Review image removal** if available. The app checks the full image ID against the current engine. Check the context, dates, size and ID. Pause builds, deployments, retagging and other clients that could change the image. Confirm that no task or rollback requires it. Cancel if unsure.
3. Confirm permanent removal separately within 90 seconds. The desktop app reruns the checks before issuing a single [Docker Engine image deletion](https://docs.docker.com/reference/api/engine/version/v1.50/#tag/Image/operation/ImageDelete) by full ID with `force=false` and `noprune=true`. It never requests a prune, deletes a container or volume, or changes a remote engine.
4. A verified result requires both an explicit deletion receipt for the expected ID without any untagging and a fresh inventory on the same engine showing it absent. Any other outcome requires inspection of the original engine. The app never retries removal. Docker VM disk usage may not fall by the displayed image size.

在「资源 → Docker」读取清单，展开镜像。无容器引用也可能受保护。选择「预览单个镜像回收」后核对上下文、完整 ID、大小和日期。请暂停构建、部署、重新打标签和其他可能更改镜像的操作，确认无任务或回滚依赖，再单独确认永久删除。90 秒后预览失效。删除前会重新检查，删除后必须同时收到对应 ID 的删除回执且无标签移除记录、从同一引擎回读确认镜像不存在，才会显示成功。结果不确定时请检查原引擎，应用不会自动重试。不会清理容器、卷、构建缓存或远端资源。虚拟磁盘实际释放空间可能小于镜像大小。

The CLI is read-only for Docker. `afterrun docker` lists preliminary candidates. `afterrun docker-preview <full-sha256-id>` performs the additional checks. Its short-lived preview cannot authorize a desktop operation. No scheduler, assistant or MCP call can remove an image.

CLI 的 Docker 功能仅用于查看清单和预检。命令行生成的预览不能授权桌面端删除。计划任务、助手和 MCP 均不提供删除镜像能力。

## What blocks an action

- Only an identified, non-Swarm daemon on a [supported local socket](RESOURCES.md#docker) is eligible. The app binds the preview to the daemon, context, socket identity, Docker configuration metadata, API version, full image ID, size and timestamps. The desktop process keeps one single-use preview in memory.
- The image must be present once in the usage report, the full list and the engine's dangling list. The engine must report zero shared bytes, zero container references, no child or parent image, no repository tags, no repository digests, no labels and a supported image type. Both creation and last-tag timestamps must be known and at least 30 days old. Unknown or zero dates block removal.
- An unmatched container, any reported active build cache, image mounts, ambiguous metadata or conflicting evidence blocks removal. The checks include stopped containers. The app reads engine metadata locally and omits Docker labels, configuration values, environment data and raw engine responses from the UI and CLI.
- The engine does not offer an atomic “delete only if still untagged” condition. A [single tag added concurrently](https://github.com/moby/moby/blob/v28.3.0/daemon/images/image_delete.go#L163-L185) can be removed even without force. The app checks again immediately before sending the request. Only you can verify external rollback requirements, work in progress and whether another client might modify an image. Skip removal if these cannot be confirmed.

仅支持身份明确、未加入 Swarm 的标准本机引擎。清单、引擎、上下文或套接字变化会使复核失败。镜像必须是独立悬空镜像，无父子关系、共享层、容器引用、仓库标签、仓库摘要或镜像标签，创建与最后打标签均已满 30 天。时间缺失或为零时保留。存在未匹配容器、镜像挂载、使用中的构建缓存或其他不确定证据时也会跳过。

Docker 不提供「仅当仍无标签时删除」的原子条件。即使不强制删除，并发新增的单个标签仍有可能被删除。应用会在发出请求前再次核对。外部回滚计划、在途任务和并发修改需要使用者确认，无法确认时请取消。
