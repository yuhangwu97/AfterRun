<p align="center"><img src="src-tauri/icons/128x128.png" width="92" alt="AfterRun"></p>

# AfterRun · 收工

AI 负责干活，收工负责善后。

AfterRun 是一款开源的 macOS 桌面工具。你可以查看 Codex、Claude Code 等编程工具的磁盘占用，跟踪哪些目录增长最快，把确认不需要的中间文件移入废纸篓。无需账号或模型密钥，数据留在本机。

[English](README.md) · [整理规则](docs/RULES.md#中文) · [CLI、MCP 和 Skill](docs/AGENT-INTEGRATION.md) · [安全与恢复](SECURITY.md)

![收工首次启动，真实 Mac 窗口](docs/images/welcome.png)

## 本机安装

当前为 0.1 预览版。需要 macOS 13 及以上、Xcode 命令行工具、Rust 和 Cargo、Node.js 22.12 及以上与 Corepack。请使用普通用户运行。

```sh
git clone https://github.com/yuhangwu97/AfterRun.git
cd AfterRun
corepack enable
pnpm install --frozen-lockfile
pnpm package
```

打开 `target/packages` 下的 DMG，把 AfterRun 拖入“应用程序”。本机构建采用临时签名，未经过 Apple 公证。开发时运行 `pnpm desktop`。仅启动前端无法访问本机能力。

## 第一次使用

1. 点击“开始扫描”。第一次扫描只统计文件，默认不选中任何文件。
2. 点击图例按工具筛选。展开目录查看具体文件，使用访达按钮定位。工具总占用和符合整理条件的容量分别统计。
3. 勾选后再次核对清单。执行前重新检查文件身份、最后修改时间、所有者及可观察到的占用状态。无法确认时跳过。
4. 在“整理记录”查看每批文件、操作提示和全盘可用空间变化。移动到废纸篓仍占空间，收工不会代你清空。清空前可尝试恢复，目标重名时不会覆盖。
5. 在“定期与偏好”选择每日或每周一本地时间 9 点扫描。自动移入废纸篓需要单独确认。软件运行时才执行计划，错过多次在下次运行时补一次。有扫描警告时跳过自动整理。

![收工在隔离样例目录中的扫描结果](docs/images/storage.png)

## 清理边界

- 默认保留 14 天。仅识别特定格式的 Codex 桌面旧日志、Claude Code 旧调试日志，以及已明确标记可丢弃的任务文件。任务结束时间和文件修改时间都要满足保留期。
- 会话、工作树、快照、配置、凭据、数据库及未知工具目录没有清理入口。Cursor、OpenCode、Gemini CLI、Playwright 当前只统计。任务临时区只放可重建的中间文件，切勿在里面存放密钥、源码和交付物。
- “增长趋势”保留最近 90 天的每日末次统计，至少需要两个不同日期的观测点。占用回升根据实际观测推断，不能证明具体是哪个进程写入。
- “后台进程”按可识别的父子关系显示常驻内存、生命周期平均 CPU、运行时长、系统压力和交换空间。仅对身份可复核的部分辅助进程提供退出请求，需手工确认。
- “任务临时区”也能通过 CLI、MCP 和 Skill 使用。已恢复的同卷同 inode 文件会跳过后续自动整理。手动清理仍需确认。

## 数据位置与卸载

本机目录 `~/Library/Application Support/AfterRun` 保存最近的扫描清单、趋势汇总、偏好、任务目录和恢复记录。路径与任务名称可能包含隐私，请勿直接上传数据库或终端输出。卸载前先关闭登录启动，处理待恢复文件，并移出需要保留的任务数据。删除该目录会丢失任务文件和恢复依据。

[手工验收记录](docs/VERIFICATION.md) · [贡献指南](CONTRIBUTING.md) · [Apache-2.0](LICENSE)
