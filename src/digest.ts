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
  archives: Record<string, { reduced: number; expanded: number }>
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
