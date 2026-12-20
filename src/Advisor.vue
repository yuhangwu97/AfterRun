<script setup lang="ts">
import { computed, ref, watch, onMounted, onUnmounted, nextTick } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { ArrowRight, ShieldCheck, Sparkles, LoaderCircle, ScanLine } from 'lucide-vue-next'
import { ask, answer, pending, run, scan, snapshot, rescan, lastAdvice } from './store'
import { bytes, categoryName, stamp as displayTime, t, toolName } from './display'
import { usageRows, guidance } from './usage'

const props = defineProps<{startWithCheckup?: boolean; startWithArchive?: boolean; startWithDiagnosis?: boolean}>()
defineEmits<{storage: []; settings: []; costs: []; checkup: []; archive: []; diagnosis: []; reviewTool: [tool:string]; usage: [tool:string]}>()
type Preview = { stamp: string; message: string }
const focus = ref(props.startWithDiagnosis ? 'diagnosis' : props.startWithCheckup ? 'checkup' : props.startWithArchive || (scan.value && !scan.value.candidates.length) ? 'archive' : 'space')
const checkup = computed(() => focus.value === 'checkup')
const archive = computed(() => focus.value === 'archive')
const diagnosis = computed(() => focus.value === 'diagnosis')

// These are whole categories from the existing scan. Only Smart archive can
// determine file eligibility or measure savings. No files are selected here.
const archiveRows = computed(() => {
  const state = snapshot.value
  if (!state?.latest) return []
  const protectedGroups = state.settings.protected_groups
  const sources = [
    { id: 'harness-antigravity-app', tool: 'Antigravity', path: '.gemini/antigravity', kind: 'brain',
      title: t('Antigravity 任务资料', 'Antigravity task data'),
      note: t('只核对闲置任务的系统日志和步骤输出，保留其他资料。', 'Review only system logs and step outputs from idle tasks.') },
    { id: 'codex-cache', tool: 'Codex', path: '.codex/cache', kind: 'cache',
      title: t('Codex 缓存', 'Codex cache'),
      note: t('只核对远程插件目录的缓存清单，保留已安装插件。', 'Review only cached remote plugin catalogs. Keep installed plugins.') },
    { id: 'codex-archive', tool: 'Codex', path: '.codex/archived_sessions', kind: 'archive',
      title: t('Codex 已归档会话', 'Codex archived sessions'),
      note: t('包含历史上下文。只在确认不常用后手动选择。', 'These contain past context. Select manually only if rarely used.') },
  ]
  return sources.flatMap(source => {
    if (protectedGroups.includes(source.id) || (source.tool === 'Codex' && protectedGroups.includes('codex-state'))) return []
    const group = state.latest?.groups.find(g => g.id === source.id && g.tool === source.tool && g.path === state.home + '/' + source.path)
    const total = group?.usage?.find(row => row.kind === source.kind)?.bytes
    return total ? [{ ...source, total }] : []
  })
})
const localArchiveOnly = computed(() => archive.value && archiveRows.value.length < 2)
const provider = ref('local')
const port = ref(11434)
const custom = ref('')
const model = ref('')
const key = ref('')
const preview = ref<Preview>()
const answerArea = ref<HTMLElement>()
const reviewArea = ref<HTMLElement>()
let confirming = false
function forget() {
  key.value = ''
  if (confirming) answer(false)
}
function hide() { if (document.hidden) forget() }
onMounted(() => {
  window.addEventListener('blur', forget)
  document.addEventListener('visibilitychange', hide)
})
onUnmounted(() => {
  window.removeEventListener('blur', forget)
  document.removeEventListener('visibilitychange', hide)
  forget()
})
const showData = ref(false)
const local = computed(() => provider.value === 'local')
const endpoint = computed(() => {
  switch (provider.value) {
    case 'local': return 'http://127.0.0.1:' + port.value + '/v1'
    case 'openai': return 'https://api.openai.com/v1'
    case 'deepseek': return 'https://api.deepseek.com/v1'
    default: return custom.value.trim().replace(/\/$/, '')
  }
})
const invalid = computed(() => localArchiveOnly.value || (focus.value === 'space' && !eligible.value) || !model.value.trim() || (local.value
  ? !Number.isInteger(port.value) || port.value < 1024 || port.value > 65535
  : !/^https:\/\/[a-zA-Z0-9.-]+\/v1$/.test(endpoint.value)))
const cannotSend = computed(() => invalid.value || (!local.value && !key.value.trim()))
const ranked = computed(() => {
  const byTool = new Map<string, { tool: string; bytes: number; eligible: number }>()
  for (const g of scan.value?.groups ?? []) {
    const row = byTool.get(g.tool) ?? {tool: g.tool, bytes: 0, eligible: 0}
    row.bytes += g.bytes
    row.eligible += g.eligible
    byTool.set(g.tool, row)
  }
  return [...byTool.values()].sort((a,b) => b.bytes-a.bytes)
})
const eligible = computed(() => ranked.value.reduce((n,g) => n + g.eligible, 0))
const greatest = computed(() => ranked.value[0])
const largestSources = computed(() => {
  const rows = usageRows(scan.value?.groups ?? [])
  return ranked.value.slice(0,2).flatMap(tool => {
    const part = rows.find(row => row.group.tool === tool.tool)
    return part ? [part] : []
  })
})
const priorities = computed(() => ranked.value.filter(g => g.eligible > 0)
  .sort((a,b) => b.eligible-a.eligible).slice(0,3))
const auto = computed(() => snapshot.value!.settings.automatic)
watch(() => scan.value?.id, () => {
  if (focus.value === 'space' && scan.value && !scan.value.candidates.length) focus.value = 'archive'
})
watch(provider, value => { model.value = value === 'deepseek' ? 'deepseek-flash' : ''; key.value = '' })
watch(endpoint, () => { key.value = '' })
watch([focus, model, endpoint, () => scan.value?.id, () => snapshot.value?.settings.language], () => {
  key.value = ''
  preview.value = undefined
  showData.value = false
})
async function review() {
  if (invalid.value || (!checkup.value && !scan.value)) return
  key.value = ''
  const ok = await run('preview', async () => {
    preview.value = await invoke<Preview>('advice_preview', {
      focus: focus.value, endpoint: endpoint.value, model: model.value.trim(),
      scanId: checkup.value ? null : scan.value?.id,
    })
    showData.value = true
  })
  if (!ok) preview.value = undefined
  await nextTick()
  reviewArea.value?.scrollIntoView({block: 'nearest'})
}
async function send() {
  if (!preview.value || cannotSend.value || (!checkup.value && !scan.value)) return
  const source = scan.value
  const stamp = preview.value.stamp
  const destination = endpoint.value
  const selected = model.value.trim()
  confirming = true
  const confirmed = await ask({
    title: t('将这份汇总发给模型？', 'Send this summary to the model?'),
    description: selected + ' · ' + destination + '\n' + (local.value
      ? t('仅请求指定本机端口。请确认该服务不会将请求继续外发。', 'The request goes to this loopback service. Check its own sharing policy.')
      : t('该服务会收到汇总数据和用于鉴权的密钥，可能计费。密钥不会保存。', 'The provider receives the summary and authentication key. Charges may apply. The key is not saved.')) +
      t('\n本机记录服务类别、模型 ID 和用量，可在模型成本中清除。','\nService type, model ID and usage are saved locally. Clear them in Model costs.'),
    confirm: t('仅发送这次', 'Send once'),
  })
  confirming = false
  if (!confirmed || cannotSend.value || preview.value?.stamp !== stamp) { forget(); return }
  await run('advice', async () => {
    const request = { stamp, endpoint: destination, model: selected, key: local.value ? '' : key.value.trim(), focus: focus.value, confirm: true }
    key.value = ''
    const text = await invoke<string>('analyze_report', { request })
    lastAdvice.value = {
      scanId: checkup.value ? undefined : source?.id, focus: focus.value,
      at: checkup.value ? Date.now() / 1000 : source!.at, model: selected, text,
    }
    preview.value = undefined
    showData.value = false
    await nextTick()
    answerArea.value?.scrollIntoView({block: 'start'})
  })
}
</script>

<template>
  <div v-if="!scan && !checkup" class="empty">
    <Sparkles :size="31"/>
    <h2>{{ t('先获取本机空间数据', 'Scan your tools first') }}</h2>
    <p>{{ t('本地统计无需联网。发送给模型前，你可以先核对每一项数据。', 'The scan runs locally. You can review every detail before sharing a summary.') }}</p>
    <button class="primary" :disabled="!!pending" @click="rescan"><ScanLine/>{{ t('开始扫描','Start scan') }}</button>
    <button class="link" @click="focus='checkup'">{{ t('只看助手体检，无需扫描磁盘','Review agent setup without a storage scan') }}<ArrowRight/></button>
  </div>
  <div v-else class="scroll">
    <div v-if="checkup" class="panel local-report">
      <div class="inline"><ShieldCheck :size="17" class="good"/>
        <h2>{{ t('助手体检 · 先处理哪一项？','Agent checkup · What should I review first?') }}</h2>
        <button class="link end" @click="$emit('checkup')">{{ t('查看本机体检','Open checkup') }}<ArrowRight/></button>
      </div>
      <p>{{ t('预览时会重新统计文档元数据和 MCP 声明。模型只能给已发现的问题排序，复核理由与操作提示由收工生成。','Preview recounts file metadata and MCP declarations. The model ranks existing findings. AfterRun provides the evidence and review steps.') }}</p>
    </div>
    <div v-else-if="diagnosis && scan" class="panel local-report">
      <div class="inline">
        <ShieldCheck :size="17" class="good"/>
        <h2 class="grow">{{ t('7 天候选 · 优先核对什么？','Seven-day review priorities') }}</h2>
        <button class="link" @click="$emit('diagnosis')">{{ t('回到空间诊断','Space diagnosis') }}<ArrowRight/></button>
      </div>
      <p>{{t('预览时会在本机重新筛选闲置任务。模型只对通过初筛的分类排序。数据库、在用会话、图片和交付物不参与排序。','Preview checks idle tasks locally. Only screened categories are ranked. Databases, active chats, images and deliverables are excluded.')}}</p>
      <p>{{t('候选占用只是上限。实际能节省多少，请在智能归档中试压。','Candidate size is an upper bound. Try compression in Smart archive to measure savings.')}}</p>
    </div>
    <div v-else-if="archive && scan" class="panel local-report">
      <div class="inline">
        <ShieldCheck :size="17" class="good"/>
        <h2 class="grow">{{ t('本机建议 · 哪些资料值得试压？','Local review · What could compress well?') }}</h2>
        <button class="primary" :disabled="!!pending" @click="$emit('archive')">{{ t('打开智能归档','Open Smart archive') }}<ArrowRight/></button>
      </div>
      <p v-if="scan.warnings.length" class="warning">{{ t('扫描不完整，以下仅含已读取的分类。','Partial scan. Only observed categories are shown.') }}</p>
      <p v-if="archiveRows.length">
        {{ !eligible ? t('暂无符合清理条件的文件。','No files qualify for cleanup. ') : '' }}
        {{ t('下方显示整个分类的占用。可节省多少空间，要在智能归档中筛选后试压。数据库和活跃会话始终受保护。','Sizes cover entire categories. Use the compression trial in Smart archive to measure potential savings. Databases and active sessions remain protected.') }}
      </p>
      <div v-for="row in archiveRows" :key="row.id" class="inline archive-row">
        <div class="item-text">
          <strong>{{ row.title }} · {{ bytes(row.total) }}</strong>
          <small>{{ row.note }}</small>
        </div>
        <button class="link" @click="$emit('usage',row.tool)">{{ t('查看占用','Breakdown') }}<ArrowRight/></button>
      </div>
      <p v-if="!archiveRows.length">{{ t('本次扫描没有可供排序的分类。可以重新扫描，或在智能归档中按本机规则核对。','This scan has no categories to rank. Rescan or check local eligibility in Smart archive.') }}</p>
    </div>
    <div v-else-if="scan" class="panel local-report">
      <div class="inline"><ShieldCheck :size="17" class="good"/><h2>{{ t('本机概览','Local summary') }}</h2>
        <button class="link end" @click="$emit('storage')">{{ t('核对文件','Review files') }}<ArrowRight/></button>
      </div>
      <div class="meters">
        <div><small>{{ t('占用最多','Largest tool') }}</small><strong>{{ greatest ? toolName(greatest.tool) : '—' }}</strong>
          <small>{{ bytes(greatest?.bytes ?? 0) }}</small></div>
        <div><small>{{ t('可手动核对','Eligible for review') }}</small><strong>{{ bytes(eligible) }}</strong>
          <small>{{ scan.candidates.length }} {{ t('个文件','files') }}</small></div>
        <div><small>{{ t('自动整理', 'Scheduled cleanup') }}</small><strong>{{ auto ? t('已开启','Enabled') : t('未开启','Off') }}</strong>
          <button class="link" @click="$emit('settings')">{{ t('调整偏好','Settings') }}</button></div>
      </div>
      <p v-if="scan.warnings.length" class="warning">{{ t('本次扫描有警告，占用可能不完整。','This scan has warnings. Some usage may be missing.') }}</p>
      <div v-if="largestSources.length" class="sources">
        <small>{{ t('本机分析 · 各工具的主要占用来源','Local analysis · What takes up the most space') }}</small>
        <div class="inline" v-for="row in largestSources" :key="row.key">
          <div class="item-text">
            <strong>{{ toolName(row.group.tool) }} · {{ categoryName(row.kind) }} · {{ bytes(row.bytes) }}</strong>
            <small>{{ guidance(row) }}</small>
          </div>
          <button class="link" @click="$emit('usage',row.group.tool)">{{ t('查看占用','Breakdown') }}<ArrowRight/></button>
        </div>
      </div>
      <div v-if="priorities.length" class="local-links inline">
        <small>{{ t('按可整理容量核对','Review by eligible size') }}</small>
        <button v-for="tool in priorities" :key="tool.tool" class="link" :disabled="!!pending" @click="$emit('reviewTool', tool.tool)">
          {{ toolName(tool.tool) }} · {{ bytes(tool.eligible) }}<ArrowRight/>
        </button>
      </div>
    </div>
    <div class="section-title">
      <h2 class="inline"><Sparkles :size="16"/>{{ t('让大模型分析', 'Ask a language model') }}</h2>
      <button type="button" class="link" @click="$emit('costs')">{{ t('模型成本','Model costs') }}<ArrowRight/></button>
    </div>
    <form @submit.prevent="review" class="panel form">
      <fieldset :disabled="!!pending">
        <div class="segments">
          <button v-for="[value,title] in [['space', t('整理建议','Cleanup')],['diagnosis',t('7 天诊断','7-day review')],['archive', t('归档建议','Archive')],['growth', t('增长原因','Growth')],['schedule', t('计划建议','Schedule')],['checkup', t('助手体检','Agent checkup')]]" type="button" :key="value"
            :aria-pressed="focus === value" @click="focus = value">{{ title }}</button>
        </div>
        <p v-if="focus === 'space'">{{ !eligible ? t('没有可整理的文件。选择归档建议可查看本机压缩范围。', 'No eligible files. Choose Archive to review local compression options.') : t('模型只对候选工具排序。容量和整理范围由本机核对。','The model ranks tools only. Sizes and rules are verified locally.') }}</p>
        <p v-if="localArchiveOnly">{{ t('可核对的分类不足两类，无需模型排序。请直接在智能归档中查看。','Fewer than two categories to rank. Review Smart archive locally without a model request.') }}</p>
        <p v-else-if="archive">{{ t('模型只能为上面的分类排序。你可以直接在本机试压，无需调用模型。','The model can only order the categories above. You can try compression locally without a model.') }}</p>
        <template v-if="!localArchiveOnly">
          <div class="fields">
            <label>{{ t('模型服务','Service') }}
              <select v-model="provider">
                <option value="local">{{ t('本机 · Ollama 等', 'Local · Ollama, etc.') }}</option>
                <option value="openai">OpenAI</option><option value="deepseek">DeepSeek</option>
                <option value="custom">{{ t('其他兼容服务','Compatible service') }}</option>
              </select>
            </label>
            <label v-if="local">{{ t('本机端口','Loopback port') }}<input v-model.number="port" type="number" min="1024" max="65535" required/></label>
            <label v-else-if="provider === 'custom'">{{ t('兼容接口地址', 'Compatible base URL') }}<input v-model.trim="custom" type="url" required placeholder="https://example.com/v1" autocomplete="off"/></label>
            <label>{{ t('模型 ID','Model ID') }}<input v-model.trim="model" required :placeholder="local ? 'qwen2.5:0.5b' : t('填写已开通的模型名','Your model ID')" autocomplete="off" maxlength="160" spellcheck="false"/></label>
          </div>
          <p>{{ local ? t('请先启动本机兼容服务并加载模型。收工不会自动下载模型。','Start a compatible local service with an installed model first. No models are downloaded automatically.') : t('仅使用你信任的服务。请确认计费和数据保留规则。','Use a trusted provider. Check its billing and retention policy.') }}</p>
          <div class="inline bottom">
            <small v-if="checkup" class="grow">{{ t('只发送预览中的统计数字和固定提示。不含记忆正文、路径、服务名或地址。','Only the previewed counts and fixed prompt are shared. No memory text, paths, server names or addresses.') }}</small>
            <small v-else-if="diagnosis" class="grow">{{ t('仅发送固定分类、容量、候选数和排序提示。正文、路径和任务编号都留在本机。','Only fixed labels, byte counts, candidate counts and the prompt are shared. No content, paths or task IDs.') }}</small>
            <small v-else-if="archive" class="grow">{{ t('仅发送固定提示、固定分类名和分类总字节数。文件名、路径和内容均留在本机。','Shares only a fixed prompt, category labels and aggregate bytes. Names, paths and contents stay local.') }}</small>
            <small v-else class="grow">{{ t('只发送工具名、容量和规则摘要，不含路径、文件内容、会话或任务名。','Shares tool names, sizes and policy totals. No paths, file contents, chats or task names.') }}</small>
            <button type="submit" :disabled="invalid">{{ t('预览数据','Preview data') }}</button>
          </div>
        </template>
      </fieldset>
    </form>
    <div class="panel review" v-if="preview" ref="reviewArea">
      <details :open="showData" @toggle="showData = ($event.target as HTMLDetailsElement).open">
        <summary>{{ t('发送内容','Message') }} · {{ endpoint }}/chat/completions</summary>
        <pre>{{ preview.message }}</pre>
      </details>
      <div class="actions">
        <label class="grow" v-if="!local">API Key<input v-model="key" type="password" autocomplete="off" required maxlength="2048" :disabled="!!pending" :placeholder="t('仅本次使用，切出窗口后清除','One use. Cleared when leaving the window.')"/></label>
        <button class="primary" :disabled="cannotSend || !!pending" @click="send">
          <LoaderCircle v-if="pending === 'advice'" class="spin"/><Sparkles v-else/>
          {{ pending === 'advice' ? t('分析中…','Analyzing…') : t('确认并分析','Review and send') }}
        </button>
      </div>
    </div>
    <div v-if="lastAdvice" class="panel review" ref="answerArea">
      <div class="inline">
        <h2 class="grow">{{ t('上次模型建议','Last model advice') }} · {{ lastAdvice.model }}</h2>
        <button class="link" @click="lastAdvice = undefined">{{ t('清除', 'Clear') }}</button>
      </div>
      <small v-if="lastAdvice.focus === 'checkup'">{{ t('助手体检','Agent checkup') }} · {{ displayTime(lastAdvice.at,true) }} · {{ t('以当时的统计为准，退出应用后清除','Based on the counts at that time. Cleared on quit.') }}</small>
      <small v-else :class="{warning: lastAdvice.scanId !== scan?.id}">{{ displayTime(lastAdvice.at) }} ·
        {{ lastAdvice.scanId !== scan?.id ? t('依据较早的扫描，数据已变化','Based on an earlier scan') : t('本次扫描 · 仅保留到退出应用', 'Current scan · Kept until you quit') }}</small>
      <p>{{ t('建议可能有误。模型无权移动文件、执行命令或修改偏好。','Verify model advice. It cannot move files, run commands or change settings.') }}</p>
      <div class="reply">{{ lastAdvice.text }}</div>
      <button v-if="['archive','diagnosis'].includes(lastAdvice.focus)" class="link" @click="$emit('archive')">{{ t('在智能归档中核对并试压','Review and try compression in Smart archive') }}<ArrowRight/></button>
      <button v-if="lastAdvice.focus === 'checkup'" class="link" @click="$emit('checkup')">{{ t('回到助手体检核对原始声明','Check declarations in Agent checkup') }}<ArrowRight/></button>
    </div>
  </div>
</template>
<style scoped>
.local-report, .review, .form { padding: 15px 18px }
.local-report { background: var(--muted) }
.local-report > p { margin-top: 9px }
.archive-row { border-top: 1px solid var(--rule); padding-top: 9px; margin-top: 10px }
.sources { margin-top:12px; padding-top:10px; border-top:1px solid var(--rule) }
.sources .inline { margin-top:9px }
.segments { flex-wrap: wrap }
.local-links { flex-wrap: wrap; margin-top: 10px; border-top: 1px solid var(--rule); padding-top: 6px; gap: 4px 10px }
.meters { display: grid; grid-template-columns: repeat(3, minmax(0,1fr)); gap: 12px; margin-top: 12px }
.meters strong { display: block; font-size: 19px; margin: 3px 0; overflow-wrap: anywhere }
.meters button { padding: 0; min-height: 18px }
fieldset { border: 0; min-width: 0; margin: 0; padding: 0 }
.fields { display: grid; grid-template-columns: repeat(auto-fit, minmax(145px,1fr)); gap: 12px; margin: 13px 0 }
label { display: grid; gap: 5px; min-width: 0; font-size: 12px }
select, input { width: 100%; min-width: 0 }
p { font-size: 12px }
.bottom, .review, .actions { margin-top: 13px }
.review h2 { overflow-wrap: anywhere }
summary { cursor: pointer; overflow-wrap: anywhere }
pre, .reply { white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; line-height: 1.6 }
pre { font-size: 12px; background: var(--muted); padding: 12px; border-radius: 9px }
.reply { margin-top: 12px }
</style>
