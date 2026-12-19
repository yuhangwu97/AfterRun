<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { CircleAlert, LoaderCircle, ScanSearch } from 'lucide-vue-next'
import type { SchedulePreview as PreviewResult, Settings } from './api'
import { bytes, stamp, t } from './display'
import { pending } from './store'

const props = defineProps<{
  settings: Settings
  report?: PreviewResult
  invalid: boolean
}>()
defineEmits<{ preview: [] }>()
const busy = computed(() => pending.value === 'schedule-preview')
const panel = ref<HTMLElement>()
watch(() => props.report, value => {
  if (value) panel.value?.scrollIntoView({ block: 'nearest' })
}, { flush: 'post' })
const outcome = computed(() => {
  const report = props.report
  if (!report) return ''
  if (report.warnings.length) return t(
    '本次扫描有警告。遇到这种情况，计划会跳过自动整理。',
    'Scan warnings would prevent automatic moves for this run.'
  )
  if (!props.settings.automatic || props.settings.cadence === 'manual') return t(
    '自动整理已关闭，符合条件的文件也不会自动移动。',
    'Automatic cleanup is off. No files would move automatically.'
  )
  return report.files
    ? t('按这套规则，符合条件的文件将自动移入废纸篓。执行时会重新核对。',
      'Eligible files would move to Trash automatically. Each run checks again.')
    : t('当前没有需要自动移动的文件。','No files would move automatically right now.')
})
</script>

<template>
  <div ref="panel" class="preview panel" :aria-busy="busy">
    <div class="row">
      <div class="item-text">
        <strong>{{ t('现在会影响哪些文件？', 'What would change today?') }}</strong>
        <small>{{ t('用当前设置在本机试扫，不移动文件、不保存偏好、不写入历史。',
          'Checks this draft locally. No files move, and settings and history stay unchanged.') }}</small>
      </div>
      <button type="button" :disabled="invalid || !!pending" @click="$emit('preview')">
        <LoaderCircle v-if="busy" class="spin"/><ScanSearch v-else/>
        {{ busy ? t('试算中…', 'Checking…') : report ? t('重新试算', 'Check again') : t('试算影响', 'Preview impact') }}
      </button>
    </div>
    <div aria-live="polite">
      <div v-if="report" class="result">
        <div class="totals">
          <div>
            <strong>{{ bytes(report.bytes) }}</strong>
            {{ t(report.files + ' 个文件符合条件', report.files + ' eligible files') }}
          </div>
          <small>{{ t('试算于 ', 'Checked ') + stamp(report.at, true) }}</small>
        </div>
        <p :class="{warning: report.warnings.length}">
          <strong v-if="report.next_run">{{ (report.next_run <= report.at ? t('已到期 ', 'Due since ') : t('预计下次 ', 'Next run · ')) + stamp(report.next_run) }} · </strong>{{ outcome }}
        </p>
        <p v-if="report.next_run && settings.background_schedule">{{ t('保存后，登录期间即使退出收工也可执行计划。后台执行不发送通知。', 'Once saved, this can run after you quit while signed in. Background runs are silent.') }}</p>
        <div class="breakdown caption">
          <span>{{ t('诊断日志', 'Logs') }} · {{ report.logs }}</span>
          <span>{{ t('任务文件', 'Task files') }} · {{ report.tasks }}</span>
          <span>{{ t('受保护分组', 'Protected groups') }} · {{ report.protected }}</span>
          <span>{{ t('跳过已恢复文件', 'Restored files skipped') }} · {{ report.skipped_restored }}</span>
        </div>
        <small>{{ t('另有仅可手动整理的缓存', 'Additional manual-only caches') }} · {{ bytes(report.manual_bytes) }}</small>
        <details v-if="report.warnings.length" class="warning">
          <summary><CircleAlert :size="13"/> {{ t('扫描警告', 'Scan warnings') }} ({{ report.warnings.length }})</summary>
          <div v-for="(issue, i) in report.warnings" :key="i">{{ issue }}</div>
        </details>
      </div>
    </div>
  </div>
</template>

<style scoped>
.preview { background: var(--muted); margin-top: 12px }
.result { padding: 12px 16px; border-top: 1px solid var(--border) }
.totals, .breakdown { display:flex; align-items:center; flex-wrap: wrap; gap: 4px 16px }
.totals { justify-content: space-between }
.totals strong { font-size:19px; letter-spacing:-.03em; margin-right: 8px }
p { margin: 4px 0 8px; color: var(--ink); font-size: 12.5px }
p.warning { color: var(--warning) }
.breakdown { margin-bottom: 3px }
details { margin-top: 8px; font-size: 12px; overflow-wrap: anywhere }
details div { padding-top: 4px }
</style>
