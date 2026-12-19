import { ref } from 'vue'

export const language = ref(navigator.language.startsWith('zh') ? 'zh' : 'en')
export const t = (zh: string, en: string) => language.value === 'zh' ? zh : en

const names: Record<string, [string, string]> = {
  logs: ['诊断日志', 'Diagnostic logs'],
  sessions: ['历史会话', 'Conversations'],
  worktrees: ['工作树', 'Worktrees'],
  checkpoints: ['恢复快照', 'Checkpoints'],
  cache: ['缓存', 'Caches'],
  extensions: ['扩展与插件', 'Extensions'],
  scratch: ['任务临时区', 'Task folders'],
  downloads: ['下载缓存', 'Downloads'],
  state: ['本地数据', 'Local data'],
  temp: ['临时数据', 'Temporary files'],
  brain: ['任务资料 · brain', 'Task data · brain'],
  database: ['数据库与辅助文件', 'Databases & sidecars'],
  archive: ['归档会话', 'Archived conversations'],
  visualizations: ['可视化产物', 'Visualizations'],
  artifacts: ['生成产物', 'Artifacts'],
  images: ['图片与截图', 'Images & screenshots'],
  attachments: ['附件', 'Attachments'],
  skills: ['技能', 'Skills'],
  plugins: ['插件', 'Plugins'],
}
export const categoryName = (key: string) => names[key] ? t(...names[key]) : key
const hues: Record<string, string> = {
  Codex: '#4288ed', 'Claude Code': '#e48252', AfterRun: '#13a690',
  npm: '#d65c66', Cargo: '#a6694d', Go: '#06a6cb', pip: '#cc9d28', Xcode: '#5579c5', Chromium: '#6772d5',
  Cursor: '#8970d2', OpenCode: '#8394ac', 'Gemini CLI': '#ca6fac', Playwright: '#87ac48',
}
export function color(key: string) {
  if (hues[key]) return hues[key]
  let hash = 0
  for (const c of key) hash = (hash * 31 + c.charCodeAt(0)) >>> 0
  return 'hsl(' + (hash % 360) + ', 52%, 55%)'
}
export const toolName = (key: string) => key === 'AfterRun' ? t('任务临时区', 'Task folders') : key

// Decimal units match Finder. Positive sub-KB values are never rounded to zero.
export function bytes(n: number) {
  if (!Number.isFinite(n)) return '—'
  const units = ['B', 'KB', 'MB', 'GB', 'TB', 'PB']
  let level = 0
  let value = Math.abs(n)
  while (level < units.length - 1 && value >= 999.95) { value /= 1000; level++ }
  return (n < 0 ? '−' : '') + value.toFixed(level === 0 || value >= 100 ? 0 : value < 10 ? 2 : 1) + ' ' + units[level]
}
export const delta = (n: number) => (n > 0 ? '+' : '') + bytes(n)

export function stamp(seconds: number, compact = false) {
  if (!seconds) return '—'
  const d = new Date(seconds * 1000)
  const mins = d.getHours().toString().padStart(2, '0') + ':' + d.getMinutes().toString().padStart(2,'0')
  if (compact && d.toDateString() === new Date().toDateString()) return t('今天 ', 'Today ') + mins
  const date = d.toLocaleDateString(t('zh-CN', 'en-US'), {
    month: 'short', day: 'numeric', year: d.getFullYear() === new Date().getFullYear() ? undefined : 'numeric',
  })
  return date + ' ' + mins
}

let home = ''
export function setHome(path: string) { home = path }
export function shortPath(path: string) {
  if (home && path.startsWith(home + '/')) return '~' + path.slice(home.length)
  return path.replace(/^\/Users\/[^/]+\//, '~/')
}
