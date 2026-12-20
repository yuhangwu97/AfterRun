import type { Point, Snapshot } from './api'
import { observations } from './forecast'

interface Counts {
  at: number; memory: number; instructions: number; skills: number; servers: number
  documents_partial: boolean; mcp_partial: boolean
}
interface Requests {
  count: number; measured: number; priced: number; tokens: string; estimates: Record<string, number>
}
export interface DigestReport {
  requests: Record<string, Requests>
  archives: Record<string, { reduced: number; expanded: number; operations: number; last_reduction_at: number | null }>
  tasks: Record<string, { finished: number; failed: number; reopened: number }>
  imports: { source: string; day: string; tokens: number; usd: number | null }[]
  checkups: Record<string, Counts>
}

export function localDay(seconds: number) {
  const date = new Date(seconds * 1000)
  return [date.getFullYear(), date.getMonth() + 1, date.getDate()].map(n => String(n).padStart(2, '0')).join('-')
}

// List only observations. Neither a missing day nor a missing folder is a zero.
export function reportDays(state: Snapshot, report: DigestReport | undefined, now: number) {
  const today = localDay(now)
  const start = new Date(now * 1000)
  start.setDate(start.getDate() - 89)
  const first = localDay(start.getTime() / 1000)
  const dates = new Set([
    today, ...state.points.map(row => localDay(row.at)),
    ...state.tasks.map(row => localDay(row.created_at)),
    ...state.receipts.map(row => localDay(row.at)),
    ...Object.keys(report?.archives ?? {}),
    ...Object.keys(report?.requests ?? {}), ...Object.keys(report?.tasks ?? {}),
    ...Object.keys(report?.checkups ?? {}), ...(report?.imports ?? []).map(r => r.day),
  ])
  return [...dates].filter(day => day >= first && day <= today).sort().reverse()
}

export function storageDay(points: Point[], now: number, day: string) {
  const history = observations(points, now)
  const index = history.findIndex(p => localDay(p.at) === day)
  if (index < 0) return
  const current = history[index]
  const previous = history[index - 1]
  const tools = Object.entries(current.tools)
    .map(([name, size]) => ({ name, size }))
    .sort((a, b) => b.size - a.size)
  const ids = Object.keys(current.groups)
  const shared = previous ? ids.filter(id => previous.groups[id] != null) : []
  const subset = !!previous && (shared.length !== ids.length || shared.length !== Object.keys(previous.groups).length)
  const change = shared.length ? shared.reduce((n, id) => n + current.groups[id] - previous.groups[id], 0) : null
  // Historical group keys do not carry tool labels. When scope changes,
  // attributing a change in a tool's full total to matched folders is unsafe.
  const drivers = previous && !subset && shared.length ? tools.flatMap(tool => {
    const before = previous.tools[tool.name]
    return before == null || before === tool.size ? [] : [{ name: tool.name, change: tool.size - before }]
  }).sort((a, b) => Math.abs(b.change) - Math.abs(a.change)) : []
  return {
    at: current.at, free: current.free, bytes: tools.reduce((n, tool) => n + tool.size, 0),
    tools, baseline: previous?.at, change, shared: shared.length, subset, driver: drivers[0],
  }
}

// Include the chosen civil day. Local noon avoids a 24-hour assumption at DST boundaries.
export function archiveWindow(report: DigestReport, points: Point[], now: number, day: string, span: 7 | 30) {
  const oldest = new Date(now * 1000)
  oldest.setDate(oldest.getDate() - 89)
  const floor = localDay(oldest.getTime() / 1000)
  const dates = Array.from({ length: span }, (_, i) => {
    const date = new Date(day + 'T12:00:00')
    date.setDate(date.getDate() + i + 1 - span)
    return localDay(date.getTime() / 1000)
  }).filter(date => date >= floor)
  const series = dates.map(date => ({ date, record: report.archives[date] }))
  let reduced = 0, expanded = 0, operations = 0, peak = 0, lastReduction = 0
  for (const { record } of series) {
    if (!record) continue
    reduced += record.reduced
    expanded += record.expanded
    operations += record.operations
    peak = Math.max(peak, record.reduced, record.expanded)
    lastReduction = Math.max(lastReduction, record.last_reduction_at ?? 0)
  }

  // A scan records the last complete reading of a day. Comparing against a
  // pre-compression reading would mix the original saving into later activity.
  const readings = lastReduction ? observations(points, now)
    .filter(p => p.at > lastReduction && localDay(p.at) <= day) : []
  const first = readings[0], last = readings[readings.length - 1]
  const shared = readings.length < 2 ? [] : Object.keys(first.groups)
    .filter(key => last.groups[key] != null)
  const change = shared.length
    ? shared.reduce((sum, id) => sum + last.groups[id] - first.groups[id], 0) : null
  return {
    start: dates[0] ?? day, clipped: dates.length < span, series, peak, operations,
    reduced, expanded, net: reduced - expanded, lastReduction,
    samples: readings.length, from: first?.at, to: last?.at, shared: shared.length, change,
  }
}

export function importedUsage(report: DigestReport | undefined, day: string) {
  const sources = report?.imports.filter(row => row.day === day) ?? []
  return {
    sources,
    tokens: sources.reduce((n, r) => n + BigInt(r.tokens), 0n),
    usd: sources.reduce((n, r) => n + (r.usd ?? 0), 0),
    priced: sources.filter(r => r.usd !== null).length,
  }
}

export function checkupDay(report: DigestReport | undefined, day: string) {
  const now = report?.checkups[day]
  if (!report || !now) return
  const previousDay = Object.keys(report.checkups).filter(key => key < day).sort().pop()
  const prior = previousDay ? report.checkups[previousDay] : undefined
  const rows = (['memory', 'instructions', 'skills', 'servers'] as const).map(key => {
    const incomplete = key === 'servers' ? 'mcp_partial' : 'documents_partial'
    const change = prior && !prior[incomplete] && !now[incomplete] ? now[key] - prior[key] : null
    return { key, value: now[key], partial: now[incomplete], change }
  })
  return { rows, at: now.at, previousDay, partial: rows.some(row => row.partial || (prior && row.change === null)) }
}
