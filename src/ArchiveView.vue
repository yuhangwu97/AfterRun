<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { Archive, ArrowRight, CheckCircle2, ChevronLeft, ChevronRight, CircleAlert, LoaderCircle, RotateCcw, RotateCw, ShieldCheck, Sparkles } from 'lucide-vue-next'
import { api } from './api'
import { accept, announce, ask, error, pending, question, run, scan, snapshot, syncFailed } from './store'
import { bytes, delta, stamp, t } from './display'

type Group = { files:number; bytes:number; logical:number }
type Action = 'trial'|'pack'|'restore'
type Result = { at:number; operation:Action; files:number; before:number; after:number; reductions?:Record<string,number>; skipped:number; ineffective:number; interrupted:boolean; stopped:boolean; refreshed:boolean; saved:boolean; free_change:number|null }
type Task = {modified:number; groups:Record<string,Group>}
type Plan = { stamp:string; page:number; pages:number; groups:Record<string,Group>; all_groups:Record<string,Group>; tasks:Record<string,Task>; skipped:number; pending:number; history:Result[] }
const props = defineProps<{refreshKey?:number}>()
defineEmits<{archiveAdvice:[]; navigate:[page:number]}>()
const plan = shallowRef<Plan>()
const result = shallowRef<Result>()
const days = ref(7)
const restore = ref(false)
const chosen = ref<string[]>([])
const limitTasks = ref(false)
const taskIds = ref<string[]>([])
const taskLimit = ref(12)
const codex = (id:string) => id==='catalog' || id==='archived'
const taskOnly = computed(()=>chosen.value.length>0 && !chosen.value.some(codex))
const byTask = computed(()=>Object.entries(plan.value?.tasks ?? {}).map(([id,task])=>{
  const part = chosen.value.flatMap(key=>task.groups[key] ? [task.groups[key]!] : [])
  const bytes = part.reduce((a,g)=>a+g.bytes,0)
  return {id, modified:task.modified, part, bytes, files:part.reduce((a,g)=>a+g.files,0)}
}).filter(row=>row.files).sort((a,b)=>b.bytes-a.bytes))
const scopedTasks = computed(()=>byTask.value.filter(row=>taskIds.value.includes(row.id)))
function resetTasks() {
  taskIds.value=[]
  taskLimit.value=12
  result.value=undefined
}
const progress = ref([0,0] as [number,number])
const mode = ref<Action>()
const stopping=ref(false)
let started = 0
const verifying = computed(() => progress.value[0] >= progress.value[1] || !!result.value)
const remaining = computed(() => {
  const [done,total] = progress.value
  if (stopping.value || verifying.value || done<5) return ''
  const elapsed = (performance.now()-started)/1000
  if (elapsed<4) return ''
  const seconds = Math.ceil(elapsed * (total-done) / done)
  if (seconds<60) return t('预计剩余不到 1 分钟','Under a minute left')
  const minutes = Math.ceil(seconds/60)
  return t('约剩 '+minutes+' 分钟','About '+minutes+' min left')
})
async function stop() {
  stopping.value=true
  try {await invoke('stop_archive')} catch(e) {error.value=String(e);stopping.value=false}
}
const captions = computed<Record<string,[string,string]>>(() => ({
  logs:[t('Antigravity · 任务日志','Antigravity · Task logs'),t('只检查闲置任务的运行日志，保留对话正文和数据库。','Idle task logs only. Transcripts and databases stay untouched.')],
  outputs:[t('Antigravity · 步骤输出','Antigravity · Step output'),t('只处理工具生成的 output.txt，跳过截图和交付物。','Only generated output.txt files. Images and deliverables stay intact.')],
  small:[t('Antigravity · 小型日志与输出','Antigravity · Small logs and output'),t('64–128 KiB 的运行日志和步骤输出，逐个核算收益。','Generated logs and step output from 64 to 128 KiB. Savings checked per file.')],
  transcripts:[t('Antigravity · 历史任务文字记录','Antigravity · Task transcripts'),t('含对话正文。只核对闲置至少 7 天的任务，可按任务缩小范围。','Contains conversation text. Review tasks idle for at least 7 days. Narrow by task below.')],
  chunks:[t('Antigravity · 历史记录分块','Antigravity · Transcript chunks'),t('含对话正文。保留原路径和文件结构，文件较多时耗时较长。','Contains conversation text. Files stay in place. Large batches may take time.')],
  catalog:[t('Codex · 插件目录缓存','Codex · Catalog cache'),t('只检查远程目录索引，已安装的插件不受影响。','Only remote catalog indexes. Installed plugins are unaffected.')],
  archived:[t('Codex · 已归档会话','Codex · Archived conversations'),t('含会话正文，建议先退出 Codex。活跃会话始终排除。','Contains chat text. Quit Codex first. Active chats are excluded.')],
}))
const rows = computed(() => Object.entries(plan.value?.groups ?? {}).sort(([,a],[,b])=>b.bytes-a.bytes))
const sum = (groups:Group[]) => groups.reduce((a,g)=>({
  files:a.files+g.files, bytes:a.bytes+g.bytes, logical:a.logical+g.logical,
}),{files:0,bytes:0,logical:0})
const all = computed(() => sum(Object.values(plan.value?.all_groups ?? {})))
const available = computed(() => sum(Object.values(plan.value?.groups ?? {})))
const selected = computed(() => limitTasks.value ? scopedTasks.value.flatMap(row=>row.part)
  : rows.value.filter(([id])=>chosen.value.includes(id)).map(([,g])=>g))
const total = computed(() => selected.value.reduce((n,g)=>n+g.bytes,0))
const logical = computed(() => selected.value.reduce((n,g)=>n+g.logical,0))
const files = computed(() => selected.value.reduce((n,g)=>n+g.files,0))
const latest = computed(() => mode.value ? undefined : result.value ?? (restore.value ? undefined : plan.value?.history[0]))
const stale = ref(false)
const canRun = computed(() => !!plan.value && !stale.value && !pending.value && !question.value
  && !!files.value && !plan.value.pending && (!limitTasks.value || taskOnly.value))
const heading = (a:Action) => a==='trial'?t('试压预计节省','Estimated savings'):a==='restore'?t('还原增加占用','Expansion cost'):t('文件占用减少','Allocation reduced')
const action = (a:Action) => a==='trial'?t('试压','Trial'):a==='restore'?t('还原','Expand'):t('无损压缩','Compress')
const count = (n:number) => n.toLocaleString()+t(' 个文件',n===1?' file':' files')
const savings = (r:Result) => bytes(Math.abs(r.before-r.after))
const finished = computed(() => snapshot.value?.tasks.filter(f => f.finished_at).length ?? 0)
const batchLabel = (p:Plan) => t('第 '+p.page+' 批，共 '+p.pages+' 批','Batch '+p.page+' of '+p.pages)
const preview = (page:number) => invoke<Plan>('archive_preview',{days:days.value,restore:restore.value,page})
let deferred:number|undefined
function load(page=1) {
  if (pending.value || question.value) { deferred=page; return }
  deferred=undefined
  const cleared = chosen.value.length>0 && plan.value?.page!==page
  stale.value=false
  chosen.value=[]
  limitTasks.value=false
  resetTasks()
  plan.value=undefined
  void run('archive-preview',async () => {
    plan.value=await preview(page)
    if(cleared) announce(t('已清空上一批的勾选。请核对本批文件。','Previous selections cleared. Review this batch.'))
  })
}
function turnBatch(offset:-1|1) {
  const current=plan.value
  if (!current || pending.value || question.value) return
  const page=current.page+offset
  if (page>=1 && page<=current.pages) load(page)
}
watch([pending,question],()=>{if(deferred) load(deferred)})
watch(()=>props.refreshKey,()=>{
  if(chosen.value.length) {
    announce(t('已保留勾选。重新分析会清空选择。','Selection kept. Analyzing again will clear it.'))
  } else load(plan.value?.page)
})
watch(()=>scan.value?.id,()=>{
  // In-app compression reads its own fresh plan. An external scan must never
  // silently carry a previous selection over to a different group of files.
  if(pending.value==='archive') return
  if(chosen.value.length) stale.value=true
  else if(plan.value) load(plan.value.page)
})
function change(tab:boolean) {
  if (tab!==restore.value && !pending.value) {restore.value=tab; load()}
}
let removeListener: (()=>void)|undefined
let gone=false
onMounted(async () => {
  load()
  const stop=await listen<[number,number]>('afterrun-archive-progress',e=>{
    if(!mode.value) return
    if(!e.payload[0]) started=performance.now()
    progress.value=e.payload
  })
  if(gone)stop()
  else removeListener=stop
})
onUnmounted(()=>{gone=true;removeListener?.()})
async function execute(operation:Action) {
  const current=plan.value
  if (!current || !canRun.value) return
  const tasks=limitTasks.value ? scopedTasks.value.map(row=>row.id) : []
  if(limitTasks.value && !tasks.length) return
  const groups=chosen.value.filter(key=>!limitTasks.value || tasks.some(id=>current.tasks[id]?.groups[key]))
  const sensitive=groups.some(g=>['archived','transcripts','chunks'].includes(g))
  const summary=groups.map(k=>captions.value[k]?.[0]).join(' · ')+'\n'
    +(current.pages>1?batchLabel(current)+' · ':'')+count(files.value)+' · '+bytes(total.value)
    +(tasks.length?' · '+t(tasks.length+' 个指定任务',tasks.length+' selected tasks'):'')
    +(sensitive?'\n'+t('所选资料包含会话正文。请先退出相关工具，确认保留可用备份。','Includes conversation text. Quit the source tool first and keep a separate backup.'):'')
  const detail=operation==='trial'?t('仅在私有临时目录创建、校验和移除压缩副本。不会替换原件，也不会释放空间。','Private copies are compressed, checked and removed. No originals change and no space is reclaimed.')
    :t('逐个校验内容后原位替换。保留路径、内容、权限和修改时间，文件标识和创建时间可能变化。占用中或已变化的文件会跳过。','Files are replaced after verification. Path, bytes, permissions and modification time stay the same. Identity and creation time can change. Busy or changed files are skipped.')
  if(!await ask({
    title:action(operation)+t('所选文件？',' selected files?'),
    description:summary+'\n\n'+detail+'\n'+t('仅在本机读取内容，不发送给模型。请保持应用运行。','Contents stay on this Mac. Keep AfterRun running.'),
    confirm:action(operation),caution:operation!=='trial',
  }))return
  if (plan.value!==current || !canRun.value) return
  started=performance.now()
  progress.value=[0,files.value]
  stopping.value=false
  mode.value=operation
  await run('archive',async()=>{
    result.value=undefined
    const request={stamp:current.stamp,page:current.page,days:days.value,groups,tasks,operation,confirm:true}
    const response=await invoke<Result>('archive_run',{request})
    result.value=response
    if(operation!=='trial'){
      chosen.value=[]
      taskIds.value=[]
      taskLimit.value=12
      limitTasks.value=false
      plan.value=undefined
      try{ accept(await api.state()) }catch{ syncFailed.value=true }
      plan.value=await preview(1)
      if(current.page>1) announce(t('清单已更新，已回到第 1 批。','Inventory refreshed. Back at batch 1.'))
    }
  })
  mode.value=undefined
}
</script>

<template>
  <section class="scroll">
    <div class="inline top">
      <div class="segments">
        <button :aria-pressed="!restore" :disabled="!!pending" @click="change(false)">{{ t('压缩归档','Compress') }}</button>
        <button :aria-pressed="restore" :disabled="!!pending" @click="change(true)">{{ t('还原文件','Expand') }}</button>
      </div>
      <select v-if="!restore" class="end" :aria-label="t('闲置时间','Idle time')" :disabled="!!pending" v-model.number="days" @change="load()">
        <option v-for="n in [2,7,14,30]" :key="n" :value="n">{{ t(n+' 天未改动','Unchanged for '+n+' days') }}</option>
      </select>
      <button :class="{end:restore}" :disabled="!!pending" @click="load(plan?.page)"><RotateCw :class="{spin:pending==='archive-preview'}"/>{{t('重新分析','Analyze again')}}</button>
    </div>
    <div class="panel hero">
      <div class="inline">
        <div class="grow">
          <h2>{{restore?t('恢复为普通文件','Return to uncompressed files'):t('文件留在原处，减少磁盘占用','Save space and keep files in place')}}</h2>
          <p>{{restore?t('只列出收工压缩且身份匹配的文件。还原会占用更多空间。','Only matching files compressed by AfterRun are listed. Expansion uses more space.'):t('用 macOS 透明压缩保留原路径和内容。先试压，确认节省量后再决定。','Keep paths and contents with macOS compression. Try a preview before committing.') }}</p>
        </div>
        <button v-if="!restore && scan" :disabled="!!pending" @click="$emit('archiveAdvice')"><Sparkles/>{{t('AI 排序','AI priorities')}}</button>
      </div>
      <div class="numbers" v-if="restore && plan && all.files">
        <div><small>{{t('全部可还原','All eligible files')}}</small><strong>{{count(all.files)}}</strong></div>
        <div><small>{{t('当前总占用','Total allocated')}}</small><strong>{{bytes(all.bytes)}}</strong></div>
        <div><small>{{t('还原后逻辑大小','Uncompressed size')}}</small><strong>{{bytes(all.logical)}}</strong></div>
      </div>
      <div v-if="latest" class="receipt">
        <strong>{{result?t('本次','Current · '):t('上次','Last · ')}}{{action(latest.operation)}}</strong>
        <small>{{stamp(latest.at,true)}}</small>
      </div>
      <div class="numbers" v-if="latest">
        <div><small>{{ heading(latest.operation) }}</small><strong :class="{good:latest.operation!=='restore' && latest.before>latest.after}">{{savings(latest)}}</strong></div>
        <div><small>{{latest.operation==='trial'?t('试压前后','Trial sizes'):t('处理前后','Before and after')}}</small><strong>{{bytes(latest.before)}} → {{bytes(latest.after)}}</strong></div>
        <div><small>{{t('整盘可用空间变化','Volume free change')}}</small><strong>{{latest.free_change===null?'—':delta(latest.free_change)}}</strong></div>
      </div>
      <small v-if="latest" class="note">
        {{ count(latest.files) }}
        <template v-if="latest.ineffective"> · {{t('节省不足，保留原件 ','Too little saved, kept originals ')}}{{latest.ineffective}}</template>
        <template v-if="latest.skipped"> · {{t('检查未通过，跳过 ','Skipped after checks ')}}{{latest.skipped}}</template>
        · {{latest.operation==='trial'?t('原件未变，尚未释放空间。','Originals unchanged. No space freed.'):t('整盘变化也受快照、共享数据和其他程序影响。','Snapshots, shared blocks and other apps affect free space.')}}
      </small>
      <details v-if="latest?.reductions && Object.keys(latest.reductions).length" class="changes">
        <summary>{{t('各分类占用变化','Changes by category')}}</summary>
        <div v-for="(n,key) in latest.reductions" :key="key" class="inline"><span>{{captions[key]?.[0]}}</span><b class="end">{{delta(latest.operation==='restore'?n:-n)}}</b></div>
      </details>
      <p v-if="latest?.stopped">{{t('已按要求停止，以上仅统计已处理的文件。','Stopped at your request. Figures cover processed files only.')}}</p>
      <p v-if="latest?.interrupted || plan?.pending" class="warning">{{t('操作中断。请检查剩余空间和收工数据目录内的 archive-stage，保留待核对的副本。','Interrupted. Check free space and archive-stage in the app data folder. Keep any remaining copies.')}}</p>
      <p v-if="latest && latest.operation!=='trial' && (!latest.saved || (latest.files>0 && !latest.refreshed))" class="warning">{{t('记录或扫描未完成，请重新扫描核对。','Recording or rescan incomplete. Rescan to verify.')}}</p>
    </div>
    <p v-if="stale" class="inline warning" role="status"><CircleAlert/>{{t('扫描记录已更新。请重新分析，再核对要处理的文件。','The scan changed. Analyze again and review the new files.')}}</p>
    <div v-if="plan && rows.length">
      <div class="section-title">
        <h2>{{restore?t('选择要还原的类别','Choose categories to expand'):t('按类别核对','Review by category')}}</h2>
        <small>{{t('本批 ','This batch · ')}}{{count(available.files)}} · {{bytes(available.bytes)}}</small>
      </div>
      <div v-if="plan.pages>1" class="batch">
        <div class="inline pager">
          <span v-if="!restore" class="grow">{{t('全部候选 ','All candidates · ')}}{{count(all.files)}} · {{bytes(all.bytes)}}</span>
          <span v-else class="grow">{{t('本批还原后 ','This batch expanded · ')}}{{bytes(available.logical)}}</span>
          <div class="inline">
            <button :disabled="!!pending || plan.page<=1" @click="turnBatch(-1)"><ChevronLeft/>{{t('上一批','Previous')}}</button>
            <strong aria-live="polite">{{batchLabel(plan)}}</strong>
            <button :disabled="!!pending || plan.page>=plan.pages" @click="turnBatch(1)">{{t('下一批','Next')}}<ChevronRight/></button>
          </div>
        </div>
        <small>{{t('每批最多 2,000 个文件。同一任务可能跨批，切换批次会清空勾选。','Up to 2,000 files per batch. A task can span batches. Switching clears selections.')}}</small>
      </div>
      <div class="panel list">
        <label class="row" v-for="[id,row] in rows" :key="id">
          <input type="checkbox" :value="id" :disabled="!!pending || (limitTasks && codex(id))" v-model="chosen" @change="resetTasks">
          <span class="item-text grow"><strong>{{captions[id]?.[0]}}</strong><small>{{captions[id]?.[1]}}</small></span>
          <span class="right"><b>{{bytes(row.bytes)}}</b><small>{{count(row.files)}}</small></span>
        </label>
      </div>
      <div v-if="taskOnly || limitTasks" class="panel list task-picker">
        <label class="row"><input type="checkbox" v-model="limitTasks" :disabled="!!pending" @change="resetTasks">
          <span class="item-text"><strong>{{t('仅处理指定的 Antigravity 任务','Limit to selected Antigravity tasks')}}</strong>
            <small>{{t('本批 '+byTask.length+' 个任务。编号仅供本机核对，时间取数据库与候选文件中较晚的修改时间。','Tasks in this batch · '+byTask.length+'. Local IDs and latest database or candidate modification times.')}}</small>
            <small v-if="limitTasks">{{t('仅处理本批勾选的任务。取消任务限制后才能选择 Codex。','Only checked tasks in this batch. Turn off the task limit to select Codex.')}}</small>
          </span>
        </label>
        <template v-if="limitTasks">
          <label v-for="task in byTask.slice(0,taskLimit)" :key="task.id" class="row">
            <input type="checkbox" :value="task.id" v-model="taskIds" :disabled="!!pending" @change="result=undefined">
            <span class="item-text grow"><strong>{{stamp(task.modified)}}</strong><small>{{task.id}}</small></span>
            <span class="right"><b>{{bytes(task.bytes)}}</b><small>{{count(task.files)}}</small></span>
          </label>
          <button v-if="byTask.length>taskLimit" class="link" @click="taskLimit+=24">{{t('显示更多任务','Show more tasks')}}</button>
        </template>
      </div>
      <small v-if="!restore && days<7" class="note">{{t('历史任务文字记录和分块仅在 7 天及以上的方案中列出。','Task transcripts and chunks require a window of at least 7 days.')}}</small>
    </div>
    <div v-else-if="plan" class="inline zero"><CheckCircle2 class="good"/><span>{{restore?t('当前没有符合还原条件的文件。','No matching compressed files.'):t('当前范围内没有适合压缩的旧文件。','No old files suitable for compression in this range.')}}</span></div>
    <p v-else-if="!mode" class="inline zero"><LoaderCircle v-if="pending" class="spin"/>{{pending?t('正在核对本机文件元数据…','Checking metadata on this Mac…'):t('请重新分析。','Analyze again to retry.')}}</p>
    <p class="policy"><ShieldCheck/>{{t('保护数据库、活跃会话、图片和项目。只核对已知目录，单个文件 64 KiB 至 256 MiB。压缩和还原都需要确认。','Databases, active chats, images and projects stay protected. Known folders only, 64 KiB to 256 MiB. Each action requires approval.')}}</p>
    <small v-if="plan?.skipped">{{t('未纳入的活跃、受保护或不可读目录 · ','Active, protected or unreadable folders excluded · ')}}{{plan.skipped}}</small>
    <button class="link tasks" @click="$emit('navigate',6)">{{t('查看已结束的临时任务','Review finished task folders')}} · {{finished}}<ArrowRight/></button>
    <details v-if="plan?.history.length" class="past">
      <summary>{{t('最近归档记录','Recent activity')}}</summary>
      <div class="row" v-for="(r,i) in plan.history" :key="i"><small>{{stamp(r.at)}}</small><span>{{action(r.operation)}} · {{count(r.files)}}</span><strong class="end">{{heading(r.operation)}} {{savings(r)}}</strong></div>
    </details>
  </section>
  <footer class="action-bar">
    <div v-if="mode" class="working">
      <strong class="inline"><LoaderCircle class="spin"/>{{action(mode)}} · {{progress[0]}} / {{progress[1]}}</strong>
      <span v-if="verifying" role="status">{{t('正在复核','Verifying')}}</span>
      <span v-else-if="remaining">{{remaining}}</span>
      <button v-if="!verifying" class="end" :disabled="stopping" @click="stop">{{stopping?t('处理完当前文件后停止…','Stopping after this file…'):t('停止处理','Stop')}}</button>
      <progress v-if="verifying" :aria-label="t('正在复核','Verifying')"/>
      <progress v-else :value="progress[0]" :max="progress[1]" :aria-label="action(mode)"/>
    </div>
    <template v-else>
      <div class="grow"><strong>{{t('本批已选 ','Selected here · ')}}{{count(files)}} · {{bytes(total)}}</strong>
        <small>{{restore?t('还原后逻辑大小 ','Expanded size ')+bytes(logical):t('候选占用不等于可释放容量','Selected size is not the amount saved')}}</small>
      </div>
      <button v-if="!restore" :disabled="!canRun" @click="execute('trial')">{{t('先试压','Try first')}}</button>
      <button class="primary" :disabled="!canRun" @click="execute(restore?'restore':'pack')">
        <RotateCcw v-if="restore"/><Archive v-else/>{{restore?t('还原所选','Expand selected'):t('压缩所选','Compress selected')}}
      </button>
    </template>
  </footer>
</template>

<style scoped>
.top { flex-wrap:wrap; margin-bottom:16px }
.hero { background:linear-gradient(110deg,var(--tint),var(--raised)); padding:17px 19px; border-color:color-mix(in srgb,var(--blue) 13%,var(--rule)) }
.hero p { margin-top:5px }
.receipt { display:flex; gap:10px; align-items:baseline; border-top:1px solid var(--rule); margin-top:12px; padding-top:10px; font-size:13px }
.receipt + .numbers { margin-top:7px }
.numbers { display:grid; grid-template-columns:1fr 1.4fr 1fr; gap:10px; margin-top:15px }
.numbers strong { display:block; margin-top:2px; font-size:17px; letter-spacing:-.03em }
.note { display:block; margin-top:9px }
.changes { margin-top:8px; font-size:12px }
.changes summary { color:var(--link) }
.changes div { margin-top:5px }
.list { padding:0 16px }
.task-picker { margin-top:12px; max-height:310px; overflow:auto }
.batch { margin-bottom:10px; font-size:12px; line-height:1.5 }
.pager,.section-title { flex-wrap:wrap }
.pager { margin-bottom:5px }
.pager .grow { flex:1 0 auto }
.pager strong { font-weight:550; font-variant-numeric:tabular-nums }
.pager button { padding-inline:8px }
.row { padding:13px 0; gap:12px }
.right { text-align:right }
.right small { display:block }
.policy { margin-top:17px; font-size:12px }
.policy svg { width:15px; height:15px; margin-right:6px; vertical-align:-3px; color:var(--green) }
.working { display:flex; align-items:center; flex-wrap:wrap; gap:7px 12px; width:100%; font-variant-numeric:tabular-nums }
.working span { color:var(--dim); font-size:12px }
.working svg { width:16px; height:16px }
.zero,.past { margin-top:17px }
.zero svg { width:18px }
progress { width:100%; height:8px }
.tasks { display:flex; padding-inline:0; margin-top:7px }
.past summary { font-weight:600 }
@media(max-width:920px){ .numbers strong { font-size:14px } .hero {padding:13px} }
</style>
