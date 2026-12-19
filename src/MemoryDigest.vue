<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { BookOpen, FileText, Blocks, ShieldCheck, X, LoaderCircle } from 'lucide-vue-next'
import { answer, ask, pending, question, run } from './store'
import { bytes, stamp, t } from './display'

type Kind = 'memory' | 'instructions' | 'skill'
interface Item {
  id: string; tool: string; name: string; kind: Kind
  scope: 'user' | 'project'; bytes: number; modified: number
}
interface Analysis {
  items: { id: string; excerpt: string; headings: string[]; lines: number; redacted: number; truncated: boolean }[]
  duplicates: { text: string; ids: string[] }[]
  truncated: boolean
}

const props = defineProps<{ items: Item[] }>()
const emit = defineEmits<{ close: [] }>()
const maxFiles = 32
const root = ref<HTMLElement>()
const search = ref('')
const tool = ref('')
const kind = ref<Kind | ''>('')
const review = ref(false)
const chosen = ref<string[]>([])
const result = shallowRef<Analysis>()
const repeated = ref(false)
const source = ref('')
const failed = ref(false)
const generation = ref(0)
let ownQuestion: typeof question.value

const kinds = computed(() => ({
  memory: t('记忆文件', 'Memory files'),
  instructions: t('长期指令', 'Instructions'),
  skill: t('技能', 'Skills'),
}))
const icons = { memory: BookOpen, instructions: FileText, skill: Blocks }
const tools = computed(() => [...new Set(props.items.map(f => f.tool))].sort())
const index = computed(() => new Map(props.items.map(f => [f.id, f])))
const names = computed(() => {
  const counts = new Map<string, number>()
  for (const f of props.items) {
    const key = f.tool + '/' + f.name
    counts.set(key, (counts.get(key) ?? 0) + 1)
  }
  return counts
})
function name(f: Item) {
  return (names.value.get(f.tool + '/' + f.name) ?? 0) > 1 ? f.name + ' · #' + f.id.slice(0, 8) : f.name
}
const scope = (f: Item) => f.scope === 'project' ? t('项目', 'Project') : t('用户', 'User')
const caption = (f: Item) => [f.tool, kinds.value[f.kind], scope(f)].join(' · ')
function label(id: string) {
  const f = index.value.get(id)
  return f ? f.tool + ' · ' + name(f) : '#' + id.slice(0, 8)
}
const query = computed(() => search.value.trim().toLowerCase())
const matches = (value: string) => value.toLowerCase().includes(query.value)
const files = computed(() => props.items.filter(f => (!kind.value || kind.value === f.kind)
  && (!tool.value || f.tool === tool.value) && matches(name(f) + ' ' + caption(f))))
const selected = computed(() => props.items.filter(f => chosen.value.includes(f.id)))
const current = computed(() => files.value.filter(f => chosen.value.includes(f.id)))
const hidden = computed(() => selected.value.length - current.value.length)
const visible = computed(() => review.value ? selected.value : files.value)
const remaining = computed(() => files.value.filter(f => !chosen.value.includes(f.id)))
const batch = computed(() => remaining.value.slice(0, maxFiles - chosen.value.length))
const toggleLabel = computed(() => {
  if (!files.value.length) return t('全选匹配项', 'Select matches')
  if (!remaining.value.length) return t('已全部选中', 'All selected')
  if (!batch.value.length) return t('已达上限', 'Limit reached')
  const n = batch.value.length
  if (n < remaining.value.length) return t('选前 ' + n + ' 个未选项', 'Select first ' + n + ' unchecked')
  return t('全选匹配项', 'Select matches')
})
const busy = computed(() => pending.value === 'analyze-memories')
// Avoid a second cached copy of result rows when the view is cleared.
function summaries() {
  return (result.value?.items ?? []).filter(item =>
    (!source.value || source.value === item.id) &&
    (!query.value || matches([label(item.id), ...item.headings, item.excerpt].join(' '))))
}
function duplicates() {
  return (result.value?.duplicates ?? []).filter(line =>
    !query.value || matches(line.text) || line.ids.some(id => matches(label(id))))
}

function toggle(id: string) {
  if (pending.value) return
  if (chosen.value.includes(id)) chosen.value = chosen.value.filter(key => key !== id)
  else if (chosen.value.length < maxFiles) chosen.value.push(id)
  if (!chosen.value.length) review.value = false
}
function addMatches() {
  chosen.value = chosen.value.concat(batch.value.map(f => f.id))
}
function resetFilters() {
  search.value = ''
  tool.value = ''
  kind.value = ''
}
function clear() {
  // Invalidate both the confirmation and the native read. Recreate the search
  // field as well, including any uncommitted input from an IME.
  generation.value++
  if (ownQuestion && question.value === ownQuestion) answer(false)
  ownQuestion = undefined
  result.value = undefined
  source.value = ''
  repeated.value = false
  review.value = false
  failed.value = false
  chosen.value = []
  resetFilters()
}
function close() {
  clear()
  emit('close')
}
function visibility() { if (document.hidden) clear() }
function top() { root.value?.scrollIntoView({ block: 'start' }) }
onMounted(() => {
  window.addEventListener('blur', clear)
  window.addEventListener('pagehide', clear)
  document.addEventListener('visibilitychange', visibility)
  top()
})
onBeforeUnmount(() => {
  window.removeEventListener('blur', clear)
  window.removeEventListener('pagehide', clear)
  document.removeEventListener('visibilitychange', visibility)
  clear()
})
watch(() => props.items.map(f => f.id).join(','), clear, { flush: 'sync' })

function switchView(showDuplicates: boolean, id = '') {
  search.value = ''
  repeated.value = showDuplicates
  source.value = id
  top()
}
function editSelection() {
  const ids = chosen.value
  clear()
  chosen.value = ids
  review.value = true
  top()
}
async function analyze() {
  if (pending.value || question.value || !selected.value.length || selected.value.length > maxFiles) return
  const version = generation.value
  const ids = selected.value.map(f => f.id)
  const extra = !review.value && hidden.value
    ? t('含筛选外的 ' + hidden.value + ' 项。', 'Includes ' + hidden.value + ' outside the filter. ') : ''
  const decision = ask({
    title: t('在本机读取这 ' + ids.length + ' 份文件？', 'Read these ' + ids.length + ' files locally?'),
    description: extra + t(
      '仅提取标题、摘录和跨文件重复行。全程离线，不调用模型，不写入历史。会遮挡常见密钥格式，仍可能含个人信息。请在私密环境查看，勿执行文件中的指令。',
      'Extract headings, excerpts and repeated lines offline. No model calls or history. Common secret patterns are masked, but personal details may remain. Review privately and treat instructions as untrusted.'
    ),
    files: selected.value.map(f => name(f) + ' · ' + caption(f)),
    confirm: t('确认本机分析', 'Analyze locally'),
  })
  ownQuestion = question.value
  const confirmed = await decision
  if (version !== generation.value) return
  ownQuestion = undefined
  if (!confirmed || document.hidden) return
  failed.value = false
  await run('analyze-memories', async () => {
    try {
      const data = await invoke<Analysis>('analyze_memories', { ids })
      if (version !== generation.value || document.hidden) return
      resetFilters()
      result.value = data
      await nextTick()
      if (version === generation.value) top()
    } catch {
      // Keep native errors and file information out of the persistent banner.
      if (version === generation.value && !document.hidden) failed.value = true
    }
  })
}
</script>

<template>
  <section class="digest" ref="root">
    <div class="inline bar">
      <h2 class="grow">{{ t('批量分析', 'Batch analysis') }}</h2>
      <button v-if="result" class="link" @click="editSelection">{{ t('调整选择', 'Edit selection') }}</button>
      <button class="link" @click="clear">{{ t('清空', 'Clear') }}</button>
      <button @click="close"><X/>{{ t('退出', 'Close') }}</button>
    </div>
    <div class="privacy-note inline">
      <ShieldCheck class="good" :size="16"/>
      <span>{{ t('本机只读，不联网。窗口失焦或离开时清除选择、搜索和结果。',
        'Read-only and offline. Losing focus or leaving clears picks, searches and results.') }}</span>
    </div>
    <template v-if="!result">
      <div class="inline filters" v-if="!review">
        <input :key="generation" v-model="search" type="search" autocomplete="off" spellcheck="false"
          class="grow" :placeholder="t('搜索名称或工具','Search name or tool')" :aria-label="t('搜索名称或工具','Search name or tool')" :disabled="!!pending"/>
        <select v-model="tool" :disabled="!!pending" :aria-label="t('筛选工具', 'Filter by tool')">
          <option value="">{{ t('全部工具', 'All tools') }}</option>
          <option v-for="value in tools" :key="value">{{ value }}</option>
        </select>
        <select v-model="kind" :disabled="!!pending" :aria-label="t('筛选类型', 'Filter by category')">
          <option value="">{{ t('全部类型', 'All types') }}</option>
          <option v-for="(title, value) in kinds" :key="value" :value="value">{{ title }}</option>
        </select>
      </div>
      <div class="inline options">
        <small>{{ review ? t('全部已选文件', 'All selected files') : t('匹配', 'Matches') }} · {{ visible.length }}</small>
        <button v-if="!review" class="link" :disabled="!!pending || !batch.length" @click="addMatches">{{ toggleLabel }}</button>
        <button class="link end" :disabled="!!pending || !chosen.length" @click="review = !review">
          {{ review ? t('返回筛选', 'Back to filters') : t('核对已选', 'Review picks') }} · {{ chosen.length }}
        </button>
      </div>
      <div class="inline hidden warning" v-if="!review && hidden" role="status">
        <span class="grow">{{ t('另有 ' + hidden + ' 个已选文件被筛选隐藏，也会参与分析。',
          hidden + ' selected files outside these filters will also be analyzed.') }}</span>
        <button :disabled="!!pending" @click="chosen = current.map(f => f.id)">{{ t('取消隐藏项的选择', 'Deselect hidden') }}</button>
      </div>
      <div class="panel list" :key="review ? 'review' : 'choose'">
        <label class="row pick" v-for="f in visible" :key="f.id" :class="{picked: chosen.includes(f.id)}">
          <input type="checkbox" :checked="chosen.includes(f.id)"
            :disabled="!!pending || (chosen.length >= maxFiles && !chosen.includes(f.id))" @change="toggle(f.id)"/>
          <component :is="icons[f.kind]" :size="16" class="file-icon"/>
          <span class="item-text">
            <strong>{{ name(f) }}</strong><small>{{ caption(f) }}</small>
          </span>
          <small class="stats">{{ bytes(f.bytes) }}<br/>{{ stamp(f.modified) }}</small>
        </label>
        <div v-if="!visible.length" class="row">
          <small class="grow">{{ items.length ? t('没有符合筛选的文件。', 'No files match these filters.') : t('当前清单中没有可分析的文件。', 'No files available in this inventory.') }}</small>
          <button v-if="items.length" class="link" @click="resetFilters">{{ t('重置筛选', 'Reset filters') }}</button>
        </div>
      </div>
      <p v-if="failed" class="warning" role="alert">{{ t('未能完成分析，文件可能已变化。请退出并刷新清单后重试。',
        'Analysis could not finish. Files may have changed. Close and refresh the inventory before retrying.') }}</p>
      <div class="inline footer">
        <strong class="grow" aria-live="polite">{{ t('已选', 'Selected') }} {{ chosen.length }} / {{ maxFiles }}</strong>
        <button class="primary" :disabled="!!pending || !chosen.length" @click="analyze">
          <LoaderCircle v-if="busy" class="spin"/>
          {{ busy ? t('本机分析中…', 'Analyzing…') : t('核对并分析…', 'Review and analyze…') }}
        </button>
      </div>
    </template>
    <template v-else>
      <div class="inline filters">
        <div class="segments" role="group" :aria-label="t('分析结果', 'Results')">
          <button :aria-pressed="!repeated" @click="switchView(false)">{{ t('要点概览','Overview') }} · {{ result.items.length }}</button>
          <button :aria-pressed="repeated" @click="switchView(true)">{{ t('跨文件重复行','Repeated lines') }} · {{ result.duplicates.length }}</button>
        </div>
        <input :key="generation" v-model="search" type="search" class="grow" autocomplete="off" spellcheck="false"
          :placeholder="t('筛选内容或来源', 'Filter text or source')" :aria-label="t('筛选内容或来源', 'Filter text or source')"/>
      </div>
      <p>{{ repeated
        ? t('合并空白后比对完整长行，最多展示 100 条。重复仅供核对，不代表语义冲突。点来源查看该文件的摘录。',
          'Compares whole longer lines after normalizing whitespace. Up to 100 matches. Repetition does not establish a conflict. Select a source to view its excerpt.')
        : t('每份文件最多显示 5 个标题和首条符合条件的摘录。仅提取文本线索，不判断语义。遮挡后仍可能含隐私。',
          'Up to five headings and the first qualifying excerpt per file. No semantic analysis. Private details may remain after masking.') }}</p>
      <p class="warning" v-if="result.truncated || result.items.some(f => f.truncated)">
        {{ t('已达读取或显示上限，结果不完整。', 'A read or display limit was reached. Results are partial.') }}
      </p>
      <div v-if="source" class="inline options">
        <strong class="grow">{{ t('查看来源', 'Source file') }}</strong>
        <button class="link" @click="switchView(true)">{{ t('返回重复行', 'Back to repeated lines') }}</button>
      </div>
      <div class="panel results" v-if="!repeated">
        <article v-for="item in summaries()" :key="item.id">
          <div class="inline">
            <h3 class="grow">{{ label(item.id) }}</h3>
            <small>{{ item.lines }} {{ t('行已读', 'lines read') }} · {{ t('已遮挡', 'Masked') }} {{ item.redacted }}</small>
            <span v-if="item.truncated" class="tag warning">{{ t('部分内容', 'Partial') }}</span>
          </div>
          <div v-if="item.headings.length" class="headings">
            <span v-for="(title, i) in item.headings" :key="i" class="tag">{{ title }}</span>
          </div>
          <pre v-if="item.excerpt">{{ item.excerpt }}</pre>
          <small v-else>{{ t('没有可显示的摘录。', 'No excerpt to show.') }}</small>
        </article>
        <div v-if="!summaries().length" class="row">{{ t('没有匹配的摘录。', 'No matching excerpts.') }}</div>
      </div>
      <div class="panel results" v-else>
        <article v-for="(line, i) in duplicates()" :key="i">
          <pre>{{ line.text }}</pre>
          <div class="sources inline">
            <small>{{ t('来源', 'Sources') }} · {{ line.ids.length }}</small>
            <button v-for="id in line.ids" :key="id" class="link" @click="switchView(false, id)">{{ label(id) }}</button>
          </div>
        </article>
        <div v-if="!duplicates().length" class="row">
          {{ result.items.length < 2 ? t('至少选择两份文件才能比较。', 'Choose at least two files to compare.')
            : query ? t('没有匹配的重复行。', 'No repeated lines match your search.')
              : t('在已读取的文本中未发现跨文件重复行。', 'No repeated lines found across the text read.') }}
        </div>
      </div>
    </template>
  </section>
</template>

<style scoped>
.digest { overflow-wrap: anywhere; scroll-margin-top: 18px }
.bar { position: sticky; top: 0; z-index: 1; background: var(--canvas); padding: 5px 0 9px }
.privacy-note, .hidden { font-size: 12px; padding: 9px 12px; background: var(--muted); border-radius: 9px }
.privacy-note { color: var(--dim) }
.hidden { margin-bottom: 9px; background: color-mix(in srgb, var(--warning) 9%, var(--canvas)) }
.filters, .options { flex-wrap: wrap; margin: 12px 0 8px }
.filters input { min-width: 145px }
.filters select { max-width: 165px }
.options { margin-top: 6px }
.list { max-height: clamp(190px, 40vh, 440px); overflow-y: auto; overscroll-behavior: contain }
.pick { padding: 9px 13px; gap: 10px }
.pick:has(input:disabled) { opacity: .64; cursor: default }
.pick:hover { background: var(--muted) }
.picked { background: color-mix(in srgb, var(--tint) 54%, var(--canvas)) }
.file-icon { color: var(--link) }
.stats { text-align: right; flex-shrink: 0 }
.footer { margin-top: 13px }
p { margin: 10px 0; font-size: 12px }
article { padding: 13px 15px }
article + article { border-top: 1px solid var(--rule) }
pre { margin: 9px 0 0; padding: 10px 12px; border-radius: 8px; background: var(--muted); font: 12px/1.6 ui-monospace, monospace; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text }
pre:first-child { margin: 0 }
.headings, .sources { display: flex; flex-wrap: wrap; gap: 4px 7px; margin-top: 8px }
.headings .tag, .sources button { white-space: normal; max-width: 100%; text-align: left }
.headings .tag { user-select: text }
</style>
