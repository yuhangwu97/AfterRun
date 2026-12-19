# Space forecast · 空间预测

Open **Trends → Forecast**. The selector switches between free space on the home volume and storage used by a tool. The tool list puts budgets already reached first, then the nearest projected crossings. **Review** filters Storage to that tool with no files selected. Forecasts run on existing local statistics and never trigger cleanup, notifications, model calls or uploads.

打开「增长趋势 → 空间预测」，从下拉菜单选择主目录所在磁盘的可用空间或单个工具的占用。工具列表优先显示已达到提醒值的工具，其次是预计最早触线的工具。「核对」会在空间概览中筛选该工具，保留空选状态。预测仅使用本机已有统计，不会触发整理、通知、模型调用或上传。

## What to look for · 怎样读图

- The solid line joins actual readings. The dashed line starts at the last complete scan and stops at the threshold or the end of the projection. The wedge shows how the crossing changes at faster or slower rates. When all three rates coincide, the lines overlap.
- Free space includes the effects of other apps, macOS and files still in Trash. Tool counts cover recognized folders only. The two measurements are estimated independently. A growing folder cannot establish why free space fell.
- The alert settings apply to both history and projections. A zero threshold disables that forecast. The disk alert requires **less than** the threshold. At equality the chart marks the boundary separately. The tool budget is reached **at or above** its value. Existing crossings are reported as readings.
- Use **Tool storage** or **Free disk** to inspect the underlying history over 7, 30 or 90 days. Two observed dates are enough to compare changes. A dash means a tool was missing on one of the dates.

实线连接实际观测，虚线从最近一次完整扫描推算到提醒值或预测期末。阴影表示不同变化速度对应的范围。变化速度一致时，阴影会收窄至一条线。

磁盘余量还会受其他应用、系统活动和废纸篓占用影响。工具只统计识别到的目录。两者独立计算，无法据此认定具体目录造成了磁盘余量下降。

当前提醒值设为 0 时关闭对应预测。磁盘余量严格低于设定值才提醒，正好相等会单独标明。单工具占用达到或超过设定值即算触线。已触线时显示实测状态。切换到「工具占用」或「磁盘可用」可查看近 7、30 或 90 天的历史，两天即可比较。某天缺少工具记录时用横线表示。

## Calculation · 计算口径

1. Use the last complete scan on each local date in the past 90 days, including today. A partial scan stays available in Storage. It cannot replace the complete reading. Missing dates and missing tool measurements are skipped. Each series needs at least five observed dates. **Schedule scans** opens settings to collect them.
2. Divide every pair's signed byte change by actual elapsed seconds and multiply by 86,400. The median of these daily rates is the estimated pace. The 25th and 75th percentiles give the displayed range. This is a range of observed slopes, with no assigned probability.
3. For a trend toward the threshold, divide the remaining gap by the absolute pace. Repeat for both quartiles. Dates start at the last complete reading. A history spanning under 7 elapsed days projects 7 days ahead, 7 to under 15 projects 14, and 15 or more projects 30. Dates beyond that window are withheld. If only the faster rate crosses, the card flags that scenario.
4. Suppress dates for tiny rates (under 1 MB/day), movement away from the threshold, conflicting directions, large spread or a recent change of pace. Check the last five and last three observations separately. Project all readings to the last scan time and compare their median with the actual latest value. Large deviations suspend projection.
5. Higher stability requires at least ten dates, a middle-half spread of at most half the median magnitude, median absolute deviations no larger than a typical step and a recent pace between half and double the overall rate. Other accepted projections show moderate stability. Both labels describe the observed data only.
6. Rescan after an incomplete scan, an invalidated preview or a missed projected window. A reading also expires after 1.5 times its median sample interval, bounded to 2–8 days.

近 90 个本地日期内，每天保留末次完整记录。扫描不完整会保留在空间概览中，不覆盖当天完整记录。每项至少需要 5 个不同日期，缺失日期和工具记录均跳过。可用「设置计划扫描」定期积累记录。

任意两次记录的差值按实际间隔秒数折算到 24 小时，取所有日变化的中位数。用距离提醒值的差额除以变化速度，得到预计触线时间。再用第 25、75 百分位的速度估算时间范围。该范围只描述历史速度分布，不代表发生概率。

起点是最近一次完整扫描。观测跨度不足 7 天推算 7 天，满 7 天且不足 15 天推算 14 天，满 15 天推算 30 天。超出范围不报日期，只有较快速度可触线时单独提示。

每日变化小于 1 MB、远离提醒值、波动大、最近 5 次或 3 次走势反转、最新值偏离趋势过大时不报日期。稳定度较高要求至少 10 个观测日，日变化中间一半的跨度不超过中位速度绝对值的一半，典型偏差不超过一次常规间隔的变化量，近期速度在整体速度的 0.5 到 2 倍之间。其余通过检查的估算标为中等。

最近扫描不完整、预览失效或预计最早触线时间已过时，应重新扫描。记录有效期取扫描间隔中位数的 1.5 倍，最短 2 天，最长 8 天。
