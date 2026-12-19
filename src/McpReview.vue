<script lang="ts">
import { t } from './display'

export interface McpServer {
  tool:string; name:string; scope:'user'|'project'; transport:string
  disabled:boolean; env:boolean; headers:boolean; issues:string[]; target:number|null
}
export interface McpReport { servers:McpServer[]; files:number; skipped:number; truncated:boolean }
export type McpGroup = 'all'|'issues'|'duplicates'|'disabled'
type Relation = 'sameName'|'repeated'
export interface McpFilter { group:McpGroup; issue?:string; relation?:Relation }

export function issueDescriptions(): Record<string,[string, string]> {
  return {
    missing_command:[t('缺少启动命令','Missing command'),t('请在来源工具中核对启动项。仅有参数无法启动本地服务。','Check the launch command in the source tool. Arguments alone cannot start a local server.')],
    missing_url:[t('缺少服务地址','Missing URL'),t('在来源工具中核对该传输方式要求的地址字段。','Check which URL field this transport requires in the source tool.')],
    invalid_url:[t('地址格式异常','Invalid URL'),t('核对服务地址的协议、主机和端口。收工没有访问该地址。','Check the scheme, host and port. AfterRun has not visited this address.')],
    plain_http:[t('非回环明文 HTTP','Non-loopback HTTP'),t('确认服务商是否提供 HTTPS。明文传输时请勿发送敏感内容。','Check whether the service offers HTTPS. Avoid sending private data over plain HTTP.')],
    conflict:[t('配置相互矛盾','Conflicting settings'),t('核对传输类型、启用选项及本地命令和远端地址是否混用。','Check transport and enable flags, and whether local and remote settings are mixed.')],
    invalid_format:[t('字段格式需复核','Check field format'),t('请对照来源工具当前版本核对字段名、类型与必填值。','Check the field names, types and required values for this client version.')],
  }
}

export function compareServers(servers: McpServer[]) {
  const labels = issueDescriptions()
  return servers.map((s,index) => {
    const names = servers.filter(other => other.name === s.name)
    const matching = servers.filter(other => s.target !== null && other.target === s.target)
    const repeated = matching.length > 1
    const sameName = names.length > 1
    const different = s.target !== null && names.some(other=>other.target !== null && other.target !== s.target)
    const flags = s.issues.map(issue=>labels[issue] ?? labels.invalid_format)
    return { ...s, index, flags, sameName, repeated, different, related: [...new Set([...names, ...matching])].filter(other=>s!==other) }
  })
}
</script>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { AlertTriangle, ChevronDown, ChevronRight, PlugZap } from 'lucide-vue-next'
import { stamp } from './display'
import { pending } from './store'

const props = defineProps<{report:McpReport; initial:McpFilter}>()
const servers = computed(() => props.report.servers)
const group = ref<McpGroup>(props.initial.group)
const issue = ref(props.initial.issue ?? '')
const relation = ref(props.initial.relation)
const issueText = computed(issueDescriptions)
function chooseGroup(value:McpGroup) {
  group.value = value
  issue.value = ''
  relation.value = undefined
}
const tool = ref('')
const filter = ref('')
const limit = ref(30)
const expanded = ref<number>()
const live = ref<number>()
const observed = ref(0)
let timer = 0
let reading = false
let disposed = false
async function refresh() {
  if (reading || document.hidden || disposed) return
  reading = true
  try {
    const count = await invoke<number>('mcp_sessions')
    if (!disposed) { live.value = count; observed.value = Date.now()/1000 }
  } catch { live.value = undefined }
  finally { reading = false }
}
onMounted(() => {
  void refresh()
  timer = window.setInterval(refresh,10000)
  document.addEventListener('visibilitychange',refresh)
})
onUnmounted(() => {
  disposed = true
  window.clearInterval(timer)
  document.removeEventListener('visibilitychange',refresh)
})
const tools = computed(() => [...new Set(servers.value.map(s=>s.tool))].sort())
const rows = computed(() => compareServers(servers.value))
const inScope = computed(() => rows.value.filter(s=>
  (!tool.value || s.tool===tool.value)
  && (s.name+' '+s.tool+' '+s.transport+' '+s.flags.map(f=>f[0]).join(' ')).toLowerCase().includes(filter.value.trim().toLowerCase())
))
const filters = computed(()=>[
  { id:'all', name:t('全部','All'), count:inScope.value.length },
  { id:'issues', name:t('待核对','Review'), count:inScope.value.filter(s=>s.flags.length).length },
  { id:'duplicates', name:t('重复线索','Overlap'), count:inScope.value.filter(s=>s.sameName||s.repeated).length },
  { id:'disabled', name:t('已停用','Disabled'), count:inScope.value.filter(s=>s.disabled).length },
] as const)
const relations = computed(()=>[
  { id:'sameName', name:t('同名','Same name'), count:inScope.value.filter(s=>s.sameName).length },
  { id:'repeated', name:t('同目标','Same target'), count:inScope.value.filter(s=>s.repeated).length },
] as const)
const shown = computed(() => inScope.value.filter(s=>
  group.value==='all' || (group.value==='issues' && s.flags.length && (!issue.value || s.issues.includes(issue.value)))
  || (group.value==='duplicates' && (relation.value ? s[relation.value] : s.sameName||s.repeated))
  || (group.value==='disabled' && s.disabled)
).sort((a,b)=>{
  if (relation.value==='sameName') return a.name.localeCompare(b.name, undefined, {numeric:true}) || a.index-b.index
  if (relation.value==='repeated') return (a.target ?? 0)-(b.target ?? 0) || a.index-b.index
  return Number(!!b.flags.length)-Number(!!a.flags.length) || a.index-b.index
}))
watch([group,tool,filter,issue,relation],()=>{expanded.value=undefined; limit.value=30})
function scope(s:McpServer) { return s.scope==='project'?t('项目','Project'):t('用户','User') }
</script>

<template>
  <section class="review">
    <div class="summary">
      <div class="inline head">
        <strong>{{ report.files }} {{ t('份配置文件','config files') }}</strong>
        <span class="inline"><PlugZap :size="14"/>{{ t('收工活跃会话','AfterRun sessions') }} {{ live ?? '—' }}{{ live===64 ? '+' : '' }}<small v-if="live!==undefined">· {{ stamp(observed,true) }}</small></span>
      </div>
      <p>{{ t('仅检查本机声明。点击服务查看复核建议。活跃数只统计收工自己的 MCP 会话，第三方连接未验证。','Local declarations only. Open a service for details. Only AfterRun sessions are counted. External connections are unverified.') }}</p>
    </div>
    <div class="segments" role="group" :aria-label="t('按状态筛选','Filter by status')">
      <button v-for="f in filters" :key="f.id" :aria-pressed="group===f.id" @click="chooseGroup(f.id)">{{ f.name }} · {{ f.count }}</button>
    </div>
    <div v-if="issue" class="inline restriction">
      <small>{{ t('仅显示','Showing only') }}</small>
      <button class="link" @click="issue=''">{{ issueText[issue]?.[0] ?? issue }} ×</button>
    </div>
    <div v-if="group==='duplicates'" class="inline restriction" role="group" :aria-label="t('对照方式','Compare by')">
      <small>{{ t('对照方式','Compare by') }}</small>
      <button v-for="r in relations" :key="r.id" :aria-pressed="relation===r.id"
        @click="relation=relation===r.id?undefined:r.id">{{ r.name }} · {{ r.count }}</button>
      <button v-if="relation" class="link" @click="relation=undefined">{{ t('取消筛选','Clear comparison') }}</button>
    </div>
    <div class="inline search">
      <input class="grow" type="search" autocomplete="off" spellcheck="false" v-model="filter" :aria-label="t('搜索 MCP 声明','Search MCP declarations')" :placeholder="t('搜索名称、工具、传输或提示','Search service, tool, transport or flag')"/>
      <select v-model="tool" :aria-label="t('来源工具','Source')">
        <option value="">{{ t('全部工具','All tools') }}</option>
        <option v-for="name in tools" :key="name">{{ name }}</option>
      </select>
      <small>{{ shown.length }} / {{ servers.length }}</small>
    </div>
    <div class="panel">
      <div v-if="!shown.length" class="row">{{ t('当前范围没有匹配的声明。工具可能使用其他配置位置。','No matching declarations here. Clients may use other locations.') }}</div>
      <article v-for="s in shown.slice(0,limit)" :key="s.index">
        <button class="row line" :aria-expanded="expanded===s.index" :disabled="!!pending" @click="expanded=expanded===s.index?undefined:s.index">
          <ChevronDown v-if="expanded===s.index"/><ChevronRight v-else/>
          <span class="item-text">
            <strong>{{ s.name }}</strong>
            <small>{{ s.tool }} · {{ scope(s) }}{{ s.env?t(' · 环境变量',' · Env'):'' }}{{ s.headers?t(' · 请求头',' · Headers'):'' }}</small>
          </span>
          <span class="tags">
            <span class="warning inline" v-if="s.flags.length"><AlertTriangle/>{{ issueText[issue]?.[0] ?? s.flags[0][0] }}{{ s.flags.length>1?' +'+(s.flags.length-1):'' }}</span>
            <span class="tag" v-if="s.different">{{ t('同名不同目标','Name, different targets') }}</span>
            <span class="tag" v-if="s.repeated">{{ t('同目标','Same target') }} #{{ s.target }}</span>
            <span class="tag" v-if="s.sameName && !s.different">{{ t('同名','Same name') }}</span>
          </span>
          <small class="transport">{{ s.transport==='unknown'?t('未知','Unknown'):s.transport.toUpperCase() }}</small>
          <span>{{ s.disabled?t('已停用','Disabled'):t('已配置','Configured') }}</span>
        </button>
        <div v-if="expanded===s.index" class="details">
          <p v-for="[label,note] in s.flags" :key="label"><b class="warning">{{ label }}</b> · {{ note }}</p>
          <p v-if="!s.flags.length && s.transport==='unknown'">{{ t('仅凭这条声明无法判断传输方式。可在来源工具里核对完整配置或继承设置。','Transport is unclear. Check the complete configuration and inherited settings in the client.') }}</p>
          <p v-else-if="!s.flags.length">{{ t('未识别出明显的格式问题。登录、权限和可用性需要在原工具中验证。','No obvious format issue. Verify authentication, permissions and availability in the client.') }}</p>
          <template v-if="s.related.length">
            <strong>{{ t('关联声明','Related declarations') }}</strong>
            <p v-for="(other,i) in s.related" :key="i">{{ other.tool }} · {{ scope(other) }} · {{ other.name }} ·
              {{ s.target!==null && s.target===other.target?t('目标相同','Same target'):s.target!==null && other.target!==null?t('同名，目标不同','Same name, different target'):t('同名，目标不可比较','Same name, targets not comparable') }}
            </p>
            <small>{{ t('同一服务可能用于不同账号或项目。检查原工具的作用域和授权后再作决定。','The same service may support different accounts. Check scopes and permissions in the original client.') }}</small>
          </template>
        </div>
      </article>
    </div>
    <button v-if="shown.length>limit" class="link" @click="limit+=30">{{ t('显示更多','Show more') }}</button>
  </section>
</template>
<style scoped>
.review { margin-top:14px }
.summary { padding:12px 14px; background:var(--muted); border-radius:10px; margin-bottom:14px }
.head { justify-content:space-between; flex-wrap:wrap }
.head span { color:var(--green) }
p { margin:5px 0 0 }
.search { margin:12px 0 }
.restriction { flex-wrap:wrap; gap:6px; margin-top:9px }
.restriction button { font-size:12px; min-height:25px; padding:3px 8px }
.restriction button[aria-pressed=true] { color:var(--link); background:var(--tint); border-color:currentColor }
.segments { flex-wrap:wrap }
article + article { border-top:1px solid var(--rule) }
.line { width:100%; border:none; box-shadow:none; border-radius:0; text-align:left; background:transparent; white-space:normal }
.line:hover, .line[aria-expanded=true] { background:var(--muted) }
.line > svg { flex:none; color:var(--dim) }
.tags { display:flex; flex-direction:column; gap:4px; align-items:flex-end; max-width:34%; font-size:12px }
.transport { width:60px; text-align:center }
.details { background:var(--muted); padding:0 18px 14px 42px; font-size:12px; overflow-wrap:anywhere }
.details p { padding-top:3px; margin:0 0 5px }
</style>
