import type { Scan } from './api'
import { localDay } from './digest'

// Only these built-in groups count a primary session file. A similarly named
// custom root or an archived copy must not contribute a second observation.
const sources = [
  { id: 'codex-sessions', name: 'Codex' },
  { id: 'harness-antigravity-app', name: 'Antigravity' },
  { id: 'claude-projects', name: 'Claude Code' },
] as const

const sum = (items: number[]) => items.reduce((n, item) => n + item, 0)
const hours = () => Array<number>(24).fill(0)

export function profile(scan: Scan, span: 7 | 30) {
  const dates = Array.from({ length: span }, (_, i) => {
    const date = new Date(scan.at * 1000)
    date.setHours(12, 0, 0, 0)
    date.setDate(date.getDate() + i + 1 - span)
    return localDay(date.getTime() / 1000)
  })
  let missing = false
  const space = sources.map(({ name }) => ({
    name, bytes: sum(scan.groups.filter(g => g.tool === name).map(g => g.bytes)),
  })).filter(row => row.bytes > 0).sort((a, b) => b.bytes - a.bytes)
  const tools = sources.flatMap(({ id, name }) => {
    const group = scan.groups.find(g => g.id === id && g.tool === name)
    if (!group) return []
    const source = group.usage?.find(row => row.kind === 'sessions')
    if (!source?.session_activity) {
      // Undefined is an older inventory or an unavailable source. An empty
      // histogram on a supported source really does mean no recent files.
      if (source || !group.usage?.length) missing = true
      return []
    }
    const values = dates.map(day => source.session_activity?.[day] ?? hours())
    if (!values.every(row => Array.isArray(row) && row.length === 24 &&
      row.every(value => Number.isSafeInteger(value) && value >= 0))) {
      missing = true
      return []
    }
    const count = sum(values.map(sum))
    if (count > source.files) {
      missing = true
      return []
    }
    return [{ name, values, count }]
  }).sort((a, b) => b.count - a.count)
  return { dates, tools, space, total: sum(tools.map(t => t.count)), missing }
}

export function distribution(data: ReturnType<typeof profile>, tool: string) {
  const hourly = hours()
  const daily = data.dates.map((date, i) => {
    let count = 0
    for (const row of data.tools) {
      if (tool && row.name !== tool) continue
      row.values[i].forEach((n, h) => {
        count += n
        hourly[h] += n
      })
    }
    return { date, count }
  })
  const high = Math.max(...hourly)
  return {
    daily, hourly, high,
    active: daily.filter(d => d.count > 0).length,
    peakDays: Math.max(...daily.map(d => d.count)),
    peaks: hourly.flatMap((count, h) => high > 0 && count === high ? [h] : []),
  }
}
