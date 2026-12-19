<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, shallowRef } from 'vue'
import { CornerDownRight, Activity, LoaderCircle, LockKeyhole, RotateCw } from 'lucide-vue-next'
import { api, type Monitor, type Process } from './api'
import { bytes, color, stamp, t } from './display'
import { announce, ask, pending, question, run } from './store'

const current = shallowRef<Monitor>()
const loading = ref(false)
const failure = ref('')
const asOf = ref(0)
const live = ref(true)
const pressure = computed(() => {
  switch (current.value?.pressure) {
    case 'normal': return t('正常', 'Normal')
    case 'warning': return t('偏高', 'Elevated')
    case 'critical': return t('紧张', 'Critical')
    default: return t('未知', 'Unknown')
  }
})
const processes = computed(() => current.value?.processes ?? [])
const total = computed(() => processes.value.reduce((n,p) => n+p.rss, 0))
const groups = computed(() => {
  const tools = new Map<string, Process[]>()
  for (const p of processes.value) {
    if (!tools.has(p.tool)) tools.set(p.tool, [])
    tools.get(p.tool)!.push(p)
  }
  return Array.from(tools, ([tool, procs]) => ({
    tool, rss: procs.reduce((n,p) => n + p.rss, 0),
    cpu: procs.reduce((n,p) => n + p.cpu, 0), rows: tree(procs),
  })).sort((a,b) => b.rss-a.rss)
})

function tree(procs: Process[]) {
  const ids = new Set(procs.map(p => p.pid))
  const children = new Map<number, Process[]>()
  const rows: { process: Process; depth: number }[] = []
  const visited = new Set<number>()
  const visit = (p: Process, depth: number) => {
    if (visited.has(p.pid)) return
    visited.add(p.pid)
    rows.push({ process: p, depth })
    for (const child of children.get(p.pid) ?? []) visit(child, depth + 1)
  }
  procs.sort((a,b) => b.rss - a.rss)
  for (const p of procs) {
    if (!children.has(p.ppid)) children.set(p.ppid, [])
    children.get(p.ppid)!.push(p)
  }
  for (const p of procs) if (!ids.has(p.ppid)) visit(p,0)
  for (const p of procs) visit(p,0)
  return rows
}
function age(seconds: number) {
  if (seconds < 60) return seconds + 's'
  if (seconds < 3600) return Math.floor(seconds / 60) + 'm'
  if (seconds < 86400) return Math.floor(seconds / 3600) + 'h ' + Math.floor((seconds % 3600) / 60) + 'm'
  return Math.floor(seconds / 86400) + 'd ' + Math.floor((seconds % 86400) / 3600) + 'h'
}
async function load() {
  if (loading.value || question.value) return
  loading.value = true
  try {
    current.value = await api.monitor()
    asOf.value = Math.floor(Date.now()/1000)
    failure.value = ''
  } catch (e) {
    failure.value = String(e)
  } finally { loading.value = false }
}
let interval = 0
let delayed = 0
onMounted(() => {
  void load()
  interval = window.setInterval(() => {
    if (live.value && !document.hidden && !pending.value) void load()
  }, 10000)
})
onUnmounted(() => {
  window.clearInterval(interval)
  window.clearTimeout(delayed)
})

async function stop(p: Process) {
  if (!p.can_stop || !await ask({
    title: t('请求结束进程？', 'Request process exit?'),
    description: p.tool + ' · ' + p.name + ' (PID ' + p.pid + ')\n' +
      t('当前任务可能中断，未保存的内容可能丢失。请先确认该进程没有被其他任务使用。',
        'Running work may be interrupted and unsaved changes lost. Make sure no other task needs this process.'),
    caution: true, confirm: t('发送 SIGTERM', 'Send SIGTERM'),
  })) return
  if (await run('stop', async () => {
    await api.terminate(p.pid,p.token)
    announce(t('已发送 SIGTERM，进程退出可能需要一些时间', 'Exit requested. The process may take time to stop.'))
  })) delayed = window.setTimeout(load, 1000)
}
</script>

<template>
  <div class="scroll">
    <div class="section-title">
      <small>{{ asOf ? t('上次更新 ', 'Updated ') + stamp(asOf,true) : t('读取进程信息','Reading processes') }}</small>
      <div class="actions">
        <label class="inline caption"><input type="checkbox" v-model="live"/>{{ t('每 10 秒更新', 'Refresh every 10s') }}</label>
        <button @click="load" :disabled="loading || !!pending"><RotateCw :class="{spin:loading}"/>{{ t('刷新', 'Refresh') }}</button>
      </div>
    </div>
    <p v-if="failure" class="error" role="alert">{{ failure }}</p>
    <div v-if="current" class="panel metrics">
      <div><small>{{ t('工具驻留内存', 'Tool RSS') }}</small><strong>{{ bytes(total) }}</strong></div>
      <div><small>{{ t('物理内存', 'Physical RAM') }}</small><strong>{{ current.memory ? bytes(current.memory) : '—' }}</strong></div>
      <div><small>{{ t('交换空间已用', 'Swap used') }}</small><strong>{{ bytes(current.swap) }}</strong></div>
      <div><small>{{ t('内存压力', 'Pressure') }}</small><strong :class="{ good: current.pressure === 'normal', warning: current.pressure === 'warning', error: current.pressure === 'critical' }">{{ pressure }}</strong></div>
    </div>
    <p class="caption" v-if="current">{{ t('仅列出能关联到工具的进程。RSS 可能重复统计共享内存。CPU 为启动以来的平均值，100% 代表一个核心。', 'Only attributable processes are shown. RSS can count shared pages more than once. CPU is averaged since launch. 100% equals one core.') }}</p>
    <div v-if="!current && loading" class="empty"><LoaderCircle class="spin" :size="26"/></div>
    <div v-else-if="current && !groups.length" class="empty panel">
      <Activity :size="30"/><h2>{{ t('未发现相关进程', 'No matching processes') }}</h2>
      <p>{{ t('启动受支持的编程工具后再刷新。','Open a supported coding tool, then refresh.') }}</p>
    </div>
    <details v-for="group in groups" :key="group.tool" open class="panel">
      <summary>
        <span class="inline"><span class="dot" :style="{background:color(group.tool)}"/><strong>{{ group.tool }}</strong>
          <small class="grow">({{ group.rows.length }})</small>
          <span class="caption">{{ group.cpu.toFixed(1) }}% CPU</span><strong>{{ bytes(group.rss) }}</strong>
        </span>
      </summary>
      <table>
        <thead><tr><th>{{ t('进程','Process') }}</th><th>PID</th><th>{{ t('已运行', 'Running') }}</th><th>{{ t('平均 CPU', 'Avg CPU') }}</th><th>RSS</th><th>{{ t('操作','Action') }}</th></tr></thead>
        <tbody>
          <tr v-for="{process:p,depth} in group.rows" :key="p.pid">
            <td :title="p.name + ' · PPID ' + p.ppid"><div class="truncate" :style="{paddingLeft:Math.min(depth,4)*10+'px'}"><CornerDownRight v-if="depth" :size="13"/> {{ p.name }}</div></td>
            <td>{{ p.pid }}</td><td>{{ age(p.elapsed) }}</td><td>{{ p.cpu.toFixed(1) }}%</td><td>{{ bytes(p.rss) }}</td>
            <td>
              <button v-if="p.can_stop" class="link" @click="stop(p)" :disabled="!!pending || loading || !!failure">{{ t('结束','Stop') }}</button>
              <span v-else class="caption" :title="t('受保护进程','Protected process')"><LockKeyhole :size="14"/></span>
            </td>
          </tr>
        </tbody>
      </table>
    </details>
  </div>
</template>

<style scoped>
.metrics { display: grid; grid-template-columns: repeat(4,minmax(0,1fr)); padding: 15px 16px; gap: 12px; background: var(--muted) }
.metrics strong { display: block; font-size: clamp(17px,2.1vw,26px); letter-spacing: -.03em; margin-top: 3px }
p { margin: 12px 0 }
details { margin-top: 13px }
summary { padding: 13px 15px; background: var(--muted) }
summary .inline { display: inline-flex; width: calc(100% - 25px) }
table { width: 100%; border-collapse: collapse; table-layout: fixed }
th,td { text-align: right; font-size: 12px; height: 36px; padding: 3px 6px; border-top: 1px solid var(--rule); white-space: nowrap }
th { font-size: 11.5px; font-weight: 500; color: var(--dim); height: 30px }
tr > :first-child { text-align: left; padding-left: 16px }
tr > :nth-child(2) { width: 64px }
tr > :nth-child(3),tr > :nth-child(4) { width: 74px }
tr > :nth-child(5) { width: 86px }
tr > :last-child { width: 65px; text-align: center }
td .link { color: var(--danger) }
td .link:not(:disabled):hover { background: color-mix(in srgb,var(--danger) 10%, transparent) }
td div svg { color: var(--faint) }
</style>
