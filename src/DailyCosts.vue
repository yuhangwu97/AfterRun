<script setup lang="ts">
import { computed, onMounted, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { FileUp, RotateCw } from 'lucide-vue-next'
import { announce, ask, pending, run } from './store'
import { t } from './display'

interface Tool { id: string; label: string; roots: string[] }
interface Day { source: string; day: string; tokens: number; usd: number | null }
interface Summary {
  rows: number; first: string; last: string; replaced: number
  tokens: number; usd: number; missing: number
}
const tools = shallowRef<Tool[]>([])
const records = shallowRef<Day[]>()
const selection = ref('')
const custom = ref('')
const source = computed(() => selection.value === ':custom' ? custom.value : selection.value)
const valid = computed(() => /^[a-z][a-z0-9-]{0,39}$/.test(source.value)
  && source.value !== 'all' && !source.value.startsWith('sk-'))
const preview = shallowRef<{ source: string; body: string; summary: Summary }>()
const file = ref<HTMLInputElement>()
const filter = ref('')
const sources = computed(() => [...new Set(records.value?.map(r => r.source))].sort())
const rows = computed(() => (records.value ?? []).filter(r => !filter.value || r.source === filter.value))
const limit = ref(30)
const total = computed(() => rows.value.reduce((sum, row) => ({
  tokens: sum.tokens + BigInt(row.tokens),
  usd: sum.usd + (row.usd ?? 0),
  missing: sum.missing + Number(row.usd === null),
}), { tokens: 0n, usd: 0, missing: 0 }))
const label = (id: string) => tools.value.find(item => item.id === id)?.label ?? id
const dollars = (n: number) => 'USD ' + n.toLocaleString(t('zh-CN', 'en-US'), { maximumSignificantDigits: 9 })
function amount(usd: number, missing: number, count: number) {
  if (missing === count) return t('未定价', 'Unpriced')
  return (missing ? t('部分估算 · ', 'Partial · ') : '') + dollars(usd)
}
watch([selection, custom], () => { preview.value = undefined })
watch(filter, () => { limit.value = 30 })

async function read() {
  records.value = await invoke<Day[]>('daily_costs_report')
  if (!sources.value.includes(filter.value)) filter.value = ''
  limit.value = 30
}
function refresh() {
  void run('daily-report', async () => {
    tools.value = await invoke<Tool[]>('harness_catalog')
    await read()
  })
}
onMounted(refresh)
function inspect(event: Event) {
  const picker = event.target as HTMLInputElement
  const chosen = picker.files?.[0]
  picker.value = ''
  if (!chosen || !valid.value) return
  preview.value = undefined
  const id = source.value
  void run('daily-preview', async () => {
    if (chosen.size < 1 || chosen.size > 4_000_000) {
      throw t('请选择非空的 JSON 日报，最大 4 MB。', 'Choose a nonempty JSON report up to 4 MB.')
    }
    const body = await chosen.text()
    const summary = await invoke<Summary>('import_daily_costs', { source: id, body, confirm: false })
    if (source.value === id) preview.value = { source: id, body, summary }
  })
}
async function save() {
  const draft = preview.value
  if (!draft || source.value !== draft.source) return
  const s = draft.summary
  const confirmed = await ask({
    title: t('保存这份工具日报？', 'Save this daily report?'),
    description: draft.source + ' · ' + s.first + ' – ' + s.last + '\n' +
      t('写入 ' + s.rows + ' 条，预览时已有 ' + s.replaced + ' 条。同一工具同一天的记录将被替换，无法撤销。',
        'Save ' + s.rows + ' rows. ' + s.replaced + ' existed at preview. Matching tool and date pairs will be replaced permanently.'),
    confirm: t('确认保存', 'Save report'), caution: s.replaced > 0,
  })
  if (!confirmed || preview.value !== draft || source.value !== draft.source) return
  await run('daily-import', async () => {
    const saved = await invoke<Summary>('import_daily_costs', { source: draft.source, body: draft.body, confirm: true })
    preview.value = undefined
    filter.value = draft.source
    await read()
    announce(t('已保存 ' + saved.rows + ' 条日报，替换 ' + saved.replaced + ' 条',
      'Saved ' + saved.rows + ' rows, including ' + saved.replaced + ' replacements'))
  })
}
async function clearReports() {
  if (!await ask({
    title: t('清除所有工具日报？', 'Clear all harness reports?'),
    description: t('永久清除全部工具的已导入日报，包括当前筛选未显示的记录。收工请求、自设单价和原始文件保持不变。',
      'Permanently remove every imported row, including hidden tools. AfterRun requests, rates and source files stay unchanged.'),
    confirm: t('清除全部日报', 'Clear all reports'), caution: true,
  })) return
  await run('daily-clear', async () => {
    await invoke('clear_daily_costs')
    records.value = []
    filter.value = ''
    announce(t('已清除全部工具日报', 'All harness reports cleared'))
  })
}
</script>

<template>
  <section>
    <div class="section-title">
      <h2>{{ t('导入单个工具的日报', 'Import one tool’s daily report') }}</h2>
      <small>{{ t('本机预览 · JSON ≤ 4 MB', 'Local preview · JSON ≤ 4 MB') }}</small>
    </div>
    <div class="panel import">
      <p>{{ t('手动选择通用或 ccusage 日报。仅保存工具 ID、日期、Token 数和美元估算。收工不会自动采集会话。',
        'Select a generic or ccusage daily export. Only tool ID, date, tokens and USD estimates are stored. No automatic chat collection.') }}</p>
      <div class="inline controls">
        <select v-model="selection" class="grow" :disabled="!!pending" :aria-label="t('日报来源','Report source')">
          <option disabled value="">{{ t('选择来源工具', 'Choose a tool') }}</option>
          <option v-for="tool in tools" :key="tool.id" :value="tool.id">{{ tool.label }} · {{ tool.id }}</option>
          <option value=":custom">{{ t('自定义工具 ID', 'Custom tool ID') }}</option>
        </select>
        <input v-if="selection === ':custom'" v-model.trim="custom" class="grow" :disabled="!!pending"
          maxlength="40" autocomplete="off" spellcheck="false" placeholder="my-agent" :aria-label="t('自定义工具 ID', 'Custom tool ID')"/>
        <input ref="file" type="file" hidden accept=".json,application/json" @change="inspect"/>
        <button :disabled="!!pending || !valid" @click="file?.click()"><FileUp/>{{ t('选择 JSON 并预览', 'Choose JSON to preview') }}</button>
      </div>
      <p v-if="selection === ':custom'" :class="{warning: !valid}">{{ t('以小写字母开头，仅限小写字母、数字和短横线，最多 40 位。不能使用 all 或 sk- 前缀。请勿输入密钥。',
        'Use 1–40 lowercase letters, digits or hyphens, starting with a letter. Avoid all, the sk- prefix and secrets.') }}</p>
      <details>
        <summary>{{ t('查看通用格式示例', 'Show generic format') }}</summary>
        <code>{"daily":[{"date":"2025-05-01","totalTokens":1200,"totalCost":0.01}]}</code>
        <p>{{ t('每天一条，金额可省略。请勿选择原始会话文件。','One row per date. Cost is optional. Do not select raw chat files.') }}</p>
      </details>
      <div v-if="preview" class="preview" aria-live="polite">
        <strong>{{ preview.source }} · {{ preview.summary.first }} – {{ preview.summary.last }}</strong>
        <p>{{ preview.summary.tokens.toLocaleString() }} Tokens · {{ amount(preview.summary.usd, preview.summary.missing, preview.summary.rows) }}</p>
        <p :class="{warning: preview.summary.replaced || preview.summary.missing}">
          {{ preview.summary.rows }} {{ t('条记录', 'rows') }} · {{ preview.summary.replaced }} {{ t('条将替换', 'to replace') }} ·
          {{ preview.summary.missing }} {{ t('条未定价', 'unpriced') }}
        </p>
        <div class="actions">
          <button :disabled="!!pending" @click="preview = undefined">{{ t('取消', 'Cancel') }}</button>
          <button :disabled="!!pending" class="primary" @click="save">{{ t('保存日报…', 'Save report…') }}</button>
        </div>
      </div>
    </div>
    <div class="section-title">
      <h2 class="grow">{{ t('已导入日报', 'Imported reports') }}</h2>
      <select v-if="sources.length" v-model="filter" :aria-label="t('筛选来源', 'Filter by tool')">
        <option value="">{{ t('全部工具', 'All tools') }}</option>
        <option v-for="id in sources" :key="id" :value="id">{{ label(id) }}</option>
      </select>
      <button :disabled="!!pending || !!preview" @click="refresh"><RotateCw/>{{ t('刷新','Refresh') }}</button>
    </div>
    <div v-if="rows.length" class="panel">
      <div class="row totals">
        <div class="item-text">
          <strong>{{ total.tokens.toLocaleString() }} Tokens</strong>
          <small>{{ rows.length }} {{ t('条记录', 'rows') }} · {{ total.missing }} {{ t('条未定价', 'unpriced') }}</small>
        </div>
        <strong :class="{warning: total.missing}">{{ amount(total.usd, total.missing, rows.length) }}</strong>
      </div>
      <table>
        <thead><tr>
          <th>{{ t('日期', 'Date') }}</th><th>{{ t('工具', 'Tool') }}</th><th>Tokens</th><th>{{ t('美元估算', 'USD estimate') }}</th>
        </tr></thead>
        <tbody>
          <tr v-for="row in rows.slice(0, limit)" :key="row.source + row.day">
            <td>{{ row.day }}</td><td :title="row.source">{{ label(row.source) }}</td><td>{{ row.tokens.toLocaleString() }}</td>
            <td :class="{warning: row.usd === null}">{{ row.usd === null ? t('未定价', 'Unpriced') : dollars(row.usd) }}</td>
          </tr>
        </tbody>
      </table>
      <button v-if="rows.length > limit" class="link more" @click="limit += 30">{{ t('显示更多','Show more') }} · {{ limit }} / {{ rows.length }}</button>
    </div>
    <p v-else-if="records">{{ t('暂无工具日报。请先选择来源并预览文件。', 'No reports yet. Choose a tool and preview a file.') }}</p>
    <div v-if="records?.length" class="section-title">
      <small>{{ t('未定价的记录不计入金额，实际费用以账单为准。', 'Unpriced rows are excluded. Check actual bills for charges.') }}</small>
      <button :disabled="!!pending || !!preview" @click="clearReports">{{ t('清除全部工具日报…', 'Clear all reports…') }}</button>
    </div>
  </section>
</template>

<style scoped>
.import { padding: 15px 16px }
.controls { margin: 12px 0 }
select { max-width: 55% }
p, details { font-size: 12px }
details { margin-top: 8px; color: var(--dim) }
code { display:block; overflow-wrap:anywhere; user-select:text; margin: 6px 0 }
.preview { margin-top: 13px; padding-top: 13px; border-top: 1px solid var(--rule); overflow-wrap:anywhere }
.preview p { margin-top: 4px }
.totals { background: var(--muted); overflow-wrap: anywhere }
table { width: 100%; border-collapse: collapse; font-size: 12px }
th, td { padding: 9px 12px; text-align: left; border-top: 1px solid var(--rule); overflow-wrap:anywhere }
th { font-weight:500; color: var(--dim) }
td:first-child { white-space: nowrap }
th:nth-child(n+3), td:nth-child(n+3) { text-align: right }
.more { width: 100% }
</style>
