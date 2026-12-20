<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { Archive, CalendarDays, ChartPie, UserRound } from 'lucide-vue-next'
import UsageProfile from './UsageProfile.vue'
import DiskGrowth from './DiskGrowth.vue'
import SessionLifecycle from './SessionLifecycle.vue'
import ProjectCosts from './ProjectCosts.vue'
import { Files, ChartColumn, FolderGit2 } from 'lucide-vue-next'
import SpaceDiagnosis from './SpaceDiagnosis.vue'
import DailyDigest from './DailyDigest.vue'
import ArchiveView from './ArchiveView.vue'
import {
  Activity, BookOpen, CalendarClock, Search, ChartNoAxesCombined, FolderOpen, HardDrive, History, LoaderCircle,
  RotateCw, ScanLine, Settings2, ShieldCheck, X, CircleAlert, CheckCircle2, ScanSearch, Boxes, Sparkles, Wallet,
} from 'lucide-vue-next'
import { api } from './api'
import { announce, ask, dirty, error, externalBusy, notice, pending, question, refresh, rescan, scan, scanSeconds, snapshot, syncFailed, useSnapshotSync, reviewTarget } from './store'
import { stamp, t } from './display'
import Storage from './Storage.vue'
import Trends from './Trends.vue'
import Processes from './Processes.vue'
import Tasks from './Tasks.vue'
import HistoryView from './HistoryView.vue'
import Preferences from './Preferences.vue'
import Advisor from './Advisor.vue'
import Analyzer from './Analyzer.vue'
import Resources from './Resources.vue'
import CostView from './CostView.vue'
import CodingInsights from './CodingInsights.vue'
import PageSwitcher from './PageSwitcher.vue'
import ConfirmDialog from './ConfirmDialog.vue'
import './app.css'

// Keep page indexes stable for existing keyboard shortcuts and in-app links.
// Both languages remain searchable regardless of the display preference.
const tools = 'codex claude code cursor opencode gemini aider cline roo kilo continue windsurf github copilot amp qwen goose droid pi openclaw kiro antigravity trae zed junie crush hermes kimi mistral vibe codebuddy iflow qoder devin openhands auggie'
const routes = [
  { zh: '空间概览', en: 'Storage', icon: HardDrive, component: Storage,
    keywords: tools + ' 磁盘 空间占用 占用分析 清理 整理 文件 扫描 日志 开发缓存 浏览器 disk space breakdown cleanup scan logs caches npm cargo node rust go python pip xcode playwright chromium' },
  { zh: '增长趋势', en: 'Trends', icon: ChartNoAxesCombined, component: Trends,
    keywords: '增长 空间预测 历史 低空间 预警 磁盘 可用空间 disk space forecast growth budget alert' },
  { zh: '后台进程', en: 'Processes', icon: Activity, component: Processes,
    keywords: '活动监视器 内存 压力 交换 cpu ram monitor memory swap pid' },
  { zh: '大文件与重复项', en: 'Large & duplicate files', icon: ScanSearch, component: Analyzer,
    keywords: '磁盘分析 下载 影片 查重 重复文件 disk analyzer downloads movies duplicates' },
  { zh: 'Docker 与模型', en: 'Docker & models', icon: Boxes, component: Resources,
    keywords: '镜像 容器 本地模型 权重 构建缓存 回收 image container cache ollama lm studio gguf hugging face' },
  { zh: '智能分析', en: 'AI insights', icon: Sparkles, component: Advisor,
    keywords: '整理建议 增长原因 计划建议 大语言模型 服务接口 advice assistant deepseek openai ollama api llm' },
  { zh: '任务临时区', en: 'Task folders', icon: FolderOpen, component: Tasks,
    keywords: tools + ' 工具接入 归档 临时目录 自定义 预设 scratch agent cli archive wrap harnesses mcp' },
  { zh: '整理记录', en: 'History', icon: History, component: HistoryView,
    keywords: '恢复 还原 撤销 整理历史 废纸篓 计划记录 restore recover undo trash schedule runs' },
  { zh: '定期与偏好', en: 'Settings', icon: Settings2, component: Preferences,
    keywords: '设置 定期扫描 定时任务 计划 自动清理 保护 保留期 试算 提醒 通知 语言 主题 外观 深色 preferences schedule protect retention alerts language theme dark' },
  { zh: '模型成本', en: 'Model costs', icon: Wallet, component: CostView,
    keywords: '用量 费用 价格 账单 导入 统计 计费 token usage price billing import ccusage deepseek openai' },
  { zh: '助手体检', en: 'Agent checkup', icon: BookOpen, component: CodingInsights,
    keywords: 'ai编程分析 coding context 处理建议 诊断 记忆 长期指令 技能 配置 查重 连接 memory memories mcp server agents.md rules instructions skills codex claude code cursor gemini opencode' },
  { zh: 'AI 开发日报', en: 'AI daily report', icon: CalendarDays, component: DailyDigest,
    keywords: '工作 日报 总结 用量 成本 任务 趋势 记忆 mcp daily digest report usage' },
  { zh: '智能归档', en: 'Smart archive', icon: Archive, component: ArchiveView,
    keywords: '压缩 解压 释放空间 还原 保留日志 antigravity codex archive compress reclaim space restore' },
  { zh: '空间诊断', en: 'Space diagnosis', icon: ChartPie, component: SpaceDiagnosis,
    keywords: '深度诊断 分析 占用 数据库 文件 风险 归档 冷数据 antigravity codex cold history diagnosis' },
  { zh: '使用画像', en: 'Usage profile', icon: UserRound, component: UsageProfile,
    keywords: '用户画像 开发者画像 AI 编程行为洞察 编程习惯 会话 更新 时段 工具分布 codex antigravity claude profile activity sessions habits' },
  { zh: '磁盘增长归因', en: 'Disk changes', icon: ChartColumn, component: DiskGrowth,
    keywords: '整机 全盘 系统盘 增长 进程 写入 文件 项目 可用空间 归因 快照 disk changes baseline writes pid project machine' },
  { zh: '项目成本', en: 'Project costs', icon: FolderGit2, component: ProjectCosts,
    keywords: '项目分析 成本 费用 导入 用量 账单 会话 token billing project usage codex claude' },
  { zh: '会话管理', en: 'Session review', icon: Files, component: SessionLifecycle,
    keywords: '生命周期 复查 归档 会话 标记 保留 sessions lifecycle review keep codex antigravity' },
]
const pages = computed(() => routes.map((item, index) => ({
  ...item, index, title: t(item.zh, item.en),
  shortcut: index < 10 ? '⌘' + ((index + 1) % 10) : '',
})))
// Preserve page IDs for shortcuts, deep links and the native status menu.
// Only the current section's destinations appear in the window toolbar.
const groups = [
  { zh: '磁盘空间', en: 'Disk space', icon: HardDrive, ids: [0, 15, 1, 13] },
  { zh: '清理与归档', en: 'Cleanup', icon: Archive, ids: [12, 3, 7] },
  { zh: 'AI 工作区', en: 'AI workspace', icon: Sparkles, ids: [11, 14, 17, 10, 5] },
  { zh: '用量与成本', en: 'Usage & costs', icon: Wallet, ids: [16, 9] },
  { zh: '开发资源', en: 'Dev resources', icon: Boxes, ids: [2, 4, 6] },
  { zh: '定期与偏好', en: 'Settings', icon: Settings2, ids: [8] },
]
const tabNames: Record<number, [string, string]> = {
  0: ['空间概览', 'Overview'], 15: ['增长归因', 'Disk changes'], 1: ['增长趋势', 'Trends'],
  13: ['空间诊断', 'Diagnosis'], 11: ['开发日报', 'Daily report'], 14: ['使用画像', 'Profile'],
  17: ['会话管理', 'Sessions'], 10: ['助手体检', 'Checkup'], 5: ['智能分析', 'AI insights'],
}
const sections = computed(() => groups.map(group => ({
  ...group, name: t(group.zh, group.en),
  items: group.ids.map(id => {
    const destination = pages.value[id]!
    const label = tabNames[id]
    return { ...destination, tab: label ? t(...label) : destination.title,
      keywords: [group.zh, group.en, destination.keywords].join(' ') }
  }),
})))
const destinations = computed(() => sections.value.flatMap(group => group.items))
const switching = ref(false)
const blocked = computed(() => !!question.value || (!!pending.value && pending.value !== 'refresh'))
const page = ref(0)
const active = computed(() => sections.value.find(group => group.ids.includes(page.value))!)
const refreshKey = ref(0)
const startWithCheckup = ref(false)
const startWithArchive = ref(false)
const startWithDiagnosis = ref(false)
const startWithImports = ref(false)
const startWithUsage = ref('')
const syncSnapshot = useSnapshotSync()
const current = computed(() => pages.value[page.value]!)
async function navigate(index: number, tool = '', usage = '') {
  switching.value = false
  if (blocked.value) return false
  if (index === page.value) return true
  if (dirty.value && !await ask({
    title: t('放弃未保存的偏好？', 'Discard unsaved changes?'),
    description: t('离开后仍使用上次保存的整理规则。', 'Your previously saved rules will stay in effect.'),
    confirm: t('放弃修改', 'Discard changes'), caution: true,
  })) return false
  reviewTarget.value = index === 0 ? tool : ''
  startWithCheckup.value = index === 5 && tool === 'checkup'
  startWithArchive.value = index === 5 && tool === 'archive'
  startWithDiagnosis.value = index === 5 && tool === 'diagnosis'
  startWithImports.value = index === 9 && tool === 'imports'
  startWithUsage.value = index === 0 ? usage : ''
  page.value = index
  return true
}
function trayBlocked() {
  if (!pending.value && !question.value && !switching.value) return false
  announce(t('请先完成当前操作，再从菜单栏重试。', 'Finish the current action, then retry from the menu bar.'))
  return true
}
function openFromTray(index: number) {
  if (!Number.isInteger(index) || !routes[index] || trayBlocked()) return
  if (index === page.value && [11, 12, 14, 15, 17].includes(index)) {
    refreshKey.value++
    return
  }
  syncSnapshot()
  void navigate(index)
}
async function scanFromTray() {
  if (trayBlocked() || !await navigate(0)) return
  await rescan()
}
function onKey(event: KeyboardEvent) {
  if (!event.metaKey || event.altKey || event.shiftKey || event.ctrlKey || question.value || event.isComposing) return
  if (event.key.toLowerCase() === 'k') {
    event.preventDefault()
    if (!blocked.value && !event.repeat) switching.value = !switching.value
    return
  }
  if (/^[0-9]$/.test(event.key) || event.key === ',') {
    event.preventDefault()
    void navigate(event.key === ',' ? 8 : event.key === '0' ? 9 : Number(event.key) - 1)
  } else if (event.key === 'r') {
    event.preventDefault()
    if (!switching.value && [0, 1, 5, 14].includes(page.value) && snapshot.value) void rescan()
  }
}
const listeners: Array<() => void> = []
// Mirror only the existence of a draft. Its contents stay in Preferences.
watch(dirty, value => {
  void invoke('settings_draft', { dirty: value }).catch(e => { error.value = String(e) })
}, { immediate: true })
async function confirmQuit() {
  switching.value = false
  if (trayBlocked()) return
  if (dirty.value && !await ask({
    title: t('放弃未保存的偏好并退出？', 'Discard unsaved settings and quit?'),
    description: t('下次启动仍使用上次保存的设置。', 'Your previously saved settings will be used next time.'),
    confirm: t('放弃并退出', 'Discard and quit'), caution: true,
  })) return
  try { await invoke('discard_settings_and_quit') } catch(e) { error.value = String(e) }
}
onMounted(async () => {
  window.addEventListener('keydown', onKey)
  refresh()
  try {
    listeners.push(await api.onRefresh(syncSnapshot))
    listeners.push(await listen('afterrun-confirm-quit', confirmQuit))
    listeners.push(await listen<number>('afterrun-navigate', ({payload}) => openFromTray(payload)))
    listeners.push(await api.onTrayScan(scanFromTray))
    listeners.push(await api.onScheduleError(() => {
      syncSnapshot()
      error.value = t('计划任务遇到问题，请查看整理记录并重新扫描。', 'A scheduled task encountered a problem. Check History and scan again.')
    }))
  }
  catch (e) { error.value = String(e) }
})
onUnmounted(() => {
  window.removeEventListener('keydown', onKey)
  listeners.forEach(stop => stop())
})
</script>

<template>
  <div class="shell">
    <aside>
      <div class="brand" data-tauri-drag-region>
        <svg width="40" height="40" viewBox="0 0 40 40" aria-hidden="true">
          <defs><linearGradient id="brand" x2=".22" y2="1"><stop stop-color="#61caff"/><stop offset="1" stop-color="#1454e4"/></linearGradient></defs>
          <rect width="40" height="40" rx="11" fill="url(#brand)"/>
          <path d="M9 14l6.5 6.5L9 27m11-1h10" stroke="#fff" stroke-width="3" fill="none" stroke-linecap="round" stroke-linejoin="round"/>
          <path d="M26 6q.5 6 6.5 6.5-6 .5-6.5 7-.5-6.5-6.5-7Q25.5 12 26 6" fill="#fff"/>
        </svg>
        <div>AfterRun<small>{{ t('收工', 'for macOS') }}</small></div>
      </div>
      <button class="switch-trigger" :disabled="blocked" aria-haspopup="dialog" aria-keyshortcuts="Meta+K" @click="switching = true">
        <Search aria-hidden="true" />{{ t('查找页面', 'Find a page') }}<kbd>⌘K</kbd>
      </button>
      <nav :aria-label="t('主导航','Main navigation')">
        <button v-for="section in sections" :key="section.en"
          :aria-current="active === section ? 'page' : undefined"
          :title="section.items.map(item => item.title).join(' · ')"
          @click="navigate(section.ids[0]!)">
          <component :is="section.icon" aria-hidden="true"/>{{ section.name }}
          <span v-if="section.ids.includes(8) && dirty" class="unsaved" :title="t('未保存', 'Unsaved')" />
        </button>
      </nav>
      <div class="side-bottom">
        <button v-if="snapshot?.next_run" class="next" @click="navigate(8)">
          <CalendarClock aria-hidden="true"/>
          <span><small>{{ t('下次扫描', 'Next scan') }}</small>
            <strong>{{ stamp(snapshot.next_run) }}</strong>
          </span>
        </button>
        <div v-else class="privacy"><ShieldCheck :size="15" />{{ t('扫描记录仅存本机', 'Saved locally') }}</div>
      </div>
    </aside>
    <main>
      <header data-tauri-drag-region>
        <h1 :class="{ 'page-heading': active.items.length > 1 }">{{ current.title }}</h1>
        <div v-if="active.items.length > 1" class="page-links" role="group" :aria-label="active.name">
          <button v-for="item in active.items" :key="item.index" :aria-label="item.title"
            :title="item.title + (item.shortcut ? '  ' + item.shortcut : '')"
            :aria-current="item.index === page ? 'page' : undefined" @click="navigate(item.index)">
            {{ item.tab }}
          </button>
        </div>
        <div class="actions" v-if="[0, 1, 5, 14].includes(page) && snapshot">
          <small v-if="pending==='scan' && scanSeconds">{{ t('正在统计文件大小 · ', 'Measuring files · ') }}{{ scanSeconds }}{{ t(' 秒',' s') }}</small>
          <small v-else-if="scan">{{ t('上次扫描 ', 'Last scan ') }}{{ stamp(scan.at, true) }}</small>
          <button v-if="scan || page === 1 || page === 14" :disabled="!!pending" @click="rescan"
            :title="scan ? t('上次扫描 ', 'Last scan ') + stamp(scan.at, true) + '  ·  ⌘R' : '⌘R'">
            <LoaderCircle v-if="pending === 'scan'" class="spin" /><RotateCw v-else-if="scan"/><ScanLine v-else/>
            {{ pending === 'scan' ? t('扫描中', 'Scanning') : scan ? t('重新扫描','Rescan') : t('开始扫描','Scan') }}
          </button>
        </div>
      </header>
      <div v-if="error" class="banner error" role="alert">
        <CircleAlert :size="17"/><span>{{ error }}</span>
        <button class="icon" :aria-label="t('关闭','Dismiss')" @click="error = ''"><X/></button>
      </div>
      <div v-if="externalBusy && snapshot" class="banner warning" role="status">
        <LoaderCircle class="spin" :size="17"/><span>{{ t('后台处理中，当前显示上次记录。完成后会自动刷新。','Another operation is running. Showing the last snapshot until it finishes.') }}</span>
        <button :disabled="!!pending" @click="syncSnapshot">{{ t('刷新状态','Refresh status') }}</button>
      </div>
      <div v-else-if="syncFailed && snapshot" class="banner warning" role="status">
        <CircleAlert :size="17"/><span>{{ t('未能更新本机记录，当前显示上次读取的内容。','Showing the previous snapshot. Local records could not be updated.') }}</span>
        <button :disabled="!!pending" @click="syncSnapshot">{{ t('重新读取','Retry') }}</button>
      </div>
      <div v-if="snapshot?.unfinished_schedule && !error && !syncFailed && !externalBusy" class="banner warning" role="status">
        <CircleAlert :size="17"/><span>{{ stamp(snapshot.unfinished_schedule) }} · {{ t('计划未正常完成，请先核对整理记录。', 'Scheduled run interrupted. Review History before retrying.') }}</span>
        <button v-if="page !== 7" :disabled="!!pending" @click="navigate(7)">{{ t('查看记录', 'View History') }}</button>
      </div>
      <div v-if="pending && !['refresh', 'reveal'].includes(pending)" class="progress" role="progressbar" :aria-label="t('处理中','Working')" />
      <component v-if="snapshot" :is="current.component" v-bind="page === 5 ? { startWithCheckup, startWithArchive, startWithDiagnosis } : page === 0 ? { startWithUsage } : page === 9 ? { startWithImports } : [11, 12, 14, 15, 17].includes(page) ? { refreshKey } : {}"
        @navigate="navigate($event)" @imports="navigate(9,'imports')" @archive="navigate(12)" @archive-advice="navigate(5,'archive')"
        @usage="navigate(0, '', $event)"
        @history="navigate(7)" @settings="navigate(8)" @advice="navigate(5, page === 13 ? 'diagnosis' : '')" @diagnosis="navigate(13)"
        @checkup-advice="navigate(5, 'checkup')" @checkup="navigate(10)" @storage="navigate(0)"
        @review-tool="navigate(0, $event)" @analyzer="navigate(3)" @costs="navigate(9)" />
      <div v-else-if="externalBusy" class="empty" role="status">
        <LoaderCircle class="spin" :size="26"/><h2>{{ t('收工正在后台处理任务','AfterRun is working in the background') }}</h2>
        <p>{{ t('任务结束后会自动读取本机记录。请保持后台任务运行。','Local records will load automatically when the current operation finishes.') }}</p>
        <button :disabled="!!pending" @click="syncSnapshot"><RotateCw/>{{ t('刷新状态','Refresh status') }}</button>
      </div>
      <div v-else-if="pending" class="empty"><LoaderCircle class="spin" :size="26" />{{ t('正在读取本机记录…', 'Loading local history…') }}</div>
      <div v-else class="empty">
        <CircleAlert :size="32"/><h2>{{ t('无法读取本机数据', 'Unable to read local data') }}</h2>
        <p>{{ t('请在 AfterRun 桌面应用中重试。', 'Retry in the AfterRun desktop app.') }}</p>
        <button @click="refresh"><RotateCw />{{ t('重试','Retry') }}</button>
      </div>
      <div class="toast" v-if="notice" role="status"><CheckCircle2 :size="16" />{{ notice }}</div>
    </main>
    <ConfirmDialog v-if="question"/>
    <PageSwitcher v-else-if="switching" :pages="destinations" :current="page"
      @dismiss="switching = false" @navigate="navigate"/>
  </div>
</template>
