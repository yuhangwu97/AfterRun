<script setup lang="ts">
import { computed, onMounted, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { ArrowRight, ChevronRight, LoaderCircle, RotateCw } from 'lucide-vue-next'
import { announce, pending, question, run } from './store'
import { bytes, color, stamp, t } from './display'

const props = defineProps<{ refreshKey?: number }>()
defineEmits<{ navigate: [index: number] }>()
const tools = ['Codex', 'Antigravity', 'Claude Code'] as const
type Tool = typeof tools[number]
type Stage = 'recent' | 'quiet' | 'idle' | 'archived' | 'unknown'
type Review = 'none' | 'keep' | 'later' | 'due'
type Action = 'keep' | 'later' | 'clear'
interface Session {
  id: string; tool: Tool; stage: Stage; modified: number
  bytes: number; linked_bytes: number; linked_files: number; sidecars: number
  compressed_bytes: number; compressed_files: number
  review: Review; review_at: number | null
}
interface Report { at: number; partial: boolean; rows: Session[] }
const report = shallowRef<Report>()
const tool = ref<Tool | ''>('')
const stage = ref<Stage | ''>('')
const review = ref<Review | ''>('')
const order = ref('size')
const compressed = ref(false)
const search = ref('')
const expanded = ref('')
const limit = ref(24)
const stages = computed(() => ({
  recent: t('近 24 小时', 'Last 24 hours'),
  quiet: t('1–6 天前', '1–6 days ago'),
  idle: t('至少 7 天', '7+ days ago'),
  archived: t('已归档', 'Archived'),
  unknown: t('时间待核对', 'Uncertain'),
}))
const reviews = computed(() => ({
  due: t('复查到期', 'Due for review'),
  later: t('稍后复查', 'Snoozed'),
  keep: t('想保留', 'Keep (label)'),
  none: t('未标记', 'Unmarked'),
}))
const scoped = computed(() => (report.value?.rows ?? []).filter(s => !tool.value || s.tool === tool.value))
const due = computed(() => scoped.value.filter(s => s.review === 'due').length)
const matches = computed(() => {
  const query = search.value.trim().toLowerCase()
  return scoped.value.filter(s => (!stage.value || s.stage === stage.value)
    && (!review.value || s.review === review.value)
    && (!compressed.value || s.compressed_files > 0)
    && s.id.includes(query))
    .sort((a, b) => order.value === 'recent' ? b.modified - a.modified
      : order.value === 'old' ? a.modified - b.modified
      : order.value === 'linked' ? b.linked_bytes - a.linked_bytes : b.bytes - a.bytes)
})
const total = computed(() => matches.value.reduce((sum, s) => ({
  bytes: sum.bytes + s.bytes, linked: sum.linked + s.linked_bytes, packed: sum.packed + s.compressed_bytes,
}), { bytes: 0, linked: 0, packed: 0 }))
const files = (n: number) => n.toLocaleString() + t(' 个文件', n === 1 ? ' file' : ' files')
function reset(value: Review | '' = '') {
  review.value = value
  search.value = ''
  stage.value = ''
  compressed.value = false
}
watch(tool, () => reset())
watch([tool, stage, review, order, search, compressed], () => {
  limit.value = 24
  expanded.value = ''
})

let deferred = false
function refresh() {
  if (pending.value || question.value) { deferred = true; return }
  deferred = false
  void run('session-lifecycle', async () => {
    report.value = await invoke<Report>('session_lifecycle')
  })
}
onMounted(refresh)
watch(() => props.refreshKey, refresh)
watch([pending, question], () => { if (deferred) refresh() })

function mark(id: string, action: Action) {
  if (pending.value || question.value) return
  void run('session-review', async () => {
    report.value = await invoke<Report>('session_review', { id, action })
    if (!matches.value.some(s => s.id === id)) expanded.value = ''
    announce(action === 'later'
      ? t('已延后 7 天。到期后打开此页复查。', 'Snoozed for 7 days. Come back here to review.')
      : action === 'keep' ? t('已记录保留意向，整理规则不变。', 'Preference noted. Cleanup rules are unchanged.')
      : t('已清除标记。', 'Label cleared.'))
  })
}
</script>

<template>
  <div class="scroll sessions">
    <div class="inline toolbar">
      <div class="segments" role="group" :aria-label="t('工具筛选', 'Tools')">
        <button :aria-pressed="!tool" @click="tool = ''">{{ t('全部', 'All') }}</button>
        <button v-for="name in tools" :key="name" :aria-pressed="tool === name" @click="tool = name">
          <i class="dot" :style="{ background: color(name) }"/>{{ name }}
        </button>
      </div>
      <small v-if="report" class="end">{{ stamp(report.at, true) }}</small>
      <button :disabled="!!pending" @click="refresh">
        <RotateCw :class="{ spin: pending === 'session-lifecycle' }"/>{{ t('刷新', 'Refresh') }}
      </button>
    </div>
    <p v-if="report?.partial" class="warning">{{ t('有目录或文件被跳过，或已达到扫描上限。以下只显示已识别的部分。', 'Some entries were skipped or the scan limit was reached. Totals are partial.') }}</p>
    <template v-if="report?.rows.length">
      <div class="inline prompt" v-if="due">
        <strong>{{ t(due + ' 个会话到了复查时间', due + (due === 1 ? ' session is due' : ' sessions are due')) }}</strong>
        <button class="end" @click="reset('due')">{{ t('只看已到期', 'Show due') }}<ArrowRight/></button>
      </div>
      <div class="inline filters">
        <select v-model="stage" :aria-label="t('按阶段筛选', 'Filter by stage')">
          <option value="">{{ t('全部阶段', 'All stages') }}</option>
          <option v-for="(label, key) in stages" :key="key" :value="key">{{ label }}</option>
        </select>
        <select v-model="review" :aria-label="t('按标记筛选', 'Filter by label')">
          <option value="">{{ t('全部标记', 'All labels') }}</option>
          <option v-for="(label, key) in reviews" :key="key" :value="key">{{ label }}</option>
        </select>
        <label class="inline"><input type="checkbox" v-model="compressed">{{ t('含压缩文件', 'Has compressed files') }}</label>
        <input type="search" v-model="search" maxlength="16" :placeholder="t('查找本机编号', 'Find local ID')" :aria-label="t('查找本机编号', 'Find local ID')">
      </div>
      <section class="panel metrics">
        <div><small>{{ t('匹配会话', 'Matches') }}</small><strong>{{ matches.length.toLocaleString() }}</strong></div>
        <div><small>{{ t('合计占用', 'Allocated') }}</small><strong>{{ bytes(total.bytes) }}</strong></div>
        <div><small>{{ t('其中关联文件', 'Linked files') }}</small><strong>{{ bytes(total.linked) }}</strong></div>
        <div><small>{{ t('其中已压缩', 'Compressed files') }}</small><strong>{{ bytes(total.packed) }}</strong></div>
      </section>
      <p class="caption">{{ t('关联文件和已压缩文件可重叠。占用按磁盘分配量统计，可释放空间需单独评估。', 'Linked and compressed files may overlap. Sizes show allocated space. Savings require a separate review.') }}</p>
      <div class="section-title">
        <h2>{{ t('逐条复查', 'Review sessions') }}</h2>
        <select v-model="order" :aria-label="t('排序', 'Sort')">
          <option value="size">{{ t('占用最大', 'Largest first') }}</option>
          <option value="linked">{{ t('关联文件最大', 'Most linked space') }}</option>
          <option value="recent">{{ t('最近修改', 'Newest first') }}</option>
          <option value="old">{{ t('最久未改', 'Oldest first') }}</option>
        </select>
      </div>
      <section v-if="matches.length" class="panel">
        <article v-for="s in matches.slice(0, limit)" :key="s.id">
          <button class="summary" :aria-expanded="expanded === s.id" @click="expanded = expanded === s.id ? '' : s.id">
            <ChevronRight class="chevron"/>
            <span class="item-text">
              <span class="inline">
                <i class="dot" :style="{ background: color(s.tool) }"/><b>{{ s.tool }}</b>
                <span class="tag">{{ stages[s.stage] }}</span>
                <span v-if="s.review !== 'none'" class="tag mark">{{ reviews[s.review] }}</span>
              </span>
              <small>{{ stamp(s.modified, true) }} · {{ s.id }}</small>
            </span>
            <span class="amount">
              <strong>{{ bytes(s.bytes) }}</strong>
              <small v-if="s.compressed_files">{{ t('已压缩 ', 'Compressed ') }}{{ bytes(s.compressed_bytes) }}</small>
              <small v-else-if="s.linked_files">{{ t('关联 ', 'Linked ') }}{{ bytes(s.linked_bytes) }}</small>
            </span>
          </button>
          <div class="details" v-if="expanded === s.id">
            <div class="inline identity">{{ t('本机编号', 'Local ID') }} <code>{{ s.id }}</code></div>
            <div class="inline facts">
              <span>{{ t('主记录 ', 'Primary ') }}{{ bytes(s.bytes - s.linked_bytes) }}</span>
              <span>{{ t('关联 ', 'Linked ') }}{{ files(s.linked_files) }} · {{ bytes(s.linked_bytes) }}</span>
              <span v-if="s.compressed_files">{{ t('已压缩 ', 'Compressed ') }}{{ files(s.compressed_files) }} · {{ bytes(s.compressed_bytes) }}</span>
            </div>
            <p v-if="s.sidecars" class="warning">{{ t('检测到数据库辅助文件，会话可能仍在写入。', 'Database sidecars detected. Writes may still be in progress.') }}</p>
            <p v-if="s.review_at">{{ t('复查时间 ', 'Review due ') }}{{ stamp(s.review_at) }}</p>
            <p>{{ t('标记仅用于本机复查，不会保护文件或更改整理规则。到期后在此页查看。', 'Labels only organize this list. They do not protect files or change cleanup rules. Check this page for due reviews.') }}</p>
            <div class="inline">
              <button v-if="s.review !== 'keep'" :disabled="!!pending" @click="mark(s.id, 'keep')">{{ t('标记想保留', 'Mark to keep') }}</button>
              <button v-if="s.review !== 'later'" :disabled="!!pending" @click="mark(s.id, 'later')">{{ t('7 天后复查', 'Review in 7 days') }}</button>
              <button v-if="s.review !== 'none'" :disabled="!!pending" @click="mark(s.id, 'clear')">{{ t('清除标记', 'Clear label') }}</button>
              <LoaderCircle v-if="pending === 'session-review'" class="spin" :size="16"/>
            </div>
            <template v-if="s.stage === 'archived' || (s.tool === 'Antigravity' && s.linked_files && !s.sidecars && s.stage === 'idle')">
              <p>{{ s.tool === 'Antigravity'
                ? t('可用上方编号核对智能归档中的候选任务。预览会重新检查，不会自动勾选。', 'Match the ID above against eligible tasks in Smart archive. A fresh preview opens with no selections.')
                : t('此记录在 Codex 归档目录中。智能归档会独立核对整批候选，需另行选择。', 'This record is in the Codex archive. Smart archive checks candidates by batch. Choose what to review there.') }}</p>
              <button class="link" :disabled="!!pending" @click="$emit('navigate', 12)">{{ t('查看智能归档', 'View Smart archive') }}<ArrowRight/></button>
            </template>
          </div>
        </article>
      </section>
      <div v-else class="empty panel">
        <h3>{{ t('当前筛选下没有会话', 'No matching sessions') }}</h3>
        <button @click="tool = ''; reset()">{{ t('显示全部', 'Show all') }}</button>
      </div>
      <button v-if="limit < matches.length" class="more" @click="limit += 24">{{ t('显示更多', 'Show more') }} · {{ limit }} / {{ matches.length }}</button>
    </template>
    <div class="panel empty" v-else>
      <template v-if="pending === 'session-lifecycle'">
        <LoaderCircle class="spin"/><h3>{{ t('正在核对会话和关联文件…', 'Checking session metadata…') }}</h3>
      </template>
      <h3 v-else>{{ report ? t('未识别到主会话', 'No primary sessions found') : t('暂未读取会话，请刷新', 'Refresh to load sessions') }}</h3>
    </div>
    <p class="caption note">{{ t('仅核对默认目录的文件元数据，不读取正文。阶段按主记录与关联文件最近修改时间推断，无法判断任务是否结束。已归档表示记录位于 Codex 归档目录。', 'Uses file metadata in default locations only. No conversation text is read. Stages use the latest write to a session or linked file. Task completion is unknown. Archived means the record is in the Codex archive.') }}</p>
  </div>
</template>

<style scoped>
.sessions { container-type: inline-size }
.inline, .segments, .section-title { flex-wrap: wrap }
.toolbar, .filters, .sessions > .warning { margin-bottom: 14px }
.prompt { color: var(--link); background: var(--tint); border-radius: 10px; padding: 10px 14px; margin-bottom: 14px }
.filters label { color: var(--dim); font-size: 12px; gap: 5px }
.filters input[type="search"] { min-width: 120px; width: 130px; flex: 1; font-size: 12px }
.metrics { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 12px; padding: 14px 16px; margin-bottom: 8px }
.metrics strong { display: block; font-size: 19px; letter-spacing: -.03em; margin-top: 2px }
article + article { border-top: 1px solid var(--rule) }
.summary { width: 100%; text-align: left; white-space: normal; border: 0; box-shadow: none; border-radius: 0; gap: 10px; padding: 12px 15px; background: transparent }
.summary[aria-expanded="true"] .chevron { transform: rotate(90deg) }
.chevron, .facts { color: var(--dim) }
.mark { color: var(--link); background: var(--tint) }
.amount { text-align: right }
.amount small { display: block; margin-top: 3px }
.details { padding: 12px 16px 14px 40px; background: var(--muted); font-size: 12px; overflow-wrap: anywhere }
.details p { margin: 7px 0 }
.identity { margin-bottom: 5px }
.identity code { user-select: all }
.facts { column-gap: 18px }
.more { display: flex; margin: 12px auto }
.note { margin-top: 15px }
@container (max-width: 530px) {
  .metrics { grid-template-columns: repeat(2, minmax(0, 1fr)) }
  .toolbar .segments { width: 100%; justify-content: space-around }
  .summary { padding: 10px; gap: 6px }
  .details { padding: 12px }
}
</style>
