const url = new URL(location.href)
const language = url.searchParams.get('lang')
const zh = language === 'zh' || (language !== 'en' && navigator.language.startsWith('zh'))
const locale = document.querySelector('#locale')
const selector = document.querySelector('.selectors')
const buttons = [...selector.querySelectorAll('button')]
const screen = document.querySelector('#screen')
const imageLink = document.querySelector('#enlarge')
const copy = document.querySelector('#copy')
const views = {
  checkup: ['What should I check first?', 'One of seven MCP declarations uses plain HTTP beyond this Mac. Open that finding to see which one. When there are several kinds of findings, an optional model can rank them using counts alone.',
    '先核对哪一项？', '样本里有 7 条 MCP 声明，其中 1 条通过明文 HTTP 访问非本机地址。点这条提示就能找到对应配置。有多类线索时，还可以只发统计数字和固定提示，让模型帮你排顺序。'],
  storage: ['What can I safely review?', 'The biggest folders may hold your conversations. AfterRun separates them from old logs and eligible caches. Start with an empty selection and review every file before moving it.',
    '哪些文件值得先看？', '占用最大的目录可能保存着重要对话。收工把它们和可整理的旧日志、缓存分开，默认不勾选任何文件。移动前还能跨类别核对整份清单。'],
  forecast: ['How long until space runs low?', 'With 30 GB free and a 2 GB daily decline, the 20 GB alert is five days away. AfterRun uses at least five days of local readings and holds back a date when the pace is unstable.',
    '还要多久会触及空间提醒线？', '样本磁盘还剩 30 GB，平均每天少 2 GB，预计五天后达到 20 GB 提醒线。收工至少需要五天完整观测，变化不稳定时会暂缓预测。'],
  digest: ['Did I already tell another agent?', 'Compare up to 32 selected files offline. Follow a repeated line back to its source before deciding which instructions to keep. Each file contributes at most its first 16 KiB.',
    '这条约定，我还告诉过谁？', '一次最多比对 32 份选中的记忆、指令和技能文件。点击重复行的来源就能回看摘录。全程在本机进行，每份只读取开头 16 KiB。'],
  overlap: ['Same MCP name, different destination?', 'Review overlapping declarations and six common configuration problems across 14 tools. Compare recognized targets without launching a command or contacting a third-party server.',
    '同名的 MCP，连的是同一处吗？', '核对 14 种工具的服务声明，识别可以比对的目标和六类配置问题。收工不会执行配置中的命令，也不会探测第三方连接。']
}
if (zh) {
  document.documentElement.lang = 'zh-CN'
  document.title = 'AfterRun 收工 · 给 AI 编程助手做一次体检'
  document.querySelectorAll('[data-zh]').forEach(el => { el.textContent = el.dataset.zh })
  locale.textContent = 'English'
  locale.hreflang = 'en'
  selector.setAttribute('aria-label','产品导览')
}
function linkToTranslation() {
  const other = new URL(location.href)
  other.searchParams.set('lang',zh ? 'en' : 'zh')
  locale.href = other.href
}
function select(button, changeURL) {
  const view = button.dataset.view
  const offset = zh ? 2 : 0
  const file = view + (zh ? (['storage','forecast','checkup'].includes(view) ? '-zh' : '') : '-en')
  screen.src = 'images/' + file + '.png'
  screen.alt = button.textContent + (zh ? ' · 收工实机截图，样本数据' : ' · AfterRun with sample data')
  imageLink.href = screen.src
  imageLink.title = zh ? '打开完整截图' : 'Open the full screenshot'
  document.querySelector('#question').textContent = views[view][offset]
  document.querySelector('#caption').textContent = views[view][offset+1]
  for (const el of buttons) el.setAttribute('aria-pressed', String(el === button))
  if (changeURL && location.protocol !== 'file:') {
    const active = new URL(location.href)
    active.searchParams.set('view',view)
    history.replaceState(null, '', active.href)
  }
  linkToTranslation()
}
buttons.forEach((button,index) => {
  button.addEventListener('click', () => select(button, true))
  button.addEventListener('keydown', event => {
    if (!['ArrowLeft','ArrowRight'].includes(event.key)) return
    const step = event.key === 'ArrowLeft' ? -1 : 1
    const next = buttons[(index + step + buttons.length) % buttons.length]
    next.focus()
    select(next, true)
  })
})
select(buttons.find(el=>el.dataset.view===url.searchParams.get('view')) || buttons[0], false)
window.addEventListener('hashchange', linkToTranslation)
let reset
copy.addEventListener('click',async () => {
  const code = document.querySelector('#build')
  try {
    await navigator.clipboard.writeText(code.textContent)
    copy.textContent = zh ? '已复制' : 'Copied'
  } catch {
    const range = document.createRange()
    range.selectNodeContents(code)
    const selection = getSelection()
    selection.removeAllRanges()
    selection.addRange(range)
    copy.textContent = zh ? '按 ⌘C 复制' : 'Press ⌘C'
  }
  clearTimeout(reset)
  reset = setTimeout(() => { copy.textContent = zh ? '复制命令' : 'Copy commands' },2500)
})
