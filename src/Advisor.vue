<script setup lang="ts">
import { computed, ref, watch, onMounted, onUnmounted, nextTick } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { ArrowRight, ShieldCheck, Sparkles, LoaderCircle, ScanLine } from 'lucide-vue-next'
import { ask, answer, pending, run, scan, snapshot, rescan, lastAdvice } from './store'
import { bytes, stamp as displayTime, t, toolName } from './display'

defineEmits<{storage: []; settings: []; costs: []; reviewTool: [tool:string]}>()
type Preview = { stamp: string; message: string }
const focus = ref('space')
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
const invalid = computed(() => (focus.value === 'space' && !eligible.value) || !model.value.trim() || (local.value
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
const priorities = computed(() => ranked.value.filter(g => g.eligible > 0)
  .sort((a,b) => b.eligible-a.eligible).slice(0,3))
const auto = computed(() => snapshot.value!.settings.automatic)
watch(provider, value => { model.value = value === 'deepseek' ? 'deepseek-flash' : ''; key.value = '' })
watch(endpoint, () => { key.value = '' })
watch([focus, model, endpoint, () => scan.value?.id, () => snapshot.value?.settings.language], () => {
  key.value = ''
  preview.value = undefined
  showData.value = false
})
async function review() {
  if (invalid.value || !scan.value) return
  key.value = ''
  const ok = await run('preview', async () => {
    preview.value = await invoke<Preview>('advice_preview', {focus: focus.value, endpoint: endpoint.value, model: model.value.trim()})
    showData.value = true
  })
  if (!ok) preview.value = undefined
  await nextTick()
  reviewArea.value?.scrollIntoView({block: 'nearest'})
}
async function send() {
  if (!preview.value || cannotSend.value || !scan.value) return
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
  if (!confirmed || cannotSend.value) { forget(); return }
  await run('advice', async () => {
    const request = { stamp, endpoint: destination, model: selected, key: local.value ? '' : key.value.trim(), focus: focus.value, confirm: true }
    key.value = ''
    const text = await invoke<string>('analyze_report', { request })
    lastAdvice.value = { scanId: source.id, at: source.at, model: selected, text }
    preview.value = undefined
    showData.value = false
    await nextTick()
    answerArea.value?.scrollIntoView({block: 'start'})
  })
}
</script>

<template>
  <div v-if="!scan" class="empty">
    <Sparkles :size="31"/>
    <h2>{{ t('先获取本机空间数据', 'Scan your tools first') }}</h2>
    <p>{{ t('本地统计无需联网。发送给模型前，你可以先核对每一项数据。', 'The scan runs locally. You can review every detail before sharing a summary.') }}</p>
    <button class="primary" :disabled="!!pending" @click="rescan"><ScanLine/>{{ t('开始扫描','Start scan') }}</button>
  </div>
  <div v-else class="scroll">
    <div class="panel local-report">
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
          <button v-for="[value,title] in [['space', t('整理建议','Cleanup')],['growth', t('增长原因','Growth')],['schedule', t('计划建议','Schedule')]]" type="button" :key="value"
            :aria-pressed="focus === value" @click="focus = value">{{ title }}</button>
        </div>
        <p v-if="focus === 'space'">{{ !eligible ? t('没有可整理的文件。可改选增长原因或计划建议。', 'No eligible files. Choose Growth or Schedule instead.') : t('模型只对候选工具排序。容量和整理范围由本机核对。','The model ranks tools only. Sizes and rules are verified locally.') }}</p>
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
          <small class="grow">{{ t('只发送工具名、容量和规则摘要，不含路径、文件内容、会话或任务名。','Shares tool names, sizes and policy totals. No paths, file contents, chats or task names.') }}</small>
          <button type="submit" :disabled="invalid">{{ t('预览数据','Preview data') }}</button>
        </div>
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
      <small :class="{warning: lastAdvice.scanId !== scan.id}">{{ displayTime(lastAdvice.at) }} ·
        {{ lastAdvice.scanId !== scan.id ? t('依据较早的扫描，数据已变化','Based on an earlier scan') : t('本次扫描 · 仅保留到退出应用', 'Current scan · Kept until you quit') }}</small>
      <p>{{ t('建议可能有误。模型无权移动文件、执行命令或修改偏好。','Verify model advice. It cannot move files, run commands or change settings.') }}</p>
      <div class="reply">{{ lastAdvice.text }}</div>
    </div>
  </div>
</template>
<style scoped>
.local-report, .review, .form { padding: 15px 18px }
.local-report { background: var(--muted) }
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
