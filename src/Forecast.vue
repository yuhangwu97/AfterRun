<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { ArrowRight, CalendarClock, Settings2 } from 'lucide-vue-next'
import type { Point } from './api'
import { bytes, color, delta, stamp, t, toolName } from './display'
import { DAY, MIN_DAYS, estimate, type Estimate } from './forecast'
import { pending, scan, snapshot, syncFailed } from './store'

const props = defineProps<{ points: Point[]; now: number }>()
const emit = defineEmits<{ settings: []; reviewTool: [tool: string] }>()
const tool = ref('')
const last = computed(() => props.points[props.points.length - 1])
const reviewable = computed(() => new Set(scan.value?.groups.map(g => g.tool)))
const forecasts = computed(() => {
  const latest = last.value
  const { low_space_gb, tool_budget_gb } = snapshot.value!.settings
  const fresh = !syncFailed.value && !!scan.value && !scan.value.warnings.length && scan.value.at === latest?.at
  const now = props.now
  const disk = estimate(props.points, '', low_space_gb * 1e9, fresh, now)
  const tools = Object.keys(latest?.tools ?? {})
    .map(name => estimate(props.points, name, tool_budget_gb * 1e9, fresh, now))
    .sort((a,b) => urgency(a) - urgency(b)
      || (b.pace?.median ?? 0) - (a.pace?.median ?? 0)
      || latest.tools[b.name] - latest.tools[a.name])
  return { disk, tools }
})
function urgency(f: Estimate) {
  if (f.status === 'reached') return 0
  return f.projection?.center ?? (f.status === 'near' ? 31 : 32)
}
const active = computed(() => forecasts.value.tools.find(f => f.name === tool.value) ?? forecasts.value.disk)
watch(active, f => { tool.value = f.name })
const count = computed(() => active.value.samples.length)
const needsDays = computed(() => count.value < MIN_DAYS)
const projection = computed(() => active.value.projection)
const current = computed(() => active.value.samples[count.value - 1])
const nextScan = computed(() => snapshot.value?.next_run)
const scheduleLabel = computed(() => nextScan.value ? t('调整计划','Edit schedule') : t('设置计划扫描','Schedule scans'))

function date(at: number) {
  return new Date(at * 1000).toLocaleDateString(t('zh-CN','en-US'), { month: 'short', day: 'numeric' })
}
function crossing(offset: number) {
  return date(last.value.at + offset * DAY)
}
function timing(f: Estimate) {
  const p = f.projection
  if (!p || p.earliest == null) return ''
  const first = crossing(p.earliest)
  if (p.latest == null) return t(first + ' 起，可能超出预测期','From ' + first + ', possibly beyond the horizon')
  const final = crossing(p.latest)
  return first === final ? first : first + ' – ' + final
}
function missing(observed: number) {
  const n = MIN_DAYS - observed
  return t('还差 ' + n + ' 个观测日', 'Need ' + n + (n === 1 ? ' more day' : ' more days'))
}
function headline(f: Estimate) {
  switch (f.status) {
    case 'off': return t('提醒已关闭', 'Alert off')
    case 'reached': return f.name ? t('已达到提醒值','Budget reached') : t('已低于提醒值','Below threshold')
    case 'boundary': return t('正好处于提醒值','At threshold')
    case 'collecting': return missing(f.samples.length)
    case 'stale': return t('需重新扫描','Rescan needed')
    case 'noisy': return t('波动较大，暂不推算', 'Too variable to project')
    case 'flat': return t('近期基本持平', 'Nearly flat')
    case 'away': return f.name ? t('占用正在下降','Storage declining') : t('可用空间正在回升','Free space rising')
    case 'crossing': return t('预计 ' + crossing(f.projection!.center!) + ' 触线', 'Threshold around ' + crossing(f.projection!.center!))
    case 'near': return t('按较快速度可能触线','Faster pace could reach limit')
    case 'beyond': return t(f.projection!.horizon + ' 天内预计未触线','No crossing projected in ' + f.projection!.horizon + ' days')
  }
}
function signed(n: number) {
  return delta(Math.round(n))
}
const lead = computed(() => {
  const d = projection.value?.center
  if (d == null) return ''
  if (d < 1) return t('扫描后 24 小时内', 'Within 24h of scan')
  const n = Math.round(d)
  return t('扫描后约 ' + n + ' 天','About ' + n + (n === 1 ? ' day' : ' days') + ' after scan')
})

// Project only as far as the alert boundary. The shaded wedge spans the
// middle half of observed pairwise rates, not a probability interval.
const plot = computed(() => {
  const { samples, target, name, pace, projection } = active.value
  if (!projection || !pace) return
  const first = samples[0]
  const end = current.value
  const { horizon, earliest, center, latest } = projection
  const point = (rate: number, hit?: number) => ({
    at: end.at + (hit ?? horizon) * DAY, value: hit == null ? end.value + horizon * rate : target,
  })
  const fast = point(name ? pace.upper : pace.lower, earliest)
  const mid = point(pace.median, center)
  const slow = point(name ? pace.lower : pace.upper, latest)
  const values = [...samples.map(p => p.value), fast.value, slow.value]
  const max = Math.max(...values)
  const min = Math.min(...values)
  const pad = Math.max(1, (max - min) * .1)
  const high = max + pad
  const low = Math.max(0, min - pad)
  const label = (v: number) => bytes(high) === bytes(low) ? (v / 1e9).toFixed(3) + ' GB' : bytes(v)
  const x = (at: number) => (at - first.at) * 100 / (end.at - first.at + horizon * DAY)
  const y = (value: number) => (high - value) * 100 / (high - low)
  const coord = (p: { at: number; value: number }) => x(p.at) + ',' + y(p.value)
  const wedge = [end, fast]
  if (earliest != null && latest == null) wedge.push({ at: slow.at, value: target })
  wedge.push(slow)
  return {
    start: date(first.at), end: crossing(horizon), low: label(low), high: label(high), anchor: x(end.at), value: y(end.value),
    threshold: target >= low && target <= high ? y(target) : null,
    actual: samples.map(coord).join(' '), future: [end, mid].map(coord).join(' '),
    area: wedge.map(coord).join(' '), final: mid.value,
  }
})
</script>

<template>
  <section class="panel forecast">
    <div class="inline">
      <select v-model="tool" :aria-label="t('选择预测对象','Choose forecast')">
        <option value="">{{ t('磁盘可用空间','Free disk space') }}</option>
        <option v-for="f in forecasts.tools" :key="f.name" :value="f.name">{{ toolName(f.name) }}</option>
      </select>
      <small class="grow">{{ count }}{{ t(' 个观测日', count === 1 ? ' observed day' : ' observed days') }}<template v-if="current"> · {{ stamp(current.at) }}</template></small>
      <button class="link" :disabled="!!pending" @click="emit('settings')">
        <template v-if="needsDays"><CalendarClock/>{{ scheduleLabel }}</template>
        <template v-else><Settings2/>{{ t('调整提醒','Edit alerts') }}</template>
      </button>
    </div>

    <div class="inline verdict" aria-live="polite">
      <h2 :class="{ warning: ['reached','boundary'].includes(active.status) }">{{ headline(active) }}</h2>
      <small v-if="lead">{{ lead }}</small>
      <span v-if="projection" class="tag end">{{ projection.strong ? t('稳定度较高','Higher stability') : t('稳定度中等','Moderate stability') }}</span>
    </div>
    <div v-if="current" class="metrics">
      <div><small>{{ t('最近完整记录','Last complete reading') }}</small><strong>{{ bytes(current.value) }}</strong></div>
      <div><small>{{ t('每日变化中位数','Median daily change') }}</small><strong>{{ active.pace ? signed(active.pace.median) : '—' }}</strong></div>
      <div><small>{{ tool ? t('工具提醒值','Tool budget') : t('低空间提醒值','Low-space threshold') }}</small><strong>{{ active.target ? bytes(active.target) : t('关闭','Off') }}</strong></div>
    </div>

    <div v-if="needsDays" class="progress-note">
      <div class="steps" aria-hidden="true"><i v-for="n in MIN_DAYS" :key="n" :class="{filled:n <= count}"/></div>
      <p class="caption">
        <template v-if="active.status !== 'collecting'">{{ missing(count) + t('。','.') }}</template>
        {{ t('至少要有 5 个不同日期的完整记录。同一天多次扫描只更新当天数据。', 'Scan on at least 5 different dates. A new complete scan replaces that day’s reading.') }}
        <template v-if="nextScan">{{ t('下次计划扫描 ', 'Next scheduled scan ') + stamp(nextScan) }}</template>
        <template v-else>{{ t('可在偏好中开启每日扫描。','Set a daily scan in Settings.') }}</template>
      </p>
    </div>

    <template v-if="plot && projection">
      <div class="visual" aria-hidden="true">
        <div class="scale"><span>{{ plot.high }}</span><span>{{ plot.low }}</span></div>
        <div class="graph">
          <svg viewBox="0 0 100 100" preserveAspectRatio="none">
            <rect :x="plot.anchor" y="0" :width="100 - plot.anchor" height="100" fill="var(--tint)" opacity=".42"/>
            <line v-if="plot.threshold != null" x1="0" x2="100" :y1="plot.threshold" :y2="plot.threshold" stroke="var(--warning)" stroke-dasharray="3 3"/>
            <line :x1="plot.anchor" :x2="plot.anchor" y1="0" y2="100" stroke="var(--border)"/>
            <polygon :points="plot.area" fill="currentColor" opacity=".2"/>
            <polyline :points="plot.actual" stroke="currentColor"/>
            <polyline :points="plot.future" stroke="currentColor" stroke-dasharray="5 4"/>
          </svg>
          <i :style="{ left:plot.anchor+'%', top:plot.value+'%' }"/>
          <div class="axis">
            <span>{{ plot.start }}</span>
            <span :style="{ left:plot.anchor+'%' }">{{ date(current.at) }}</span>
            <span>{{ plot.end }}</span>
          </div>
        </div>
      </div>
      <div class="inline legend">
        <span>{{ t('实测','Observed') }}</span>
        <span>{{ t('推算','Projected') }}</span>
        <span v-if="plot.threshold != null">{{ t('提醒值','Threshold') }}</span>
        <small class="end" v-if="timing(active)">{{ t('触线范围 ', 'Possible crossing ') + timing(active) }}</small>
        <small class="end" v-else>{{ t('预计 ', 'Projected ') + plot.end + ' · ' + bytes(plot.final) }}</small>
      </div>
    </template>
    <p v-else-if="active.status === 'stale'" class="caption note">{{ t('最新数据无法确认当前趋势。请点击右上角重新扫描。','Use Rescan at the top right for a fresh, complete reading.') }}</p>
    <p v-else-if="active.status === 'noisy'" class="caption note">{{ t('近期速度变化明显。继续定期扫描，等趋势稳定后再查看。','Recent rates disagree. Keep scanning regularly and check again when the trend settles.') }}</p>
    <details>
      <summary class="caption">{{ t('如何计算预测','How this works') }}</summary>
      <p v-if="active.pace" class="caption">{{ t('每日变化中间 50% ', 'Middle 50% of daily rates ') + signed(active.pace.lower) + ' – ' + signed(active.pace.upper) }}</p>
      <p class="caption">{{ t('从每天末次完整扫描中取任意两次，用变化量除以实际间隔，再取所有日变化的中位数。缺少工具记录的日期不计入该工具。', 'We divide each pair’s change by the actual time between daily readings and use the median rate. Missing tool values are skipped.') }}</p>
      <p class="caption">{{ t('从最近记录起推算 7、14 或 30 天，观测跨度越长，预测期越长。阴影和触线范围取日变化的中间 50%，不表示概率。稳定度取决于样本数、速度分散程度和近期走势。', 'From the latest reading, we project 7, 14 or 30 days depending on history length. The band and date range use the middle half of rates. Stability reflects sample count, spread and recent pace, not probability.') }}</p>
      <p class="caption">{{ t('变化不足 1 MB/天、波动过大或记录过期时，不推算触线日期。预测只供核对，不自动整理。','No crossing date for rates below 1 MB/day, erratic changes or stale scans. Forecasts never trigger cleanup.') }}</p>
    </details>
  </section>

  <div class="section-title">
    <h2>{{ t('各工具增长预测','Growth by tool') }}</h2>
    <small>{{ t('按触线时间、日增长排序', 'By crossing time, then daily growth') }}</small>
  </div>
  <div v-if="forecasts.tools.length" class="panel tool-list">
    <div class="tool-row titles">
      <span>{{ t('工具','Tool') }}</span><span>{{ t('最近占用','Latest') }}</span>
      <span>{{ t('每日变化','Per day') }}</span><span>{{ t('提醒值预测','Budget outlook') }}</span><span>{{ t('空间概览','Storage') }}</span>
    </div>
    <div class="tool-row" v-for="f in forecasts.tools" :key="f.name">
      <strong><i class="dot" :style="{ background:color(f.name) }"/>{{ toolName(f.name) }}</strong>
      <span>{{ bytes(last.tools[f.name]) }}</span>
      <span>{{ f.pace ? signed(f.pace.median) : '—' }}</span>
      <span :class="{ warning: f.status === 'reached' }">{{ headline(f) }}</span>
      <button v-if="reviewable.has(f.name)" class="link" :disabled="!!pending"
        :aria-label="t('在概览核对 ','Review in Storage · ') + toolName(f.name)"
        @click="emit('reviewTool',f.name)">{{ t('核对','Review') }}<ArrowRight/></button>
      <small v-else>{{ t('仅历史','History only') }}</small>
    </div>
  </div>
  <p v-else class="caption">{{ t('最近没有完整的工具记录。请先完成一次扫描。','No tools in the latest complete scan. Try scanning again.') }}</p>
  <p class="caption note">{{ t('工具只统计已识别目录。磁盘余量还受其他应用和系统活动影响，两者分别推算。核对时不会选中文件。','Tools cover recognized folders only. Disk forecasts are independent and include changes from other apps and macOS. Review opens with no files selected.') }}</p>
</template>

<style scoped>
.forecast { padding: 13px 16px 10px }
select { min-width: 130px; max-width: 175px }
.verdict { margin: 14px 0 12px; flex-wrap: wrap }
.verdict h2 { font-size: 18px; letter-spacing: -.02em }
.metrics { display: grid; grid-template-columns: repeat(3,1fr); gap: 12px }
.metrics strong { display: block; font-size: 16px; font-weight: 540; margin-top: 1px }
.steps { display: flex; gap: 5px; margin: 16px 0 10px }
.steps i { background: var(--rule); border-radius: 4px; flex: 1; height: 5px }
.steps .filled { background: var(--blue) }
.visual { display: flex; height: clamp(82px,14vh,140px); margin: 19px 3px 26px 0; gap: 12px }
.scale,.axis { display: flex; justify-content: space-between; font-size: 11px; color: var(--dim) }
.scale { flex-direction: column; text-align: right; margin: -7px 0 }
.graph { flex: 1; position: relative; color: var(--blue); border-block: 1px solid var(--rule) }
.graph svg { width: 100%; height: 100% }
.graph polyline, .graph line { vector-effect: non-scaling-stroke }
.graph polyline { stroke-width: 2; fill: none; stroke-linejoin: round }
.graph i { position: absolute; border-radius: 50%; background: currentColor; border: 2px solid var(--canvas); width: 10px; height: 10px; transform: translate(-50%,-50%) }
.axis { margin-top: 3px; position: relative }
.axis span:nth-child(2) { position: absolute; transform: translateX(-50%) }
.legend { flex-wrap: wrap; font-size: 11.5px; color: var(--dim) }
.legend span::before { content: ''; display: inline-block; vertical-align: middle; border-top: 2px solid var(--blue); width: 17px; margin-right: 6px }
.legend span:nth-child(2)::before { border-top-style: dashed }
.legend span:nth-child(3)::before { border-top: 1px dashed var(--warning) }
details { margin-top: 12px; border-top: 1px solid var(--rule); padding-top: 8px }
details p { margin-top: 6px }
.tool-row { display: grid; grid-template-columns: minmax(80px, 1fr) 86px 91px minmax(120px, 1.25fr) 71px; align-items: center; text-align: right; padding: 6px 13px; gap: 8px; font-size: 12.5px }
.tool-row + .tool-row { border-top: 1px solid var(--rule) }
.tool-row > :first-child { text-align: left }
.tool-row strong { display: flex; gap: 7px; align-items: center; font-weight: 540; overflow-wrap: anywhere }
.tool-row button { justify-self: end; margin-right: -4px }
.titles { background: var(--muted); color: var(--dim); font-size: 11.5px; font-weight: 500; padding-block: 8px }
.note { margin-top: 11px }
</style>
