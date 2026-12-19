<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { BookOpen, FileText, Blocks, Plug, Eye, X, ShieldCheck, RotateCw, Search, ListChecks, AlertTriangle, ChevronRight, Copy, CirclePause, Clock3, Sparkles, LoaderCircle } from 'lucide-vue-next'
import MemoryDigest from './MemoryDigest.vue'
import McpReview, { compareServers, issueDescriptions, type McpFilter, type McpReport } from './McpReview.vue'
import { answer, ask, pending, question, run } from './store'
import { bytes, stamp, t } from './display'

const emit = defineEmits<{checkupAdvice: []}>()
type Kind = 'memory'|'instructions'|'skill'
type Scope = 'user'|'project'
interface Item { id:string; tool:string; name:string; scope:Scope; kind:Kind; bytes:number; modified:number }
interface Files { items:Item[]; skipped:number; truncated:boolean }
interface Preview { text:string; truncated:boolean; redacted:number }
const files = shallowRef<Files>()
const services = shallowRef<McpReport>()
type View = Kind|'mcp'|'summary'
const mode = ref<View>('summary')
const mcpFilter = ref<McpFilter>({group:'all'})
const viewport = ref<HTMLElement>()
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
const fileViews = computed(() => [
  { id:'memory', icon:BookOpen, label:t('记忆文件','Memory files'), n:count('memory') },
  { id:'instructions', icon:FileText, label:t('长期指令','Instructions'), n:count('instructions') },
  { id:'skill', icon:Blocks, label:t('技能','Skills'), n:count('skill') },
] as const)
const views = computed(() => [
  { id:'summary', icon:ListChecks, label:t('复核建议','Overview'), n:null },
  ...fileViews.value,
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
const aged = computed(() => fileViews.value.map(v => ({
  ...v, n: records.value.filter(f => f.kind === v.id && old(f)).length,
})).filter(v => v.n > 0))
const diagnostics = computed(() => {
  const rows = compareServers(servers.value)
  const labels = issueDescriptions()
  const codes = ['plain_http', 'conflict', 'invalid_url', 'invalid_format', 'missing_command', 'missing_url']
  return {
    flagged:rows.filter(s => s.flags.length).length,
    overlap:rows.filter(s => s.sameName || s.repeated).length,
    sameName:rows.filter(s => s.sameName).length,
    shared:rows.filter(s => s.repeated).length,
    disabled:rows.filter(s => s.disabled).length,
    issues:codes.map(code => ({
      code, label:labels[code][0], count:rows.filter(s => s.issues.includes(code)).length,
    })).filter(item => item.count > 0),
  }
})
const selectedFiles = computed(() => all.value.filter(f => match(f) && (!focus.value || old(f))))
const size = computed(() => selectedFiles.value.reduce((sum,f)=>sum+f.bytes,0))
const shown = computed(() => selectedFiles.value.length)
const skipped = computed(() => (files.value?.skipped ?? 0) + (services.value?.skipped ?? 0))
const partial = computed(() => !!(skipped.value || files.value?.truncated || services.value?.truncated))
const hasFindings = computed(() => {
  const { flagged, overlap, disabled } = diagnostics.value
  return !!(flagged || overlap || disabled || aged.value.length)
})
const canRank = computed(() => {
  const { issues, sameName, shared, disabled } = diagnostics.value
  return issues.length + [sameName, shared, disabled, aged.value.length, partial.value].filter(Boolean).length > 1
})
function openView(view:View, initial:McpFilter = {group:'all'}, olderOnly = false) {
  if (view === mode.value) return
  reset()
  mcpFilter.value = initial
  mode.value = view
  focus.value = olderOnly
  if (viewport.value) viewport.value.scrollTop = 0
}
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
function clear() {
  reset()
  services.value = undefined
  files.value = undefined
  batch.value = false
  mode.value = 'summary'
  if (viewport.value) viewport.value.scrollTop = 0
}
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
    asOf.value = Math.floor(Date.now()/1000)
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
  <div class="scroll coding" ref="viewport" :key="String(batch)">
    <MemoryDigest v-if="batch" :items="records" @close="batch=false"/>
    <div v-else-if="!files || !services" class="panel intro">
      <span class="status-icon"><ListChecks/></span>
      <h2>{{ t('助手的规则还适用吗？', 'Are your assistants using the right setup?') }}</h2>
      <p>{{ t('找出长期未改动的记忆、指令和技能，检查 MCP 配置里容易忽略的问题。', 'Find older memories, instructions and skills. Check MCP settings for missing details and overlapping services.') }}</p>
      <div class="steps">
        <div class="row"><FileText/><span>{{ t('先统计文件。查看正文或对照重复行前会单独确认。','Previewing or comparing file contents requires a separate confirmation.') }}</span></div>
        <div class="row"><Plug/><span>{{ t('只读已支持的本机配置，不启动命令或连接第三方服务。','Inspect supported local settings without running commands or contacting other services.') }}</span></div>
        <div class="row"><ShieldCheck/><span>{{ t('体检在本机完成，不写入历史。AI 排序需要另行确认。','The checkup runs locally and stays out of history. AI ranking requires approval.') }}</span></div>
      </div>
      <button class="primary large" :disabled="!!pending" @click="analyze">
        <LoaderCircle class="spin" v-if="pending==='coding-context'"/><Search v-else/>
        {{ pending==='coding-context' ? t('检查中…','Checking…') : t('开始体检','Start checkup') }}
      </button>
    </div>
    <template v-else>
      <div class="section-title top">
        <small class="inline"><ShieldCheck class="good" :size="15"/>{{ t('本机体检','Local checkup') }} · {{ stamp(asOf,true) }}</small>
        <div class="actions">
          <button v-if="records.length && mode!=='mcp'" :disabled="!!pending" @click="close(); batch=true"><Copy/>{{ t('提取要点与查重','Extract & compare') }}</button>
          <button class="link" :disabled="!!pending" @click="clear">{{ t('清空本页','Clear view') }}</button>
          <button :disabled="!!pending" @click="analyze"><RotateCw/>{{ t('重新体检','Refresh') }}</button>
        </div>
      </div>
      <div class="cards" role="group" :aria-label="t('体检详情','Checkup details')">
        <button v-for="v in views" :key="v.id" :disabled="!!pending" :aria-pressed="mode===v.id" @click="openView(v.id)">
          <component :is="v.icon"/>{{ v.label }}<strong v-if="v.n!==null">{{ v.n }}</strong>
        </button>
      </div>
      <div v-if="partial" class="inline partial warning" role="status">
        <AlertTriangle :size="15"/>
        <span class="grow">
          {{ t('结果不完整','Partial results') }}
          <template v-if="skipped"> · {{ t('跳过','Skipped') }} {{ skipped }} {{ t('项','entries') }}</template>
          <template v-if="files.truncated || services.truncated"> · {{ t('已达读取上限','Read limit reached') }}</template>
          · {{ t('仅覆盖支持的默认位置，请在原工具核对。','Check other locations in the original tools.') }}
        </span>
      </div>
      <template v-if="mode==='summary'">
        <div v-if="hasFindings || partial" class="section-title guidance">
          <div class="grow">
            <h2>{{ t('建议先核对','Where to start') }}</h2>
            <p v-if="canRank">{{ t('AI 排序只用汇总数字。下一步可预览，确认后才发送。','AI ranking uses counts only. Preview and confirm before sending.') }}</p>
            <p v-else>{{ t('只有一类线索，可直接在本机核对。','Only one category to review. You can check it locally.') }}</p>
          </div>
          <button v-if="canRank" class="primary" :disabled="!!pending" @click="emit('checkupAdvice')"><Sparkles/>{{ t('用 AI 排优先级','Prioritize with AI') }}</button>
        </div>
        <div v-if="hasFindings" class="panel suggestions">
          <div v-if="diagnostics.flagged">
            <button class="row suggestion" :disabled="!!pending" @click="openView('mcp', {group:'issues'})">
              <AlertTriangle class="warning"/>
              <span class="item-text">
                <strong>{{ t('MCP 配置待核对','MCP settings to review') }}</strong>
                <small>{{ t('点击下方提示筛选声明，再展开服务查看建议。','Select a flag below, then open a service for guidance.') }}</small>
              </span>
              <b>{{ diagnostics.flagged }}</b><ChevronRight/>
            </button>
            <div class="inline flags">
              <button v-for="item in diagnostics.issues" :key="item.code" :disabled="!!pending"
                @click="openView('mcp', {group:'issues',issue:item.code})">{{ item.label }} · {{ item.count }}</button>
            </div>
          </div>
          <button v-if="diagnostics.overlap" class="row suggestion" :disabled="!!pending" @click="openView('mcp', {group:'duplicates'})">
            <Copy/>
            <span class="item-text">
              <strong>{{ t('同名或同目标的 MCP 声明','Overlapping MCP declarations') }}</strong>
              <small>{{ t('同名','Same name') }} {{ diagnostics.sameName }} · {{ t('同目标','Same target') }} {{ diagnostics.shared }} · {{ t('核对来源和作用域。','Check sources and scopes.') }}</small>
            </span>
            <b>{{ diagnostics.overlap }}</b><ChevronRight/>
          </button>
          <button v-if="diagnostics.disabled" class="row suggestion" :disabled="!!pending" @click="openView('mcp', {group:'disabled'})">
            <CirclePause/>
            <span class="item-text">
              <strong>{{ t('已停用的 MCP 声明','Disabled MCP declarations') }}</strong>
              <small>{{ t('若找不到某个服务，请先核对它的启停状态。','If a service is missing, check whether it was disabled intentionally.') }}</small>
            </span>
            <b>{{ diagnostics.disabled }}</b><ChevronRight/>
          </button>
          <button v-for="item in aged" :key="item.id" class="row suggestion" :disabled="!!pending" @click="openView(item.id, undefined, true)">
            <Clock3/>
            <span class="item-text">
              <strong>{{ item.label }} · {{ t('90 天未改动','Unchanged for 90 days') }}</strong>
              <small>{{ t('检查约定是否仍适用。修改时间不能反映使用频率。','Review whether the guidance still applies. Age alone cannot show usage.') }}</small>
            </span>
            <b>{{ item.n }}</b><ChevronRight/>
          </button>
        </div>
        <div v-else class="empty">
          <Search :size="25"/>
          <h2>{{ records.length || servers.length ? t('本次检查未发现需要复核的配置','No configuration flags in the checked items') : t('在已检查位置没有发现配置','No items in the checked locations') }}</h2>
          <p>{{ t('仅检查支持的默认位置。自定义目录、云端数据和实际加载情况请在原工具中核实。','Only supported defaults were checked. Check custom locations, cloud data and active settings in the original tools.') }}</p>
        </div>
        <p v-if="servers.length" class="caveat">{{ t('MCP 按配置声明计数，同一项可能有多条提示。第三方连接状态未验证。','A declaration can have multiple flags. Third-party connections are unverified.') }}</p>
      </template>
      <McpReview v-else-if="mode==='mcp'" :report="services" :initial="mcpFilter"/>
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
.cards { display:flex; gap:4px; flex-wrap:wrap; padding:4px; border-radius:11px; background:var(--muted) }
.cards button { flex:1; background:transparent; box-shadow:none; border:0; min-height:34px; padding:5px 8px; color:var(--dim) }
.cards button:hover { color:var(--link) }
.cards button[aria-pressed=true] { background:var(--raised); color:var(--link); box-shadow:0 1px 4px #1221401a }
.cards strong { font-size:13px }
.partial { margin-top:12px; font-size:12px }
.guidance { margin-top:18px; flex-wrap:wrap }
.suggestions > * + * { border-top:1px solid var(--rule) }
.suggestion { width:100%; text-align:left; white-space:normal; background:transparent; border:0; box-shadow:none; border-radius:0; font-weight:400 }
.suggestion > svg:first-child:not(.warning) { color:var(--link) }
.suggestion > svg:last-child { color:var(--dim) }
.suggestion b { font-size:15px }
.flags { gap:6px; padding:0 12px 12px 43px; flex-wrap:wrap }
.flags button { font-size:12px; min-height:25px; padding:3px 8px; border-color:var(--rule); background:var(--muted) }
.flags button:hover { background:var(--tint); color:var(--link) }
.caveat { font-size:12px; margin:10px 0 0 }
@media (max-width:960px) {
  .cards button { padding-inline:4px; gap:5px; font-size:12px }
  .cards button svg { display:none }
}
.summary { margin:16px 0; padding:12px 14px; background:var(--muted); border-radius:10px }
.summary p { margin:4px 0 }
.filters { margin-bottom:12px; flex-wrap:wrap }
.filters input[type=search] { flex:1; min-width:120px }
.filters select { max-width:170px }
article + article { border-top:1px solid var(--rule) }
.detail { padding:0 16px 13px; display:grid; gap:8px }
pre { font:12px/1.65 ui-monospace,monospace; max-height:260px; padding:14px; margin:0; border-radius:8px; overflow:auto; overflow-wrap:anywhere; white-space:pre-wrap; background:var(--muted); user-select:text }
</style>
