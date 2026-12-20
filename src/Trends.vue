<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { ArrowRight, CalendarClock, ChartNoAxesCombined, CircleAlert, RotateCcw } from 'lucide-vue-next'
import { pending, snapshot, scan } from './store'
import { bytes, categoryName, color, delta, shortPath, stamp, t, toolName } from './display'
import Forecast from './Forecast.vue'
import { observations } from './forecast'

const emit = defineEmits<{ settings: []; reviewTool: [tool: string]; navigate: [index: number] }>()
const range = ref(7)
const measure = ref<'forecast'|'tools'|'free'>('forecast')
const index = ref(-1)
// Expire old readings and past forecasts even if the window stays open.
const now = ref(Date.now() / 1000)
let clock = 0
onMounted(() => {
  clock = window.setInterval(() => { now.value = Date.now() / 1000 }, 60_000)
})
onUnmounted(() => window.clearInterval(clock))
watch(snapshot, () => { now.value = Date.now() / 1000 })
const history = computed(() => observations(snapshot.value!.points, now.value))
const days = computed(() => {
  const start = new Date()
  start.setHours(0,0,0,0)
  start.setDate(start.getDate() - range.value + 1)
  return history.value.filter(p => p.at * 1000 >= start.getTime())
    .map(p => ({ ...p, value: measure.value === 'free' ? p.free : Object.values(p.tools).reduce((a,b) => a+b, 0) }))
})
const first = computed(() => days.value[0])
const last = computed(() => days.value[days.value.length-1])
const multi = computed(() => days.value.length > 1)
const hasOlder = computed(() => range.value < 90 && history.value.length > days.value.length)
const isToday = computed(() => last.value && new Date(last.value.at * 1000).toDateString() === new Date().toDateString())
const selected = computed(() => days.value[index.value] ?? last.value)
const upper = computed(() => Math.max(1, ...days.value.map(p => p.value)) * 1.04)
const lower = computed(() => Math.max(0, Math.min(...days.value.map(p => p.value)) * .96))
const coords = computed(() => days.value.map(p => ({
  x: (p.at - first.value.at) / Math.max(1,last.value.at - first.value.at) * 100,
  y: (upper.value - p.value) / (upper.value - lower.value) * 100,
})))
const path = computed(() => coords.value.map(p => p.x + ',' + p.y).join(' '))
const cursor = computed(() => coords.value[index.value] ?? coords.value[coords.value.length-1])
watch([measure, range, snapshot], () => { index.value = -1 })
function inspect(event: MouseEvent) {
  const bounds = (event.currentTarget as HTMLElement).getBoundingClientRect()
  const x = (event.clientX - bounds.left) / bounds.width * 100
  index.value = coords.value.reduce((best,p,i) => Math.abs(p.x-x) < Math.abs(coords.value[best].x-x) ? i : best,0)
}

// The preview may be newer and incomplete. Never use it as a trend point.
// Only attach current folder labels to a matching, complete observation.
const partial = computed(() => !!scan.value?.warnings.length)
const latestGroups = computed(() => !partial.value && scan.value && scan.value.at === last.value?.at
  ? scan.value.groups : [])
const reviewable = computed(() => new Set(scan.value?.groups.map(g => g.tool)))
const budget = computed(() => snapshot.value!.settings.tool_budget_gb * 1e9)
const floor = computed(() => snapshot.value!.settings.low_space_gb * 1e9)
const low = computed(() => floor.value > 0 && last.value?.free < floor.value)
const changes = computed(() => {
  if (!last.value) return []
  const keys = new Set([...Object.keys(first.value.tools), ...Object.keys(last.value.tools)])
  return [...keys].map(name => {
    const before = first.value.tools[name]
    const after = last.value.tools[name]
    const change = multi.value && before != null && after != null ? after - before : null
    const driver = change != null && change > 0 ? growth.value.get(name) : undefined
    return { name, before, after, change, driver, over: budget.value > 0 && after != null && after >= budget.value }
  }).sort((a,b) => {
    if (a.change != null && b.change != null) return b.change - a.change
    if (a.change != null || b.change != null) return a.change == null ? 1 : -1
    return (b.after ?? -1) - (a.after ?? -1)
  })
})
const comparable = computed(() => changes.value.filter(row => row.change != null).length)
const over = computed(() => changes.value.filter(row => row.over).map(row => toolName(row.name)))
const growth = computed(() => {
  const result = new Map<string, { label: string; path: string; increase: number }>()
  if (multi.value) for (const group of latestGroups.value) {
    const start = first.value.groups[group.id]
    const end = last.value.groups[group.id]
    if (start == null || end == null || end <= start) continue
    const increase = end - start
    if (increase > (result.get(group.tool)?.increase ?? 0)) {
      result.set(group.tool, { label: categoryName(group.category), path: shortPath(group.path), increase })
    }
  }
  return result
})

// A missing directory is never a zero. Show an observed fall and a subsequent
// rise, without attributing the fall to cleanup or the rise to a particular job.
const rebounds = computed(() => latestGroups.value.flatMap(g => {
  const baseline = days.value.slice(-8)
  const end = last.value.groups[g.id]
  if (end == null) return []
  let low = -1
  for (let i=1; i<baseline.length-1; i++) {
    const now = baseline[i].groups[g.id]
    const previous = baseline[i-1].groups[g.id]
    if (now != null && previous != null && previous - now >= 1e6) low = i
  }
  if (low < 0) return []
  const before = baseline[low-1].groups[g.id]
  const trough = baseline[low].groups[g.id]
  const change = end - trough
  return change >= 1e6 ? [{ group:g, change, before, trough, end, at:baseline[low].at }] : []
}).sort((a,b) => b.change-a.change).slice(0,4))
</script>

<template>
  <div class="scroll">
    <div class="section-title">
      <div class="segments" role="group" :aria-label="t('统计指标','Measure')">
        <button :aria-pressed="measure === 'forecast'" @click="measure = 'forecast'">{{ t('空间预测','Forecast') }}</button>
        <button :aria-pressed="measure === 'tools'" @click="measure = 'tools'">{{ t('工具占用','Tool storage') }}</button>
        <button :aria-pressed="measure === 'free'" @click="measure = 'free'">{{ t('磁盘可用','Free disk') }}</button>
      </div>
      <small v-if="measure === 'forecast'">{{ t('近 90 天 · 仅完整扫描', 'Last 90 days · Complete scans') }}</small>
      <div v-else class="segments" role="group" :aria-label="t('日期范围','Date range')">
        <button v-for="d in [7,30,90]" :key="d" :aria-pressed="range === d" @click="range = d">{{ d }}{{ t(' 天',' days') }}</button>
      </div>
    </div>

    <div v-if="measure === 'free'" class="inline">
      <small class="grow">{{ t('整盘可用空间也受构建、应用和系统数据影响。','Builds, apps and system data also change available space.') }}</small>
      <button class="link" @click="emit('navigate', 15)">{{ t('查找增长来源', 'Inspect disk changes') }} →</button>
    </div>
    <p v-if="partial" class="inline warning caution" role="status">
      <CircleAlert :size="15"/>{{ t('最近一次扫描不完整，未计入趋势。空间概览中的数据可能不同。', 'The latest scan was incomplete and is excluded here. Storage may show different values.') }}
    </p>

    <Forecast v-if="measure === 'forecast'" :points="history" :now="now" @review-tool="emit('reviewTool', $event)" @settings="emit('settings')"/>
    <template v-else>
      <div v-if="multi" class="panel chart">
        <div class="inline">
          <strong>{{ bytes(selected.value) }}</strong><small class="grow">{{ stamp(selected.at) }}</small>
          <span>{{ t('期间变化', 'Net change') }} · {{ delta(last.value-first.value) }}</span>
        </div>
        <div class="chart-row">
          <div class="scale caption"><span>{{ bytes(upper) }}</span><span>{{ bytes(lower) }}</span></div>
          <div class="plot" @mousemove="inspect" @mouseleave="index = -1">
            <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
              <defs><linearGradient id="area" x2="0" y2="1"><stop stop-color="currentColor" stop-opacity=".22"/><stop offset="1" stop-color="currentColor" stop-opacity=".02"/></linearGradient></defs>
              <path d="M0 50H100" stroke="var(--rule)" stroke-dasharray="4 4" vector-effect="non-scaling-stroke"/>
              <polygon :points="'0,100 ' + path + ' 100,100'" fill="url(#area)"/>
              <polyline :points="path" stroke="currentColor" fill="none" stroke-width="2.3" stroke-linejoin="round" vector-effect="non-scaling-stroke"/>
            </svg>
            <span v-for="(p,i) in coords" :key="i" class="tick" :style="{left:p.x+'%', top:p.y+'%'}"/>
            <span class="marker" :style="{left:cursor.x+'%', top:cursor.y+'%'}"/>
          </div>
        </div>
        <div class="axis caption"><span>{{ stamp(first.at) }}</span><span>{{ stamp(last.at) }}</span></div>
        <details>
          <summary class="caption">{{ t('每天最后一次完整扫描','Last complete scan per day') }} · {{ days.length }}{{ t(' 个观测日', ' observed days') }}</summary>
          <div v-for="d in days" :key="d.at" class="inline caption">{{ stamp(d.at) }}<span class="end">{{ bytes(d.value) }}</span></div>
        </details>
      </div>

      <div v-else class="row panel onboarding">
        <ChartNoAxesCombined :size="26"/>
        <div class="item-text">
          <h2 v-if="last">{{ bytes(last.value) }} · {{ t('已记录一天', 'One day recorded') }}</h2>
          <h2 v-else>{{ t('所选时段内没有完整扫描','No complete scans in this period') }}</h2>
          <small v-if="last && isToday">{{ t('明天再扫描即可比较变化。今天重新扫描只会更新当天记录。', 'Scan again tomorrow to compare. Another scan today only updates today’s reading.') }}</small>
          <small v-else>{{ t('点击右上角扫描。完成两个不同日期的扫描后即可比较。', 'Scan from the top right. Two different scan dates are needed to compare.') }}</small>
          <small v-if="snapshot?.next_run">{{ t('下次计划扫描 ', 'Next scan ') + stamp(snapshot.next_run) }}</small>
          <button v-if="hasOlder" class="link older" @click="range = 90">{{ t('查看近 90 天记录','View last 90 days') }}</button>
        </div>
        <button :disabled="!!pending" @click="emit('settings')"><CalendarClock/>{{ snapshot?.next_run ? t('调整计划','Edit schedule') : t('设置计划扫描','Schedule scans') }}</button>
      </div>

      <template v-if="last">
        <div class="section-title">
          <h2>{{ multi ? t('工具占用变化','Storage by tool') : t('工具占用','Tool storage') }}</h2>
          <small>{{ t('最近完整扫描','Last complete scan') }} · {{ stamp(last.at) }}</small>
        </div>
        <div v-if="low || over.length" class="inline warning thresholds">
          <CircleAlert :size="15"/>
          <div class="grow">
            <div v-if="low">{{ t('可用空间 ', 'Free disk ') + bytes(last.free) + t('，低于提醒值 ', ', below ') + bytes(floor) }}</div>
            <div v-if="over.length">{{ over.join(t('、', ', ')) + t(' 达到单工具提醒值 ', ' at or above ') + bytes(budget) }}</div>
          </div>
          <button class="link" :disabled="!!pending" @click="emit('settings')">{{ t('调整提醒','Edit alerts') }}</button>
        </div>

        <div v-if="changes.length" class="panel">
          <table>
            <thead>
              <tr>
                <th>{{ t('工具','Tool') }}</th>
                <th v-if="multi" :title="stamp(first.at)">{{ t('期初','First') }}</th>
                <th :title="stamp(last.at)">{{ t('最近','Latest') }}</th>
                <th v-if="multi">{{ t('变化','Change') }}</th>
                <th>{{ t('空间概览','Storage') }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="c in changes" :key="c.name">
                <td>
                  <span class="inline"><i class="dot" :style="{background:color(c.name)}"/><strong>{{ toolName(c.name) }}</strong></span>
                  <small v-if="c.driver" class="driver" :title="c.driver.path">
                    {{ c.driver.label }} {{ delta(c.driver.increase) }}
                  </small>
                </td>
                <td v-if="multi">{{ bytes(c.before) }}</td>
                <td :class="{warning: c.over}">{{ bytes(c.after) }}</td>
                <td v-if="multi" :class="{good: c.change != null && c.change < 0}">{{ c.change == null ? '—' : delta(c.change) }}</td>
                <td>
                  <button v-if="reviewable.has(c.name)" class="link" :disabled="!!pending"
                    :aria-label="t('在概览核对 ', 'Review in Storage · ') + toolName(c.name)" @click="emit('reviewTool', c.name)">
                    {{ t('在概览核对','Review') }}<ArrowRight/>
                  </button>
                  <small v-else>{{ t('仅历史','History only') }}</small>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
        <p v-else class="caption">{{ t('这些日期没有记录工具目录。','No tool folders were recorded on these dates.') }}</p>
        <p v-if="multi && changes.length" class="caption note">
          {{ t('首尾均有记录的工具 ', 'Tools recorded at both ends ') + comparable + ' / ' + changes.length + t('。', '.') }}
          <template v-if="comparable < changes.length">{{ t('缺失值显示为 —，工具范围变化也会影响合计。', 'A dash means missing data. Coverage changes can affect totals.') }}</template>
          <template v-if="growth.size">{{ t('工具下方标出增长最多的可比目录。', 'Subtitles show the largest gain among matching folders.') }}</template>
          {{ t('核对时不会选中文件。', 'Review opens with no files selected.') }}
        </p>

        <template v-if="rebounds.length">
          <div class="section-title">
            <h2 class="inline"><RotateCcw :size="15"/>{{ t('下降后再次增长的目录','Folders growing again') }}</h2>
            <small>{{ t('最近最多 8 个观测日', 'Up to 8 recent observations') }}</small>
          </div>
          <div class="panel">
            <div class="row" v-for="r in rebounds" :key="r.group.id">
              <div class="item-text">
                <strong>{{ toolName(r.group.tool) }} · {{ categoryName(r.group.category) }}</strong>
                <small class="path">{{ shortPath(r.group.path) }}</small>
                <small>{{ bytes(r.before) }} → {{ bytes(r.trough) }} → {{ bytes(r.end) }}</small>
              </div>
              <div class="rise">
                <small>{{ t('自 ', 'Since ') + stamp(r.at) }}</small>
                <strong>{{ delta(r.change) }}</strong>
              </div>
              <button class="link" :disabled="!!pending" :aria-label="t('核对再次增长的目录 ', 'Review regrowth for ') + toolName(r.group.tool)"
                @click="emit('reviewTool', r.group.tool)">{{ t('核对','Review') }}<ArrowRight/></button>
            </div>
          </div>
        </template>
        <p class="caption note">{{ t('工具占用只涵盖已识别的目录。磁盘可用空间还受其他应用和系统活动影响。', 'Tracked storage covers recognized folders. Free space also reflects other apps and system activity.') }}</p>
      </template>
    </template>
  </div>
</template>

<style scoped>
.chart { padding: 14px 18px }
.chart strong { font-size: 24px; letter-spacing: -.035em }
.chart-row { display: flex; gap: 14px; margin: 18px 4px 9px 0; height: clamp(92px,17vh,176px) }
.scale,.axis { display: flex; justify-content: space-between; font-size: 11px }
.scale { flex-direction: column; text-align: right; width: 67px; margin: -7px 0 }
.axis { margin-left: 81px }
.plot { flex: 1; cursor: crosshair; position: relative; border-block: 1px solid var(--rule); color: var(--blue) }
.plot svg { width: 100%; height: 100%; overflow: visible }
.marker,.tick { position: absolute; border-radius: 50%; background: currentColor; transform: translate(-50%,-50%); pointer-events: none }
.tick { width: 5px; height: 5px }
.marker { width: 10px; height: 10px; border: 2px solid var(--canvas) }
details { margin-top: 12px; border-top: 1px solid var(--rule); padding-top: 9px }
details div { margin-top: 8px }
.caution,.thresholds { font-size: 12px; background: color-mix(in srgb,var(--warning) 7%,transparent); border-radius: 8px; padding: 7px 11px; margin-bottom: 10px }
.thresholds .link { flex-shrink: 0 }
.onboarding > svg { color: var(--blue) }
.older { padding: 0; min-height: 24px }
table { width: 100%; border-collapse: collapse; table-layout: fixed; font-size: 12.5px }
th,td { padding: 8px 6px; white-space: nowrap; text-align: right }
th { font-size: 11.5px; color: var(--dim); font-weight: 500; background: var(--muted) }
td { border-top: 1px solid var(--rule) }
tr > :first-child { padding-left: 14px; text-align: left; white-space: normal; overflow-wrap: anywhere }
tr > :not(:first-child):not(:last-child) { width: 84px }
tr > :last-child { width: 114px; padding-right: 12px }
td strong { font-weight: 540 }
td button.link { margin-right: -4px }
.driver { display: block; margin: 3px 0 0 18px }
.note { margin-top: 11px }
.rise { text-align: right }
.rise strong { display: block; font-weight: 540 }
</style>
