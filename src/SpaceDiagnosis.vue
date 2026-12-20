<script setup lang="ts">
import { computed, onMounted, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { Archive, ArrowRight, ChevronRight, LoaderCircle, LockKeyhole, RotateCw, Sparkles } from 'lucide-vue-next'
import { api } from './api'
import { accept, pending, question, rescan, run, scan, scanSeconds } from './store'
import { bytes, categoryName, color, stamp, t } from './display'

defineEmits<{ archive: []; advice: []; navigate: [index: number] }>()
const tools = ['Antigravity', 'Codex'] as const
const actions = ['clean', 'archive', 'review', 'keep'] as const
type Tool = typeof tools[number]
type Action = typeof actions[number]
type Totals = {
  bytes: number; files: number; older_bytes: number; eligible: number
  idle_bytes: number | null; compressed_bytes: number | null
}
interface Part {
  kind: string; bytes: number; files: number; idle_bytes: number; compressed_bytes: number
}
interface Row extends Totals {
  group_id: string; tool: Tool; kind: string; largest: number; modified: number
  action: Action; risk: 'low' | 'medium' | 'high'; protected: boolean
  reason: string; reason_en: string; parts: Part[]
}
interface Diagnosis extends Totals { scan_id: string; at: number; partial: boolean; rows: Row[] }

const report = shallowRef<Diagnosis>()
const current = computed(() => report.value?.scan_id === scan.value?.id ? report.value : undefined)
const tool = ref<Tool | ''>('')
const filter = ref<Action | ''>('')
const expanded = ref('')
const key = (row: Row) => row.group_id + '/' + row.kind
function title(row: Row) {
  if (row.group_id.startsWith('codex-desktop-')) return t('Codex 桌面版', 'Codex desktop')
  if (row.group_id === 'codex-cli-logs') return 'Codex CLI'
  if (row.group_id === 'harness-antigravity-ide') return 'Antigravity IDE'
  if (row.group_id === 'harness-antigravity-cli') return 'Antigravity CLI'
  return row.tool
}
const count = (n: number) => n.toLocaleString() + t(' 个文件', n === 1 ? ' file' : ' files')
const size = (n: number | null) => n === null ? '—' : bytes(n)
const labels = computed(() => ({
  clean: t('可整理', 'Cleanup'), archive: t('评估归档', 'Check for archiving'),
  review: t('需复核', 'Review'), keep: t('保留', 'Keep'),
}))
const risk = computed(() => ({
  low: t('低风险', 'Low risk'), medium: t('中风险', 'Medium risk'), high: t('高风险', 'High risk'),
}))
const parts = computed<Record<string, string>>(() => ({
  history: t('对话历史主库', 'Conversation history database'),
  database: t('数据库及关联文件', 'Databases & sidecars'),
  transcript: t('会话记录', 'Transcripts'), logs: t('日志', 'Logs'),
  outputs: t('步骤输出', 'Step output'), media: t('图片与音视频', 'Media'),
  bundle: t('压缩包', 'Archive files'), runtime: t('运行环境及依赖', 'Runtimes & dependencies'),
  catalog: t('插件目录索引', 'Plugin catalog'), other: t('其他文件', 'Other files'),
}))

// The tool tabs scope the figures. The decision filter narrows the list only.
const rows = computed(() => (current.value?.rows ?? []).filter(r => !tool.value || r.tool === tool.value)
  .sort((a, b) => b.bytes - a.bytes))
const visible = computed(() => rows.value.filter(r => !filter.value || r.action === filter.value))
const totals = computed<Totals | undefined>(() => {
  if (!tool.value) return current.value
  const sum = (field: keyof Totals) => rows.value.reduce((n, row) => n + (row[field] ?? 0), 0)
  const known = (field: 'idle_bytes' | 'compressed_bytes') => rows.value.some(row => row[field] == null) ? null : sum(field)
  return {
    bytes: sum('bytes'), files: sum('files'), eligible: sum('eligible'), older_bytes: sum('older_bytes'),
    idle_bytes: known('idle_bytes'), compressed_bytes: known('compressed_bytes'),
  }
})
const options = computed(() => actions.map(id => ({
  id, label: labels.value[id], count: rows.value.filter(row => row.action === id).length,
})))
const share = (amount: number) => totals.value?.bytes ? amount / totals.value.bytes * 100 : 0
watch(tool, () => { filter.value = ''; expanded.value = '' })
watch(filter, () => { expanded.value = '' })

// Only resolve the saved scan. Never run a second filesystem walk on navigation.
let requested = ''
function load() {
  const id = scan.value?.id
  if (!id) { requested = ''; report.value = undefined; return }
  if (pending.value || question.value || requested === id) return
  requested = id
  expanded.value = ''
  filter.value = ''
  void run('space-diagnosis', async () => {
    const data = await invoke<Diagnosis>('space_diagnosis')
    // The CLI may have written a newer inventory while this view was opening.
    if (data.scan_id !== scan.value?.id) accept(await api.state())
    if (data.scan_id === scan.value?.id) requested = data.scan_id
    report.value = data
  })
}
function retry() { requested = ''; load() }
onMounted(load)
watch([() => scan.value?.id, pending, question], load)
</script>

<template>
  <div class="scroll diagnosis">
    <div class="inline toolbar">
      <div class="segments" role="group" :aria-label="t('选择工具', 'Tool filter')">
        <button :aria-pressed="!tool" @click="tool = ''">{{ t('全部', 'Both') }}</button>
        <button v-for="name in tools" :key="name" :aria-pressed="name === tool" @click="tool = name">
          <i class="dot" :style="{ background: color(name) }"/>{{ name }}
        </button>
      </div>
      <small class="end" v-if="pending === 'scan'">{{ t('扫描中 ', 'Scanning ') }}{{ scanSeconds }} s</small>
      <small class="end" v-else-if="scan">{{ stamp(scan.at, true) }}</small>
      <button v-if="scan" :disabled="!!pending" @click="rescan">
        <RotateCw :class="{ spin: pending === 'scan' }"/>{{ t('重新扫描', 'Rescan') }}
      </button>
    </div>
    <p class="warning" v-if="current?.partial">{{ t('部分扫描明细缺失，请重新扫描后核对。', 'Incomplete details. Rescan to check the results.') }}</p>

    <template v-if="current && totals && rows.length">
      <section class="panel overview">
        <div class="numbers">
          <div><small>{{ t('当前占用', 'Allocated') }}</small><strong>{{ bytes(totals.bytes) }}</strong></div>
          <div><small>{{ t('7 天未修改', 'Unchanged 7d+') }}</small><strong>{{ size(totals.idle_bytes) }}</strong></div>
          <div><small>{{ t('已压缩文件占用', 'Compressed files') }}</small><strong>{{ size(totals.compressed_bytes) }}</strong></div>
          <div><small>{{ t('可整理候选', 'Cleanup candidates') }}</small><strong :class="{ good: totals.eligible > 0 }">{{ bytes(totals.eligible) }}</strong></div>
        </div>
        <div class="caption">
          {{ count(totals.files) }} · {{ t('30 天未修改 ', 'Unchanged 30d+ ') }}{{ bytes(totals.older_bytes) }}
        </div>
        <p>{{ t('未修改与已压缩的文件可能重合。可节省多少空间需在智能归档中试压确认。', 'Unchanged and compressed files can overlap. Try compression in Smart archive to estimate savings.') }}</p>
      </section>

      <div class="section-title">
        <h2>{{ t('按占用核对', 'Largest first') }}</h2>
        <select v-model="filter" :aria-label="t('按处理建议筛选', 'Filter by recommendation')">
          <option value="">{{ t('全部建议', 'All actions') }} · {{ rows.length }}</option>
          <option v-for="o in options" :key="o.id" :value="o.id" :disabled="!o.count">{{ o.label }} · {{ o.count }}</option>
        </select>
      </div>
      <section class="panel">
        <article v-for="row in visible" :key="key(row)">
          <button class="summary" :aria-expanded="expanded === key(row)" @click="expanded = expanded === key(row) ? '' : key(row)">
            <ChevronRight class="chevron" aria-hidden="true"/>
            <span class="label">
              <span class="inline name">
                <i class="dot" :style="{ background: color(row.tool) }"/>
                <strong>{{ title(row) }} · {{ categoryName(row.kind) }}</strong>
                <LockKeyhole v-if="row.protected" :aria-label="t('已保护', 'Protected')"/>
                <span class="tag" :class="row.action">{{ labels[row.action] }}</span>
              </span>
              <span v-if="row.parts.length && row.parts[0].kind !== 'other' && expanded !== key(row)" class="leading">
                {{ parts[row.parts[0].kind] }} · {{ bytes(row.parts[0].bytes) }}
              </span>
              <span class="caption">{{ t(row.reason, row.reason_en) }}</span>
            </span>
            <span class="amount">
              <strong>{{ bytes(row.bytes) }}</strong>
              <span class="meter" aria-hidden="true"><i :style="{ width: share(row.bytes) + '%', background: color(row.tool) }"/></span>
              <small>{{ share(row.bytes).toFixed(1) }}%</small>
            </span>
          </button>
          <div v-if="expanded === key(row)" class="details">
            <div class="inline facts">
              <strong :class="{ warning: row.risk === 'high' }">{{ risk[row.risk] }}</strong>
              <span v-if="row.protected">{{ t('已保护', 'Protected') }}</span>
              <span>{{ count(row.files) }}</span>
              <span>{{ t('最大文件 ', 'Largest ') }}{{ bytes(row.largest) }}</span>
              <span>{{ t('最近修改 ', 'Modified ') }}{{ stamp(row.modified) }}</span>
              <span>{{ t('30 天未修改 ', 'Unchanged 30d+ ') }}{{ bytes(row.older_bytes) }}</span>
            </div>
            <table v-if="row.parts.length" :aria-label="categoryName(row.kind)">
              <thead><tr>
                <th>{{ t('文件类型', 'File type') }}</th><th>{{ t('数量', 'Count') }}</th>
                <th>{{ t('占用', 'Allocated') }}</th><th>{{ t('7 天未修改', 'Idle 7d+') }}</th><th>{{ t('已压缩占用', 'Compressed') }}</th>
              </tr></thead>
              <tbody>
                <tr v-for="p in row.parts" :key="p.kind">
                  <th scope="row">{{ parts[p.kind] ?? parts.other }}</th><td>{{ p.files.toLocaleString() }}</td>
                  <td>{{ bytes(p.bytes) }}</td><td>{{ bytes(p.idle_bytes) }}</td><td>{{ bytes(p.compressed_bytes) }}</td>
                </tr>
              </tbody>
            </table>
            <p v-else>{{ t('重新扫描以读取类型分布。', 'Rescan to see the file types.') }}</p>
            <button v-if="row.action === 'clean' && row.eligible && !row.protected" class="link" :disabled="!!pending" @click="$emit('navigate', 0)">
              {{ t('到概览核对候选', 'Review in Storage') }} · {{ bytes(row.eligible) }}<ArrowRight/>
            </button>
            <button v-else-if="row.action === 'archive' && !row.protected" class="link" :disabled="!!pending" @click="$emit('archive')">
              {{ t('核对归档条件', 'Check archive eligibility') }}<ArrowRight/>
            </button>
          </div>
        </article>
      </section>
    </template>
    <div v-else-if="pending" class="empty" role="status">
      <LoaderCircle class="spin"/>{{ t('正在读取本机记录…', 'Reading local records…') }}
    </div>
    <div v-else class="empty">
      <h2>{{ !scan ? t('先扫描本机文件', 'Scan this Mac first') : current ? t('未发现相关文件', 'No matching files') : t('未能读取诊断', 'Diagnosis unavailable') }}</h2>
      <p>{{ t('仅分析 Antigravity 和 Codex 的占用与文件类型，不读取会话正文。', 'Reviews storage and file types for Antigravity and Codex. Conversation contents stay private.') }}</p>
      <button v-if="!scan" class="primary" @click="rescan">{{ t('开始扫描', 'Start scan') }}</button>
      <button v-else-if="!current" @click="retry">{{ t('重新读取', 'Retry') }}</button>
    </div>
  </div>
  <footer class="action-bar">
    <button class="link" :disabled="!!pending" @click="$emit('navigate', 11)">{{ t('空间收益追踪', 'Archive savings') }}<ArrowRight/></button>
    <div class="actions">
      <button :disabled="!!pending || !current?.rows.length" @click="$emit('advice')"><Sparkles/>{{ t('AI 排序预览', 'Preview AI ranking') }}</button>
      <button class="primary" :disabled="!!pending" @click="$emit('archive')"><Archive/>{{ t('智能归档', 'Smart archive') }}</button>
    </div>
  </footer>
</template>

<style scoped>
.toolbar { flex-wrap: wrap; gap: 7px; margin-bottom: 14px }
.toolbar .dot { width: 7px; height: 7px }
.overview { background: linear-gradient(110deg, var(--tint), var(--raised)); padding: 14px 17px; margin-top: 10px }
.numbers { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 8px; align-items: end }
.numbers strong { display: block; font-size: clamp(17px, 2vw, 22px); letter-spacing: -.035em }
.overview .caption { margin-top: 8px; color: var(--ink) }
p { font-size: 12px; margin-top: 4px; line-height: 1.5 }
.section-title { margin: 15px 0 9px }
article + article { border-top: 1px solid var(--rule) }
.summary { display: grid; width: 100%; grid-template-columns: auto minmax(0, 1fr) 94px; padding: 13px 15px; gap: 9px; border-radius: 0; border: 0; box-shadow: none; text-align: left; white-space: normal; background: transparent }
.summary:focus-visible { outline-offset: -3px }
.chevron { color: var(--dim) }
.summary[aria-expanded=true] .chevron { transform: rotate(90deg) }
.name { gap: 7px; flex-wrap: wrap }
.name strong { font-size: 13px }
.name svg { color: var(--dim); height: 13px; width: 13px }
.leading { display: block; margin-top: 4px; font-size: 12px }
.label .caption { display: block; font-weight: 400; margin-top: 4px }
.tag.clean { color: var(--green); background: color-mix(in srgb,var(--green) 10%,var(--canvas)) }
.tag.archive { color: var(--link); background: var(--tint) }
.tag.review { color: var(--warning); background: color-mix(in srgb,var(--warning) 10%,var(--canvas)) }
.amount { font-size: 14px; text-align: right }
.amount small { font-weight: 400 }
.meter { display: block; margin: 5px 0 2px; height: 4px; border-radius: 2px; overflow: hidden; background: var(--rule) }
.meter i { display: block; height: 100%; border-radius: inherit }
.details { padding: 9px 15px 12px 39px; background: var(--muted) }
.facts { flex-wrap: wrap; gap: 4px 13px; color: var(--dim); font-size: 12px }
.details .link { padding-left: 0; margin-top: 4px }
table { width: 100%; border-collapse: collapse; margin-top: 8px; font-size: 12px }
th, td { text-align: right; padding: 5px 0 5px 8px; white-space: nowrap; border-top: 1px solid var(--border) }
th:first-child { text-align: left; padding-left: 0; white-space: normal; overflow-wrap: anywhere }
thead th { color: var(--dim); font-weight: 500 }
@media (max-width: 920px) {
  .segments button { padding-inline: 7px }
  .summary { padding: 11px; grid-template-columns: auto minmax(0, 1fr) 76px }
  .details { padding-inline: 11px }
}
</style>
