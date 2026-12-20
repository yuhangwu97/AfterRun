<script setup lang="ts">
import { computed, onBeforeUnmount, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { LoaderCircle, ShieldCheck } from 'lucide-vue-next'
import { api, type Settings, type SchedulePreview as PreviewResult } from './api'
import { accept, announce, ask, dirty, pending, run, snapshot, syncFailed } from './store'
import { categoryName, shortPath, stamp, t } from './display'
import SchedulePreview from './SchedulePreview.vue'
import RunHistory from './RunHistory.vue'

const saved = computed(() => snapshot.value!.settings)
const copy = (settings: Settings): Settings => ({ ...settings, protected_groups: [...settings.protected_groups] })
const draft = ref<Settings>(copy(saved.value))
const externalChange = ref(false)
function differs(a: Settings, b: Settings) {
  const keys = Object.keys(a) as (keyof Settings)[]
  if (keys.some(key => key !== 'protected_groups' && key !== 'harness_roots' && a[key] !== b[key])) return true
  if (JSON.stringify(a.harness_roots) !== JSON.stringify(b.harness_roots)) return true
  const other = new Set(b.protected_groups)
  return a.protected_groups.length !== b.protected_groups.length || a.protected_groups.some(id => !other.has(id))
}
const scheduled = computed(() => draft.value.cadence !== 'manual')
const weekdays = computed(() => [
  t('周一', 'Monday'), t('周二', 'Tuesday'), t('周三', 'Wednesday'), t('周四', 'Thursday'),
  t('周五', 'Friday'), t('周六', 'Saturday'), t('周日', 'Sunday'),
])
const pad = (n: number) => String(n).padStart(2, '0')
function timing(s: Settings) {
  return [s.cadence, s.schedule_hour, s.schedule_minute, s.cadence === 'weekly' ? s.schedule_weekday : 0].join('/')
}
function describeTime(s: Settings) {
  const day = s.cadence === 'daily' ? t('每天', 'Every day') : t('每', 'Every ') + weekdays.value[s.schedule_weekday - 1]
  return day + ' ' + pad(s.schedule_hour) + ':' + pad(s.schedule_minute)
}
function changeSchedule() {
  draft.value.automatic = false
}
type Registration = 'registered' | 'absent' | 'orphan' | 'repair' | 'conflict' | 'checking' | 'unknown'
const registration = ref<Registration>('checking')
const checkRemoval = ref(false)
const residual = computed(() => !saved.value.background_schedule &&
  (checkRemoval.value || ['orphan', 'repair', 'conflict'].includes(registration.value)))
let request = 0
async function checkRegistration() {
  const current = ++request
  registration.value = 'checking'
  try {
    const status = await invoke<Registration>('background_status')
    if (current === request) {
      registration.value = status
      if (status === 'absent' || status === 'registered') checkRemoval.value = false
    }
  } catch {
    if (current === request) registration.value = 'unknown'
  }
}
watch(() => saved.value.background_schedule && timing(saved.value), checkRegistration, { immediate: true })

// Revocations may already be committed even if macOS refused the separate
// login-item change. Preserve any other unsaved edits in the form.
async function persist(next: Settings, expected: Settings, removal = false) {
  try {
    accept(await api.configure(next, expected))
  } catch (failure) {
    if (removal || (expected.background_schedule && !next.background_schedule)) checkRemoval.value = true
    try {
      accept(await api.state())
      await checkRegistration()
    } catch {
      syncFailed.value = true
    }
    throw failure
  }
}

async function retryRemoval() {
  if (pending.value || dirty.value || saved.value.background_schedule || registration.value !== 'repair') return
  const current = copy(saved.value)
  if (!await ask({
    title: t('移除残留的后台注册？', 'Remove the leftover background registration?'),
    description: t('只移除经核验的收工计划注册。退出后运行将保持关闭，其他设置不变。',
      'Only the verified AfterRun schedule registration will be removed. Runs after quitting stay off. Other settings stay unchanged.'),
    files: ['~/Library/LaunchAgents/io.github.yuhangwu97.afterrun.schedule.plist'],
    confirm: t('移除注册', 'Remove registration'), caution: true,
  })) return
  await run('settings', async () => {
    checkRemoval.value = true
    await persist(current, current, true)
    await checkRegistration()
    if (registration.value === 'absent') announce(t('后台注册已移除', 'Background registration removed'))
  })
}
const report = shallowRef<PreviewResult>()
const visibleGroups = ref(10)
const nextRun = computed(() => report.value ? report.value.next_run :
  timing(draft.value) === timing(saved.value) ? snapshot.value?.next_run : null)
const afterScan = computed(() => draft.value.automatic ? 'move' : draft.value.notifications ? 'notify' : 'record')
const protectedList = computed(() => {
  const groups = new Map(snapshot.value!.latest?.groups.map(g => [g.id, g]))
  const kept = new Set(draft.value.protected_groups)
  return [...new Set([...saved.value.protected_groups, ...kept])].map(id => {
    const group = groups.get(id)
    const name = group ? group.tool + ' · ' + categoryName(group.category) : id
    return { id, name, path: group ? shortPath(group.path) : '', kept: kept.has(id) }
  })
})
const released = computed(() => protectedList.value.filter(g => !g.kept))
function toggleGroup(id: string) {
  const groups = new Set(draft.value.protected_groups)
  if (groups.has(id)) groups.delete(id)
  else groups.add(id)
  draft.value.protected_groups = [...groups]
}
function setMode(mode: 'record' | 'notify' | 'move') {
  draft.value.automatic = mode === 'move'
  if (mode !== 'move') draft.value.notifications = mode === 'notify'
}
const invalid = computed(() => {
  const { retention_days: days, low_space_gb: free, tool_budget_gb: budget } = draft.value
  return !Number.isInteger(days) || days < 1 || days > 365 ||
    [free, budget].some(n => !Number.isInteger(n) || n < 0 || n > 100000)
})
watch(saved, (next, previous) => {
  if (!differs(previous, next)) return
  report.value = undefined
  if (!differs(draft.value, previous)) draft.value = copy(next)
  else if (differs(draft.value, next)) externalChange.value = true
})
watch([draft, saved], () => {
  dirty.value = differs(draft.value, saved.value)
  if (!dirty.value) externalChange.value = false
}, { deep: true })
watch(draft, value => {
  if (value.cadence === 'manual') value.background_schedule = false
  if (value.cadence === 'manual' || !(value.logs || value.scratch)) value.automatic = false
  report.value = undefined
}, { deep: true })
watch([() => snapshot.value?.latest?.id, () => snapshot.value?.next_run], () => { report.value = undefined })
onBeforeUnmount(() => { dirty.value = false })

async function preview() {
  if (invalid.value || pending.value) return
  const next = copy(draft.value)
  report.value = undefined
  await run('schedule-preview', async () => {
    const response = await api.schedulePreview(next)
    if (!differs(draft.value, next)) report.value = response
  })
}

async function save() {
  if (invalid.value || !dirty.value || pending.value) return
  const next = copy(draft.value)
  const expected = copy(saved.value)
  if (!differs(next, expected)) return
  if (externalChange.value && !await ask({
    title: t('覆盖其他地方保存的偏好？', 'Replace settings saved elsewhere?'),
    description: t('当前草稿会替换其他地方保存的偏好。若要采用最新偏好，请取消并点“撤销更改”。',
      'Your draft will replace the newer settings. Cancel and choose Revert to use the latest settings instead.'),
    confirm: t('继续保存', 'Continue'), caution: true,
  })) return
  const categories = [next.logs && t('旧诊断日志','old diagnostic logs'), next.scratch && t('已结束任务的临时文件','files from finished tasks')].filter(Boolean).join(t('、',', '))
  const register = next.background_schedule && (!expected.background_schedule ||
    timing(next) !== timing(expected) || next.schedule_weekday !== expected.schedule_weekday)
  if (next.automatic || released.value.length || register) {
    const lines: string[] = []
    if (register || next.automatic) {
      lines.push(describeTime(next) + t('，按本地时间执行。', ' local time.'))
      if (next.background_schedule) lines.push(t(
        '退出收工后，macOS 仍会在登录期间执行计划。后台执行不发通知。请将应用保留在当前位置。',
        'macOS can run the schedule silently while signed in, even after you quit. Keep AfterRun in its current location.'
      ))
      if (timing(next) === timing(expected)) lines.push(t('已到期的计划可能在保存后立即执行。', 'An overdue schedule can run immediately after saving.'))
      if (!next.automatic) lines.push(t('只检查并记录，不移动文件。','Checks and records results without moving files.'))
    }
    if (next.automatic) {
      lines.push(t(
        '符合条件且已保留至少 ' + next.retention_days + ' 天的' + categories + '会自动移入废纸篓，无需再次确认。请先保留交付物。',
        'Eligible ' + categories + ' at least ' + next.retention_days + ' days old can move to Trash without further confirmation. Keep deliverables elsewhere.'
      ))
    }
    if (released.value.length) lines.push(next.automatic
      ? t('以下分组将解除保护。符合自动整理规则的文件可能从下次扫描起被移入废纸篓。',
        'These groups will lose protection. Eligible files may move to Trash automatically from the next scheduled scan.')
      : t('保存后将解除以下分组的保护。当前计划不会自动移动文件。',
        'Saving removes protection from these groups. Automatic cleanup will be off.'))
    if (!await ask({
      title: next.automatic ? t('允许定期移入废纸篓？', 'Allow scheduled moves to Trash?') : register
        ? t('允许退出后运行计划？', 'Allow scheduled runs after quitting?') : t('确认解除保护？', 'Remove protection?'),
      description: lines.join('\n\n'),
      files: released.value.map(g => g.path ? g.name + ' · ' + g.path : g.id),
      caution: true, confirm: next.automatic || register ? t('保存并允许','Save and allow') : t('保存并解除','Save and remove protection'),
    })) return
  }
  await run('settings', async () => {
    await persist(next, expected)
    draft.value = copy(saved.value)
    announce(t('偏好已保存','Settings saved'))
  })
}
</script>

<template>
  <form @submit.prevent="save">
    <div class="scroll">
      <fieldset :disabled="!!pending">
        <div class="section-title">
          <h2>{{ t('定期检查', 'Schedule') }}</h2>
          <small v-if="!scheduled">{{ t('没有计划任务', 'No scheduled run') }}</small>
          <small v-else-if="nextRun && nextRun * 1000 <= Date.now()" class="warning">{{ t('已到期 ', 'Due since ') + stamp(nextRun) }}</small>
          <small v-else-if="nextRun">{{ dirty ? t('保存后预计 ', 'After saving · ') : t('下次执行 ', 'Next run · ') }}{{ stamp(nextRun) }}</small>
          <small v-else>{{ t('试算可查看下次执行时间', 'Preview to see the next run') }}</small>
        </div>
        <div class="panel">
          <label class="row">
            <span class="item-text">{{ t('扫描频率', 'Scan frequency') }}<small>{{ t('更改频率、时间或后台运行选项后，须重新选择自动整理。', 'Changing the schedule or background option turns off automatic cleanup.') }}</small></span>
            <select v-model="draft.cadence" @change="changeSchedule">
              <option value="manual">{{ t('仅手动', 'Manual only') }}</option>
              <option value="daily">{{ t('每天', 'Daily') }}</option>
              <option value="weekly">{{ t('每周', 'Weekly') }}</option>
            </select>
          </label>
          <div v-if="scheduled" class="row">
            <span class="item-text">{{ t('执行时间', 'Run at') }}<small>{{ t('按本地时间，使用 24 小时制。', 'Local time, 24-hour clock.') }}</small></span>
            <div class="clock" role="group" :aria-label="t('执行时间', 'Run at')">
              <select v-if="draft.cadence === 'weekly'" class="day" v-model="draft.schedule_weekday" :aria-label="t('星期', 'Weekday')" @change="changeSchedule">
                <option v-for="(day, i) in weekdays" :key="i" :value="i + 1">{{ day }}</option>
              </select>
              <select v-model="draft.schedule_hour" :aria-label="t('小时', 'Hour')" @change="changeSchedule">
                <option v-for="h in 24" :key="h" :value="h - 1">{{ pad(h - 1) }}</option>
              </select>
              <span aria-hidden="true">:</span>
              <select v-model="draft.schedule_minute" :aria-label="t('分钟', 'Minute')" @change="changeSchedule">
                <option v-for="m in 60" :key="m" :value="m - 1">{{ pad(m - 1) }}</option>
              </select>
            </div>
          </div>
          <label v-if="scheduled" class="row">
            <span class="item-text">{{ t('退出收工后也按计划运行', 'Run the schedule after quitting') }}
              <small v-if="draft.background_schedule">{{ t('登录期间由 macOS 运行，登录时检查错过的计划。后台执行不发通知。', 'macOS checks for missed runs at login and runs the schedule while signed in. Background runs are silent.') }}</small>
              <small v-else>{{ t('关闭时，需保持收工运行。错过的计划会在下次打开时检查。', 'Keep AfterRun open. Missed runs are checked when you reopen it.') }}</small>
            </span>
            <input type="checkbox" v-model="draft.background_schedule" @change="changeSchedule"/>
          </label>
          <div v-if="scheduled && draft.background_schedule && saved.background_schedule" class="row registration">
            <div class="item-text" role="status">
              <small v-if="registration === 'checking'">{{ t('正在核对已保存的后台计划…', 'Checking the saved schedule…') }}</small>
              <small v-else-if="registration === 'registered'" class="good">{{ t('已保存的后台计划已在 macOS 注册。', 'Saved schedule registered with macOS.') }}</small>
              <small v-else-if="registration === 'conflict'" class="warning">{{ t('检测到同名文件冲突，已停止修改。请核对 LaunchAgents 目录。', 'A conflicting file was left intact. Check your LaunchAgents folder.') }}</small>
              <small v-else-if="registration === 'orphan'" class="warning">{{ t('注册文件丢失。请先关闭此选项并保存，再注销并重新登录 macOS。', 'Registration file missing. Turn this off and save, then sign out and back in to macOS.') }}</small>
              <small v-else-if="registration === 'unknown'" class="warning">{{ t('无法核对注册状态。请检查 macOS 登录项中的后台权限。', 'Status unavailable. Check background permissions in macOS Login Items.') }}</small>
              <small v-else class="warning">{{ t('后台计划未生效。请核对 macOS 登录项，关闭此选项并保存，再重新启用并保存。', 'Schedule needs repair. Check macOS Login Items, turn this off and save, then enable and save again.') }}</small>
            </div>
            <button type="button" class="link" :disabled="registration === 'checking'" @click="checkRegistration">{{ t('重新核对', 'Check again') }}</button>
          </div>
          <div v-else-if="residual" class="row registration">
            <div class="item-text" role="status">
              {{ t('已关闭退出后的计划运行', 'Scheduled runs after quitting are off') }}
              <small v-if="registration === 'checking'">{{ t('正在核对系统注册…', 'Checking macOS registration…') }}</small>
              <small v-else-if="registration === 'repair' && dirty" class="warning">{{ t('系统仍有收工计划注册。请先保存或撤销草稿，再重试移除。', 'The schedule is still registered. Save or revert edits before retrying removal.') }}</small>
              <small v-else-if="registration === 'repair'" class="warning">{{ t('macOS 仍保留收工的计划注册，可重试移除。', 'The schedule is still registered with macOS. You can retry removal.') }}</small>
              <small v-else-if="registration === 'orphan'" class="warning">{{ t('注册文件丢失，服务仍在。请注销并重新登录 macOS 后核对。', 'The job is still loaded but its file is missing. Sign out and back in to macOS, then check again.') }}</small>
              <small v-else-if="registration === 'conflict'" class="warning">{{ t('同名文件无法核验，已保留。请核对 LaunchAgents 目录。', 'Unverified registration left intact. Check your LaunchAgents folder.') }}</small>
              <small v-else class="warning">{{ t('无法核对残留注册。请检查系统设置中的登录项。', 'Registration removal is unconfirmed. Check macOS Login Items.') }}</small>
            </div>
            <button v-if="registration === 'repair'" type="button" :disabled="dirty || !!pending" @click="retryRemoval">{{ t('重试移除', 'Retry removal') }}</button>
            <button type="button" class="link" :disabled="registration === 'checking'" @click="checkRegistration">{{ t('重新核对', 'Check again') }}</button>
          </div>
          <div v-if="scheduled" class="row">
            <div class="item-text">
              {{ t('扫描完成后', 'After a scan') }}
              <small v-if="afterScan === 'move'" class="warning">{{ t('自动移入废纸篓。扫描有警告时跳过，不清空废纸篓。', 'Moves to Trash. Skips scans with warnings. Never empties the Trash.') }}</small>
              <small v-else-if="afterScan === 'notify'">{{ t('桌面端执行时发送系统通知，不移动文件。', 'Desktop runs send a notification. No files move.') }}</small>
              <small v-else>{{ t('记录扫描结果，不移动文件，也不发送系统通知。', 'Records results without moving files or sending notifications.') }}</small>
            </div>
            <div class="segments" role="group" :aria-label="t('扫描完成后', 'After a scan')">
              <button type="button" :aria-pressed="afterScan === 'record'" @click="setMode('record')">{{ t('只记录', 'Record') }}</button>
              <button type="button" :aria-pressed="afterScan === 'notify'" @click="setMode('notify')">{{ t('仅提醒', 'Notify') }}</button>
              <button type="button" :aria-pressed="afterScan === 'move'" :disabled="!draft.logs && !draft.scratch" @click="setMode('move')">{{ t('自动整理', 'Auto-clean') }}</button>
            </div>
          </div>
        </div>
        <div class="section-title">
          <h2>{{ t('整理规则', 'Eligibility rules') }}</h2>
          <small v-if="scheduled && !draft.logs && !draft.scratch">{{ t('至少选一类才能开启自动整理', 'Pick a category to enable auto-clean') }}</small>
          <small v-else>{{ t('适用于手动和定期整理', 'Manual and scheduled') }}</small>
        </div>
        <div class="panel">
          <label class="row">
            <span class="item-text">{{ t('最短保留期', 'Minimum age') }}
              <small v-if="saved.retention_days !== draft.retention_days">{{ t('当前为 ' + saved.retention_days + ' 天，保存前可先试算。', 'Currently ' + saved.retention_days + ' days. Preview before saving.') }}</small>
              <small v-else>{{ t('保存规则后会刷新已有的扫描结果。', 'Saving rules updates any existing scan.') }}</small>
            </span>
            <input type="number" min="1" max="365" required v-model.number="draft.retention_days"/>{{ t('天', 'days') }}
          </label>
          <label class="row">
            <span class="item-text">{{ t('旧诊断日志', 'Old diagnostic logs') }}<small>{{ t('限支持的 Codex 和 Claude Code 日志。', 'Recognized Codex and Claude Code logs only.') }}</small></span>
            <input type="checkbox" v-model="draft.logs"/>
          </label>
          <label class="row">
            <span class="item-text">{{ t('任务临时区', 'Task folders') }}<small>{{ t('仅处理已标记结束并超过保留期的任务。', 'Only finished tasks past the retention period.') }}</small></span>
            <input type="checkbox" v-model="draft.scratch"/>
          </label>
        </div>
        <SchedulePreview :settings="draft" :report="report" :invalid="invalid" @preview="preview"/>
        <RunHistory/>
        <div class="section-title">
          <h2 class="inline"><ShieldCheck :size="16" class="good"/>{{ t('受保护的分组', 'Protected groups') }} · {{ draft.protected_groups.length }}</h2>
          <small v-if="released.length" class="warning">{{ t('保存后解除 ', 'Unprotect on save · ') + released.length }}</small>
          <small v-else>{{ t('每项保护范围限于指定分组', 'Each protection applies to one group') }}</small>
        </div>
        <div class="panel">
          <div v-if="!protectedList.length" class="row caption">
            {{ t('可在「空间概览」中保护指定分组，避免自动移动其中的文件。', 'Protect a group in Storage to exclude its files from automatic cleanup.') }}
          </div>
          <div v-for="group in protectedList.slice(0, visibleGroups)" :key="group.id" class="row">
            <div class="item-text">
              <strong :class="{warning: !group.kept}">{{ group.name }}</strong>
              <small class="path" v-if="group.path">{{ group.path }}</small>
            </div>
            <button type="button" @click="toggleGroup(group.id)">
              {{ group.kept ? t('解除保护', 'Unprotect') : t('撤销解除', 'Undo removal') }}
            </button>
          </div>
          <div v-if="protectedList.length > visibleGroups" class="row">
            <button type="button" class="link" @click="visibleGroups += 50">{{ t('显示更多分组', 'Show more groups') }}</button>
          </div>
        </div>
        <div class="section-title"><h2>{{ t('缓存预览', 'Cache previews') }}</h2><small>{{ t('仅手动整理，不随计划移动', 'Manual review only') }}</small></div>
        <div class="panel">
          <label class="row">
            <span class="item-text">{{ t('开发缓存', 'Developer caches') }}<small>{{ t('下次构建可能需要重新下载或编译。','Future builds may download or compile packages again.') }}</small></span>
            <input type="checkbox" v-model="draft.dev_cache"/>
          </label>
          <label class="row">
            <span class="item-text">{{ t('浏览器缓存', 'Browser caches') }}<small>{{ t('仅限识别出的缓存，保留安装包和浏览器配置。','Recognized cache files only. Keep browser installations and profiles.') }}</small></span>
            <input type="checkbox" v-model="draft.browser_cache"/>
          </label>
        </div>
        <div class="section-title"><h2>{{ t('空间提醒', 'Storage alerts') }}</h2><small>{{ t('设为 0 关闭阈值', 'Set to 0 to disable a limit') }}</small></div>
        <div class="panel">
          <label class="row"><span class="grow">{{ t('磁盘可用空间低于', 'Free space below') }}</span><input type="number" min="0" max="100000" v-model.number="draft.low_space_gb" required/>GB</label>
          <label class="row"><span class="grow">{{ t('单个工具占用达到', 'Storage per tool reaches') }}</span><input type="number" min="0" max="100000" v-model.number="draft.tool_budget_gb" required/>GB</label>
          <label class="row">
            <span class="item-text">{{ t('系统通知', 'System notifications') }}<small>{{ t('桌面端运行时提醒空间变化、任务结束和计划结果。关闭后不通知。需在 macOS 中允许通知。','Desktop only. Get storage alerts, task completion and schedule updates. Turn off to silence. Requires macOS notification permission.') }}</small></span>
            <input type="checkbox" v-model="draft.notifications"/>
          </label>
        </div>
        <div class="section-title"><h2>{{ t('通用', 'General') }}</h2></div>
        <div class="panel">
          <label class="row"><span class="grow">{{ t('登录时启动', 'Open at login') }}</span><input type="checkbox" v-model="draft.launch_at_login"/></label>
          <label class="row"><span class="grow">{{ t('关闭窗口后在菜单栏继续运行','Keep running in the menu bar when the window closes') }}</span><input type="checkbox" v-model="draft.keep_in_tray"/></label>
          <label class="row"><span class="grow">{{ t('外观', 'Appearance') }}</span>
            <select v-model="draft.theme">
              <option value="system">{{ t('跟随系统','System') }}</option><option value="light">{{ t('浅色','Light') }}</option><option value="dark">{{ t('深色','Dark') }}</option>
            </select>
          </label>
          <label class="row"><span class="grow">{{ t('语言', 'Language') }}</span>
            <select v-model="draft.language"><option value="zh">简体中文</option><option value="en">English</option></select>
          </label>
        </div>
      </fieldset>
    </div>
    <footer class="action-bar">
      <small v-if="invalid" class="error">{{ t('保留期须为 1–365 天，提醒阈值为 0–100000 GB 整数。','Use 1–365 days and whole limits of 0–100000 GB.') }}</small>
      <small v-else-if="externalChange" class="warning">{{ t('其他地方已修改偏好，当前保留你的草稿。','Settings changed elsewhere. Your draft is intact.') }}</small>
      <small v-else-if="dirty">{{ draft.automatic ? t('保存后将按计划自动整理','Automatic cleanup will run on schedule') : t('未保存，仍按原设置执行','Unsaved. Current settings still apply.') }}</small>
      <small v-else>{{ saved.automatic ? t('自动整理已开启', 'Scheduled cleanup enabled') : t('未开启自动整理', 'Scheduled cleanup off') }}</small>
      <div class="actions">
        <button type="button" :disabled="!!pending || !dirty" @click="draft = copy(saved)">{{ t('撤销更改', 'Revert') }}</button>
        <button class="primary" :disabled="!!pending || !dirty || invalid"><LoaderCircle v-if="pending === 'settings'" class="spin"/>{{ t('保存偏好','Save settings') }}</button>
      </div>
    </footer>
  </form>
</template>

<style scoped>
form, fieldset { padding: 0; border: 0; margin: 0; min-width: 0 }
form { display: flex; flex-direction: column; min-height: 0; flex: 1 }
fieldset .section-title:first-child { margin-top: 0 }
input[type=number] { width: 94px; text-align: right }
select { min-width: 152px }
.row { min-height: 47px; padding: 11px 16px }
.clock { display: flex; gap: 5px; align-items: center; font-variant-numeric: tabular-nums }
.clock select { min-width: 62px }
.clock .day { min-width: 108px; margin-right: 6px }
.registration { background: var(--muted); padding-block: 6px }
.registration small { margin: 0 }
</style>
