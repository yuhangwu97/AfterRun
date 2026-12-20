<script setup lang="ts">
import { computed, onMounted, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { ArrowRight, FileUp, RotateCw, ShieldCheck } from 'lucide-vue-next'
import { announce, ask, pending, run } from './store'
import { t } from './display'

defineEmits<{ navigate: [index: number] }>()
const fields = ['input', 'cached', 'writes', 'output'] as const
type Field = typeof fields[number]
type Rate = Record<Field, number | ''>
type Metric = 'project' | 'tool' | 'model'
type Usage = Record<Field, number> & { incomplete: boolean }
interface Amount { tokens: number; priced_tokens: number; usd: number | null }
interface Row extends Amount { project: string; tool: string; model: string; usage: Usage | null }
interface Report {
  days: number
  source: 'import' | 'sessions'
  rows: Row[]
  scan: null | { files: number; skipped: number; invalid: number; limited: boolean }
}
interface Summary extends Amount { rows: number; first: string; last: string; replaced: number }

const days = ref(30)
const sessions = ref(false)
const ledger = shallowRef<Report>()
const local = shallowRef<Report>()
const preview = shallowRef<{ body: string; summary: Summary }>()
const picker = ref<HTMLInputElement>()
const rates = ref<Record<string, Rate>>({})
const groupBy = ref<Metric>('project')
const project = ref('')
const show = ref(15)
const sortUsd = ref(false)
const active = computed(() => sessions.value ? local.value : ledger.value)
const scan = computed(() => active.value?.scan)
const ranges = computed(() => [
  [7, t('近 7 天', 'Last 7 days')], [30, t('近 30 天', 'Last 30 days')], [0, t('全部', 'All time')],
] as const)
const metrics = computed(() => ({
  project: t('项目', 'Project'), tool: t('工具', 'Tool'), model: t('模型', 'Model'),
}))
const labels = computed(() => ({
  input: t('普通输入', 'Input'), cached: t('缓存读取', 'Cache read'),
  writes: t('缓存写入', 'Cache write'), output: t('输出', 'Output'),
}))
const sample = '{"rows":[{"date":"2026-01-01","project":"demo","tool":"codex","model":"gpt-5","tokens":1500,"usd":0.012}]}'
const fmt = (n: number) => n.toLocaleString(t('zh-CN', 'en-US'), { maximumSignificantDigits: 15 })
const money = (n: number | null) => n === null ? t('未定价', 'Unpriced')
  : 'USD ' + n.toLocaleString(t('zh-CN', 'en-US'), { maximumSignificantDigits: 6 })
const share = (n: number, total: number) => total && n !== total
  ? (Math.floor(n * 1000 / total) / 10).toFixed(1) + '%' : total ? '100%' : '—'
const priceKey = (r: Row) => r.tool + '/' + r.model
const rowKey = (r: Row) => r.project + '/' + priceKey(r)
const display = (value: string) => value === 'unknown' ? t('未识别', 'Unknown') : value
const emptyRate = (): Rate => ({ input: '', cached: '', writes: '', output: '' })
const rateLabels = computed(() => {
  const map = new Map<string, Set<Field>>()
  for (const row of local.value?.rows ?? []) {
    if (!row.usage || row.usage.incomplete || row.model === 'unknown') continue
    const key = priceKey(row)
    const set = map.get(key) ?? new Set<Field>()
    for (const field of fields) if (row.usage[field]) set.add(field)
    map.set(key, set)
  }
  return [...map].map(([key, set]) => ({ key, used: fields.filter(field => set.has(field)) }))
})
const rateSelection = ref('')
const usedRates = computed(() => rateLabels.value.find(item => item.key === rateSelection.value))
function priced(row: Row): Row {
  const usage = row.usage
  const price = rates.value[priceKey(row)]
  if (!usage || usage.incomplete || row.model === 'unknown' || !price) return row
  let usd = 0
  for (const key of fields) {
    if (!usage[key]) continue
    const n = price[key]
    if (typeof n !== 'number' || !Number.isFinite(n) || n < 0 || n > 1e9) return row
    usd += n * usage[key] / 1e6
  }
  return { ...row, priced_tokens: row.tokens, usd }
}
function total(rows: Row[]): Amount {
  const tally: Amount = { tokens: 0, priced_tokens: 0, usd: null }
  for (const row of rows) {
    tally.tokens += row.tokens
    tally.priced_tokens += row.priced_tokens
    if (row.usd !== null) tally.usd = (tally.usd ?? 0) + row.usd
  }
  return tally
}
const projects = computed(() => [...new Set(active.value?.rows.map(row => row.project))].sort())
const rows = computed(() => (active.value?.rows ?? []).filter(row => !project.value || row.project === project.value)
  .map(priced))
const totals = computed(() => total(rows.value))
const groups = computed(() => {
  const map = new Map<string, Row[]>()
  for (const row of rows.value) {
    const key = row[groupBy.value]
    if (!map.has(key)) map.set(key, [])
    map.get(key)!.push(row)
  }
  return [...map].map(([name, items]) => ({ name, items, ...total(items) }))
    .sort((a, b) => (sortUsd.value ? (b.usd ?? -1) - (a.usd ?? -1) : 0) || b.tokens - a.tokens)
})
watch([groupBy, project, active, sortUsd], () => { show.value = 15 })
watch([sessions, days, active], () => { project.value = '' })

async function read() {
  ledger.value = await invoke<Report>('project_costs_report', { days: days.value })
}
function refresh() {
  void run('project-report', read)
}
let deferred = false
onMounted(() => {
  deferred = !!pending.value
  if (!deferred) refresh()
})
watch(pending, value => {
  if (!value && deferred) { deferred = false; refresh() }
})
function period(range: number) {
  if (days.value === range) return
  days.value = range
  ledger.value = undefined
  local.value = undefined
  if (!sessions.value) refresh()
}
function source(useSessions: boolean) {
  sessions.value = useSessions
  if (!useSessions && !ledger.value) refresh()
}
async function analyze() {
  if (!await ask({
    title: t('仅在本机分析这段用量？', 'Analyze usage on this Mac?'),
    description: t('收工将读取默认目录中的 Codex 和 Claude Code 主会话文件，提取日期、项目目录名、模型与用量，最多 128 个文件、256 MiB。对话正文不会显示、上传或保存。分析结果只在本页保留。',
      'Read up to 128 primary Codex and Claude Code session files (256 MiB) in the default folders. Extract dates, directory labels, models and usage. No chat content is displayed, uploaded or saved. Results stay on this page.'),
    confirm: t('读取本机用量', 'Read local usage'),
  })) return
  await run('project-sessions', async () => {
    local.value = undefined
    local.value = await invoke<Report>('project_session_costs', { days: days.value, confirm: true })
    for (const { key } of rateLabels.value) rates.value[key] ??= emptyRate()
    rateSelection.value = rateLabels.value[0]?.key ?? ''
  })
}
function inspect(event: Event) {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!file) return
  preview.value = undefined
  void run('project-preview', async () => {
    if (file.size < 1 || file.size > 4_000_000) throw t('请选择 4 MB 以内的非空 JSON。', 'Choose a nonempty JSON file up to 4 MB.')
    const body = await file.text()
    const summary = await invoke<Summary>('import_project_costs', { body, confirm: false })
    preview.value = { body, summary }
  })
}
async function save() {
  const draft = preview.value
  if (!draft) return
  const s = draft.summary
  if (!await ask({
    title: t('保存项目账本？', 'Save to project ledger?'),
    description: s.first + ' – ' + s.last + ' · ' + fmt(s.tokens) + ' Tokens\n' +
      t('写入 ' + s.rows + ' 条。预览发现 ' + s.replaced + ' 条同日、同项目、同工具、同模型记录。匹配记录将永久替换。',
        'Write ' + s.rows + ' rows. Preview found ' + s.replaced + ' matches. Rows matching date, project, tool and model will be permanently replaced.'),
    confirm: t('保存账本', 'Save ledger'), caution: !!s.replaced,
  }) || preview.value !== draft) return
  await run('project-import', async () => {
    const saved = await invoke<Summary>('import_project_costs', { body: draft.body, confirm: true })
    preview.value = undefined
    days.value = 0
    local.value = undefined
    ledger.value = undefined
    announce(t('已保存 ' + saved.rows + ' 条，替换 ' + saved.replaced + ' 条',
      'Saved ' + saved.rows + ' rows, replacing ' + saved.replaced))
    await read()
  })
}
async function clear() {
  if (!await ask({
    title: t('清除全部项目账本？', 'Clear the whole project ledger?'),
    description: t('永久清除所有已导入的项目记录，含当前筛选未显示的记录。原文件、工具日报和收工请求保持不变。',
      'Permanently remove all imported project rows, including hidden rows. Source files, daily reports and app requests stay unchanged.'),
    confirm: t('清除账本', 'Clear ledger'), caution: true,
  })) return
  await run('project-clear', async () => {
    await invoke('clear_project_costs')
    ledger.value = undefined
    await read()
    announce(t('项目账本已清除', 'Project ledger cleared'))
  })
}
</script>

<template>
  <section class="project-cost">
    <div class="bar">
      <div class="segments">
        <button :aria-pressed="!sessions" :disabled="!!pending" @click="source(false)">{{ t('项目账本', 'Ledger') }}</button>
        <button :aria-pressed="sessions" :disabled="!!pending || !!preview" @click="source(true)">{{ t('本机会话', 'Sessions') }}</button>
      </div>
      <div class="segments">
        <button v-for="[count, label] in ranges" :key="count" :aria-pressed="days === count" :disabled="!!pending"
          @click="period(count)">{{ label }}</button>
      </div>
    </div>
    <div v-if="sessions" class="panel source">
      <div class="bar">
        <strong class="inline"><ShieldCheck :size="17"/>Codex · Claude Code</strong>
        <button class="primary" :disabled="!!pending" @click="analyze">
          <RotateCw v-if="scan"/>{{ pending === 'project-sessions' ? t('读取中…','Reading…') : scan ? t('重新分析…', 'Analyze again…') : t('分析本机用量…', 'Analyze local usage…') }}
        </button>
      </div>
      <p>{{ t('按会话工作目录归集，短码区分同名目录。每次读取都需要确认，结果和单价在离开本页后清除。', 'Grouped by working directory. Short IDs distinguish matching names. Every read needs confirmation. Results and prices expire when leaving this page.') }}</p>
      <template v-if="scan">
        <p :class="{warning: scan.limited || scan.skipped || scan.invalid}" aria-live="polite">
          {{ t('读取 ' + scan.files + ' 个文件 · 跳过 ' + scan.skipped + ' 项 · ' + scan.invalid + ' 条记录无法识别',
              'Read ' + scan.files + ' files · Skipped ' + scan.skipped + ' items · ' + scan.invalid + ' unreadable rows') }}
          {{ scan.limited ? t(' · 达到上限，仅显示部分用量', ' · Limit reached. Partial usage only.') : '' }}
        </p>
        <p v-if="!rows.length">{{ t('没有可归属的用量。请调整日期后重新读取，或导入带项目字段的汇总。', 'No attributable usage. Try another period and analyze again, or import project aggregates.') }}</p>
      </template>
      <details v-if="usedRates">
        <summary>{{ t('填写模型单价，估算会话成本', 'Estimate usage with your model rates') }}</summary>
        <p>{{ t('按工具和模型设置每百万 Token 的美元单价。使用到的类别都需填写。缓存拆分缺失或模型未识别时保留为未定价。',
          'Enter USD per million tokens for each used category by tool and model. Incomplete cache splits and unknown models stay unpriced.') }}</p>
        <select v-model="rateSelection" :aria-label="t('计价模型','Pricing model')">
          <option v-for="item in rateLabels" :key="item.key" :value="item.key">{{ item.key }}</option>
        </select>
        <div class="rate-fields">
          <label v-for="key in usedRates.used" :key="key">{{ labels[key] }}
            <input v-model.number="rates[rateSelection][key]" type="number" min="0" max="1000000000" step="any" placeholder="USD"/>
          </label>
        </div>
      </details>
    </div>
    <div v-else class="panel source">
      <div class="bar">
        <strong>{{ t('导入每日项目汇总', 'Import daily project totals') }}</strong>
        <div class="inline">
          <input ref="picker" type="file" hidden accept=".json,application/json" @change="inspect"/>
          <button class="primary" :disabled="!!pending || !!preview" @click="picker?.click()"><FileUp/>{{ t('选择 JSON 并预览', 'Preview JSON') }}</button>
          <button class="icon" :disabled="!!pending" :aria-label="t('刷新项目账本','Refresh ledger')" @click="refresh"><RotateCw/></button>
        </div>
      </div>
      <p>{{ t('使用项目别名。仅选择汇总文件，最多 4 MB、4,096 行。请勿导入会话、路径或密钥。',
        'Use project aliases. Choose aggregates only, up to 4 MB and 4,096 rows. Exclude chats, paths and secrets.') }}</p>
      <details>
        <summary>{{ t('示例和计费规则', 'Example and pricing rules') }}</summary>
        <code>{{ sample }}</code>
        <p>{{ t('每个日期、项目、工具、模型组合一条。再次导入相同组合时替换原值。费用用美元正数，缺失请省略。工具 ID 使用小写字母、数字和短横线。',
          'One row per date, project, tool and model. Matching rows are replaced on reimport. Use positive USD amounts or omit for unknown prices. Use lowercase letters, numbers and hyphens for tool IDs.') }}</p>
      </details>
      <div v-if="preview" class="preview" aria-live="polite">
        <strong>{{ preview.summary.first }} – {{ preview.summary.last }} · {{ fmt(preview.summary.tokens) }} Tokens</strong>
        <p :class="{warning: preview.summary.replaced || preview.summary.tokens !== preview.summary.priced_tokens}">
          {{ money(preview.summary.usd) }} · {{ t('定价覆盖', 'Priced') }} {{ share(preview.summary.priced_tokens, preview.summary.tokens) }}
          · {{ t('写入 ' + preview.summary.rows + ' 条，替换 ' + preview.summary.replaced + ' 条',
            'Save ' + preview.summary.rows + ' rows, replacing ' + preview.summary.replaced) }}
        </p>
        <div class="inline">
          <button :disabled="!!pending" @click="preview = undefined">{{ t('取消', 'Cancel') }}</button>
          <button :disabled="!!pending" class="primary" @click="save">{{ t('保存到账本…', 'Save to ledger…') }}</button>
        </div>
      </div>
      <p v-if="ledger && !ledger.rows.length && !preview">{{ t('这段时间暂无记录。可切到「本机会话」直接分析。', 'No rows in this period. Open Sessions to analyze local usage.') }}</p>
    </div>

    <template v-if="active?.rows.length">
      <div class="bar filters">
        <div class="segments">
          <button v-for="(label,key) in metrics" :key="key" :aria-pressed="groupBy === key" @click="groupBy = key">{{ label }}</button>
        </div>
        <select v-model="project" :aria-label="t('筛选项目','Filter project')">
          <option value="">{{ t('所有项目', 'All projects') }} · {{ projects.length }}</option>
          <option v-for="name in projects" :key="name" :value="name">{{ display(name) }}</option>
        </select>
      </div>
      <div class="panel numbers">
        <div><small>Tokens</small><strong>{{ fmt(totals.tokens) }}</strong></div>
        <div><small>{{ sessions ? t('会话估算', 'Estimated') : t('已导入金额', 'Reported') }}</small><strong>{{ money(totals.usd) }}</strong></div>
        <div><small>{{ t('定价覆盖', 'Priced tokens') }}</small><strong :class="{warning: totals.priced_tokens < totals.tokens}">{{ share(totals.priced_tokens, totals.tokens) }}</strong></div>
      </div>
      <p v-if="totals.priced_tokens < totals.tokens" class="warning">
        {{ fmt(totals.tokens - totals.priced_tokens) }} {{ t('个 Token 未计入金额。', 'tokens excluded from cost.') }}
      </p>
      <div class="section-title">
        <h2>{{ metrics[groupBy] }} · {{ groups.length }}</h2>
        <div class="segments">
          <button :aria-pressed="!sortUsd" @click="sortUsd = false">{{ t('按用量', 'Tokens') }}</button>
          <button :aria-pressed="sortUsd" @click="sortUsd = true">{{ t('按费用', 'Cost') }}</button>
        </div>
      </div>
      <div class="panel">
        <details v-for="group in groups.slice(0, show)" :key="groupBy + '/' + group.name" class="breakdown">
          <summary>
            <span class="name">{{ display(group.name) }}</span>
            <span>{{ fmt(group.tokens) }} <small>· {{ share(group.tokens, totals.tokens) }}</small></span>
            <span :class="{warning: group.priced_tokens < group.tokens}">{{ money(group.usd) }}
              <small v-if="group.priced_tokens && group.priced_tokens < group.tokens">{{ t('部分', 'Partial') }}</small>
            </span>
            <i><b :style="{width: (group.tokens / totals.tokens * 100) + '%'}"/></i>
          </summary>
          <div v-for="row in group.items.slice(0, 25)" :key="rowKey(row)" class="part">
            <strong>{{ [row.project, row.tool, row.model].map(display).join(' / ') }}</strong>
            <p>{{ fmt(row.tokens) }} Tokens · {{ money(row.usd) }} · {{ t('定价覆盖', 'Priced') }} {{ share(row.priced_tokens, row.tokens) }}</p>
            <small v-if="row.usage">
              {{ row.usage.incomplete ? t('输入分类不完整，保留用量', 'Usage retained with incomplete input categories')
                : fields.map(key => labels[key] + ' ' + fmt(row.usage![key])).join(' · ') }}
            </small>
          </div>
          <p v-if="group.items.length > 25">{{ t('仅展开前 25 条，可按项目筛选。', 'Showing the first 25 rows. Filter by project to narrow the list.') }}</p>
        </details>
        <button v-if="show < groups.length" class="link more" @click="show += 15">{{ t('显示更多','Show more') }}</button>
      </div>
    </template>
    <p class="note">{{ t('项目账本、本机会话和工具日报分开统计。按本地日历日筛选，实际费用以账单为准。',
      'Ledger, sessions and daily reports are separate. Dates use local calendar days. Check your bill for actual charges.') }}</p>
    <div class="bar footer">
      <button class="link" :disabled="!!pending" @click="$emit('navigate', 9)">{{ t('模型成本和工具日报','Model costs and daily reports') }}<ArrowRight/></button>
      <button v-if="!sessions && ledger && (ledger.rows.length || days !== 0)" :disabled="!!pending || !!preview" @click="clear">{{ t('清除全部项目账本…', 'Clear entire ledger…') }}</button>
    </div>
  </section>
</template>

<style scoped>
.project-cost { overflow-wrap: anywhere; container-type: inline-size }
.bar { display: flex; justify-content: space-between; align-items: center; gap: 10px; flex-wrap: wrap }
.source { margin: 14px 0; padding: 14px 16px }
.source details, .preview, .part { padding-top: 10px; margin-top: 10px; border-top: 1px solid var(--rule) }
.source summary { color: var(--link) }
code { display: block; font-size: 12px; margin-top: 9px; user-select: text }
p { margin-top: 6px; font-size: 12px }
select { max-width: 100% }
.source select, .preview .inline { margin-top: 10px }
.rate-fields, .numbers { display: grid; gap: 12px; grid-template-columns: repeat(auto-fit,minmax(105px,1fr)); margin-top: 12px }
label { color: var(--dim); font-size: 12px }
input { display: block; min-width: 0; width: 100%; margin-top: 4px }
input[hidden] { display: none }
.filters { margin-top: 22px }
.numbers { padding: 14px 16px; background: var(--muted) }
.numbers strong { display: block; font-size: 17px; margin-top: 4px }
.breakdown { padding: 12px 15px }
.breakdown + .breakdown { border-top: 1px solid var(--rule) }
.breakdown summary { display: grid; grid-template-columns: minmax(0,1fr) minmax(85px,auto) minmax(75px,auto); gap: 7px 14px; text-align: right }
.breakdown summary::-webkit-details-marker { display: none }
.name { text-align: left; color: var(--link); font-weight: 550 }
.name::before { content: '›'; display: inline-block; margin-right: 7px }
.breakdown[open] .name::before { transform: rotate(90deg) }
i, b { display: block; height: 4px; border-radius: 3px }
i { grid-column: 1/-1; background: var(--muted) }
b { background: var(--blue) }
.part { padding-left: 10px; font-size: 12px; user-select: text }
.more { width: 100%; margin-bottom: 8px }
.note { margin-top: 17px }
.footer { margin-top: 10px }
@container (max-width: 540px) {
  .breakdown summary { grid-template-columns: 1fr 1fr }
  .name { grid-column: 1/-1 }
  .breakdown summary span:nth-child(2) { text-align: left }
  .numbers strong { font-size: 15px }
}
</style>
