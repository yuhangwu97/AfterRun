# Scheduling and local records · 定期运行与本机记录

[简体中文](#定期运行与本机记录)

## Choose when and what to run

1. Put AfterRun in a stable location such as Applications. Open **Settings → Schedule**. The default is **Manual only**. Choose a daily scan or a weekday and a local time. The time controls use a 24-hour clock.
2. Choose **Record**, **Notify** or **Auto-clean**. Record and Notify leave files in place. Notifications require macOS permission and apply to runs handled by the desktop app. The background agent and CLI always run silently.
3. Review the categories and minimum age. **Preview impact** checks the draft locally without moving files, saving settings, replacing the inventory or advancing the schedule. Editing the draft clears its preview.
4. **Save settings**. Changing the frequency, time, weekday or background option switches off Auto-clean in the draft. Select it again and confirm at save time if you want automatic moves. Until you save, the previous schedule remains in effect.

Automatic cleanup can move eligible diagnostic logs and recorded files from finished tasks to Trash. Scan warnings prevent automatic moves. Manual-only caches stay in place. AfterRun never empties Trash. See the [eligibility and protection rules](RULES.md).

## After quitting

With **Run the schedule after quitting** off, keep the app running, optionally in the menu bar. The desktop app checks for overdue work at startup. Missed intervals are combined into one catch-up run. Choosing a different frequency or time uses the next future slot.

Enable the background option and confirm when saving to register a separate per-user macOS LaunchAgent. It uses the installed executable's absolute path with the single argument `--run-due-only`. It checks for due work when loaded, including at login, and at the selected time using `StartCalendarInterval`. A previously due schedule can run immediately. The Mac must be signed in to your account. Sleep, system settings and a busy app can delay a run. The next eligible check can catch up. A quiet background run may handle the schedule even while the app is open.

**Open at login** launches the desktop app independently. The desktop app, background job and `afterrun run-due` share a local lock and due date. The background job also checks the saved background option. The next slot is recorded before any automatic file moves.

## Check or remove the registration

- Open **Settings → Schedule** and use **Check again** for a saved background schedule. Check background activity in macOS **System Settings → General → Login Items**. A registered job does not guarantee that a particular run succeeded.
- Before moving or uninstalling AfterRun, turn the background option off and save. Choose **Manual only** and save to stop desktop scheduling too. AfterRun saves the revocation first, then asks macOS to remove `~/Library/LaunchAgents/io.github.yuhangwu97.afterrun.schedule.plist`. A registration that remains after a successful local stop cannot run the saved schedule after quitting. A run already in progress may finish before the settings lock becomes available.
- If saving reports an error, check the saved settings and resolve any remaining draft changes. If a verified registration remains while runs after quitting are off, click **Retry removal** and confirm. This keeps scheduling after quit disabled. **Check again** only reads registration status. If macOS refuses the change, review Login Items and try again before uninstalling.
- If the file is missing but the job is loaded, sign out and back in, then check again. Unrecognized entries are left intact. Verify their owner and source before making changes. If the app moved, open it at the new location and finish removing its old registration before opting back in.

## Check the result

Expand **Run history and local data** in Settings. The last 90 attempts show time, source and result. Candidate counts and allocated bytes include manual-only caches. Moved counts files sent to Trash. Warnings include both scan warnings and operation notices. For failed or interrupted runs, check **History** for any file moves before retrying.

`~/Library/Application Support/AfterRun/state.sqlite3` stores settings, the latest inventory, scheduled attempts and daily storage observations. Each day keeps the last scan without warnings for up to 90 days. This retention policy does not remove task files, empty Trash or clear recovery records. See [Recovery](../SECURITY.md#recovery).

## 定期运行与本机记录

请先把收工放在“应用程序”等固定位置。在「定期与偏好」选择每日或每周的执行时间，按本地 24 小时制设置。默认仅手动检查。

1. 「只记录」和「仅提醒」均不会移动文件。桌面端发送通知需要 macOS 授权。后台任务和命令行执行时均不发通知。
2. 调整类别和最短保留期后，点「试算影响」可在本机检查当前草稿。试算不会移动文件、保存偏好、替换清单或推进计划。修改草稿后须重新试算。
3. 更改频率、时间、星期或后台选项后，草稿会关闭自动整理。如需自动移入废纸篓，请重新选择并在保存时确认。保存前仍按原设置执行。

自动整理只处理符合条件的诊断日志和已结束任务登记的临时文件。扫描有警告时会跳过自动移动。缓存只能手动整理，收工不会清空废纸篓。详见[整理规则](RULES.md)。

### 退出后如何运行

默认需要保持应用运行，可以选择留在菜单栏。下次打开时会检查到期计划，多次错过只补跑一次。更改频率或时间后从下个未来时段开始。

开启「退出收工后也按计划运行」并确认保存后，收工会为当前用户单独注册一个 macOS LaunchAgent。它使用当前可执行文件的绝对路径和唯一参数 `--run-due-only`，加载时（包括用户登录时）检查到期计划，并按 `StartCalendarInterval` 在指定时刻触发。原有计划已到期时，保存后可能立即执行。只在当前用户已登录时运行，休眠、系统限制或应用正忙可能导致延迟，后续检查时可补跑。桌面端打开时也可能由后台任务先执行，此时不会发通知。

「登录时启动」单独控制桌面应用。桌面端、后台任务和 `afterrun run-due` 共享本机操作锁和到期时间。后台任务还会检查已保存的后台开关。自动移动前会先记录下次执行时间。

### 核对注册和停止运行

- 在「定期与偏好」点击「重新核对」，也可在 macOS「系统设置 → 通用 → 登录项」核对后台活动权限。某次计划是否执行成功，请查看运行记录。
- 移动或卸载应用前，关闭后台选项并保存。若要同时停止桌面端计划，请选择「仅手动」并保存。收工先在本机保存停用决定，再请求 macOS 移除 `~/Library/LaunchAgents/io.github.yuhangwu97.afterrun.schedule.plist`。确认已保存关闭状态后，即使系统仍留有注册，退出后的后台任务也不会继续执行计划。已开始的操作可能会在保存设置前完成。
- 保存时若有错误，请核对已保存的选项，处理尚未保存的草稿。已关闭退出后运行且仍有可核验的注册时，点击「重试移除」并确认。重试不会重新开启计划。「重新核对」只读取注册状态。若 macOS 仍拒绝移除，请检查登录项，卸载应用前再次尝试。
- 若配置文件丢失但服务仍在，请注销并重新登录 macOS 后核对。无法核验的同名文件会原样保留，请先确认其来源与归属。若应用已移动，从新位置打开，完成移除旧注册后再按需开启。

### 查看结果

展开「计划记录与本机数据」，可查看最近 90 次的时间、来源和结果。候选项数及占用包含只能手动整理的缓存。移入废纸篓的数量按实际移动文件统计，提示数包含扫描警告和操作提示。遇到中断或失败时，请先到「整理记录」核对文件是否移动。

偏好、最新扫描清单、计划记录和每日空间趋势保存在 `~/Library/Application Support/AfterRun/state.sqlite3`。趋势保留最近 90 天每天最后一次无警告的扫描统计。此期限不影响任务文件、废纸篓和恢复记录。详见[恢复说明](../SECURITY.md#recovery)。
