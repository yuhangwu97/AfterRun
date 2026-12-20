<script setup lang="ts">
import { computed, onMounted, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { Archive, ArrowRight, BookOpen, HardDrive, ShieldCheck } from 'lucide-vue-next'
import { api } from './api'
import { accept, pending, question, run, scan, snapshot } from './store'
import { bytes, color, stamp, t } from './display'
import { archiveWindow, localDay, type DigestReport } from './digest'
import { distribution, profile } from './profile'
import BehaviorInsights from './BehaviorInsights.vue'

const props = defineProps<{ refreshKey?: number }>()
defineEmits<{ navigate: [index: number] }>()
const span = ref<7 | 30>(7)
const selected = ref('')
const report = shallowRef<DigestReport>()
const data = computed(() => scan.value && profile(scan.value, span.value))
const chart = computed(() => data.value && distribution(data.value, selected.value))
const largest = computed(() => data.value?.space[0])
const highUse = computed(() => {
  const limit = snapshot.value?.settings.tool_budget_gb
  return !!limit && !!largest.value && largest.value.bytes >= limit * 1e9
})
const fileCount = (n: number) => n.toLocaleString() + t(' 个文件', n === 1 ? ' file' : ' files')
function percent(n: number, total: number) {
  const ratio = 100 * n / total
  if (n > 0 && ratio < 0.1) return '<0.1%'
  if (n < total && ratio > 99.9) return '>99.9%'
  return ratio.toFixed(1) + '%'
}
const hour = (h: number) => String(h).padStart(2, '0')
const interval = (h: number) => hour(h) + ':00–' + hour(h + 1) + ':00'
const barHeight = (n: number, max: number) => n ? Math.max(3, 38 * n / max) + 'px' : '1px'
const sourceLabel = computed(() => {
  const d = data.value
  if (!d?.total) return ''
  const lead = d.tools[0]
  if (d.tools.length === 1) return t('仅统计到 ', 'Only measured source · ') + lead.name
  if (d.tools[1]?.count === lead.count) return t('多个工具并列首位', 'Several tools tied for first')
  const share = percent(lead.count, d.total)
  return t(lead.name + ' 占 ' + share, lead.name + ' · ' + share)
})
const peakLabel = computed(() => {
  const c = chart.value
  if (!c?.high) return '—'
  const range = c.peaks.length === 1 ? interval(c.peaks[0]) :
    t(`${c.peaks.length} 个时段并列`, `${c.peaks.length} hours tied`)
  return range + ' · ' + fileCount(c.high)
})
const checkup = computed(() => Object.values(report.value?.checkups ?? {}).sort((a, b) => b.at - a.at)[0])
const savings = computed(() => report.value && scan.value &&
  archiveWindow(report.value, [], Date.now() / 1000, localDay(scan.value.at), span.value))
const archiveNote = computed(() => {
  const g = savings.value
  if (!g) return '—'
  if (!g.operations) return t('所选日期内未找到归档记录。试压可预估旧文件的节省量。', 'No archive changes recorded in this period. Try compression to estimate savings.')
  return [
    t('压缩减少 ', 'Saved ') + bytes(g.reduced),
    t('还原增加 ', 'Expanded ') + bytes(g.expanded),
    (g.net < 0 ? t('净增加 ', 'Net added ') : t('净减少 ', 'Net saved ')) + bytes(Math.abs(g.net)),
    g.clipped ? t('时间范围不完整', 'Partial window') : '',
    t('取最近 90 条操作', 'Last 90 operations'),
  ].filter(Boolean).join(' · ')
})

// Opening this view reads saved totals only. Coalesce a menu refresh with a
// pending scan, and never refresh a digest recursively after accepting state.
let deferred: 'digest' | 'snapshot' | undefined
function read(refresh = false) {
  if (!deferred || refresh) deferred = refresh ? 'snapshot' : 'digest'
  if (pending.value || question.value) return
  const sync = deferred === 'snapshot'
  deferred = undefined
  void run('profile-read', async () => {
    report.value = undefined
    if (sync) accept(await api.state())
    report.value = await invoke<DigestReport>('digest_report', { action: 'read' })
  })
}
onMounted(() => read())
watch([pending, question], () => { if (deferred) read() })
watch(() => props.refreshKey, () => read(true))
watch(() => scan.value?.id, () => {
  selected.value = ''
  if (pending.value !== 'profile-read') read()
})
watch(span, () => { selected.value = '' })
</script>

<template>
  <div class="scroll profile">
    <div class="inline toolbar">
      <div class="segments" role="group" :aria-label="t('统计范围', 'Date range')">
        <button :aria-pressed="span === 7" @click="span = 7">{{ t('7 天', '7 days') }}</button>
        <button :aria-pressed="span === 30" @click="span = 30">{{ t('30 天', '30 days') }}</button>
      </div>
      <small v-if="data">{{ data.dates[0] }} – {{ data.dates[span-1] }}</small>
      <small class="end private"><ShieldCheck :size="14"/>{{ t('仅本机汇总', 'Local summaries only') }}</small>
    </div>
    <div v-if="scan?.warnings.length || data?.missing" class="warning note">
      {{ t('部分来源缺少统计。请重新扫描，以下仅显示已有数据。', 'Some sources lack data. Rescan to refresh coverage. Only known values are shown.') }}
    </div>

    <template v-if="data?.total && chart">
      <section class="panel headline">
        <div class="inline title">
          <h2>{{ t('会话文件', 'Session files') }} <b>{{ data.total.toLocaleString() }}</b></h2>
          <span class="tag">{{ sourceLabel }}</span>
          <small class="end">{{ t('点选工具筛选分布和洞察', 'Select a tool to filter charts and insights') }}</small>
        </div>
        <button v-for="row in data.tools" :key="row.name" class="tool" :aria-pressed="selected === row.name"
          :disabled="!row.count" @click="selected = selected === row.name ? '' : row.name">
          <strong><i class="dot" :style="{ background: color(row.name) }"/>{{ row.name }}</strong>
          <span class="track"><i :style="{ width: 100 * row.count / data.total + '%', background: color(row.name) }"/></span>
          <span>{{ row.count.toLocaleString() }}</span>
          <span>{{ percent(row.count, data.total) }}</span>
        </button>
        <p>{{ t('每个文件按最后修改时间计一次，含后台写入。无法据此推算使用次数或工作时长。', 'Each file counts once at its last write, including background updates. This cannot measure launches or hours worked.') }}</p>
      </section>

      <div class="section-title">
        <h2>{{ t('最后修改时间分布', 'Last modification times') }}</h2>
        <small v-if="!selected">{{ t('已识别的全部来源 · 本地时间', 'All recorded sources · Local time') }}</small>
        <button v-else class="link" @click="selected = ''">{{ selected }} · {{ t('显示全部', 'Show all') }}</button>
      </div>
      <section class="panel charts" :style="{ '--accent': selected ? color(selected) : 'var(--blue)' }">
        <div class="inline chart-label">
          <strong>{{ t('按日期', 'By date') }}</strong>
          <small>{{ t(`${span} 天中有 ${chart.active} 天出现更新`, `Files updated on ${chart.active} of ${span} days`) }}</small>
        </div>
        <div class="bars dates">
          <div v-for="({ date, count }, index) in chart.daily" :key="date" role="img"
            :title="date + ' · ' + fileCount(count)" :aria-label="date + ' · ' + fileCount(count)">
            <i :class="{ zero: !count }" :style="{ height: barHeight(count, chart.peakDays) }"/>
            <small>{{ span === 7 ? date.slice(5).replace('-', '/') : index % 4 === 0 ? date.slice(8) : '' }}</small>
          </div>
        </div>
        <div class="inline chart-label">
          <strong>{{ t('按小时', 'By hour') }}</strong>
          <small>{{ t('高峰 ', 'Peak ') }}{{ peakLabel }}</small>
        </div>
        <div class="bars">
          <div v-for="(n, h) in chart.hourly" :key="h" role="img"
            :aria-label="interval(h) + ' · ' + fileCount(n)" :title="interval(h) + ' · ' + fileCount(n)">
            <i :class="{ zero: !n, secondary: n < chart.high }" :style="{ height: barHeight(n, chart.high) }"/>
            <small>{{ h % 3 === 0 ? hour(h) : '' }}</small>
          </div>
        </div>
      </section>
    </template>
    <section v-else class="panel empty">
      <h2 v-if="!scan">{{ t('先扫描本机工具', 'Scan local tools first') }}</h2>
      <h2 v-else-if="!data?.tools.length">{{ t('当前扫描缺少会话更新统计', 'No session file statistics in this scan') }}</h2>
      <h2 v-else>{{ t('这段时间没有识别到更新的会话文件', 'No updated session files found in this period') }}</h2>
      <p v-if="!data?.tools.length">{{ t('使用右上方的扫描按钮更新旧记录。没有支持的会话来源时，画像会保持空白。', 'Use the scan button above to refresh older records. This view needs a supported session source.') }}</p>
      <button v-else-if="span === 7" @click="span = 30">{{ t('查看 30 天', 'Show 30 days') }}</button>
    </section>

    <BehaviorInsights v-if="scan && data?.tools.length" :scan="scan" :tool="selected" :span="span"
      @navigate="$emit('navigate', $event)" />

    <div class="section-title">
      <h2>{{ t('本机建议', 'Suggestions for this Mac') }}</h2>
      <small>{{ t('独立于工具筛选', 'Independent of chart filters') }}</small>
    </div>
    <section class="panel suggestions">
      <div class="row" v-if="largest">
        <HardDrive/>
        <div class="item-text">
          <strong>{{ largest.name }} · {{ bytes(largest.bytes) }} <span class="warning" v-if="highUse">{{ t('已达提醒值', 'Budget reached') }}</span></strong>
          <small>{{ t('在画像支持的工具中占用最多。先核对大文件和任务产物，保留会话库。', 'Largest scanned allocation among supported tools. Check large files and outputs first. Keep session databases intact.') }}</small>
        </div>
        <button class="link" :disabled="!!pending" @click="$emit('navigate', largest.name === 'Claude Code' ? 0 : 13)">
          {{ largest.name === 'Claude Code' ? t('空间概览', 'Storage') : t('空间诊断', 'Diagnosis') }}<ArrowRight/>
        </button>
      </div>
      <div class="row" v-if="data">
        <Archive/>
        <div class="item-text">
          <strong>{{ t('所选日期 · 全部工具的归档占用变化', 'Archive changes across tools in this period') }}</strong>
          <small>{{ archiveNote }}</small>
        </div>
        <button class="link" :disabled="!!pending" @click="$emit('navigate', 12)">{{ t('智能归档', 'Archives') }}<ArrowRight/></button>
      </div>
      <div class="row">
        <BookOpen/>
        <div class="item-text">
          <strong>{{ t('最近保存的体检', 'Last saved checkup') }} <small v-if="checkup">{{ stamp(checkup.at) }}</small></strong>
          <small v-if="checkup">
            {{ t('记忆文件 ', 'Memory files ') }}{{ checkup.memory }} · {{ t('技能 ', 'Skills ') }}{{ checkup.skills }} · {{ t('MCP 配置 ', 'MCP configs ') }}{{ checkup.servers }}
            <span v-if="checkup.documents_partial || checkup.mcp_partial" class="warning">{{ t('（部分）', ' (partial)') }}</span>
          </small>
          <small v-else>{{ report ? t('在日报中记录体检计数，便于跨日对比变化。', 'Save checkup counts in the daily report to compare days.') : '—' }}</small>
        </div>
        <button class="link" :disabled="!!pending" @click="$emit('navigate', checkup ? 10 : 11)">
          {{ checkup ? t('助手体检', 'Checkup') : t('开发日报', 'Daily report') }}<ArrowRight/>
        </button>
      </div>
    </section>
    <p class="scope">{{ t('会话分布仅涵盖 Codex、Antigravity、Claude Code 的已识别主会话文件。使用已保存的元数据，不读取正文或调用模型。', 'The charts cover recognized primary session files for Codex, Antigravity and Claude Code. This page uses saved metadata only, with no chat content or model calls.') }}</p>
  </div>
</template>

<style scoped>
.toolbar, .title, .chart-label { flex-wrap: wrap }
.toolbar { margin-bottom: 14px }
.private { display: flex; align-items: center; gap: 5px }
.private svg { color: var(--green) }
.note { margin-bottom: 10px; font-size: 12px }
.headline { padding: 12px 16px; background: linear-gradient(115deg, var(--tint), var(--canvas) 90%) }
.title { margin-bottom: 5px }
.title b { margin-left: 4px; font-size: 21px; letter-spacing: -.025em }
.title .tag { background: var(--raised); color: var(--link); font-weight: 550 }
.tool { display: grid; width: 100%; grid-template-columns: 114px minmax(0, 1fr) 72px 56px; text-align: right; padding: 5px 6px; background: transparent; box-shadow: none; border: 0 }
.tool strong { text-align: left }
.tool .dot { margin-right: 6px }
.tool[aria-pressed=true] { background: var(--raised); box-shadow: inset 0 0 0 1px var(--border) }
.tool .track { display: block; background: var(--rule); overflow: hidden; border-radius: 6px }
.track i { height: 7px; display: block; border-radius: 6px }
p { font-size: 12px; margin-top: 6px; line-height: 1.5 }
.section-title { margin: 17px 0 8px }
.charts { padding: 12px 16px 8px }
.chart-label { gap: 5px 12px; margin-bottom: 4px; font-size: 12px }
.chart-label small { margin-left: auto }
.bars { display: flex; gap: 3px; align-items: end }
.bars > div { flex: 1; min-width: 0; display: grid; grid-template-rows: 38px 19px; justify-items: center; align-items: end }
.bars i { display: block; width: 86%; max-width: 43px; background: var(--accent); border-radius: 3px 3px 0 0 }
.bars i.secondary { opacity: .48 }
.bars i.zero { background: var(--border); opacity: 1 }
.bars > div:hover i:not(.zero) { opacity: 1 }
.bars small { font-size: 10.5px; white-space: nowrap }
.dates { margin-bottom: 10px }
.suggestions .row { padding: 11px 15px; gap: 12px }
.suggestions .row > svg { width: 17px; height: 17px; color: var(--link) }
.item-text strong small { display: inline; margin-left: 5px; font-weight: 400 }
.scope { margin-top: 12px }
@media(max-width: 920px) {
  .headline, .charts { padding-inline: 12px }
  .toolbar { gap: 6px }
  .tool { grid-template-columns: 104px minmax(0, 1fr) 55px 45px }
  .suggestions .row { gap: 8px; padding-inline: 12px }
}
</style>
