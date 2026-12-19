import type { Point } from './api'

export const MIN_DAYS = 5
export const DAY = 86_400
const MIN_RATE = 1_000_000 // Decimal MB per day, like the Finder units in display.ts.

interface Reading { at: number; value: number }
interface Pace { lower: number; median: number; upper: number }
type Status = 'off' | 'reached' | 'boundary' | 'collecting' | 'stale' | 'noisy' | 'flat' | 'away'
  | 'crossing' | 'near' | 'beyond'

export interface Estimate {
  name: string // Empty for free space. Tools use their original scan keys.
  samples: Reading[]
  target: number
  status: Status
  pace?: Pace
  projection?: {
    horizon: number
    strong: boolean
    // Day offsets from the last complete sample. Omit dates outside the horizon.
    earliest?: number
    center?: number
    latest?: number
  }
}

// Keep the latest reading per local date even across a time-zone change.
// Never fill unobserved dates or replace a missing tool with zero bytes.
export function observations(points: Point[], now: number) {
  const start = new Date(now * 1000)
  start.setHours(0,0,0,0)
  start.setDate(start.getDate() - 89)
  const dates = new Map<string, Point>()
  for (const p of points) {
    if (!Number.isFinite(p.at) || p.at > now || p.at * 1000 < start.getTime()) continue
    const key = new Date(p.at * 1000).toDateString()
    if ((dates.get(key)?.at ?? 0) < p.at) dates.set(key,p)
  }
  return [...dates.values()].sort((a,b) => a.at - b.at)
}

function quantile(sorted: number[], fraction: number) {
  const index = (sorted.length - 1) * fraction
  const left = Math.floor(index)
  return sorted[left] + (sorted[Math.ceil(index)] - sorted[left]) * (index - left)
}

function median(values: number[]) {
  return quantile(values.sort((a,b) => a-b), .5)
}

function rates(readings: Reading[]) {
  const result: number[] = []
  for (let j = 1; j < readings.length; j++) {
    const b = readings[j]
    for (let i = 0; i < j; i++) {
      const a = readings[i]
      result.push((b.value - a.value) * DAY / (b.at - a.at))
    }
  }
  return result.sort((a,b) => a-b)
}

// A median trend can survive a single spike but also mask a new plateau.
// Require agreement with recent samples and check the projection's anchor.
function quality(samples: Reading[], pace: Pace, cadence: number) {
  const { lower, upper, median: rate } = pace
  if (Math.max(Math.abs(lower), Math.abs(upper)) < MIN_RATE) {
    const values = samples.map(s => s.value)
    const span = (samples[samples.length - 1].at - samples[0].at) / DAY
    return Math.max(...values) - Math.min(...values) < MIN_RATE * span ? 'flat' : 'noisy'
  }
  const magnitude = Math.abs(rate)
  if (magnitude < MIN_RATE || lower * upper <= 0 || upper - lower > magnitude) return 'noisy'
  const recent = quantile(rates(samples.slice(-5)), .5) / rate
  if (recent < .25 || recent > 4 || quantile(rates(samples.slice(-3)), .5) * rate <= 0) return 'noisy'

  const last = samples[samples.length - 1]
  const anchors = samples.map(s => s.value + rate * ((last.at - s.at) / DAY))
  const center = median(anchors)
  const deviation = median(anchors.map(value => Math.abs(value - center)))
  const step = magnitude * cadence
  if (deviation > 2 * step || Math.abs(last.value - center) > Math.max(4 * deviation, 2 * step)) {
    return 'noisy'
  }
  return samples.length >= 10 && upper - lower <= .5 * magnitude && deviation <= step
    && recent >= .5 && recent <= 2 ? 'strong' : 'moderate'
}

// rows come from observations(). Compare free space and each tool independently.
export function estimate(rows: Point[], name: string, target: number, fresh: boolean, now: number): Estimate {
  const samples: Reading[] = []
  for (const p of rows) {
    const value = name ? p.tools[name] : p.free
    if (Number.isFinite(value) && value >= 0) samples.push({ at: p.at, value })
  }
  const result: Estimate = { name, samples, target, status: 'collecting' }
  const last = samples[samples.length - 1]
  const gap = last && (name ? target - last.value : last.value - target)
  // Free space alerts strictly below the floor. Tool budgets are inclusive.
  if (!target) result.status = 'off'
  else if (gap < 0 || (name && gap === 0)) result.status = 'reached'
  else if (gap === 0) result.status = 'boundary'
  if (samples.length < MIN_DAYS) return result

  const slopes = rates(samples)
  const pace = {
    lower: quantile(slopes,.25), median: quantile(slopes,.5), upper: quantile(slopes,.75),
  }
  result.pace = pace
  if (result.status !== 'collecting') return result

  const cadence = median(samples.slice(1).map((s,i) => (s.at - samples[i].at) / DAY))
  const age = (now - last.at) / DAY
  if (!fresh || last.at !== rows[rows.length - 1].at || age > Math.min(8, Math.max(2, cadence * 1.5))) {
    return { ...result, status: 'stale' }
  }
  const grade = quality(samples, pace, cadence)
  if (grade === 'noisy' || grade === 'flat') return { ...result, status: grade }
  if (name ? pace.median < 0 : pace.median > 0) return { ...result, status: 'away' }

  const span = (last.at - samples[0].at) / DAY
  const horizon = span >= 15 ? 30 : span >= 7 ? 14 : 7
  const days = (rate: number) => {
    const offset = gap / Math.abs(rate)
    return offset <= horizon ? offset : undefined
  }
  const center = days(pace.median)
  const earliest = days(name ? pace.upper : pace.lower)
  if (earliest != null && earliest <= age) return { ...result, status: 'stale' }
  const latest = days(name ? pace.lower : pace.upper)
  return {
    ...result, status: center != null ? 'crossing' : earliest != null ? 'near' : 'beyond',
    projection: { horizon, strong: grade === 'strong', earliest, center, latest },
  }
}
