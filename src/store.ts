import { computed, ref, shallowRef } from 'vue'
import { api, type Snapshot } from './api'
import { language, t, setHome } from './display'

export const snapshot = shallowRef<Snapshot>()
export const scan = computed(() => snapshot.value?.latest)
export const pending = ref('')
export const error = ref('')
export const notice = ref('')
export const dirty = ref(false)
let timeout = 0
let refreshAfter = false

export function announce(message: string) {
  notice.value = message
  window.clearTimeout(timeout)
  timeout = window.setTimeout(() => { notice.value = '' }, 5000)
}
export function accept(next: Snapshot) {
  setHome(next.home)
  snapshot.value = next
  language.value = next.settings.language
  document.documentElement.lang = language.value === 'en' ? 'en' : 'zh-CN'
  document.documentElement.dataset.theme = next.settings.theme
}

// Serialize mutating commands in the window. A tray refresh arriving during
// an operation must not replace the user's snapshot until the operation ends.
export async function run(kind: string, operation: () => Promise<void>) {
  if (pending.value) return false
  pending.value = kind
  error.value = ''
  notice.value = ''
  try {
    await operation()
    return true
  } catch (e) {
    error.value = String(e)
    return false
  } finally {
    pending.value = ''
    if (refreshAfter) {
      refreshAfter = false
      refresh()
    }
  }
}

export function refresh() {
  if (pending.value) {
    refreshAfter = true
    return
  }
  void run('refresh', async () => accept(await api.state()))
}

export function rescan() {
  return run('scan', async () => {
    accept(await api.scan())
    announce(t('扫描完成', 'Scan complete'))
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
  question.value = props
  return new Promise<boolean>(resolve => { resolveAnswer = resolve })
}
export function answer(confirmed: boolean) {
  question.value = undefined
  resolveAnswer?.(confirmed)
  resolveAnswer = undefined
}
