<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import {
  ArrowRight, CalendarDays, ChevronLeft, ChevronRight, FolderOpen, RotateCw, ShieldCheck,
} from 'lucide-vue-next'
import { api } from './api'
import { accept, announce, ask, pending, question, rescan, run, scan, snapshot } from './store'
import { bytes, color, delta, stamp, t, toolName } from './display'
import { archiveWindow, checkupDay, importedUsage, localDay, reportDays, storageDay, type DigestReport } from './digest'

const props = defineProps<{ refreshKey?: number }>()
defineEmits<{ navigate: [index: number]; imports: [] }>()
const report = shallowRef<DigestReport>()
const showText = ref(false)
const now = ref(Date.now() / 1000)
const today = computed(() => localDay(now.value))
const chosen = ref('')
const days = computed(() => reportDays(snapshot.value!, report.value, now.value))
const day = computed(() => chosen.value || today.value)
const isToday = computed(() => day.value === today.value)
const position = computed(() => days.value.indexOf(day.value))
const disk = computed(() => storageDay(snapshot.value!.points, now.value, day.value))
const partial = computed(() => scan.value?.warnings.length && localDay(scan.value.at) === day.value)
const created = computed(() => snapshot.value!.tasks.filter(row => localDay(row.created_at) === day.value).length)
const events = computed(() => report.value?.tasks[day.value])
const span = ref<7 | 30>(7)
const gains = computed(() => report.value && archiveWindow(report.value, snapshot.value!.points, now.value, day.value, span.value))
const netLabel = computed(() => (gains.value?.net ?? 0) < 0 ? t('净增加', 'Net added') : t('净减少', 'Net saved'))
const gainPeriod = computed(() => {
  const g = gains.value
  if (!g) return ''
  return g.start + ' – ' + day.value + (g.clipped ? t('（部分日期）', ' (partial window)') : '')
})
const growthNote = computed(() => {
  const g = gains.value
  if (!g?.lastReduction) return t('这段时间没有压缩记录，无法比较后续变化。', 'No compression baseline in this period.')
  if (g.samples < 2) return t(
    `最近压缩后有 ${g.samples} 个完整扫描日，至少需要 2 个才能比较。当天多次扫描只取最后一次。`,
    `Complete scan days since compression · ${g.samples} of 2 needed. Only the last complete scan per day counts.`)
  if (!g.shared) return t('压缩后的首末扫描没有共同分组。', 'No shared groups in the first and last readings after compression.')
  return t(
    `压缩后对比 ${localDay(g.from)} 和 ${localDay(g.to)} 的 ${g.shared} 个共有分组，包含还原和其他写入。`,
    `After compression · ${g.shared} matched groups from ${localDay(g.from)} to ${localDay(g.to)}. Includes expansions and other writes.`)
})
function barTitle(date: string, row: DigestReport['archives'][string] | undefined) {
  return date + ' · ' + (row ? t(`压缩减少 ${bytes(row.reduced)} · 还原增加 ${bytes(row.expanded)} · 查看当天`,
    `Saved ${bytes(row.reduced)} · Added ${bytes(row.expanded)} · View day`) : t('无记录', 'No record'))
}
const barHeight = (value: number, peak: number) => value ? Math.max(2, 17 * value / peak) + 'px' : '0'
const allocation = computed(() => {
  const record = report.value?.archives[day.value]
  if (!record) return ''
  return [
    t('文件占用', 'File allocation'),
    record.reduced ? t('压缩减少 ', 'Compression saved ') + bytes(record.reduced) : '',
    record.expanded ? t('还原增加 ', 'Expansion added ') + bytes(record.expanded) : '',
    t('按最近 90 条归档操作统计', 'From the last 90 archive operations'),
  ].filter(Boolean).join(' · ')
})
const moved = computed(() => snapshot.value!.receipts.filter(r => localDay(r.at) === day.value).reduce((sum, r) => sum + r.moved, 0))
const requests = computed(() => report.value?.requests[day.value])
const tools = computed(() => importedUsage(report.value, day.value))
const checkup = computed(() => checkupDay(report.value, day.value))
const hasCounts = computed(() => !!Object.keys(report.value?.checkups ?? {}).length)
const labels = computed(() => ({
  memory: t('记忆文件', 'Memory files'), instructions: t('长期指令', 'Instructions'),
  skills: t('技能', 'Skills'), servers: t('MCP 配置', 'MCP configs'),
}))
const amount = (value: number) => value.toLocaleString(t('zh-CN', 'en-US'), { maximumSignificantDigits: 8 })
const priced = (known: number, all: number) => t(`已估算 ${known} / ${all}`, `${known} / ${all} priced`)
const caption = computed(() => {
  const record = disk.value
  if (!record) return ''
  if (!record.baseline) return t('首个完整扫描日。下次跨日扫描后可比较变化。', 'First complete reading. Scan on another day to see changes.')
  if (!record.shared) return t('两次扫描没有共同分组。', 'These readings have no shared groups.')
  const comparison = t('对比 ', 'Since ') + stamp(record.baseline)
  if (record.subset) return comparison + t(` · 仅比较 ${record.shared} 个共有分组`, ` · Matched groups only (${record.shared})`)
  return record.driver ? comparison + t(' · 变化最大 ', ' · Largest shift ') + toolName(record.driver.name) + ' ' + delta(record.driver.change) : comparison
})

// Shareable text deliberately omits per-tool labels, custom IDs and paths.
const digest = computed(() => {
  const lines = [day.value + t(' · AI 开发日报', ' · AI development digest')]
  const d = disk.value
  if (d) {
    lines.push(t('工具占用 ', 'Tool storage ') + bytes(d.bytes) + t('，磁盘可用 ', ' · Free disk ') + bytes(d.free))
    if (d.change !== null && d.baseline) lines.push(t(
      `与 ${localDay(d.baseline)} 相比，${d.shared} 个共有分组变化 ${delta(d.change)}`,
      `Change across ${d.shared} matched groups since ${localDay(d.baseline)} · ${delta(d.change)}`))
  } else lines.push(t('当天没有完整扫描。', 'No complete scan for the day.'))
  if (!report.value) return lines.join('\n')
  if (allocation.value) lines.push(allocation.value)
  const g = gains.value
  if (g?.operations) {
    lines.push(gainPeriod.value + ' · ' + t(
      `文件占用 · 压缩减少 ${bytes(g.reduced)} · 还原增加 ${bytes(g.expanded)}`,
      `File allocation · Saved ${bytes(g.reduced)} · Added ${bytes(g.expanded)}`) +
      ' · ' + netLabel.value + ' ' + bytes(Math.abs(g.net)) + t('（最近 90 条操作内）', ' (last 90 operations)'))
    if (g.change !== null) lines.push(t('压缩后占用变化 ', 'Change after compression ') + delta(g.change) + ' · ' + growthNote.value)
  }
  const e = events.value
  lines.push(t(
    `任务临时区新建 ${created.value} 次、结束 ${e?.finished ?? 0} 次（异常 ${e?.failed ?? 0} 次）、重开 ${e?.reopened ?? 0} 次`,
    `Task folders · Created ${created.value} · Finished ${e?.finished ?? 0} · Unsuccessful ${e?.failed ?? 0} · Reopened ${e?.reopened ?? 0}`))
  const r = requests.value
  if (r) {
    const estimates = Object.entries(r.estimates).map(([code, n]) => code + ' ' + amount(n))
    lines.push([t(`收工请求 ${r.count} 次`, `AfterRun requests · ${r.count}`),
      r.measured ? BigInt(r.tokens).toLocaleString() + t(' 个已知 Token', ' reported tokens') : t('未返回用量', 'Usage unavailable'),
      priced(r.priced, r.count), ...estimates].join(' · '))
  } else lines.push(t('没有收工请求记录。', 'No recorded AfterRun requests.'))
  const u = tools.value
  if (u.sources.length) {
    lines.push(t('已导入工具用量 ', 'Imported usage ') + u.tokens.toLocaleString() + ' Tokens · ' +
      priced(u.priced, u.sources.length) + (u.priced ? ' · USD ' + amount(u.usd) : ''))
  } else lines.push(t('尚未导入当天工具用量。', 'No imported usage for this day.'))
  const c = checkup.value
  if (c) {
    lines.push(c.rows.map(row => labels.value[row.key] + ' ' + row.value + (row.partial ? t('（部分）', ' (partial)') : '')).join(' · '))
    const changes = c.rows.filter(row => row.change)
    if (changes.length) lines.push(t('相比 ', 'Since ') + c.previousDay + ' · ' +
      changes.map(row => labels.value[row.key] + ' ' + (row.change! > 0 ? '+' : '') + row.change).join(' · '))
  }
  return lines.join('\n')
})

function select(date: string) {
  chosen.value = date === today.value ? '' : date
}
function tick() { now.value = Date.now() / 1000 }
function load(action: 'read' | 'capture' | 'clear' = 'read', refresh = false) {
  return run('digest-' + action, async () => {
    if (refresh) accept(await api.state())
    report.value = await invoke<DigestReport>('digest_report', { action })
    tick()
    if (action === 'capture') {
      chosen.value = ''
      announce(t('今日体检计数已保存在本机', 'Saved today’s checkup counts on this Mac'))
    }
    if (action === 'clear') announce(t('已清空日报中的体检计数', 'Daily checkup counts cleared'))
  })
}
let timer = 0
let deferred: 'report' | 'snapshot' | undefined
function requestReport(refresh = false) {
  if (refresh || !deferred) deferred = refresh ? 'snapshot' : 'report'
  if (pending.value || question.value) return
  const readState = deferred === 'snapshot'
  deferred = undefined
  void load('read', readState)
}
onMounted(() => {
  timer = window.setInterval(tick, 60_000)
  requestReport()
})
onUnmounted(() => window.clearInterval(timer))
watch([pending, question], () => {
  if (deferred) requestReport()
})
watch(() => props.refreshKey, () => requestReport(true))
watch(() => scan.value?.id, () => {
  // A manual refresh already reads the digest immediately after accepting the scan.
  if (pending.value !== 'digest-read') requestReport()
})
watch(snapshot, tick)
watch(days, values => {
  if (!values.includes(day.value)) chosen.value = ''
})
async function recordCounts() {
  if (!isToday.value || !await ask({
    title: checkup.value ? t('替换今日体检计数？', 'Replace today’s checkup counts?') : t('记录今日体检计数？', 'Save today’s checkup counts?'),
    description: t('在本机检查记忆、指令和技能的文件信息，解析 MCP 配置。不读取记忆正文，不连接服务器。每天只保存一份计数、时间和覆盖状态，再次打开日报时移除 90 天前的记录。',
      'Inspect document metadata and parse MCP settings locally. Memory contents stay closed and servers are never contacted. Only counts, time and coverage are stored. Opening the digest trims history to 90 days.'),
    confirm: t('记录体检', 'Save counts'),
  })) return
  await load('capture')
}
async function clearCounts() {
  if (await ask({
    title: t('清空全部日报体检计数？', 'Clear all daily checkup counts?'),
    description: t('永久删除所有日期的体检计数。助手文件、MCP 配置、扫描和费用记录均会保留。',
      'Permanently remove counts for every date. Assistant files, MCP settings, scans and costs will be kept.'),
    confirm: t('清空计数', 'Clear counts'), caution: true,
  })) await load('clear')
}
</script>

<template>
  <div class="scroll digest">
    <div class="inline toolbar">
      <CalendarDays :size="17"/>
      <button class="icon" :disabled="!!pending || position >= days.length-1" :aria-label="t('上个记录日','Previous recorded day')" @click="select(days[position+1])"><ChevronLeft/></button>
      <select :value="day" :aria-label="t('选择日报日期','Report date')" :disabled="!!pending" @change="select(($event.target as HTMLSelectElement).value)">
        <option v-for="date in days" :key="date" :value="date">{{ date === today ? t('今天 · ', 'Today · ') : '' }}{{ date }}</option>
      </select>
      <button class="icon" :disabled="!!pending || position <= 0" :aria-label="t('下个记录日','Next recorded day')" @click="select(days[position-1])"><ChevronRight/></button>
      <button v-if="!isToday" class="link" :disabled="!!pending" @click="select(today)">{{ t('回到今天', 'Today') }}</button>
      <small v-else>{{ t('近 90 天', 'Last 90 days') }}</small>
      <button class="end" :disabled="!report" :aria-expanded="showText" @click="showText = !showText">{{ showText ? t('收起文字版', 'Hide text') : t('文字版日报', 'Plain text') }}</button>
      <button :disabled="!!pending" @click="load('read', true)"><RotateCw/>{{ t('刷新日报', 'Refresh digest') }}</button>
    </div>

    <div v-if="showText" class="plain">
      <small>{{ t('点选下方文字后按 ⌘C 复制。仅含日期与汇总数据。', 'Click the text and press ⌘C to copy dates and totals only.') }}</small>
      <textarea readonly :aria-label="t('文字版日报', 'Digest text')" :value="digest" @click="($event.currentTarget as HTMLTextAreaElement).select()"/>
    </div>

    <section class="panel storage">
      <template v-if="disk">
        <div class="metrics">
          <div><small>{{ t('工具占用', 'Tool storage') }}</small><strong>{{ bytes(disk.bytes) }}</strong></div>
          <div><small>{{ t('可比分组变化', 'Matched change') }}</small>
            <strong :class="{ good: disk.change !== null && disk.change < 0 }">{{ disk.change === null ? '—' : delta(disk.change) }}</strong>
          </div>
          <div><small>{{ t('磁盘可用', 'Disk available') }}</small><strong>{{ bytes(disk.free) }}</strong></div>
          <div class="when"><small>{{ stamp(disk.at, true) }}</small>
            <button class="link" :disabled="!!pending" @click="$emit('navigate', isToday ? 12 : 1)">{{ isToday ? t('智能归档', 'Archives') : t('增长趋势', 'Trends') }}<ArrowRight/></button>
          </div>
        </div>
        <div v-if="disk.bytes" class="distribution" aria-hidden="true">
          <i v-for="tool in disk.tools" :key="tool.name" :style="{ flexGrow: tool.size / disk.bytes, background: color(tool.name) }"/>
        </div>
        <div class="inline sources caption" v-if="disk.tools.length">
          <span class="truncate" v-for="tool in disk.tools.slice(0,3)" :key="tool.name"><i class="dot" :style="{ background: color(tool.name) }"/>{{ toolName(tool.name) }} {{ bytes(tool.size) }}</span>
          <span class="nowrap" v-if="disk.tools.length > 3">+{{ disk.tools.length-3 }}</span>
        </div>
        <div class="caption">{{ caption }}</div>
      </template>
      <div v-else class="inline">
        <div class="item-text">
          <h2>{{ t('当天暂无完整扫描', 'No complete scan for this day') }}</h2>
          <small>{{ t('每天取最后一次完整扫描，缺失日期留空。', 'Each day uses its last complete reading. Gaps stay empty.') }}</small>
        </div>
        <button v-if="isToday" class="primary" :disabled="!!pending" @click="rescan">{{ t('扫描工具', 'Scan tools') }}</button>
      </div>
      <p v-if="partial" class="warning">{{ t('最新扫描不完整，未计入日报。', 'The latest incomplete scan is excluded.') }}</p>
      <p v-if="allocation" class="allocation">{{ allocation }}</p>
    </section>
    <div class="inline activity">
      <FolderOpen :size="16"/>
      <strong>{{ t('任务临时区', 'Task folders') }}</strong>
      <span>{{ t('新建', 'Created') }} {{ created }} · {{ t('结束', 'Finished') }} {{ report ? events?.finished ?? 0 : '—' }} · {{ t('重开', 'Reopened') }} {{ report ? events?.reopened ?? 0 : '—' }}</span>
      <span v-if="events?.failed" class="warning">{{ t('其中异常结束', 'Unsuccessful') }} {{ events.failed }}</span>
      <button class="link end" :disabled="!!pending" @click="$emit('navigate', 6)">{{ t('查看任务', 'View tasks') }}<ArrowRight/></button>
    </div>
    <button v-if="moved" class="link" :disabled="!!pending" @click="$emit('navigate', 7)">
      {{ t(`曾移入废纸篓 ${moved} 项，未计为已释放空间`, `Moved to Trash (${moved}). Excluded from freed space.`) }}<ArrowRight/>
    </button>

    <div class="section-title gains-heading">
      <h2>{{ t('空间收益追踪', 'Archive savings') }}</h2>
      <small>{{ gainPeriod }}</small>
      <div class="segments end" role="group" :aria-label="t('截至日报日期的统计范围','Period ending on report date')">
        <button :aria-pressed="span === 7" @click="span = 7">{{ t('7 天','7 days') }}</button>
        <button :aria-pressed="span === 30" @click="span = 30">{{ t('30 天','30 days') }}</button>
      </div>
    </div>
    <section class="panel gains">
      <template v-if="gains?.operations">
        <div class="gain-metrics">
          <div><small>{{ netLabel }}</small>
            <strong :class="{ good: gains.net > 0, warning: gains.net < 0 }">{{ bytes(Math.abs(gains.net)) }}</strong>
          </div>
          <div><small><i class="dot saved"/>{{ t('压缩减少','Compression') }}</small><strong>{{ bytes(gains.reduced) }}</strong></div>
          <div><small><i class="dot added"/>{{ t('还原增加','Expansion') }}</small><strong>{{ bytes(gains.expanded) }}</strong></div>
          <div><small>{{ t('压缩后占用变化','After compression') }}</small>
            <strong>{{ gains.change === null ? '—' : delta(gains.change) }}</strong>
          </div>
        </div>
        <div class="gain-days" :class="{ dense: gains.series.length > 7 }" role="group" :aria-label="t('按日查看压缩和还原记录','Review daily compression and expansion')">
          <button v-for="({ date, record }, index) in gains.series" :key="date" :disabled="!record || !!pending"
            :title="barTitle(date,record)" :aria-label="barTitle(date,record)" @click="select(date)">
            <template v-if="record">
              <i class="saved" :style="{ height: barHeight(record.reduced, gains.peak) }"/>
              <i class="added" :style="{ height: barHeight(record.expanded, gains.peak) }"/>
            </template>
            <span v-if="gains.series.length <= 7 || index % 7 === 0">{{ date.slice(5).replace('-', '/') }}</span>
          </button>
        </div>
        <p>{{ t(`本期 ${gains.operations} 次文件占用变化 · 取最近 90 条归档记录，整盘可用空间另计。`,
          `Recorded changes · ${gains.operations} in this period from the last 90 archive operations. Volume free space is separate.`) }}</p>
        <p>{{ growthNote }}</p>
      </template>
      <div v-else class="inline">
        <div class="item-text">
          <strong>{{ gains ? t('这段时间没有归档收益记录', 'No archive changes recorded in this period') : '—' }}</strong>
          <small>{{ t('只统计最近 90 条操作中的实际压缩和还原。试压、移入废纸篓均不计入。', 'Counts compression and expansion in the last 90 operations. Trials and Trash are excluded.') }}</small>
        </div>
        <button class="link" :disabled="!!pending" @click="$emit('navigate', 12)">{{ t('智能归档', 'Archives') }}<ArrowRight/></button>
      </div>
    </section>

    <div class="section-title">
      <h2>{{ t('模型用量与费用', 'Model usage & costs') }}</h2>
      <small>{{ t('来源分开统计，估算以账单为准', 'Separate estimates by source. Check your bills.') }}</small>
    </div>
    <section class="panel">
      <div class="row">
        <div class="item-text">
          <strong>{{ t('收工请求', 'AfterRun requests') }}</strong>
          <small v-if="requests">{{ t(`${requests.count} 次请求 · ${requests.measured} 次返回用量`, `Requests with usage · ${requests.measured} / ${requests.count}`) }}</small>
          <small v-else>{{ report ? t('当天没有记录到模型请求', 'No recorded requests for this day') : '—' }}</small>
        </div>
        <div class="amount" v-if="requests">
          <strong>{{ requests.measured ? BigInt(requests.tokens).toLocaleString() + ' Tokens' : '—' }}</strong>
          <span v-for="(value, code) in requests.estimates" :key="code">{{ code }} {{ amount(value) }}</span>
          <small :class="{ warning: requests.priced < requests.count }">{{ priced(requests.priced, requests.count) }}</small>
        </div>
        <button class="link" :disabled="!!pending" @click="$emit('navigate', 9)">{{ t('查看单价', 'View rates') }}<ArrowRight/></button>
      </div>
      <div class="row">
        <div class="item-text">
          <strong>{{ t('工具日报', 'Harness reports') }}</strong>
          <small v-if="tools.sources.length">{{ tools.sources.map(row => row.source).join(' · ') }}</small>
          <small v-else>{{ report ? t('导入工具日报后显示，不采集会话', 'Import daily totals. No chat collection.') : '—' }}</small>
        </div>
        <div class="amount" v-if="tools.sources.length">
          <strong>{{ tools.tokens.toLocaleString() }} Tokens</strong>
          <span v-if="tools.priced">USD {{ amount(tools.usd) }}</span>
          <small :class="{ warning: tools.priced < tools.sources.length }">{{ priced(tools.priced, tools.sources.length) }}</small>
        </div>
        <button class="link" :disabled="!!pending" @click="$emit('imports')">{{ t('导入日报', 'Import daily totals') }}<ArrowRight/></button>
      </div>
    </section>

    <div class="section-title">
      <h2>{{ t('助手变化', 'Agent changes') }}</h2>
      <button class="link end" :disabled="!!pending" @click="$emit('navigate', 14)">{{ t('使用画像', 'Usage profile') }}<ArrowRight/></button>
      <button class="link" :disabled="!!pending" @click="$emit('navigate', 10)">{{ t('助手体检', 'Agent checkup') }}<ArrowRight/></button>
    </div>
    <section class="panel checkup">
      <div class="inline">
        <div v-if="checkup" class="counts grow">
          <div v-for="row in checkup.rows" :key="row.key">
            <small>{{ labels[row.key] }}</small>
            <strong>{{ row.value }}</strong>
            <small v-if="row.partial" class="warning">{{ t('部分', 'Partial') }}</small>
            <small v-else-if="row.change === 0">{{ t('持平','Same') }}</small>
            <small v-else-if="row.change !== null" class="change">{{ row.change > 0 ? '+' : '' }}{{ row.change }}</small>
          </div>
        </div>
        <div class="item-text" v-else>
          <strong>{{ report ? t('当天未记录体检', 'No checkup saved for this day') : '—' }}</strong>
          <small>{{ t('手动记录记忆、指令、技能和 MCP 配置数量，跨日比较。', 'Save counts of memories, instructions, skills and MCP settings to compare days.') }}</small>
        </div>
        <button v-if="isToday && report" :disabled="!!pending" @click="recordCounts">{{ checkup ? t('更新计数…', 'Update counts…') : t('记录体检…', 'Save counts…') }}</button>
      </div>
      <p v-if="checkup">
        {{ stamp(checkup.at, true) }}
        · {{ checkup.previousDay ? t('对比 ', 'Compared with ') + checkup.previousDay : t('首次记录', 'First reading') }}
        <span v-if="checkup.partial" class="warning"> · {{ t('跳过或截断的类别不计算变化', 'Changes omitted for incomplete categories') }}</span>
      </p>
    </section>
    <div class="inline foot">
      <ShieldCheck class="good" :size="15"/>
      <small>{{ t('日报在本机生成，不调用模型。', 'Generated locally without model calls.') }}</small>
      <button v-if="hasCounts" class="link end" :disabled="!!pending" @click="clearCounts">{{ t('清空体检计数…', 'Clear checkup counts…') }}</button>
    </div>
  </div>
</template>

<style scoped>
.toolbar { gap: 5px; margin-bottom: 13px }
.plain { margin-bottom: 14px }
.plain textarea { display: block; resize: vertical; width: 100%; height: 158px; font: inherit; margin-top: 5px; color: var(--ink); border: 1px solid var(--border); padding: 10px; border-radius: 8px; background: var(--muted) }
.toolbar > svg, .activity > svg { color: var(--link) }
.toolbar small { margin-left: 5px }
.storage { background: linear-gradient(115deg, color-mix(in srgb,var(--tint) 68%,var(--canvas)), var(--muted)); padding: 13px 16px }
.metrics { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)) auto; align-items: center; gap: 8px }
.metrics strong { display: block; font-size: clamp(18px, 2.05vw, 23px); letter-spacing: -.035em; white-space: nowrap }
.when { text-align: right }
.when small { display: block }
.when .link { margin-right: -4px }
.allocation { padding-top: 7px; border-top: 1px solid var(--border); color: var(--ink) }
.distribution { height: 8px; display: flex; border-radius: 4px; overflow: hidden; margin-top: 11px }
.sources { margin: 8px 0 5px; gap: 12px }
.sources .dot { margin-right: 5px }
.activity { margin-top: 8px; color: var(--dim); flex-wrap: wrap; font-size: 12px }
.activity strong { color: var(--ink) }
.section-title { margin: 15px 0 8px }
.gains-heading { flex-wrap: wrap; gap: 6px 12px }
.gains { padding: 12px 15px }
.gain-metrics { display: grid; grid-template-columns: repeat(4, minmax(0,1fr)); gap: 8px; align-items: end }
.gain-metrics strong { display: block; font-size: clamp(16px, 1.8vw, 20px); letter-spacing: -.03em }
.gain-metrics .dot { margin-right: 5px }
.saved { background: var(--green) }
.added { background: var(--warning) }
.gain-days { display: flex; gap: 3px; margin: 6px 0 18px }
.gain-days button { height: 38px; flex: 1; min-width: 0; position: relative; padding: 0; box-shadow: none; border: 0; background: transparent; opacity: 1 }
.gain-days span { position: absolute; top: 100%; color: var(--dim); font-size: 10.5px; font-weight: 400 }
.gain-days.dense button:first-child span { left: 0 }
.gain-days.dense button:last-child span { right: 0 }
.gain-days button:not(:disabled):hover { background: var(--tint) }
.gain-days button::before { content: ''; position: absolute; left: 0; right: 0; top: 50%; height: 1px; background: var(--border) }
.gain-days i { display: block; position: absolute; width: 86%; max-width: 48px; border-radius: 2px }
.gain-days .saved { bottom: 50% }
.gain-days .added { top: calc(50% + 1px) }
.gains p + p { margin-top: 0 }
.row, .checkup { padding: 10px 15px }
.row > .link { min-width: 88px; justify-content: flex-end }
.row > .item-text small { margin-top: 1px }
.amount { text-align: right; overflow-wrap: anywhere; max-width: 43%; font-size: 12px }
.amount > * { display: block }
.amount strong { font-size: 13px }
.counts { display: grid; grid-template-columns: repeat(4, 1fr); gap: 6px }
.counts > div > small:first-child { display: block }
.counts strong { margin-right: 6px; font-size: 18px }
.change { color: var(--link) }
p { margin-top: 6px; font-size: 12px }
.foot { margin-top: 12px; gap: 6px }
.foot .link { color: var(--dim); font-size: 12px }
</style>
