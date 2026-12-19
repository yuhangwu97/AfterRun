<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { LoaderCircle } from 'lucide-vue-next'
import { api, type Settings } from './api'
import { accept, announce, ask, dirty, pending, run, snapshot } from './store'
import { stamp, t } from './display'

const saved = computed(() => snapshot.value!.settings)
const draft = ref<Settings>({ ...saved.value })
const externalChange = ref(false)
const differs = (a: Settings, b: Settings) => (Object.keys(a) as (keyof Settings)[]).some(key => a[key] !== b[key])
const scheduled = computed(() => draft.value.cadence !== 'manual')
const invalid = computed(() => {
  const { retention_days: days, low_space_gb: free, tool_budget_gb: budget } = draft.value
  return !Number.isInteger(days) || days < 1 || days > 365 ||
    [free, budget].some(n => !Number.isInteger(n) || n < 0 || n > 100000)
})
watch(saved, (next, previous) => {
  if (!differs(previous, next)) return
  if (!differs(draft.value, previous)) draft.value = { ...next }
  else if (differs(draft.value, next)) externalChange.value = true
})
watch([draft, saved], () => {
  dirty.value = differs(draft.value, saved.value)
  if (!dirty.value) externalChange.value = false
}, { deep: true })
watch(draft, value => {
  if (value.cadence === 'manual' || !(value.logs || value.scratch)) value.automatic = false
}, { deep: true })
onBeforeUnmount(() => { dirty.value = false })

async function save() {
  if (invalid.value || !dirty.value) return
  const next = { ...draft.value }
  if (externalChange.value && !await ask({
    title: t('覆盖其他地方保存的偏好？', 'Replace settings saved elsewhere?'),
    description: t('当前草稿会替换其他地方保存的偏好。若要采用最新偏好，请取消并点“撤销更改”。',
      'Your draft will replace the newer settings. Cancel and choose Revert to use the latest settings instead.'),
    confirm: t('继续保存', 'Continue'), caution: true,
  })) return
  const categories = [next.logs && t('旧诊断日志','old diagnostic logs'), next.scratch && t('已结束任务的临时文件','files from finished tasks')].filter(Boolean).join(t('、',', '))
  if (next.automatic && !await ask({
    title: t('允许定期移入废纸篓？', 'Allow scheduled moves to Trash?'),
    description: t(
      '每次计划扫描后，AfterRun 会自动移动已保留至少 ' + next.retention_days + ' 天且符合条件的文件，无需再次确认。范围包括' + categories + '。请先确认已保留所有交付物。',
      'After each scheduled scan, AfterRun can move eligible files at least ' + next.retention_days + ' days old without further confirmation. This includes ' + categories + '. Keep deliverables elsewhere.'
    ), caution: true, confirm: t('保存并允许','Save and allow'),
  })) return
  await run('settings', async () => {
    accept(await api.configure(next))
    draft.value = { ...saved.value }
    announce(t('偏好已保存','Settings saved'))
  })
}
</script>

<template>
  <form @submit.prevent="save">
    <div class="scroll">
      <fieldset :disabled="!!pending">
        <div class="section-title">
          <h2>{{ t('计划扫描', 'Schedule') }}</h2>
          <small v-if="!dirty && snapshot?.next_run">{{ t('下次执行 ', 'Next run ') }}{{ stamp(snapshot.next_run) }}</small>
        </div>
        <div class="panel">
          <label class="row">
            <span class="item-text">{{ t('频率', 'Frequency') }}<small>{{ t('AfterRun 运行时按本地时间执行。', 'Runs on local time while AfterRun is open.') }}</small></span>
            <select v-model="draft.cadence">
              <option value="manual">{{ t('仅手动', 'Manual only') }}</option>
              <option value="daily">{{ t('每天 09:00', 'Daily at 09:00') }}</option>
              <option value="weekly">{{ t('每周一 09:00', 'Mondays at 09:00') }}</option>
            </select>
          </label>
          <label class="row">
            <span class="item-text">{{ t('自动移入废纸篓', 'Automatically move to Trash') }}
              <small>{{ t('仅在计划任务中按下方规则执行。若扫描有警告，该次自动整理会跳过。', 'Applies the rules below after scheduled scans only. Skips cleanup if there are scan warnings.') }}</small>
            </span>
            <input type="checkbox" v-model="draft.automatic" :disabled="!scheduled || !(draft.logs || draft.scratch)"/>
          </label>
        </div>
        <div class="section-title"><h2>{{ t('整理规则', 'Eligibility rules') }}</h2><small>{{ t('适用于手动和定期整理', 'Manual and scheduled') }}</small></div>
        <div class="panel">
          <label class="row">
            <span class="item-text">{{ t('最短保留期', 'Minimum age') }}<small>{{ t('调整后会刷新已有的扫描结果。', 'Changing rules updates any existing scan.') }}</small></span>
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
            <span class="item-text">{{ t('系统通知', 'System notifications') }}<small>{{ t('在 macOS 系统设置中允许 AfterRun 发送通知。','Allow notifications for AfterRun in macOS System Settings.') }}</small></span>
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
      <small v-else-if="dirty">{{ t('有未保存的修改','Unsaved changes') }}</small>
      <small v-else>{{ saved.automatic ? t('自动整理已开启', 'Scheduled cleanup enabled') : t('未开启自动整理', 'Scheduled cleanup off') }}</small>
      <div class="actions">
        <button type="button" :disabled="!!pending || !dirty" @click="draft = { ...saved }">{{ t('撤销更改', 'Revert') }}</button>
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
</style>
