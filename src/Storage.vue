<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue'
import { ChevronRight, FolderOpen, LockKeyhole, Trash2, CircleAlert, ShieldCheck, Settings2, Sparkles } from 'lucide-vue-next'
import { api, type Candidate } from './api'
import { accept, announce, ask, pending, reveal, run, scan, snapshot } from './store'
import { bytes, categoryName, color, shortPath, stamp, t, toolName } from './display'
import Welcome from './Welcome.vue'

const emit = defineEmits<{ history: []; settings: []; advice: [] }>()
const lane = ref('all')
const lanes = computed(() => [
  ['all', t('全部','All')], ['ai', t('AI 工具','AI tools')], ['dev', t('开发缓存','Dev caches')],
  ['browser', t('浏览器','Browsers')], ['task', t('任务','Tasks')],
])
const laneNote = computed(() => ({
  dev: t('只可手动整理。请先结束构建，后续可能需要重新下载依赖或编译。','Manual only. Stop builds first. Dependencies may need downloading or recompiling.'),
  browser: t('请先退出浏览器和自动化任务。只整理识别出的旧缓存，保留安装包、登录状态与配置。','Quit browsers and automation first. Only old cache entries qualify. Installations and profile data stay in place.'),
  ai: t('会话、工作树和配置受保护。仅指定格式的旧诊断日志可以整理。','Only recognized old diagnostics qualify. Chats, worktrees and settings stay protected.'),
  task: t('只检查已登记且过期的临时文件。可在任务临时区撤回标记。','Only approved, expired temporary files qualify. Reopen a task to protect it.'),
}[lane.value]))
const filter = ref('')
const eligibleOnly = ref(false)
const expanded = ref('')
const limit = ref(50)
const chosen = shallowRef(new Set<string>())
const settings = computed(() => snapshot.value!.settings)
const groups = computed(() => (scan.value?.groups ?? []).filter(g => lane.value === 'all'
  || (lane.value === 'ai' ? ['log','readonly'].includes(g.kind) : g.kind === lane.value)))
const groupIds = computed(() => new Set(groups.value.map(g => g.id)))
const candidates = computed(() => (scan.value?.candidates ?? []).filter(f => groupIds.value.has(f.group_id)))
const tools = computed(() => {
  const map = new Map<string, number>()
  for (const g of groups.value) map.set(g.tool, (map.get(g.tool) ?? 0) + g.bytes)
  return Array.from(map, ([name,size]) => ({ name, size })).sort((a,b) => b.size - a.size)
})
const total = computed(() => tools.value.reduce((sum,v) => sum + v.size, 0))
const over = computed(() => settings.value.tool_budget_gb && tools.value.filter(v => v.size >= settings.value.tool_budget_gb * 1e9).map(v => toolName(v.name)).join(', '))
const low = computed(() => settings.value.low_space_gb > 0 && !!scan.value?.total && scan.value.free < settings.value.low_space_gb * 1e9)
const index = computed(() => {
  const map = new Map<string, Candidate[]>()
  for (const file of candidates.value) {
    if (!map.has(file.group_id)) map.set(file.group_id, [])
    map.get(file.group_id)!.push(file)
  }
  return map
})
const visible = computed(() => groups.value
  .filter(g => !filter.value || g.tool === filter.value)
  .map(g => {
    const files = index.value.get(g.id) ?? []
    return { ...g, filesToMove: files, available: sum(files), count: files.reduce((n,f) => n + Number(chosen.value.has(f.id)), 0) }
  })
  .filter(g => !eligibleOnly.value || g.filesToMove.length)
  .sort((a,b) => eligibleOnly.value ? b.available-a.available : b.bytes-a.bytes))
const selectable = computed(() => visible.value.flatMap(g => g.filesToMove))
const selected = computed(() => selectable.value.filter(f => chosen.value.has(f.id)))
const sum = (list: Candidate[]) => list.reduce((n,f) => n + f.bytes, 0)
function toggle(files: Candidate[], checked: boolean) {
  const next = new Set(chosen.value)
  for (const file of files) {
    if (checked) next.add(file.id)
    else next.delete(file.id)
  }
  chosen.value = next
}
function expand(id: string) {
  limit.value = 50
  expanded.value = expanded.value === id ? '' : id
}
watch([lane, () => scan.value?.id], () => { filter.value = ''; eligibleOnly.value = false })
watch([lane, filter, () => scan.value?.id], () => {
  chosen.value = new Set()
  expanded.value = ''
})
async function cleanup() {
  const id = scan.value?.id
  const files = selected.value
  const caches = files.some(file => groups.value.some(group => group.id === file.group_id && ['dev','browser'].includes(group.kind)))
  if (!id || !files.length || !await ask({
    title: t('移入废纸篓？', 'Move to Trash?'),
    description: t(
      '共 ' + files.length + ' 个文件，' + bytes(sum(files)) + '。移动后原路径不可用。废纸篓中的文件仍占用磁盘空间，清空后无法恢复。',
      files.length + ' file(s), ' + bytes(sum(files)) + '. Original paths will stop working. Files still use disk space in the Trash. Emptying it prevents recovery.'
    ) + (caches ? t('\n包含手动缓存。请先退出浏览器并结束构建。下次使用可能重新下载或编译。','\nIncludes caches. Quit browsers and stop builds first. Future runs may need to download or compile again.') : ''),
    confirm: t('移入废纸篓','Move to Trash'), files: files.map(f => f.path),
  })) return
  if (await run('clean', async () => {
    const receipt = await api.clean(id, files.map(f => f.id))
    accept(await api.state())
    announce(t('已移动 ' + receipt.moved + ' 个文件，' + receipt.errors.length + ' 条提示', 'Moved ' + receipt.moved + ' file(s) · ' + receipt.errors.length + ' notices'))
  })) emit('history')
}
</script>

<template>
  <Welcome v-if="!scan"/>
  <template v-else>
    <div class="scroll">
      <div class="lanes inline">
        <div class="segments">
          <button v-for="[key,label] in lanes" :key="key" :aria-pressed="lane === key" @click="lane = key">{{ label }}</button>
        </div>
        <button class="link end" @click="emit('advice')"><Sparkles/>{{ t('智能分析','AI insights') }}</button>
      </div>
      <p v-if="laneNote" class="note">{{ laneNote }}</p>
      <div class="metrics">
        <div><small>{{ t('工具占用', 'Tracked storage') }}</small><strong>{{ bytes(total) }}</strong></div>
        <div class="candidate"><small>{{ t('可整理', 'Eligible') }}</small><strong>{{ bytes(sum(candidates)) }}</strong></div>
        <div><small>{{ t('磁盘可用', 'Free on disk') }}</small><strong :class="{ warning: low }">{{ scan.total ? bytes(scan.free) : '—' }}</strong></div>
      </div>
      <div class="distribution" aria-hidden="true">
        <span v-for="v in tools.filter(item => item.size)" :key="v.name" :style="{ background: color(v.name), flexGrow: v.size, opacity: !filter || filter === v.name ? 1 : .32 }"/>
      </div>
      <p v-if="scan.manual_truncated && ['all','dev','browser'].includes(lane)" class="caption">
        {{ t('本批只展示部分可整理缓存，容量按当前批次计算。整理后重新扫描可查看下一批。','Only part of the eligible cache is shown. Eligible size covers this batch. Rescan after cleanup for more.') }}
      </p>
      <div v-if="tools.length" class="legend">
        <button v-for="v in tools" :key="v.name" class="link" :aria-pressed="filter === v.name" @click="filter = filter === v.name ? '' : v.name">
          <i class="dot" :style="{background: color(v.name)}"/>{{ toolName(v.name) }}<small>{{ bytes(v.size) }}</small>
        </button>
        <button v-if="filter" class="link reset" @click="filter = ''">{{ t('显示全部', 'Show all') }}</button>
      </div>
      <div v-if="low || over" class="alerts warning">
        <div v-if="low">{{ t('磁盘可用空间低于 ', 'Free disk space is below ') }}{{ settings.low_space_gb }} GB</div>
        <div v-if="over">{{ t('达到单工具提醒阈值', 'Tool budget reached') }} ({{ settings.tool_budget_gb }} GB) · {{ over }}</div>
      </div>
      <details v-if="scan.warnings.length" class="alerts warning">
        <summary><CircleAlert :size="14"/> {{ t('扫描提示', 'Scan notes') }} ({{ scan.warnings.length }})</summary>
        <div v-for="(warning,i) in scan.warnings" :key="i">{{ warning }}</div>
      </details>
      <div class="section-title">
        <div class="segments">
          <button :aria-pressed="!eligibleOnly" @click="eligibleOnly = false">{{ t('全部目录', 'All folders') }}</button>
          <button :aria-pressed="eligibleOnly" @click="eligibleOnly = true">{{ t('可整理文件', 'Eligible files') }}</button>
        </div>
        <button class="link" @click="emit('settings')"><Settings2/>{{ t('保留至少 ' + settings.retention_days + ' 天', 'Keep for ' + settings.retention_days + '+ days') }}</button>
      </div>
      <div v-if="visible.length" class="panel">
        <div class="list-head inline">
          <input type="checkbox" :disabled="!selectable.length" :aria-label="t('选择列表内全部可整理文件', 'Select eligible files in view')"
            :checked="!!selectable.length && selected.length === selectable.length"
            :indeterminate="selected.length > 0 && selected.length < selectable.length" @change="toggle(selectable, selected.length !== selectable.length)"/>
          <span class="grow">{{ t('工具与目录', 'Tool and folder') }}</span>
          <span class="size">{{ t('可整理','Eligible') }}</span><span class="size">{{ t('总占用','Total') }}</span>
        </div>
        <div v-for="group in visible" :key="group.id" class="entry">
          <div class="group inline">
            <input v-if="group.filesToMove.length" type="checkbox" :checked="group.count === group.filesToMove.length"
              :aria-label="toolName(group.tool) + ' · ' + categoryName(group.category) + ' · ' + shortPath(group.path)"
              :indeterminate="!!group.count && group.count < group.filesToMove.length" @change="toggle(group.filesToMove, group.count < group.filesToMove.length)"/>
            <span v-else class="locked" :title="group.kind === 'readonly' ? t('仅统计，禁止整理','Read-only') : t('暂无匹配的文件','No eligible files')"><LockKeyhole :size="14"/></span>
            <button class="group-name grow" :aria-expanded="expanded === group.id" @click="expand(group.id)">
              <ChevronRight :class="{ open: expanded === group.id }"/>
              <span class="grow"><strong class="truncate">{{ group.tool }} · {{ categoryName(group.category) }}</strong>
                <span class="path truncate" :title="shortPath(group.path)">{{ shortPath(group.path) }}</span>
              </span>
            </button>
            <span class="size" :class="{ good: group.filesToMove.length }">{{ group.filesToMove.length ? bytes(group.available) : '—' }}</span>
            <span class="size">{{ bytes(group.bytes) }}</span>
            <button class="icon" :title="t('在访达中显示', 'Show in Finder')" :disabled="!!pending" @click="reveal(group.path)"><FolderOpen/></button>
          </div>
          <div class="details" v-if="expanded === group.id">
            <div class="path">{{ shortPath(group.path) }}</div>
            <small>{{ group.files }} {{ t('个文件','files') }} ·
              {{ group.kind === 'readonly' ? t('仅统计占用，文件受保护。','Read-only. Files are protected.')
                : group.filesToMove.length ? t('可整理 ' + group.filesToMove.length + ' 个文件','Eligible files · ' + group.filesToMove.length)
                : t('没有符合当前整理条件的文件。', 'No files meet the current cleanup rules.') }}
            </small>
            <label class="file inline" v-for="file in group.filesToMove.slice(0,limit)" :key="file.id">
              <input type="checkbox" :checked="chosen.has(file.id)" @change="toggle([file], !chosen.has(file.id))"/>
              <span class="grow path">{{ shortPath(file.path) }}</span>
              <small class="nowrap">{{ stamp(file.modified) }}</small>
              <span class="size">{{ bytes(file.bytes) }}</span>
            </label>
            <button v-if="group.filesToMove.length > limit" class="link" @click="limit += 100">{{ t('显示更多','Show more') }}</button>
          </div>
        </div>
      </div>
      <div v-else class="empty panel">
        <ShieldCheck :size="28"/>
        <h2>{{ eligibleOnly ? t('暂无可整理文件', 'No eligible files') : t('没有发现受支持的目录', 'No supported folders found') }}</h2>
        <p v-if="lane === 'dev'">{{ t('识别 npm、Cargo、Go、pip 与 Xcode 的默认缓存。','Looks for the default npm, Cargo, Go, pip and Xcode caches.') }}</p>
        <p v-else-if="lane === 'browser'">{{ t('识别 Chromium 和 Playwright 的已知本机缓存目录。','Looks for known Chromium and Playwright caches.') }}</p>
        <p v-else>{{ t('未满足规则的文件会保留在原处。', 'Files outside the current rules stay where they are.') }}</p>
      </div>
    </div>
    <footer class="action-bar">
      <div>
        <strong>{{ t('已选 ' + selected.length + ' 个文件','Selected ' + selected.length + ' file(s)') }} · {{ bytes(sum(selected)) }}</strong>
        <small>{{ t('移动后仍占磁盘空间，清空废纸篓后才会释放。', 'Files still take up space until the Trash is emptied.') }}</small>
      </div>
      <button class="primary large" :disabled="!selected.length || !!pending" @click="cleanup">
        <Trash2/>{{ pending === 'clean' ? t('正在整理…','Moving…') : t('核对并整理', 'Review cleanup') }}
      </button>
    </footer>
  </template>
</template>

<style scoped>
.lanes { flex-wrap: wrap; margin-bottom: 18px }
.note { margin: -6px 0 14px; font-size: 12px }
.metrics { display: grid; grid-template-columns: 1.2fr 1fr 1fr; gap: 16px }
.metrics strong { display: block; margin-top: 2px; font-size: clamp(22px,2.65vw,36px); letter-spacing: -.04em; white-space: nowrap }
.candidate strong { color: var(--green) }
.distribution { height: 14px; border-radius: 6px; margin: 15px 0 10px; background: var(--muted); overflow: hidden; display: flex; gap: 2px }
.distribution span { min-width: 2px }
.legend { display: flex; flex-wrap: wrap; align-items: center; gap: 0 6px; margin-left: -6px }
.legend button { color: var(--ink); font-size: 12px }
.legend button[aria-pressed=true] { background: var(--tint) }
.legend button.reset { color: var(--link) }
.alerts { background: color-mix(in srgb,var(--warning) 7%,transparent); border-radius: 8px; padding: 8px 11px; font-size: 12px; margin-top: 9px; overflow-wrap: anywhere }
.alerts[open] { max-height: 160px; overflow: auto }
.alerts div + div, summary + div { margin-top: 5px }
.list-head { background: var(--muted); padding: 9px 50px 9px 14px; font-size: 11.5px; color: var(--dim) }
.entry { border-top: 1px solid var(--rule) }
.size { width: 79px; flex: none; text-align: right; font-size: 12px; white-space: nowrap }
.group { padding: 0 14px }
.group-name { text-align: left; background: none; border: 0; box-shadow: none; padding: 12px 0; font-size: 13px; white-space: nowrap }
.group-name:hover { background: transparent!important; color: var(--link) }
.group-name strong, .group-name .path { display: block; font-weight: 500 }
.group-name .path { font-size: 11px; margin-top: 2px; font-weight: 400 }
.locked { width: 15px; flex: none; color: var(--faint) }
.group-name svg { color: var(--faint) }
.open { transform: rotate(90deg) }
.details { background: var(--muted); padding: 12px 16px }
.details > small { display: block; margin: 4px 0 }
.file { border-top: 1px solid var(--rule); padding: 9px 0 }
</style>
