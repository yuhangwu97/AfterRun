<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import {
  Activity, ChartNoAxesCombined, FolderOpen, HardDrive, History, LoaderCircle,
  RotateCw, ScanLine, Settings2, ShieldCheck, X, CircleAlert, CheckCircle2, ScanSearch, Boxes, Sparkles, Wallet,
} from 'lucide-vue-next'
import { api } from './api'
import { ask, dirty, error, notice, pending, question, refresh, rescan, scan, snapshot, syncFailed, useSnapshotSync, reviewTarget } from './store'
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
import { BookOpen } from 'lucide-vue-next'
import ConfirmDialog from './ConfirmDialog.vue'
import './app.css'

const pages = computed(() => [
  { title: t('空间概览', 'Storage'), icon: HardDrive, component: Storage },
  { title: t('增长趋势', 'Trends'), icon: ChartNoAxesCombined, component: Trends },
  { title: t('后台进程', 'Processes'), icon: Activity, component: Processes },
  { title: t('大文件与重复项', 'Large & duplicate files'), icon: ScanSearch, component: Analyzer },
  { title: t('Docker 与模型', 'Docker & models'), icon: Boxes, component: Resources },
  { title: t('智能分析', 'AI insights'), icon: Sparkles, component: Advisor },
  { title: t('任务临时区', 'Task folders'), icon: FolderOpen, component: Tasks },
  { title: t('整理记录', 'History'), icon: History, component: HistoryView },
  { title: t('定期与偏好', 'Settings'), icon: Settings2, component: Preferences },
  { title: t('模型成本', 'Model costs'), icon: Wallet, component: CostView },
  { title: t('AI 编程分析', 'Coding context'), icon: BookOpen, component: CodingInsights },
])
const menuOrder = [0,1,2,10,3,4,5,9,6,7,8]
const page = ref(0)
const syncSnapshot = useSnapshotSync()
const current = computed(() => pages.value[page.value]!)
async function navigate(index: number, tool = '') {
  if (index === page.value || question.value || (pending.value && pending.value !== 'refresh')) return
  if (dirty.value && !await ask({
    title: t('放弃未保存的偏好？', 'Discard unsaved changes?'),
    description: t('离开后仍使用上次保存的整理规则。', 'Your previously saved rules will stay in effect.'),
    confirm: t('放弃修改', 'Discard changes'), caution: true,
  })) return
  reviewTarget.value = index === 0 ? tool : ''
  page.value = index
}
function onKey(event: KeyboardEvent) {
  if (!event.metaKey || event.altKey || event.shiftKey || question.value) return
  if (/^[0-9]$/.test(event.key) || event.key === ',') {
    event.preventDefault()
    void navigate(event.key === ',' ? 8 : event.key === '0' ? 9 : Number(event.key) - 1)
  } else if (event.key === 'r') {
    event.preventDefault()
    if ((page.value <= 1 || page.value === 5) && snapshot.value) void rescan()
  }
}
const listeners: Array<() => void> = []
onMounted(async () => {
  window.addEventListener('keydown', onKey)
  refresh()
  try {
    listeners.push(await api.onRefresh(syncSnapshot))
    listeners.push(await api.onTrayScan(() => {
      if (pending.value || question.value) {
        error.value = t('请先完成当前操作，然后重试扫描。','Finish the current operation, then retry the scan.')
      } else void rescan()
    }))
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
      <nav :aria-label="t('主导航','Main navigation')">
        <template v-for="index in menuOrder" :key="index">
          <h3 v-if="index === 0">{{ t('监测', 'Monitor') }}</h3>
          <h3 v-if="index === 10">{{ t('分析', 'Inspect') }}</h3>
          <h3 v-if="index === 6">{{ t('管理', 'Manage') }}</h3>
          <button :aria-current="index === page ? 'page' : undefined" :title="pages[index]!.title + (index < 10 ? '  ⌘' + ((index+1)%10) : '')" @click="navigate(index)">
            <component :is="pages[index]!.icon" :size="17" />{{ pages[index]!.title }}
            <span v-if="index === 8 && dirty" class="unsaved" />
          </button>
        </template>
      </nav>
      <div class="side-bottom">
        <div v-if="snapshot?.next_run" class="next">
          <small>{{ t('下次扫描', 'Next scan') }}</small>
          <strong>{{ stamp(snapshot.next_run) }}</strong>
        </div>
        <div class="privacy"><ShieldCheck :size="15" />{{ t('扫描数据保存在本机', 'Scans stored locally') }}</div>
      </div>
    </aside>
    <main>
      <header data-tauri-drag-region>
        <h1>{{ current.title }}</h1>
        <div class="actions" v-if="(page <= 1 || page === 5) && snapshot">
          <small v-if="scan">{{ t('上次扫描 ', 'Last scan ') }}{{ stamp(scan.at, true) }}</small>
          <button v-if="scan || page === 1" :disabled="!!pending" @click="rescan" title="⌘R">
            <LoaderCircle v-if="pending === 'scan'" class="spin" /><RotateCw v-else-if="scan"/><ScanLine v-else/>
            {{ pending === 'scan' ? t('扫描中', 'Scanning') : scan ? t('重新扫描','Rescan') : t('开始扫描','Scan') }}
          </button>
        </div>
      </header>
      <div v-if="error" class="banner error" role="alert">
        <CircleAlert :size="17"/><span>{{ error }}</span>
        <button class="icon" :aria-label="t('关闭','Dismiss')" @click="error = ''"><X/></button>
      </div>
      <div v-if="syncFailed && snapshot" class="banner warning" role="status">
        <CircleAlert :size="17"/><span>{{ t('未能更新本机记录，当前显示上次读取的内容。','Showing the previous snapshot. Local records could not be updated.') }}</span>
        <button :disabled="!!pending" @click="syncSnapshot">{{ t('重新读取','Retry') }}</button>
      </div>
      <div v-if="snapshot?.unfinished_schedule && !error && !syncFailed" class="banner warning" role="status">
        <CircleAlert :size="17"/><span>{{ stamp(snapshot.unfinished_schedule) }} · {{ t('计划未正常完成，请先核对整理记录。', 'Scheduled run interrupted. Review History before retrying.') }}</span>
        <button v-if="page !== 7" :disabled="!!pending" @click="navigate(7)">{{ t('查看记录', 'View History') }}</button>
      </div>
      <div v-if="pending && !['refresh', 'reveal'].includes(pending)" class="progress" role="progressbar" :aria-label="t('处理中','Working')" />
      <component v-if="snapshot" :is="current.component" @history="navigate(7)" @settings="navigate(8)" @advice="navigate(5)" @storage="navigate(0)" @review-tool="navigate(0, $event)" @analyzer="navigate(3)" @costs="navigate(9)" />
      <div v-else-if="pending" class="empty"><LoaderCircle class="spin" :size="26" />{{ t('正在读取本机记录…', 'Loading local history…') }}</div>
      <div v-else class="empty">
        <CircleAlert :size="32"/><h2>{{ t('无法读取本机数据', 'Unable to read local data') }}</h2>
        <p>{{ t('请在 AfterRun 桌面应用中重试。', 'Retry in the AfterRun desktop app.') }}</p>
        <button @click="refresh"><RotateCw />{{ t('重试','Retry') }}</button>
      </div>
      <div class="toast" v-if="notice" role="status"><CheckCircle2 :size="16" />{{ notice }}</div>
    </main>
    <ConfirmDialog v-if="question"/>
  </div>
</template>
