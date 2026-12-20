import { computed, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue'
import { api, type Receipt, type Snapshot } from './api'
import { language, t, setHome } from './display'

export const snapshot = shallowRef<Snapshot>()
export const scan = computed(() => snapshot.value?.latest)
export const pending = ref('')
export const error = ref('')
export const notice = ref('')
export const dirty = ref(false)
// A link from Trends or AI insights can narrow the next view, never select files.
export const reviewTarget = ref('')
// The last response survives navigation but never enters the persistent snapshot.
export const lastAdvice = shallowRef<{scanId?: string; at: number; model: string; text: string; focus: string}>()
let timeout = 0
let revision = 0
export const syncFailed = ref(false)
export const externalBusy = ref(false)
const busyReply = (cause: unknown) => String(cause).startsWith('AFTER_RUN_BUSY ·')

export function announce(message: string) {
  notice.value = message
  window.clearTimeout(timeout)
  timeout = window.setTimeout(() => { notice.value = '' }, 5000)
}
export function accept(next: Snapshot) {
  externalBusy.value = false
  syncFailed.value = false
  setHome(next.home)
  snapshot.value = next
  language.value = next.settings.language
  document.documentElement.lang = language.value === 'en' ? 'en' : 'zh-CN'
  document.documentElement.dataset.theme = next.settings.theme
}

// The journal write succeeded. Even if another process holds the state lock,
// never offer the previous scan again or make a completed move look like a retry.
export async function refreshAfterReceipt(receipt: Receipt) {
  try {
    accept(await api.state())
    return true
  } catch {
    const prior = snapshot.value
    if (prior) {
      snapshot.value = {
        ...prior, latest: null,
        receipts: [receipt, ...prior.receipts.filter(r => r.id !== receipt.id)],
      }
    }
    syncFailed.value = true
    return false
  }
}

// Explicit operations take priority over any read already in flight.
export async function run(kind: string, operation: () => Promise<void>) {
  if (pending.value) return false
  revision++
  pending.value = kind
  error.value = ''
  notice.value = ''
  try {
    await operation()
    return true
  } catch (e) {
    if (busyReply(e)) {
      // Retry the snapshot only. An attempted write must never be replayed.
      externalBusy.value = true
      return false
    }
    error.value = String(e)
    return false
  } finally {
    pending.value = ''
  }
}

export function refresh() {
  void run('refresh', async () => accept(await api.state()))
}

// A foreground transition may emit focus, pageshow and visibilitychange.
// Coalesce them into a single local state read. Never scan, disable a form,
// clear an operation's error, or commit a response older than a user action.
export function useSnapshotSync() {
  let scheduled = 0
  let clock = 0
  let disposed = false
  let reading = false
  let requested = false
  let retries = 0
  const blocked = () => !!pending.value || !!question.value
  function schedule(delay = 150) {
    if (disposed || reading || blocked() || !requested) return
    window.clearTimeout(scheduled)
    scheduled = window.setTimeout(read, delay)
  }
  function request() {
    requested = true
    retries = 0
    schedule()
  }
  async function read() {
    if (disposed || reading || blocked() || !requested) return
    reading = true
    requested = false
    const started = revision
    let delay = 150
    try {
      const next = await api.state()
      if (!disposed && !requested && started === revision && !blocked()) accept(next)
    } catch (cause) {
      if (!disposed && started === revision && !requested) {
        if (busyReply(cause)) {
          externalBusy.value = true
        } else if (retries < 2) {
          requested = true
          delay = ++retries * 800
        } else {
          externalBusy.value = false
          syncFailed.value = true
          if (!snapshot.value) error.value = String(cause)
        }
      }
    } finally {
      reading = false
      if (started !== revision) requested = true
      schedule(delay)
    }
  }
  watch([pending, question], () => schedule())
  function foreground() {
    if (!document.hidden && pending.value !== 'refresh') request()
  }
  onMounted(() => {
    window.addEventListener('focus', foreground)
    window.addEventListener('pageshow', foreground)
    document.addEventListener('visibilitychange', foreground)
    // A Mac can wake with the same webview still focused. A delayed tick
    // detects that case without polling the database while the app is idle.
    let previous = Date.now()
    let dueCheckedAt = 0
    clock = window.setInterval(() => {
      const now = Date.now()
      // A separate LaunchAgent can finish first without sending webview events.
      const due = (snapshot.value?.next_run ?? 0) * 1000
      const checkDue = due > 0 && now >= due && !document.hidden && now - dueCheckedAt >= 60_000
      if (checkDue) dueCheckedAt = now
      if (externalBusy.value || now - previous > 45_000 || checkDue) foreground()
      previous = now
    }, 20_000)
  })
  onUnmounted(() => {
    disposed = true
    window.clearTimeout(scheduled)
    window.clearInterval(clock)
    window.removeEventListener('focus', foreground)
    window.removeEventListener('pageshow', foreground)
    document.removeEventListener('visibilitychange', foreground)
  })
  return request
}

export const scanSeconds = ref(0)
export function rescan() {
  return run('scan', async () => {
    const start = performance.now()
    scanSeconds.value = 0
    const timer = window.setInterval(() => { scanSeconds.value = Math.floor((performance.now() - start) / 1000) }, 1000)
    try {
      const next = await api.scan()
      accept(next)
      const files = (next.latest?.groups ?? []).reduce((n,group) => n + group.files,0)
      const count = files.toLocaleString()
      const seconds = ((performance.now()-start)/1000).toFixed(1)
      announce(t('已统计 ' + count + ' 个文件 · ' + seconds + ' 秒', count + (files === 1 ? ' file counted · ' : ' files counted · ') + seconds + ' s'))
    } finally {
      window.clearInterval(timer)
    }
  })
}

export function reveal(path: string) {
  return run('reveal', () => api.reveal(path))
}

interface Question {
  title: string
  description: string
  confirm: string
  caution?: boolean
  files?: string[]
}
export const question = shallowRef<Question>()
let resolveAnswer: ((confirmed: boolean) => void) | undefined

export function ask(props: Question) {
  if (question.value || pending.value) return Promise.resolve(false)
  revision++
  question.value = props
  return new Promise<boolean>(resolve => { resolveAnswer = resolve })
}
export function answer(confirmed: boolean) {
  question.value = undefined
  resolveAnswer?.(confirmed)
  resolveAnswer = undefined
}
