<script setup lang="ts">
import { computed, onMounted, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { ArrowRight, HardDrive, LoaderCircle, RotateCw, ScanLine } from 'lucide-vue-next'
import { announce, ask, error, pending, question, run } from './store'
import { bytes, delta, stamp, t } from './display'

const props = defineProps<{ refreshKey?: number }>()
defineEmits<{ navigate: [index: number] }>()
type Group = { area: string; bytes: number; change: number | null }
type Example = { path: string; bytes: number; change: number | null; created: boolean; modified: number; writers: string[] }
type Writer = { name: string; pid: number; bytes: number }
interface Report {
  started: number; at: number; prior: number | null; free: number; free_change: number | null
  during: number; files: number; skipped: number; excluded: number; missing: string[]
  prior_skipped: number | null; sampled: number; groups: Group[]; examples: Example[]
  processes: Writer[]; visible: number; handles: boolean
}

const report = shallowRef<Report | null>()
const scanning = computed(() => pending.value === 'growth-scan')
const stopping = ref(false)
const progress = ref<number>()
const seconds = ref(0)
const tab = ref<'areas' | 'files' | 'writes'>('areas')
const sort = ref('growth')
const search = ref('')
const count = (n: number) => n.toLocaleString()
const fileCount = (n: number) => count(n) + t(' 个文件', n === 1 ? ' file' : ' files')
const duration = (s: number) => s <= 0 ? t('不足 1 秒', '<1 s')
  : (s >= 60 ? Math.floor(s / 60) + t(' 分 ', ' min ') : '') + (s % 60) + t(' 秒', ' s')
function time(at: number) {
  return stamp(at, true) + ':' + String(new Date(at * 1000).getSeconds()).padStart(2, '0')
}
const windowLabel = computed(() => report.value ? time(report.value.started) + ' – ' + time(report.value.at) : '')
const prior = computed(() => report.value?.prior != null)
const areas = computed(() => [...(report.value?.groups ?? [])].sort((a, b) => {
  if (!prior.value || sort.value === 'size') return b.bytes - a.bytes
  if (a.change == null || b.change == null) return Number(a.change == null) - Number(b.change == null) || b.bytes - a.bytes
  return sort.value === 'down' ? a.change - b.change : b.change - a.change
}))
const top = computed(() => report.value?.groups.filter(g => (g.change ?? 0) > 0)
  .sort((a, b) => b.change! - a.change!)[0])
const includes = (s: string) => s.toLowerCase().includes(search.value.trim().toLowerCase())
const groups = computed(() => areas.value.filter(g => includes(g.area)))
const files = computed(() => (report.value?.examples ?? []).filter(f => includes(f.path) || f.writers.some(includes)))
const writers = computed(() => (report.value?.processes ?? []).filter(p => includes(p.name + ' ' + p.pid)))
const tabs = computed(() => ({
  areas: t('项目与目录', 'Projects & folders'),
  files: t('文件', 'Files'),
  writes: t('进程写入', 'Process writes'),
}))
const visible = computed(() => ({ areas: groups.value.length, files: files.value.length, writes: writers.value.length })[tab.value])
const name = (path: string) => path.split('/').pop() || path
const shade = (change: number | null) => change == null ? '' : change > 0 ? 'warning' : change < 0 ? 'good' : ''
const width = (value: number, max: number) => Math.min(100, Math.abs(value) * 100 / Math.max(1, max)) + '%'
const peak = computed(() => Math.max(1, ...groups.value.map(g => Math.abs(prior.value && sort.value !== 'size' ? g.change ?? 0 : g.bytes))))
watch(tab, () => { search.value = '' })
function accept(data: Report | null) {
  report.value = data
  search.value = ''
  sort.value = 'growth'
  tab.value = 'areas'
}

const request = (action: 'scan' | 'last' | 'clear') => invoke<Report | null>('disk_growth', { action })
let deferred = false
function load() {
  if (pending.value || question.value) { deferred = true; return }
  deferred = false
  void run('growth-read', async () => accept(await request('last')))
}
onMounted(load)
watch(() => props.refreshKey, load)
watch([pending, question], () => { if (deferred) load() })

async function clear() {
  if (!await ask({
    title: t('清除本机基线和最近报告？', 'Clear the local baseline and last report?'),
    description: t('将永久移除本页保存的路径、统计和进程采样。原文件不变，下次扫描将重新建立基线。', 'Removes the saved paths, metrics and process samples for this view. Original files stay intact. The next scan starts a new baseline.'),
    confirm: t('清除记录', 'Clear records'), caution: true,
  })) return
  await run('growth-clear', async () => {
    accept(await request('clear'))
    announce(t('已清除本机基线和报告。', 'Local baseline and report cleared.'))
  })
}

async function scan() {
  if (pending.value || question.value) return
  if (report.value && !await ask({
    title: t('与上次扫描对比？', 'Compare with the last scan?'),
    description: t('扫描完成后，本次结果会替换上次基线和报告。取消扫描会保留原记录。', 'A completed scan replaces the previous baseline and report. Cancelling keeps the previous records.'),
    confirm: t('扫描并对比', 'Scan & compare'),
  })) return
  await run('growth-scan', async () => {
    progress.value = undefined
    stopping.value = false
    seconds.value = 0
    const started = performance.now()
    const unlisten = await listen<number>('afterrun-growth-progress', event => { progress.value = event.payload })
    const timer = window.setInterval(() => { seconds.value = Math.floor((performance.now() - started) / 1000) }, 1000)
    try {
      accept(await request('scan'))
      announce(prior.value ? t('对比完成，已更新基线。', 'Compared. Baseline updated.') : t('基线已建立。', 'Baseline saved.'))
    } catch (cause) {
      if (!String(cause).includes('Scan cancelled')) throw cause
      announce(t('已取消扫描，原记录不变。', 'Scan cancelled. Previous records unchanged.'))
    } finally {
      window.clearInterval(timer)
      unlisten()
      stopping.value = false
    }
  })
}
async function cancel() {
  if (!scanning.value || stopping.value) return
  stopping.value = true
  try { await invoke('cancel_disk_growth') } catch (cause) {
    stopping.value = false
    error.value = String(cause)
  }
}
</script>

<template>
  <div class="scroll growth">
    <div class="inline toolbar" v-if="scanning">
      <LoaderCircle class="spin" :size="17"/>
      <strong>{{ t('已统计 ', 'Counted ') }}{{ fileCount(progress ?? 0) }}</strong>
      <small>{{ duration(seconds) }}</small>
      <button class="end" :disabled="stopping || progress === undefined" @click="cancel">{{ stopping ? t('正在取消…', 'Cancelling…') : t('取消扫描', 'Cancel scan') }}</button>
    </div>
    <div v-else class="inline toolbar">
      <small v-if="report">{{ t('上次完成 ', 'Completed ') }}{{ stamp(report.at, true) }}</small>
      <button v-if="report || report === undefined && !pending" class="link" :disabled="!!pending" @click="clear">{{ t('清除基线', 'Clear baseline') }}</button>
      <button class="end" :disabled="!!pending" @click="load"><RotateCw :class="{spin:pending === 'growth-read'}"/>{{ t('重读记录', 'Reload') }}</button>
      <button v-if="report" class="primary" :disabled="!!pending" @click="scan"><ScanLine/>{{ t('扫描并对比', 'Scan & compare') }}</button>
    </div>

    <template v-if="report">
      <section class="panel overview">
        <div class="numbers">
          <div>
            <small>{{ prior ? t('可用空间变化', 'Change in free space') : t('基线可用空间', 'Baseline free space') }}</small>
            <strong :class="report.free_change == null ? '' : shade(-report.free_change)">{{ report.free_change == null ? bytes(report.free) : delta(report.free_change) }}</strong>
          </div>
          <div><small>{{ prior ? t('扫描后可用', 'Free at finish') : t('文件数量', 'Files measured') }}</small><strong>{{ prior ? bytes(report.free) : count(report.files) }}</strong></div>
          <div><small>{{ t('扫描期间可用变化', 'Free space during scan') }}</small><strong>{{ delta(report.during) }}</strong></div>
        </div>
        <div class="insight">
          <template v-if="prior">
            <strong v-if="top">{{ t('可比目录中增长最多', 'Largest measured folder increase') }} · <bdi :title="top.area">{{ name(top.area) }}</bdi> <span class="warning">{{ delta(top.change ?? 0) }}</span></strong>
            <strong v-else>{{ t('本次列出的可比目录未见增长', 'No increase in the comparable folders listed') }}</strong>
            <p>{{ t('对比起点 ', 'Compared with ') }}{{ stamp(report.prior ?? 0, true) }} · {{ (report.free_change ?? 0) < 0
              ? t('清理期间其他文件也可能增长。先看增长目录，再核对新建文件和 APFS 快照。', 'Other files may grow while cleanup runs. Check growing folders, new files and APFS snapshots.')
              : t('可用空间会同时受其他写入、文件移除和 APFS 快照影响。', 'Other writes, removals and APFS snapshots can all affect free space.') }}</p>
          </template>
          <template v-else>
            <strong>{{ t('已记录起点。完成一次工作或整理后，再扫描对比。', 'Baseline saved. Scan again after a work session or cleanup.') }}</strong>
            <p>{{ t('首次扫描列出当前占用和扫描期间写入，无法回推此前的增长。', 'This first scan shows current sizes and writes during the scan. Earlier growth is unknown.') }}</p>
          </template>
          <div class="inline">
            <button class="link" @click="tab = 'files'">{{ prior ? t('核对增长文件', 'Inspect file changes') : t('查看大文件', 'Inspect large files') }}<ArrowRight/></button>
            <button v-if="report.processes.length" class="link" @click="tab = 'writes'">{{ t('本次写入最多 ', 'Most writes this scan · ') }}{{ report.processes[0].name }} · {{ bytes(report.processes[0].bytes) }}<ArrowRight/></button>
          </div>
        </div>
      </section>

      <details class="coverage">
        <summary>{{ t('覆盖范围', 'Coverage') }} · {{ fileCount(report.files) }} · {{ t('跳过 ', 'Skipped ') }}{{ count(report.skipped) }} · {{ t('排除 ', 'Excluded ') }}{{ count(report.excluded) }}</summary>
        <p>{{ t('本次留作下次对比的文件样本 ', 'File samples saved for next comparison ') }}{{ count(report.sampled) }}<template v-if="report.prior_skipped != null"> · {{ t('上次跳过 ', 'Previously skipped ') }}{{ count(report.prior_skipped) }}</template></p>
        <div v-if="report.missing.length">
          <strong>{{ t('未能完整读取的目录示例', 'Examples of incomplete coverage') }}</strong>
          <div v-for="path in report.missing" :key="path" class="path" dir="ltr">{{ path }}</div>
        </div>
      </details>
      <div class="inline sections">
        <div class="segments" role="group" :aria-label="t('查看明细', 'View details')">
          <button v-for="(label, key) in tabs" :key="key" :aria-pressed="tab === key" @click="tab = key">{{ label }}</button>
        </div>
        <small class="end">{{ t('耗时 ', 'Duration ') }}{{ duration(report.at - report.started) }}</small>
      </div>
      <div class="inline tools">
        <input type="search" v-model="search" :aria-label="t('筛选明细', 'Filter details')" :placeholder="tab === 'writes' ? t('进程名或 PID', 'Process or PID') : t('在本次结果中查找路径', 'Filter listed paths')"/>
        <select v-if="tab === 'areas' && prior" v-model="sort" :aria-label="t('目录排序', 'Sort folders')">
          <option value="growth">{{ t('增长优先', 'Largest increase') }}</option>
          <option value="down">{{ t('减少优先', 'Largest decrease') }}</option>
          <option value="size">{{ t('占用优先', 'Largest size') }}</option>
        </select>
        <button v-if="tab === 'writes'" class="link" :disabled="!!pending" @click="$emit('navigate', 2)">{{ t('后台进程', 'Processes') }}<ArrowRight/></button>
      </div>
      <p class="caption" v-if="tab === 'areas'">{{ prior
        ? t('按项目或目录分组，最多展示 40 项。缺少上次数据时仅显示本次占用。权限或目录变化会影响差值。', 'Up to 40 project or folder groups. Unmatched groups show current size only. Permission or folder changes can affect comparisons.')
        : t('按分配空间列出最大的 40 个项目或目录组。', 'Up to 40 project or folder groups by allocated size.') }}</p>
      <p class="caption" v-else-if="tab === 'files'">{{ prior
        ? t('最多展示 40 个增长样本或期间新建文件。新建项显示当前占用。', 'Up to 40 growing samples or newly created files. New files show their current size.')
        : t('首扫按当前占用排序，最多展示 40 个文件。', 'Up to 40 large files by current size on the first scan.') }}
        {{ report.handles ? t('采样结束时持有可写句柄的进程仅供排查，无法证明实际写入。', 'Writable handles at scan end are clues only. They cannot prove a write.') : t('未获取可写句柄信息。', 'Writable handle information unavailable.') }}
      </p>
      <p class="caption" v-else>
        {{ windowLabel }} · {{ t('可见进程 ', 'Visible processes ') }}{{ count(report.visible) }}<br/>
        {{ t('仅统计扫描首尾都可见的本账户进程，列出期间累计写入最多的 12 项。反复覆盖也会累计，无法换算为磁盘净增长或分配给某个文件。', 'Up to 12 processes visible to this account at both endpoints, ranked by cumulative writes during this scan. Overwrites count again. These bytes cannot establish net growth or a specific file change.') }}
      </p>

      <section class="panel list">
        <div class="empty" v-if="!visible">
          <h3>{{ search ? t('没有匹配结果', 'No matches') : t('本次没有可展示的记录', 'No records to show') }}</h3>
          <button v-if="search" @click="search = ''">{{ t('清除筛选', 'Clear filter') }}</button>
        </div>
        <template v-else-if="tab === 'areas'">
          <div class="row" v-for="g in groups" :key="g.area">
            <div class="item-text">
              <strong dir="auto">{{ name(g.area) }}</strong>
              <small class="path" dir="ltr">{{ g.area }}</small>
              <div class="meter" v-if="sort === 'size' || !prior || g.change != null"><i :class="shade(g.change)" :style="{width:width(prior && sort !== 'size' ? g.change ?? 0 : g.bytes, peak)}"/></div>
            </div>
            <div class="amount">
              <strong :class="shade(g.change)">{{ g.change != null ? delta(g.change) : bytes(g.bytes) }}</strong>
              <small v-if="g.change != null">{{ t('现占 ', 'Now ') }}{{ bytes(g.bytes) }}</small>
              <small v-else-if="prior">{{ t('无可比记录', 'No baseline') }}</small>
            </div>
          </div>
        </template>
        <template v-else-if="tab === 'files'">
          <div class="row" v-for="f in files" :key="f.path">
            <div class="item-text">
              <strong dir="auto">{{ name(f.path) }}</strong>
              <small class="path" dir="ltr">{{ f.path }}</small>
              <small>{{ t('修改 ', 'Modified ') }}{{ stamp(f.modified, true) }}</small>
              <small v-if="f.writers.length" class="hint">{{ t('可写句柄 · ', 'Writable handle · ') }}{{ f.writers.join(' · ') }}</small>
            </div>
            <div class="amount">
              <strong :class="shade(f.change)">{{ f.change != null ? delta(f.change) : bytes(f.bytes) }}</strong>
              <span v-if="f.created" class="tag">{{ t('期间新建', 'New file') }}</span>
              <small v-else-if="f.change != null">{{ t('现占 ', 'Now ') }}{{ bytes(f.bytes) }}</small>
            </div>
          </div>
        </template>
        <template v-else>
          <div class="row" v-for="p in writers" :key="p.pid">
            <div class="item-text">
              <strong>{{ p.name }} <small class="pid">PID {{ p.pid }}</small></strong>
              <div class="meter"><i :style="{width:width(p.bytes, report.processes[0].bytes)}"/></div>
            </div>
            <strong class="amount">{{ bytes(p.bytes) }}</strong>
          </div>
        </template>
      </section>
    </template>
    <section v-else-if="report === null && !scanning" class="panel empty start">
      <div class="status-icon"><HardDrive :size="24"/></div>
      <h2>{{ t('清理后，可用空间为什么又少了？', 'Why did free space drop after cleanup?') }}</h2>
      <p>{{ t('先记录启动盘占用。下次扫描时，对比可用空间、项目和文件的变化，另看扫描期间哪些进程在写入。', 'Record your startup disk now. Scan again to compare free space, projects and files. Process writes are measured separately during each scan.') }}</p>
      <button class="primary large" :disabled="!!pending" @click="scan"><ScanLine/>{{ t('扫描并建立基线', 'Scan & save baseline') }}</button>
      <small>{{ t('仅本机保留一份基线和最近报告，含部分路径。可随时清除。', 'One local baseline and the latest report include some paths. Clear them at any time.') }}</small>
    </section>
    <section v-else class="panel empty">
      <LoaderCircle v-if="pending" class="spin"/>
      <h3>{{ scanning ? t('正在建立磁盘基线…', 'Measuring the startup disk…') : pending ? t('正在读取记录…', 'Loading records…') : t('请重新读取本机记录', 'Reload local records') }}</h3>
    </section>

    <div class="notes">
      <p>{{ t('仅统计启动盘的系统、应用、当前账户、共享目录、临时目录和交换卷等。排除其他用户目录、外接盘、网络卷、云占位和 .afterrun-keep 目录。', 'Startup disk only, including system files, apps, your account, shared and temporary folders, and swap. Excludes other home folders, external and network volumes, cloud placeholders and .afterrun-keep folders.') }}</p>
      <p>{{ t('仅查元数据，不读取文件正文，不上传。仅在本机保存一份基线和最近报告，含部分路径。权限限制、APFS 快照与共享块可能让统计和可用空间变化不一致。', 'Metadata only. No file contents are read or uploaded. One local baseline and the latest report include some paths. Access limits, APFS snapshots and shared blocks can cause differences from free space changes.') }}</p>
    </div>
  </div>
</template>

<style scoped>
.growth { container-type: inline-size; overflow-wrap: anywhere }
.inline, .segments { flex-wrap: wrap }
.toolbar, .sections, .tools { margin-bottom: 12px }
.start { gap: 12px; padding: 36px 20px }
.start h2 { font-size: 18px }
.start p { max-width: 430px }
.overview { padding: 16px 18px }
.numbers { display: grid; grid-template-columns: repeat(3, minmax(0,1fr)); gap: 10px }
.numbers strong { display: block; margin-top: 2px; font-size: clamp(17px, 2.3vw, 23px); letter-spacing: -.03em }
.insight { border-top: 1px solid var(--rule); padding-top: 12px; margin-top: 13px }
.insight p, .coverage, .notes p { font-size: 12px }
.insight p { margin-top: 3px }
.insight .inline { gap: 0 12px; margin: 5px 0 -5px -5px }
.insight button { white-space: normal; text-align: left; max-width: 100% }
.sections { margin-top: 10px }
.tools input { flex: 1; min-width: 160px; font-size: 12px }
.list { margin-top: 10px }
.row { padding-block: 11px }
.item-text strong { user-select: text }
.amount { text-align: right; flex-shrink: 0; white-space: nowrap }
.amount small, .amount .tag { display: block; margin-top: 3px }
.item-text small.pid { display: inline; margin-left: 5px; font-weight: 400 }
.hint { color: var(--link) }
.meter { max-width: 260px; height: 4px; background: var(--rule); border-radius: 3px; margin-top: 7px; overflow: hidden }
.meter i { display: block; height: 100%; border-radius: inherit; color: var(--blue); background: currentColor }
.meter i.warning { color: var(--warning) }
.meter i.good { color: var(--green) }
.coverage, .notes { margin-top: 9px; color: var(--dim) }
.coverage summary { color: var(--link); padding: 5px 0 }
.coverage .path, .coverage div, .notes p + p { margin-top: 5px }
@container (max-width: 500px) {
  .numbers { grid-template-columns: repeat(2, minmax(0, 1fr)) }
  .numbers > :first-child { grid-column: 1/-1 }
  .overview { padding: 14px }
  .row { padding: 10px }
  .sections .segments { flex: 1 }
}
</style>
