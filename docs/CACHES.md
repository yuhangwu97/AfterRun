# Developer and browser caches / 开发与浏览器缓存

[English](#english) · [中文](#中文)

## English

### Before you move files

AfterRun measures allocated space for the default macOS locations below, even when their cleanup switches are off. **Developer and browser candidates require manual selection.** A scheduled run never moves these files. Review individual paths and close the relevant build tools or browser first. Keep the cache if you need to work offline. New builds, installs and page loads can take longer or require network access.

The inventory reads directory entries and metadata. A recognized cache path alone is insufficient. A candidate must be a single-link, non-executable regular file owned by this user. Both last modification and reported last access must meet the retention threshold. Access timestamps can be stale on macOS. The app also excludes hidden, immutable, append-only, dataless and world-writable cache files. Before a move it rechecks the path, markers, file identity, age and current open references. These checks cannot predict a tool's next request.

A `.afterrun-keep` marker protects the directory containing it and all its descendants. Git, Mercurial and Subversion markers provide the same protection. Links are never followed. The [compiled policy](../crates/core/src/scan.rs) binds each [inventory rule](../rules/) to its tool, category and exact home-relative root. Custom npm, Cargo, Go, pip, Xcode and browser cache paths are outside this policy.

### Default macOS locations

| Tool | Inventory inside the home directory | What can enter the preview |
| --- | --- | --- |
| npm | [`.npm/_cacache`](https://docs.npmjs.com/cli/v11/commands/npm-cache/) | [SHA-512 content](https://github.com/npm/cacache/blob/latest/lib/content/path.js) with the exact two-level hex layout, plus [UUID temp files](https://github.com/npm/cacache/blob/latest/lib/util/tmp.js). The package index, projects, installed dependencies and `_npx` environments stay untouched. |
| Cargo | [`.cargo/registry/cache`](https://doc.rust-lang.org/cargo/guide/cargo-home.html) | Standard crates.io registry archives with a numeric three-part version, only when a corresponding extracted `registry/src` directory has a regular, user-owned `.cargo-ok` marker. Source files, executables, Git dependencies, alternate registries and credentials are excluded. Cargo may still need to download the archive again. |
| Go | [`Library/Caches/go-build`](https://go.dev/src/cmd/go/internal/cache/default.go) | [Action and output entries](https://go.dev/src/cmd/go/internal/cache/cache.go) with a 64-digit hexadecimal key, matching two-digit bucket and `-a` or `-d` suffix. Module sources and installed tools are outside the root. |
| pip | [`Library/Caches/pip/{http,http-v2,wheels}`](https://pip.pypa.io/en/stable/topics/caching/) | Only HTTP responses with the [five-level hash layout](https://github.com/pypa/pip/blob/main/src/pip/_internal/network/cache.py). If both parts of a v2 response exist, both must pass the age and file checks. Select both together to avoid leaving an unusable half. Local wheel builds are measured only. |
| Xcode | [`Library/Developer/Xcode/DerivedData/ModuleCache.noindex`](https://developer.apple.com/forums/thread/767051) | Only unlocked, hashed [Clang precompiled modules](https://clang.llvm.org/docs/Modules.html) matching the expected `.pcm` layout. Debugging may require rebuilding modules. Project build products, archives, device support and simulators stay out of scope. |
| Chromium | [`Library/Caches/Chromium`](https://chromium.googlesource.com/chromium/src/+/main/docs/user_data_dir.md) | Only recognized HTTP cache entries inside `Default` or numbered `Profile N` directories. |
| Playwright | [`Library/Caches/ms-playwright`](https://playwright.dev/docs/browsers#managing-browser-binaries) and [`Library/Caches/ms-playwright-mcp`](https://github.com/microsoft/playwright.dev/blob/main/mcp/configuration/user-profile.mdx) | Only the same Chromium HTTP entries within `mcp-{chrome,chromium,msedge}-<hex>` workspaces. Installed browsers and executable bundles are never candidates. |

For Chromium-based profiles the policy matches only [Simple Cache file names](https://github.com/chromium/chromium/blob/main/net/disk_cache/simple/simple_util.cc) in `Cache/Cache_Data`. A regular entry must be a single `<16 lowercase hex>_0` stream with no matching `_1` or `_s` sibling. Old, already-doomed `todelete_` streams are also recognized. Browser singleton or lock markers suppress affected candidates. The scanner leaves account state, cookies, history, extensions, cache indexes and profile settings alone. In an AfterRun task folder, a `Local State`, `Preferences` or `Default/Preferences` marker protects the **entire marked tree**, even after task completion.

### Review and recovery

The preview reserves capacity for eligible logs and completed tasks, then shares the remaining slots across manual cache groups. If the 5,000-file limit is reached, review and rescan in batches. Cache preview truncation alone does not interrupt the schedule. Incomplete scans still block automatic moves.

Moved items remain in the macOS Trash and consume disk space until removed. Use History to restore an item while it is available. A tool that has regenerated a file at the original path prevents automatic restoration there. AfterRun does not overwrite the replacement or empty Trash.

## 中文

**开发缓存和浏览器缓存仅供手动勾选，计划整理不处理。** 关闭对应选项后仍会统计占用。请先退出相关工具和浏览器，核对路径和保留期。需要离线构建时，请保留下载缓存。清理后可能重新下载、重新编译或重新加载网页。

- 仅识别上表列出的 macOS 默认目录和精确文件格式。npm 只纳入标准缓存内容和 UUID 临时文件。Cargo 压缩包须有已解包标记。Go 只涉及构建缓存。pip 仅处理 HTTP 响应，建议同时选择配对文件，保留本地构建的 wheel。Xcode 只涉及符合格式的预编译模块，不清理工程产物。
- Chromium 和 Playwright 仅识别指定工作区的独立旧 HTTP 缓存及浏览器已标记待删的缓存流。浏览器安装包、完整用户目录、Cookie、登录状态和历史记录不会进入候选。检测到浏览器占用标记时跳过。任务临时区中如有 `Local State`、`Preferences` 或 `Default/Preferences`，包含标记的整棵目录会受保护。
- 缓存最后访问和修改时间都要超过保留期。访问时间可能不准确，执行时还会复查文件身份和实际占用。程序不跟随链接，跳过版本库、硬链接、可执行文件、受保护文件和含 `.afterrun-keep` 标记的目录。
- 每次最多预览 5,000 项，优先保留日志与已结束任务，再按组分配缓存名额。遇到上限时请分批整理并重新扫描。仅手动缓存超出本批容量不影响定期整理。扫描不完整时仍会暂停自动移动。
- 移入废纸篓后仍占用磁盘。清空前可从历史记录恢复。若工具已在原位置新建同名文件，恢复不会覆盖它。
