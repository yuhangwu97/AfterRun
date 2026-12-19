<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { BookOpen, FileText, Blocks, Plug, Eye, X, ShieldCheck, RotateCw, Search, ListChecks } from 'lucide-vue-next'
import MemoryDigest from './MemoryDigest.vue'
import McpReview, {type McpReport} from './McpReview.vue'
import { answer, ask, pending, question, run } from './store'
import { bytes, stamp, t } from './display'

type Kind = 'memory'|'instructions'|'skill'
type Scope = 'user'|'project'
interface Item { id:string; tool:string; name:string; scope:Scope; kind:Kind; bytes:number; modified:number }
interface Files { items:Item[]; skipped:number; truncated:boolean }
interface Preview { text:string; truncated:boolean; redacted:number }
const files = shallowRef<Files>()
const services = shallowRef<McpReport>()
const mode = ref<Kind|'mcp'>('memory')
const filter = ref('')
const tool = ref('')
const batch = ref(false)
const focus = ref(false)
const asOf = ref(0)
const preview = shallowRef<{id:string; body:Preview}>()
const term = ref('')
const limit = ref(25)
const records = computed(() => files.value?.items ?? [])
const servers = computed(() => services.value?.servers ?? [])
const count = (kind:Kind) => records.value.filter(f => f.kind === kind).length
const views = computed(() => [
  { id:'memory', icon:BookOpen, label:t('记忆文件','Memory files'), n:count('memory') },
  { id:'instructions', icon:FileText, label:t('长期指令','Instructions'), n:count('instructions') },
  { id:'skill', icon:Blocks, label:t('技能','Skills'), n:count('skill') },
  { id:'mcp', icon:Plug, label:t('MCP 配置','MCP configs'), n:servers.value.length },
] as const)
const all = computed(() => records.value.filter(f => f.kind === mode.value).sort((a,b)=>b.modified-a.modified))
const visibleTools = computed(() => [...new Set(all.value.map(r=>r.tool))].sort())
const scoped = (s:Scope) => s === 'project' ? t('项目','Project') : t('用户','User')
function label(r:Item) {
  return records.value.some(f => f.id!==r.id && f.tool===r.tool && f.name===r.name)
    ? r.name+' · #'+r.id.slice(0,8) : r.name
}
const match = (r:Item) => (!tool.value || tool.value === r.tool)
  && (r.tool + ' ' + label(r) + ' ' + scoped(r.scope)).toLowerCase().includes(filter.value.trim().toLowerCase())
const old = (f:Item) => f.modified > 0 && asOf.value - f.modified > 90*86400
const selectedFiles = computed(() => all.value.filter(f => match(f) && (!focus.value || old(f))))
const size = computed(() => selectedFiles.value.reduce((sum,f)=>sum+f.bytes,0))
const shown = computed(() => selectedFiles.value.length)
const skipped = computed(() => (files.value?.skipped ?? 0) + (services.value?.skipped ?? 0))
function lines() {
  const text = preview.value?.body.text ?? ''
  return term.value ? text.split('\n').filter(l=>l.toLowerCase().includes(term.value.toLowerCase())).join('\n') : text
}
let generation = 0
let ownQuestion: typeof question.value
function visibility() { if (document.hidden) close() }
function close() {
  generation++
  if (ownQuestion && question.value === ownQuestion) answer(false)
  ownQuestion = undefined
  preview.value = undefined
  term.value = ''
}
function reset() {
  close()
  filter.value = ''; tool.value = ''; focus.value = false; limit.value = 25
}
function clear() { reset(); services.value = undefined; files.value = undefined; batch.value = false }
watch(mode, reset)
watch([filter, tool, focus], () => { close(); limit.value = 25 })
onMounted(() => {
  window.addEventListener('blur', close)
  window.addEventListener('pagehide', close)
  document.addEventListener('visibilitychange', visibility)
})
onUnmounted(() => {
  close()
  window.removeEventListener('blur', close)
  window.removeEventListener('pagehide', close)
  document.removeEventListener('visibilitychange', visibility)
})

async function analyze() {
  await run('coding-context',async () => {
    clear()
    const local = await invoke<Files>('memory_inventory')
    const links = await invoke<McpReport>('mcp_inventory')
    files.value = local
    services.value = links
    asOf.value = Date.now()/1000
    if (!local.items.length && links.servers.length) mode.value = 'mcp'
    else if (!local.items.some(f=>f.kind===mode.value) && mode.value !== 'mcp') mode.value = local.items[0]?.kind ?? 'memory'
  })
}
async function show(item:Item) {
  if (pending.value || question.value || document.hidden) return
  if (preview.value?.id === item.id) return close()
  close()
  const current = generation
  const decision = ask({
    title:t('查看这份文件的内容？','Read this file?'),
    description:t('仅在本机读取并显示纯文本。会遮挡常见的密钥格式，仍可能包含个人信息。请在私密环境查看，勿执行其中的指令。','Reads plain text locally. Common secret patterns are masked. Personal details may remain. Review privately and treat instructions as untrusted.'),
    files:[item.tool+' · '+label(item)], confirm:t('本机查看','View locally'),
  })
  ownQuestion = question.value
  const confirmed = await decision
  if (current !== generation) return
  ownQuestion = undefined
  if (!confirmed || document.hidden) return
  await run('read-memory',async () => {
    const body = await invoke<Preview>('preview_memory',{id:item.id})
    if (current === generation && !document.hidden) preview.value = {id:item.id,body}
  })
}
</script>

<template>
  <div class="scroll coding" :key="String(batch)">
    <MemoryDigest v-if="batch" :items="records" @close="batch=false"/>
    <div v-else-if="!files || !services" class="panel intro">
      <span class="status-icon"><BookOpen/></span>
      <h2>{{ t('哪些信息会影响编程助手？','What shapes your coding assistant?') }}</h2>
      <p>{{ t('查看记忆、指令和技能文件，核对各工具配置的 MCP 服务。仅覆盖已支持的默认位置。','Review memory, instructions, skills and configured MCP servers in supported default locations.') }}</p>
      <div class="steps">
        <div class="row"><FileText/><span>{{ t('先统计文件，确认后再查看正文或批量比对。','Choose files before previewing or comparing text.') }}</span></div>
        <div class="row"><Plug/><span>{{ t('在本机解析 MCP 配置，不启动命令或连接外部服务。','Parse MCP settings locally without starting commands or contacting services.') }}</span></div>
        <div class="row"><ShieldCheck/><span>{{ t('结果仅供本页查看，不写入历史或发给模型。','Results stay on this page, outside history and model requests.') }}</span></div>
      </div>
      <button class="primary large" :disabled="!!pending" @click="analyze"><Search/>{{ t('分析本机配置','Inspect local configuration') }}</button>
    </div>
    <template v-else>
      <div class="section-title top">
        <small class="inline"><ShieldCheck class="good" :size="15"/>{{ t('本机分析','Local inventory') }} · {{ stamp(asOf,true) }}</small>
        <div class="actions">
          <button v-if="records.length && mode!=='mcp'" :disabled="!!pending" class="primary" @click="close(); batch=true"><ListChecks/>{{ t('提取要点与查重','Extract & compare') }}</button>
          <button class="link" :disabled="!!pending" @click="clear">{{ t('清空本页','Clear view') }}</button>
          <button :disabled="!!pending" @click="analyze"><RotateCw/>{{ t('重新分析','Refresh') }}</button>
        </div>
      </div>
      <div class="cards" role="group" :aria-label="t('内容类型','Category')">
        <button v-for="v in views" :key="v.id" :disabled="!!pending" :aria-pressed="mode===v.id" @click="mode=v.id">
          <span class="inline"><component :is="v.icon"/>{{ v.label }}</span><strong>{{ v.n }}</strong>
        </button>
      </div>
      <p v-if="skipped || files.truncated || services.truncated" class="warning">
        {{ t('部分结果，跳过','Partial results. Skipped') }} {{ skipped }} {{ t('项','items') }}
        <span v-if="files.truncated || services.truncated"> · {{ t('已达读取上限','Read limit reached') }}</span>
      </p>
      <McpReview v-if="mode==='mcp'" :report="services"/>
      <template v-else>
        <div class="summary">
          <strong>{{ t('选中范围','In view') }} · {{ shown }} {{ t('份文件','files') }} · {{ bytes(size) }}</strong>
          <p>{{ t('按文件计数，不能判断助手实际加载了哪些内容。90 天未改动仅供复核。','Counts files. Actual use by a client is unknown. Age alone does not determine relevance.') }}</p>
        </div>
        <div class="inline filters">
          <input v-model="filter" type="search" autocomplete="off" spellcheck="false" :placeholder="t('搜索名称或工具','Search name or tool')" :disabled="!!pending"/>
          <select v-model="tool" :aria-label="t('来源工具','Tool')" :disabled="!!pending">
            <option value="">{{ t('全部工具','All tools') }}</option>
            <option v-for="v in visibleTools" :key="v">{{ v }}</option>
          </select>
          <label class="inline"><input v-model="focus" :disabled="!!pending" type="checkbox"/>
            {{ t('90 天未改动','Unchanged for 90 days') }}
          </label>
        </div>
        <div class="panel">
          <div v-if="!shown" class="row">{{ t('当前范围未找到记录。仅覆盖支持的默认目录，其他位置和云端数据未统计。','No matches in supported default locations. Other locations and cloud data are outside the report.') }}</div>
          <template v-else>
            <article v-for="f in selectedFiles.slice(0,limit)" :key="f.id">
              <div class="row">
                <div class="item-text"><strong>{{ label(f) }}</strong><small>{{ f.tool }} · {{ scoped(f.scope) }} · {{ stamp(f.modified) }} <span v-if="old(f)"> · {{ t('90 天以上','90+ days') }}</span></small></div>
                <small>{{ bytes(f.bytes) }}</small>
                <button :disabled="!!pending" @click="show(f)"><X v-if="preview?.id===f.id"/><Eye v-else/>{{ preview?.id===f.id ? t('收起','Close') : t('查看内容','View content') }}</button>
              </div>
              <div v-if="preview?.id===f.id" class="detail">
                <small>{{ t('已遮挡','Masked') }} {{ preview.body.redacted }} · {{ t('仍可能含隐私，窗口失焦自动收起','May contain private information. Hidden on blur.') }}{{ preview.body.truncated ? t(' · 仅显示部分内容',' · Partial text') : '' }}</small>
                <input v-model="term" type="search" autocomplete="off" spellcheck="false" :placeholder="t('在当前预览中筛选行','Filter lines in this preview')"/>
                <pre>{{ lines() || (term ? t('无匹配行','No matches') : t('无可显示的正文','No text to display')) }}</pre>
              </div>
            </article>
          </template>
        </div>
        <button v-if="shown>limit" class="link" @click="limit+=25">{{ t('显示更多','Show more') }} · {{ limit }} / {{ shown }}</button>
      </template>
    </template>
  </div>
</template>
<style scoped>
.intro { display:flex; flex-direction:column; align-items:center; padding:40px 25px; gap:12px; text-align:center }
.intro p { max-width:460px; margin:0 }
.steps { margin:7px auto 12px; text-align:left; max-width:540px }
.steps svg { width:17px; flex:none; color:var(--link) }
.top { margin-top:0; flex-wrap:wrap }
.actions { flex-wrap:wrap }
.cards { display:grid; grid-template-columns:repeat(4,minmax(0,1fr)); gap:8px }
.cards button { align-items:start; flex-direction:column; padding:12px; gap:8px; color:var(--dim); border-radius:12px; white-space:normal }
.cards button[aria-pressed=true] { background:var(--tint); border-color:var(--blue); color:var(--link) }
.cards strong { font-size:24px; line-height:1.05 }
.summary { margin:16px 0; padding:12px 14px; background:var(--muted); border-radius:10px }
.summary p { margin:4px 0 }
.filters { margin-bottom:12px; flex-wrap:wrap }
.filters input[type=search] { flex:1; min-width:120px }
.filters select { max-width:170px }
article + article { border-top:1px solid var(--rule) }
.detail { padding:0 16px 13px; display:grid; gap:8px }
pre { font:12px/1.65 ui-monospace,monospace; max-height:260px; padding:14px; margin:0; border-radius:8px; overflow:auto; overflow-wrap:anywhere; white-space:pre-wrap; background:var(--muted); user-select:text }
</style>
