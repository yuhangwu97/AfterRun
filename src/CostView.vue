<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { ArrowRight, ChartNoAxesCombined, LoaderCircle, RotateCw, ShieldCheck } from 'lucide-vue-next'
import { announce, ask, pending, run } from './store'
import { stamp, t } from './display'

import DailyCosts from './DailyCosts.vue'
const props = defineProps<{ startWithImports?: boolean }>()
const tab = ref<'app'|'agents'>(props.startWithImports ? 'agents' : 'app')
defineEmits<{ advice: [] }>()
type Rate = 'input' | 'cached' | 'output'
type Price = { provider: string; model: string; currency: string } & Record<Rate, number>
interface Row {
  provider: string
  model: string
  last_at: number
  requests: number
  missing_usage: number
  unknown_cache_requests: number
  input: number
  cached: number
  unclassified: number
  output: number
  price: Price | null
  estimated_requests: number
  estimate: number | null
}
interface Report {
  days: number
  total_requests: number
  requests: number
  missing_usage: number
  estimated_requests: number
  estimates: Record<string, number>
  rows: Row[]
}
const ranges = computed(() => [
  { days: 7, text: t('近 7 天', 'Last 7 days') },
  { days: 30, text: t('近 30 天', 'Last 30 days') },
  { days: 0, text: t('全部', 'All time') },
])
const labels = computed(() => ({
  input: t('普通输入', 'Uncached input'),
  cached: t('缓存命中', 'Cache hits'),
  unclassified: t('未区分输入', 'Unsplit input'),
  output: t('输出', 'Output'),
}))
const services = computed<Record<string,string>>(() => ({
  local: t('本机端口', 'Loopback'), openai: 'OpenAI', deepseek: 'DeepSeek',
  custom: t('其他兼容服务', 'Custom service'),
}))
const rates = ['input', 'cached', 'output'] as const
const tokenTypes = ['input', 'cached', 'unclassified', 'output'] as const
const report = ref<Report>()
const days = ref(30)
const editor = ref<Row>()
const currency = ref('')
const draft = ref<Record<Rate, number | ''>>({ input: '', cached: '', output: '' })
const ready = computed(() => /^[A-Z]{3}$/.test(currency.value.toUpperCase()) && rates.every(field => {
  const n = draft.value[field]
  return typeof n === 'number' && Number.isFinite(n) && n >= 0 && n <= 1e9
}))
const estimates = computed(() => Object.entries(report.value?.estimates ?? {}))
const amounts = (n: number) => n.toLocaleString(t('zh-CN', 'en-US'), { maximumSignificantDigits: 8 })
const tokens = (r: Row) => r.input + r.cached + r.unclassified + r.output
const total = computed(() => report.value?.rows.reduce((sum, row) => sum + tokens(row), 0) ?? 0)
const partial = computed(() => report.value?.estimated_requests !== report.value?.requests)
async function read() {
  report.value = undefined
  report.value = await invoke<Report>('cost_report', { days: days.value })
}
function refresh(period: number) {
  if (editor.value) return
  void run('cost-report', async () => {
    days.value = period
    await read()
  })
}
// Navigation is also possible during the initial state refresh.
let deferred = false
onMounted(() => {
  if (tab.value === 'agents') return
  deferred = !!pending.value
  if (!deferred) refresh(days.value)
})
watch(tab, value => {
  if (value === 'app' && !report.value && !pending.value) refresh(days.value)
})
watch(pending, value => {
  if (deferred && !value) {
    deferred = false
    refresh(days.value)
  }
})
function edit(row: Row) {
  editor.value = row
  currency.value = row.price?.currency ?? ''
  for (const field of rates) draft.value[field] = row.price?.[field] ?? ''
}
function save() {
  const row = editor.value
  if (!row || !ready.value) return
  const price: Price = {
    provider: row.provider, model: row.model, currency: currency.value.toUpperCase(),
    input: Number(draft.value.input), cached: Number(draft.value.cached), output: Number(draft.value.output),
  }
  void run('set-price', async () => {
    await invoke('set_price', { price })
    editor.value = undefined
    await read()
    announce(t('已按新单价重新估算', 'Estimates updated with the new rates'))
  })
}
async function clearCosts() {
  if (!await ask({
    title: t('清除收工请求和单价？', 'Clear AfterRun requests and rates?'),
    description: t(
      '这会永久清除收工在本机记录的全部请求用量和自设单价，包含当前时段以外的数据。工具日报、服务商账单和整理记录不受影响。',
      'This permanently removes all local AfterRun usage records and rates, including other periods. Harness reports, provider bills and cleanup history stay unchanged.'
    ),
    confirm: t('清除全部', 'Clear all'), caution: true,
  })) return
  await run('clear-costs', async () => {
    await invoke('clear_costs')
    await read()
    announce(t('本机成本记录和单价已清除', 'Local cost history and rates cleared'))
  })
}
</script>

<template>
  <div class="scroll costs">
    <div class="segments" role="group" :aria-label="t('成本来源','Cost source')">
      <button :aria-pressed="tab==='app'" :disabled="!!pending || !!editor" @click="tab='app'">{{ t('收工请求','AfterRun requests') }}</button>
      <button :aria-pressed="tab==='agents'" :disabled="!!pending || !!editor" @click="tab='agents'">{{ t('工具用量日报','Harness reports') }}</button>
    </div>
    <DailyCosts v-if="tab==='agents'"/>
    <template v-else>
    <div class="section-title">
      <div class="segments">
        <button v-for="period in ranges" :key="period.days" :aria-pressed="days === period.days"
          :disabled="!!pending || !!editor" @click="refresh(period.days)">{{ period.text }}</button>
      </div>
      <button :disabled="!!pending || !!editor" @click="refresh(days)">
        <LoaderCircle v-if="pending === 'cost-report'" class="spin"/><RotateCw v-else/>
        {{ t('刷新', 'Refresh') }}
      </button>
    </div>
    <div class="panel summary" v-if="report?.requests">
      <div class="metrics">
        <div>
          <small>{{ t('请求次数', 'Requests') }}</small>
          <strong>{{ amounts(report.requests) }}</strong>
        </div>
        <div>
          <small>{{ t('已知 Token', 'Reported tokens') }}</small>
          <strong>{{ report.requests > report.missing_usage ? amounts(total) : '—' }}</strong>
        </div>
        <div>
          <small>{{ estimates.length && partial ? t('部分费用估算', 'Partial estimate') : t('估算费用', 'Estimated cost') }}</small>
          <strong v-if="!estimates.length">—</strong>
          <strong v-for="[code, amount] in estimates" :key="code">{{ code }} {{ amounts(amount) }}</strong>
        </div>
      </div>
      <p :class="{warning: partial}">
        {{ t('已估算', 'Estimated') }} {{ report.estimated_requests }} / {{ report.requests }} {{ t('次请求', 'requests') }}
        <span v-if="report.missing_usage"> · {{ report.missing_usage }} {{ t('次缺少有效用量', 'without usable counts') }}</span>
      </p>
      <small>{{ t('按当前单价估算，不同币种单独汇总。实际费用以服务商账单为准。',
        'Current rates apply to the entire period. Currencies stay separate. Check provider bills for actual charges.') }}</small>
    </div>
    <div v-else-if="report" class="empty panel">
      <ChartNoAxesCombined :size="30"/>
      <h2>{{ report.total_requests ? t('此时段没有请求', 'No requests in this period') : t('尚无模型请求', 'No model requests yet') }}</h2>
      <p>{{ t('只有在智能分析或命令行确认发送给模型后才有记录。预览和扫描不计入。', 'Records start when you confirm a model request in AI insights or the CLI. Previews and scans are excluded.') }}</p>
      <button v-if="report.total_requests" @click="refresh(0)">{{ t('查看全部', 'Show all time') }}</button>
      <button v-else @click="$emit('advice')">{{ t('打开智能分析', 'Open AI insights') }}<ArrowRight/></button>
    </div>
    <template v-if="report?.rows.length">
      <div class="section-title">
        <h2>{{ t('服务与模型', 'Services and models') }}</h2>
        <small>{{ t('按最近请求排序', 'Most recent first') }}</small>
      </div>
      <article class="panel model" v-for="row in report.rows" :key="row.provider + '/' + row.model">
        <div class="inline">
          <div class="item-text">
            <h3>{{ row.model === '[private]' ? t('已隐藏模型名', 'Hidden model IDs') : row.model }}</h3>
            <small>{{ services[row.provider] }} · {{ row.requests }} {{ t('次请求', 'requests') }} · {{ stamp(row.last_at) }}</small>
          </div>
          <div class="amount">
            <strong v-if="row.price && row.estimate !== null">{{ row.price.currency }} {{ amounts(row.estimate) }}</strong>
            <strong v-else>{{ row.price || row.model === '[private]' ? t('无法估算', 'Unavailable') : t('未定价', 'No rates') }}</strong>
            <small v-if="row.estimated_requests && row.estimated_requests < row.requests">{{ t('仅计入', 'Includes') }} {{ row.estimated_requests }} / {{ row.requests }}</small>
          </div>
          <button v-if="row.model !== '[private]' && editor !== row" :disabled="!!pending || !!editor" @click="edit(row)">
            {{ row.price ? t('编辑单价', 'Edit rates') : t('设置单价', 'Set rates') }}
          </button>
        </div>
        <template v-if="row.requests > row.missing_usage">
          <div v-if="tokens(row)" class="bar" aria-hidden="true">
            <span v-for="key in tokenTypes" :key="key" :class="key" :style="{ flexGrow: row[key] }"/>
          </div>
          <div class="counts caption">
            <template v-for="key in tokenTypes" :key="key">
              <span v-if="key !== 'unclassified' || row.unclassified">
                <i class="dot" :class="key"/>{{ labels[key] }}
                {{ key !== 'output' && key !== 'unclassified' && row.unknown_cache_requests === row.requests - row.missing_usage ? '—' : amounts(row[key]) }}
              </span>
            </template>
          </div>
        </template>
        <p v-if="row.missing_usage" class="warning">{{ row.missing_usage }} {{ t('次未返回有效用量或请求失败，未计入费用。', 'requests failed or lacked usable counts. Excluded from estimates.') }}</p>
        <p v-if="row.unknown_cache_requests">{{ t('部分输入缺少缓存明细。仅当两种输入同价时，才计入这些请求的费用。',
          'Some inputs lack a cache breakdown. Those requests count toward costs only when both input rates match.') }}</p>
        <p v-if="row.provider === 'custom'">{{ t('不同兼容服务的同名模型合并统计。单价不同时请勿合并估算。',
          'Custom services share one entry per model ID. Use rates only if all such services charge the same.') }}</p>
        <p v-if="row.model === '[private]'">{{ t('为避免保存疑似路径或敏感信息，这些模型合并统计且不估算费用。', 'Potentially sensitive IDs are grouped without pricing.') }}</p>
        <p v-if="row.model.startsWith('#')">{{ t('带命名空间的模型使用固定代号，避免记录可能的路径。请核对最近请求时间后再定价。', 'A stable alias protects path-like model IDs. Check the last request time before setting rates.') }}</p>
        <form v-if="editor === row" @submit.prevent="save" @keydown.esc.prevent="editor = undefined">
          <h3>{{ t('每百万 Token 单价', 'Rates per million tokens') }}</h3>
          <p>{{ t('保存后将重新估算本模型的全部历史。免费请明确填 0。', 'Saving recalculates all past requests for this model. Enter 0 for a free tier.') }}</p>
          <div class="fields">
            <label>{{ t('币种', 'Currency') }}
              <input v-model.trim="currency" :disabled="!!pending" placeholder="USD" maxlength="3" pattern="[A-Za-z]{3}" required autocomplete="off"/>
            </label>
            <label v-for="field in rates" :key="field">{{ labels[field] }}
              <input v-model.number="draft[field]" type="number" :disabled="!!pending" min="0" max="1000000000" step="any" required/>
            </label>
          </div>
          <div class="actions">
            <button type="button" :disabled="!!pending" @click="editor = undefined">{{ t('取消', 'Cancel') }}</button>
            <button class="primary" :disabled="!ready || !!pending">{{ t('保存单价', 'Save rates') }}</button>
          </div>
        </form>
      </article>
    </template>
    <div class="section-title">
      <h2 class="inline"><ShieldCheck class="good" :size="16"/>{{ t('本机记录', 'Local records') }}</h2>
      <button v-if="report?.total_requests" :disabled="!!pending || !!editor" @click="clearCosts">{{ t('清除收工请求与单价…', 'Clear history and rates…') }}</button>
    </div>
    <p>{{ t('仅统计收工桌面端和命令行发起的模型请求，不读取其他工具的会话或账单。本机端口单独统计，网关仍可能转发请求并计费。',
      'Only model requests from AfterRun and its CLI are counted. No other app’s chats or bills are read. Loopback calls are tracked separately and may be forwarded or billed.') }}</p>
    <p>{{ t('在本机保存时间、服务类别、模型 ID、用量和自设单价，直至清除。不保存密钥、自定义域名、问题或回答。',
      'Time, service type, model ID, counts and rates stay on this Mac until cleared. Keys, custom domains, prompts and answers are excluded.') }}</p>
    </template>
  </div>
</template>

<style scoped>
.summary, .model { padding: 15px 18px }
.summary { background: var(--muted) }
.metrics { display: grid; grid-template-columns: 1fr 1.2fr 1.7fr; gap: 12px; margin-bottom: 10px }
.metrics strong { display: block; font-size: 21px; letter-spacing: -.035em; overflow-wrap: anywhere }
.metrics > div:last-child strong { color: var(--link) }
.model + .model { margin-top: 10px }
.amount { max-width: 33%; text-align: right; overflow-wrap: anywhere }
.amount small { display: block }
.bar { display: flex; height: 6px; overflow: hidden; border-radius: 4px; margin-top: 14px }
.input { background: #4684d5 }
.cached { background: #1ca58d }
.output { background: #9b79ce }
.unclassified { background: #a08a69 }
.counts { display: flex; gap: 4px 16px; margin-top: 9px; flex-wrap: wrap }
.dot { margin-right: 5px }
p { font-size: 12px; margin-top: 6px }
form { margin-top: 12px; padding-top: 12px; border-top: 1px solid var(--rule) }
.fields { display: grid; grid-template-columns: repeat(auto-fit,minmax(110px,1fr)); gap: 10px; margin: 12px 0 }
label { display: grid; gap: 4px; font-size: 12px }
input { min-width: 0; width: 100% }
input[pattern] { text-transform: uppercase }
</style>
