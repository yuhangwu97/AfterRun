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

// A primary file can move to a later date on the next scan. Compare the
// distribution within one snapshot, never sums across snapshots. Omit the
// scan day from both weeks so that the last partial day cannot skew them.
export function behavior(scan: Scan, tool: string, span: 7 | 30) {
  const history = profile(scan, 30)
  const rows = history.tools.filter(row => !tool || row.name === tool)
  if (!rows.length) return
  const partial = history.missing || scan.warnings.length > 0
  const weekly = (start: number) => {
    const dates = history.dates.slice(start, start + 7)
    const bands = [0, 0, 0, 0]
    const tools = rows.map(row => {
      const week = row.values.slice(start, start + 7)
      week.forEach(day => day.forEach((n, hour) => { bands[Math.floor(hour / 6)] += n }))
      return { name: row.name, daily: week.map(sum) }
    })
    const files = sum(bands)
    const interval = ['00:00–06:00', '06:00–12:00', '12:00–18:00', '18:00–24:00']
      .find((_, i) => bands[i] > files / 2)
    return {
      range: dates[0].slice(5) + ' – ' + dates[6].slice(5),
      days: dates.filter((_, i) => tools.some(row => row.daily[i] > 0)).length,
      files, interval,
      counts: tools.map(row => ({ name: row.name, count: sum(row.daily) })),
    }
  }
  const recent = weekly(history.dates.length - 8)
  const prior = weekly(history.dates.length - 15)
  const delta = recent.files - prior.files
  const comparable = !partial && [recent, prior].every(week => week.days >= 3 && week.files >= 5)
  const moves = recent.counts.map(({ name, count }, i) => ({ name, delta: count - prior.counts[i].count }))
    .filter(move => Math.sign(move.delta) === Math.sign(delta))
    .sort((a, b) => Math.abs(b.delta) - Math.abs(a.delta))
  const driver = comparable && delta !== 0 && rows.length > 1 && moves[0]?.delta !== moves[1]?.delta
    ? moves[0] : undefined
  // Same-day observations do not indicate concurrent use, shared projects
  // or duplicate work. Filtering keeps dates that include the chosen tool.
  const overlap = history.dates.flatMap((date, i) => {
    if (i < history.dates.length - span) return []
    const names = history.tools.filter(row => sum(row.values[i]) > 0).map(row => row.name)
    return names.length >= 2 && (!tool || names.some(name => name === tool)) ? [{ date, names }] : []
  }).reverse()
  return { recent, prior, delta, driver, partial, comparable, overlap, multiple: history.tools.length > 1 }
}
