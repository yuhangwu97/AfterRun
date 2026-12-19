<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { ChartNoAxesCombined, RotateCcw } from 'lucide-vue-next'
import { snapshot, scan } from './store'
import { bytes, categoryName, color, delta, shortPath, stamp, t, toolName } from './display'

defineEmits<{ settings: [] }>()
const range = ref(7)
const measure = ref<'tools'|'free'>('tools')
const index = ref(-1)
const days = computed(() => {
  const start = new Date()
  start.setHours(0,0,0,0)
  start.setDate(start.getDate() - range.value + 1)
  return snapshot.value!.points.filter(p => p.at*1000 >= start.getTime())
    .map(p => ({...p, value: measure.value === 'free' ? p.free : Object.values(p.tools).reduce((a,b) => a+b, 0)}))
})
const first = computed(() => days.value[0])
const last = computed(() => days.value[days.value.length-1])
const selected = computed(() => days.value[index.value] ?? last.value)
const upper = computed(() => Math.max(1, ...days.value.map(p => p.value)) * 1.06)
const lower = computed(() => Math.max(0, Math.min(...days.value.map(p => p.value)) * .94))
const coords = computed(() => days.value.map(p => ({
  x: (p.at - first.value.at) / Math.max(1,last.value.at - first.value.at) * 100,
  y: (upper.value - p.value) / (upper.value - lower.value) * 100,
})))
const path = computed(() => coords.value.map(p => p.x + ',' + p.y).join(' '))
const cursor = computed(() => coords.value[index.value] ?? coords.value[coords.value.length-1])
watch(days, () => { index.value = -1 })
function inspect(event: MouseEvent) {
  const bounds = (event.currentTarget as HTMLElement).getBoundingClientRect()
  const x = (event.clientX - bounds.left) / bounds.width * 100
  index.value = coords.value.reduce((best,p,i) => Math.abs(p.x-x) < Math.abs(coords.value[best].x-x) ? i : best,0)
}
const changes = computed(() => {
  const keys = new Set([...Object.keys(first.value.tools), ...Object.keys(last.value.tools)])
  return [...keys].map(name => {
    const before = first.value.tools[name]
    const after = last.value.tools[name]
    return { name, before, after, change: (after ?? 0) - (before ?? 0) }
  }).sort((a,b) => b.change-a.change)
})
// Only report a rebound when a group was present before and after a
// measured drop. An inaccessible or absent directory is not a zero.
const rebounds = computed(() => (scan.value?.groups ?? []).flatMap(g => {
  const baseline = days.value.slice(-8)
  let low = -1
  for (let i=1; i<baseline.length-1; i++) {
    const now = baseline[i].groups[g.id]
    const previous = baseline[i-1].groups[g.id]
    if (now !== undefined && previous !== undefined && previous - now >= 1e6) low = i
  }
  if (low < 0) return []
  const change = last.value.groups[g.id] - baseline[low].groups[g.id]
  return change >= 1e6 ? [{ group:g, change, at:baseline[low].at }] : []
}).sort((a,b) => b.change-a.change).slice(0,4))
</script>

<template>
  <div class="scroll">
    <div class="section-title">
      <div class="segments">
        <button :aria-pressed="measure === 'tools'" @click="measure = 'tools'">{{ t('工具占用','Tool storage') }}</button>
        <button :aria-pressed="measure === 'free'" @click="measure = 'free'">{{ t('磁盘可用','Free disk') }}</button>
      </div>
      <div class="segments">
        <button v-for="d in [7,30,90]" :key="d" :aria-pressed="range === d" @click="range = d">{{ d }}{{ t(' 天',' days') }}</button>
      </div>
    </div>
    <div class="panel chart" v-if="days.length > 1">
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
          <span class="marker" :style="{left:cursor.x+'%', top:cursor.y+'%'}" />
        </div>
      </div>
      <div class="axis caption"><span>{{ stamp(first.at) }}</span><span>{{ stamp(last.at) }}</span></div>
      <details>
        <summary class="caption">{{ t('每日最后一次扫描','Last scan per day') }} · {{ days.length }}</summary>
        <div v-for="d in days" :key="d.at" class="inline caption">{{ stamp(d.at) }}<span class="end">{{ bytes(d.value) }}</span></div>
      </details>
    </div>
    <div class="panel empty" v-else>
      <ChartNoAxesCombined :size="31"/>
      <h2>{{ days.length ? t('已记录首个观测点','First snapshot saved') : t('所选时段内没有扫描记录','No scans in this period') }}</h2>
      <p>{{ t('每天保留最后一次扫描，两个不同日期的记录即可比较变化。', 'Compare changes after scanning on two different days. The final scan of each day is kept.') }}</p>
      <button @click="$emit('settings')">{{ t('设置计划扫描','Schedule scans') }}</button>
    </div>
    <template v-if="days.length">
      <div v-if="changes.length" class="section-title">
        <h2>{{ days.length > 1 ? t('工具占用变化','Storage change by tool') : t('工具占用','Storage by tool') }}</h2>
        <small>{{ t('最近一次扫描','Last scan') }} · {{ stamp(last.at) }}</small>
      </div>
      <div v-if="changes.length" class="panel">
        <div class="row" v-for="c in changes" :key="c.name">
          <i class="dot" :style="{background:color(c.name)}"/><strong class="grow">{{ toolName(c.name) }}</strong>
          <small v-if="days.length > 1">{{ bytes(c.before) }} →</small>{{ bytes(c.after) }}
          <span class="change" v-if="days.length > 1" :class="{good:c.change < 0 && c.after != null}">
            {{ c.before == null || c.after == null ? '—' : delta(c.change) }}
          </span>
        </div>
      </div>
      <template v-if="rebounds.length">
        <div class="section-title">
          <h2 class="inline"><RotateCcw :size="15"/>{{ t('下降后再次增长的目录','Folders growing again') }}</h2>
          <small>{{ t('最近 8 个观测日', 'Last 8 observed days') }}</small>
        </div>
        <div class="panel">
          <div class="row" v-for="r in rebounds" :key="r.group.id">
            <div class="item-text"><strong>{{ r.group.tool }} · {{ categoryName(r.group.category) }}</strong>
              <small>{{ t('自 ', 'Since ') + stamp(r.at) }} · {{ shortPath(r.group.path) }}</small>
            </div>
            <span>{{ delta(r.change) }}</span>
          </div>
        </div>
      </template>
      <p class="caption note">{{ t('可用空间还受其他应用和系统活动影响，变化量不代表整理释放的容量。', 'Free space also reflects other apps and system activity. Its change is not the amount reclaimed by cleanup.') }}</p>
    </template>
  </div>
</template>

<style scoped>
.chart { padding: 16px 20px }
.chart strong { font-size: 24px; letter-spacing: -.035em }
.chart-row { display: flex; gap: 14px; margin: 19px 4px 9px 0; height: clamp(110px,20vh,220px) }
.scale,.axis { display: flex; justify-content: space-between; font-size: 11px }
.scale { flex-direction: column; text-align: right; width: 67px; margin: -7px 0 }
.axis { margin-left: 81px }
.plot { flex: 1; cursor: crosshair; position: relative; border-block: 1px solid var(--rule); color: var(--blue) }
.plot svg { width: 100%; height: 100%; overflow: visible }
.marker { position: absolute; width: 10px; height: 10px; border-radius: 50%; border: 2px solid var(--canvas); background: currentColor; transform: translate(-50%,-50%) }
details { margin-top: 13px; border-top: 1px solid var(--rule); padding-top: 11px }
details div { margin-top: 8px }
.change { min-width: 82px; text-align: right }
.note { margin-top: 13px }
</style>
