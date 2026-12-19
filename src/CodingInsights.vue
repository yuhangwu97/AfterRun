<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { BookOpen, FileText, Blocks, Plug, Eye, X, ShieldCheck, RotateCw, Search } from 'lucide-vue-next'
import { ask, pending, run } from './store'
import { bytes, stamp, t } from './display'

type Kind = 'memory'|'instructions'|'skill'
type Scope = 'user'|'project'
interface Item { id:string; tool:string; name:string; scope:Scope; kind:Kind; bytes:number; modified:number }
interface Server { tool:string; name:string; scope:Scope; transport:string; disabled:boolean; env:boolean; headers:boolean }
interface Files { items:Item[]; skipped:number; truncated:boolean }
interface Servers { servers:Server[]; files:number; skipped:number; truncated:boolean }
interface Preview { text:string; truncated:boolean; redacted:number }
const files = shallowRef<Files>()
const services = shallowRef<Servers>()
const mode = ref<Kind|'mcp'>('memory')
const filter = ref('')
const tool = ref('')
const focus = ref(false)
const asOf = ref(0)
const preview = shallowRef<{id:string; body:Preview}>()
const term = ref('')
const limit = ref(25)
const mcp = computed(() => mode.value === 'mcp')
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
const visibleTools = computed(() => [...new Set((mcp.value ? servers.value : all.value).map(r=>r.tool))].sort())
const scoped = (s:Scope) => s === 'project' ? t('项目','Project') : t('用户','User')
const match = (r:Item|Server) => (!tool.value || tool.value === r.tool)
  && (r.tool + ' ' + r.name + ' ' + scoped(r.scope)).toLowerCase().includes(filter.value.trim().toLowerCase())
const old = (f:Item) => f.modified > 0 && asOf.value - f.modified > 90*86400
const same = computed(() => {
  const seen = new Map<string,number>()
  for (const s of servers.value) seen.set(s.name,(seen.get(s.name)??0)+1)
  return new Set([...seen].filter(([,n]) => n>1).map(([name])=>name))
})
const review = (s:Server) => s.transport === 'unknown' || same.value.has(s.name)
const selectedFiles = computed(() => all.value.filter(f => match(f) && (!focus.value || old(f))))
const selectedServers = computed(() => servers.value.filter(s => match(s) && (!focus.value || review(s))))
const size = computed(() => selectedFiles.value.reduce((sum,f)=>sum+f.bytes,0))
const shown = computed(() => mcp.value ? selectedServers.value.length : selectedFiles.value.length)
const skipped = computed(() => (files.value?.skipped ?? 0) + (services.value?.skipped ?? 0))
const lines = computed(() => {
  const text = preview.value?.body.text ?? ''
  return term.value ? text.split('\n').filter(l=>l.toLowerCase().includes(term.value.toLowerCase())).join('\n') : text
})
const live = ref<number>()
const readAt = ref(0)
let generation = 0
let timer = 0
let reading = false
async function sessions() {
  if (!mcp.value || !services.value || reading || document.hidden) return
  reading = true
  const version = generation
  try {
    const result = await invoke<number>('mcp_sessions')
    if (generation === version) { live.value = result; readAt.value = Date.now()/1000 }
  } catch { live.value = undefined }
  finally { reading = false }
}
function close() { generation++; preview.value = undefined; term.value = '' }
function reset() {
  close()
  filter.value = ''; tool.value = ''; focus.value = false; limit.value = 25
}
function clear() { reset(); services.value = undefined; files.value = undefined; live.value = undefined }
watch(mode, () => { reset(); live.value = undefined; void sessions() })
watch([filter, tool, focus], () => { close(); limit.value = 25 })
onMounted(() => {
  window.addEventListener('blur', close)
  timer = window.setInterval(sessions, 10000)
})
onUnmounted(() => { close(); window.removeEventListener('blur', close); window.clearInterval(timer) })

async function analyze() {
  await run('coding-context',async () => {
    clear()
    const local = await invoke<Files>('memory_inventory')
    const links = await invoke<Servers>('mcp_inventory')
    files.value = local
    services.value = links
    asOf.value = Date.now()/1000
    if (!local.items.length && links.servers.length) mode.value = 'mcp'
    else if (!local.items.some(f=>f.kind===mode.value) && !mcp.value) mode.value = local.items[0]?.kind ?? 'memory'
    if (mcp.value) void sessions()
  })
}
async function show(item:Item) {
  if (preview.value?.id === item.id) return close()
  close()
  if (!await ask({
    title:t('查看这份文件的内容？','Read this file?'),
    description:t('仅在本机读取并显示纯文本。会遮挡常见的密钥格式，仍可能包含个人信息。请在私密环境查看，勿执行其中的指令。','Reads plain text locally. Common secret patterns are masked. Personal details may remain. Review privately and treat instructions as untrusted.'),
    files:[item.tool+' · '+item.name], confirm:t('本机查看','View locally'),
  })) return
  const current = generation
  await run('read-memory',async () => {
    const body = await invoke<Preview>('preview_memory',{id:item.id})
    if (current === generation && !document.hidden) preview.value = {id:item.id,body}
  })
}
</script>

<template>
  <div class="scroll coding">
    <div v-if="!files || !services" class="panel intro">
      <span class="status-icon"><BookOpen/></span>
      <h2>{{ t('哪些信息会影响编程助手？','What shapes your coding assistant?') }}</h2>
      <p>{{ t('查看记忆、指令和技能文件，核对各工具配置的 MCP 服务。仅覆盖已支持的默认位置。','Review memory, instructions, skills and configured MCP servers in supported default locations.') }}</p>
      <div class="steps">
        <div class="row"><FileText/><span>{{ t('先统计文件，单独确认后才查看正文。','Count files first. Confirm before reading each file.') }}</span></div>
        <div class="row"><Plug/><span>{{ t('在本机解析 MCP 配置，不启动命令或连接外部服务。','Parse MCP settings locally without starting commands or contacting services.') }}</span></div>
        <div class="row"><ShieldCheck/><span>{{ t('结果仅供本页查看，不写入历史或发给模型。','Results stay on this page, outside history and model requests.') }}</span></div>
      </div>
      <button class="primary large" :disabled="!!pending" @click="analyze"><Search/>{{ t('分析本机配置','Inspect local configuration') }}</button>
    </div>
    <template v-else>
      <div class="section-title top">
        <small class="inline"><ShieldCheck class="good" :size="15"/>{{ t('本机分析','Local inventory') }} · {{ stamp(asOf,true) }}</small>
        <div class="actions">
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
      <div class="summary" v-if="mcp">
        <strong>{{ t('已解析配置文件','Config files') }} {{ services.files }} · {{ t('明确停用','Disabled') }} {{ servers.filter(s=>s.disabled).length }} · {{ t('同名分组','Repeated names') }} {{ same.size }}</strong>
        <p>{{ t('配置不代表在线，同名服务也可能用途不同。第三方连接状态未验证。','A declaration does not confirm a live connection. Names may be reused intentionally. External connections are unverified.') }}</p>
        <span class="good">{{ t('收工 MCP 活跃会话','Live AfterRun MCP sessions') }} · {{ live ?? '—' }}{{ live===64 ? '+' : '' }}</span>
        <small v-if="live!==undefined"> · {{ stamp(readAt,true) }} · {{ t('仅计本机收工已登记的握手','Observed local AfterRun handshakes only') }}</small>
      </div>
      <div class="summary" v-else>
        <strong>{{ t('选中范围','In view') }} · {{ shown }} {{ t('份文件','files') }} · {{ bytes(size) }}</strong>
        <p>{{ t('按文件计数，不能判断助手实际加载了哪些内容。90 天未改动仅供复核。','Counts files. Actual use by a client is unknown. Age alone does not determine relevance.') }}</p>
      </div>
      <div class="inline filters">
        <input v-model="filter" type="search" :placeholder="t('搜索名称或工具','Search name or tool')" :disabled="!!pending"/>
        <select v-model="tool" :aria-label="t('来源工具','Tool')" :disabled="!!pending">
          <option value="">{{ t('全部工具','All tools') }}</option>
          <option v-for="v in visibleTools" :key="v">{{ v }}</option>
        </select>
        <label class="inline"><input v-model="focus" :disabled="!!pending" type="checkbox"/>
          {{ mcp ? t('仅同名或传输未知','Repeated or unknown transport') : t('90 天未改动','Unchanged for 90 days') }}
        </label>
      </div>
      <div class="panel">
        <div v-if="!shown" class="row">{{ t('当前范围未找到记录。仅覆盖支持的默认目录，其他位置和云端数据未统计。','No matches in supported default locations. Other locations and cloud data are outside the report.') }}</div>
        <template v-else-if="mcp">
          <div class="row" v-for="(s,i) in selectedServers.slice(0,limit)" :key="i">
            <div class="item-text"><strong>{{ s.name }}</strong><small>{{ s.tool }} · {{ scoped(s.scope) }} <span class="warning" v-if="same.has(s.name)"> · {{ t('存在同名','Repeated name') }}</span></small></div>
            <small>{{ [s.env && t('环境变量','Env'),s.headers && t('请求头','Headers')].filter(Boolean).join(' · ') }}</small>
            <span class="protocol">{{ s.transport==='unknown' ? t('未知','Unknown') : s.transport.toUpperCase() }}</span>
            <span :class="{warning:s.disabled}">{{ s.disabled ? t('已停用','Disabled') : t('已配置','Configured') }}</span>
          </div>
        </template>
        <template v-else>
          <article v-for="f in selectedFiles.slice(0,limit)" :key="f.id">
            <div class="row">
              <div class="item-text"><strong>{{ f.name }}</strong><small>{{ f.tool }} · {{ scoped(f.scope) }} · {{ stamp(f.modified) }} <span v-if="old(f)"> · {{ t('90 天以上','90+ days') }}</span></small></div>
              <small>{{ bytes(f.bytes) }}</small>
              <button :disabled="!!pending" @click="show(f)"><X v-if="preview?.id===f.id"/><Eye v-else/>{{ preview?.id===f.id ? t('收起','Close') : t('查看内容','View content') }}</button>
            </div>
            <div v-if="preview?.id===f.id" class="detail">
              <small>{{ t('已遮挡','Masked') }} {{ preview.body.redacted }} · {{ t('仍可能含隐私，窗口失焦自动收起','May contain private information. Hidden on blur.') }}{{ preview.body.truncated ? t(' · 仅显示部分内容',' · Partial text') : '' }}</small>
              <input v-model="term" type="search" :placeholder="t('在当前预览中筛选行','Filter lines in this preview')"/>
              <pre>{{ lines || (term ? t('无匹配行','No matches') : t('无可显示的正文','No text to display')) }}</pre>
            </div>
          </article>
        </template>
      </div>
      <button v-if="shown>limit" class="link" @click="limit+=25">{{ t('显示更多','Show more') }} · {{ limit }} / {{ shown }}</button>
    </template>
  </div>
</template>
<style scoped>
.intro { display:flex; flex-direction:column; align-items:center; padding:40px 25px; gap:12px; text-align:center }
.intro p { max-width:460px; margin:0 }
.steps { margin:7px auto 12px; text-align:left; max-width:540px }
.steps svg { width:17px; flex:none; color:var(--link) }
.top { margin-top:0 }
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
.protocol { width:72px; color:var(--dim); text-align:center; font-size:12px }
.detail { padding:0 16px 13px; display:grid; gap:8px }
pre { font:12px/1.65 ui-monospace,monospace; max-height:260px; padding:14px; margin:0; border-radius:8px; overflow:auto; overflow-wrap:anywhere; white-space:pre-wrap; background:var(--muted); user-select:text }
</style>
