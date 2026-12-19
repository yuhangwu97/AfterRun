<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue'
import { ArrowLeft, ChevronRight, FileSearch, FolderOpen, LoaderCircle, LockKeyhole, X } from 'lucide-vue-next'
import { api, type Group, type Scan, type UsageFiles } from './api'
import { bytes, categoryName, color, stamp, t, toolName, shortPath } from './display'
import { pending, reveal, run, rescan } from './store'
import { guidance, usageRows, type UsageRow } from './usage'

const props = defineProps<{ scan: Scan; groups: Group[]; initial: string; fromInsights: boolean }>()
const emit = defineEmits<{ close: []; review: [id: string] }>()
const tool = ref(props.initial)
const back = ref<HTMLButtonElement>()
const tools = computed(() => {
  const totals = new Map<string, number>()
  for (const g of props.groups) totals.set(g.tool,(totals.get(g.tool) ?? 0) + g.bytes)
  return [...totals].map(([name,size]) => ({name,size})).sort((a,b) => b.size-a.size)
})
const scope = computed(() => props.groups.filter(g => g.tool === tool.value))
const total = computed(() => scope.value.reduce((n,g) => n+g.bytes,0))
const older = computed(() => rows.value.reduce((n,row) => n+row.older_bytes,0))
const rows = computed(() => usageRows(scope.value))
const expanded = ref(rows.value[0]?.key ?? '')
const report = shallowRef<UsageFiles>()
const busy = ref(false)
const section = ref<HTMLElement>()
let generation = 0
function clearNames() {
  generation++
  report.value = undefined
}
function visibility() { if (document.hidden) clearNames() }
function toggle(row: UsageRow) {
  clearNames()
  expanded.value = expanded.value === row.key ? '' : row.key
}
function escape() {
  if (report.value || busy.value) clearNames()
  else emit('close')
}
async function showFiles(row:UsageRow) {
  if (pending.value) return
  clearNames()
  const request = generation
  busy.value = true
  try {
    await run('usage',async () => {
      const next = await api.usageFiles(props.scan.id, row.group.id, row.kind)
      if (generation !== request) return
      report.value = next
      await nextTick()
      section.value?.scrollIntoView({ block: 'start' })
    })
  } finally { busy.value = false }
}
watch(tool, () => {
  clearNames()
  expanded.value = rows.value[0]?.key ?? ''
})
onMounted(() => {
  back.value?.focus({preventScroll:true})
  window.addEventListener('blur',clearNames)
  document.addEventListener('visibilitychange',visibility)
})
onUnmounted(() => {
  clearNames()
  window.removeEventListener('blur',clearNames)
  document.removeEventListener('visibilitychange',visibility)
})
</script>

<template>
  <section class="usage" @keydown.esc.stop="escape">
    <div class="inline top">
      <button ref="back" class="link" :disabled="!!pending" @click="emit('close')"><ArrowLeft/>{{ fromInsights ? t('返回智能分析','Back to insights') : t('返回概览','Back to Storage') }}</button>
      <h2>{{ t('占用分析','Storage breakdown') }}</h2>
      <select v-model="tool" aria-label="Tool" class="end">
        <option v-for="item in tools" :key="item.name" :value="item.name">{{ toolName(item.name) }} · {{ bytes(item.size) }}</option>
      </select>
    </div>
    <div class="scroll" :key="tool">
      <div class="quick inline" v-if="tools.length>1">
        <button v-for="item in tools.slice(0,3)" :key="item.name" :aria-pressed="tool===item.name" @click="tool=item.name">
          <i class="dot" :style="{background: color(item.name)}"/><span class="truncate">{{ toolName(item.name) }}</span> <small>{{ bytes(item.size) }}</small>
        </button>
      </div>
      <p v-if="scan.warnings.length" class="warning">{{ t('扫描不完整，以下仅统计已读取的项目。','Partial scan. Only observed items are shown.') }}</p>
      <template v-if="rows.length">
        <div class="summary">
          <div><small>{{ toolName(tool) }} · {{ t('总占用','Total') }}</small><strong>{{ bytes(total) }}</strong></div>
          <div><small>{{ t('最大单项','Largest item') }} · {{ categoryName(rows[0].kind) }}</small><strong>{{ (100*rows[0].bytes/total).toFixed(1) }}%</strong></div>
          <div><small>{{ t('30 天未改动','Unchanged for 30 days') }}</small><strong>{{ bytes(older) }}</strong></div>
        </div>
        <p class="guide">{{ t('按磁盘占用排序。修改时间只能反映文件何时变动，不能判断是否仍在使用。','Sorted by disk usage. Modification dates do not show whether a file is still in use.') }}</p>
        <div class="panel">
          <div v-for="row in rows" :key="row.key" class="entry">
            <button class="head" :aria-expanded="expanded===row.key" @click="toggle(row)">
              <ChevronRight class="chevron"/>
              <span class="grow truncate">{{ categoryName(row.kind) }}<small>{{ row.files.toLocaleString() }} {{ t('个文件',row.files === 1 ? 'file' : 'files') }}</small></span>
              <span class="bar"><span :style="{width: (row.bytes/total*100)+'%',background:color(tool)}"/></span>
              <strong>{{ bytes(row.bytes) }}</strong>
            </button>
            <div v-if="expanded===row.key" class="detail">
              <p class="note">{{ guidance(row) }}</p>
              <div class="inline facts"><small>{{ t('最大文件','Largest file') }} {{ bytes(row.largest) }}</small><small>{{ t('30 天未改动','Unchanged for 30 days') }} {{ bytes(row.older_bytes) }}</small><small v-if="row.modified">{{ t('最近修改','Last change') }} {{ stamp(row.modified) }}</small></div>
              <div class="inline source">
                <span class="path grow">{{ shortPath(row.group.path) }}</span>
                <button class="link" :disabled="!!pending" @click="reveal(row.group.path)"><FolderOpen/>{{ t('定位来源目录','Show source folder') }}</button>
              </div>
              <div class="inline commands">
                <button :disabled="!!pending" @click="showFiles(row)"><LoaderCircle v-if="busy" class="spin"/><FileSearch v-else/>{{ busy ? t('读取中…','Reading…') : t('查看大文件','View largest files') }}</button>
                <button class="link" v-if="row.group.eligible" :disabled="!!pending" @click="emit('review',row.group.id)">{{ t('核对该目录可整理项','Review eligible files') }}</button>
                <small v-else><LockKeyhole :size="13"/> {{ t('只读查看','Read-only') }}</small>
              </div>
              <small class="hint">{{ t('仅在本机显示最多 20 个文件名。切出窗口后隐藏，不读取正文。','Shows up to 20 names locally, hidden on blur. File contents stay unread.') }}</small>
              <section v-if="report" :ref="el => section = el as HTMLElement" class="files">
                <div class="inline">
                  <strong class="grow">{{ categoryName(row.kind) }} · {{ t('当前大文件','Largest files now') }}</strong>
                  <button class="link" @click="clearNames"><X/>{{ t('隐藏文件名','Hide names') }}</button>
                </div>
                <small>{{ t('本次读取','Current results') }} {{ report.files.length }}<span v-if="report.truncated"> · {{ t('仅显示最大的 20 项','Largest 20 only') }}</span><span v-if="report.skipped"> · {{ t('跳过','Skipped') }} {{ report.skipped }}</span></small>
                <p v-if="!report.files.length">{{ t('没有可定位的文件。文件可能已变化、受限或存在多个链接。','No files to reveal. Files may have changed, be inaccessible or have multiple links.') }}</p>
                <div v-for="f in report.files" :key="f.id" class="inline item">
                  <bdi class="grow path truncate" :title="f.name">{{ f.name }}</bdi>
                  <small>{{ stamp(f.modified) }}</small>
                  <span>{{ bytes(f.bytes) }}</span>
                  <button class="icon" :disabled="!!pending" :aria-label="t('在访达中显示','Reveal in Finder')+' '+f.name" @click="run('reveal',()=>api.revealUsageFile(scan.id,f.id))"><FolderOpen/></button>
                </div>
              </section>
            </div>
          </div>
        </div>
      </template>
      <div v-else class="empty">
        <h2>{{ total ? t('需要更新占用明细','Refresh the breakdown') : t('没有占用磁盘空间的文件','No disk allocation') }}</h2>
        <p v-if="total">{{ t('上次扫描尚未分解目录，重新扫描后即可查看。','This scan predates the breakdown. Scan again to see it.') }}</p>
        <button v-if="total" :disabled="!!pending" @click="rescan">{{ t('重新扫描','Rescan') }}</button>
      </div>
    </div>
  </section>
</template>

<style scoped>
.usage { display:flex; flex-direction:column; min-height:0; flex:1 }
.top { padding:12px var(--gutter); border-bottom:1px solid var(--rule) }
.top h2 { padding-left:10px; border-left:1px solid var(--border) }
.top select { max-width:45% }
.quick { margin-bottom:14px; gap:6px }
.quick button { min-width:0; flex:0 1 auto; font-size:12px }
.quick button[aria-pressed=true] { color:var(--link); background:var(--tint); border-color:transparent }
.quick small { font-size:11px }
.summary { display:grid; grid-template-columns:1fr 1.25fr 1fr; gap:14px; padding:16px; border-radius:13px; background:linear-gradient(105deg,var(--tint),var(--side)) }
.summary strong { display:block; font-size:23px; margin-top:3px; font-variant-numeric:tabular-nums }
.summary small { display:block; white-space:nowrap; text-overflow:ellipsis; overflow:hidden }
.summary div { min-width:0 }
.guide { margin:12px 0; font-size:12px }
.entry + .entry,.files { border-top:1px solid var(--rule) }
.head { width:100%; border:0; box-shadow:none; background:var(--canvas); padding:13px 16px; gap:10px; border-radius:0; text-align:left }
.head small { margin-left:10px; font-weight:400 }
.head[aria-expanded=true] .chevron { transform:rotate(90deg) }
.head strong,.item span { width:80px; text-align:right; font-variant-numeric:tabular-nums }
.bar { width:23%; height:6px; border-radius:4px; background:var(--rule); overflow:hidden }
.bar span { display:block; height:100%; min-width:2px; border-radius:4px }
.detail { padding:0 18px 14px 41px }
.facts,.commands { flex-wrap:wrap; margin-top:9px; gap:7px 14px }
.note { font-size:13px; color:var(--ink) }
.source { margin-top:4px }
.source .path { user-select:text }
.hint { font-size:11px; display:block; margin-top:7px }
.files { padding-top:10px; margin-top:12px; scroll-margin:14px }
.item { border-top:1px solid var(--rule); padding:6px 0; font-size:12px }
.item .path { display:block; color:var(--ink) }
.files > small { display:block; margin:4px 0 8px }
@media(max-width:940px){.quick small{ display:none }.summary{ grid-template-columns:repeat(3,minmax(0,1fr)); gap:10px; padding:12px }.detail{ padding-left:20px }}
</style>
