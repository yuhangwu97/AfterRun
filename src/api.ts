import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export interface Settings {
  language: 'zh'|'en'
  theme: 'light'|'dark'|'system'
  retention_days: number
  logs: boolean
  scratch: boolean
  dev_cache: boolean
  browser_cache: boolean
  protected_groups: string[]
  harness_roots: Record<string,string>
  cadence: 'manual'|'daily'|'weekly'
  schedule_hour: number
  schedule_minute: number
  schedule_weekday: number
  background_schedule: boolean
  automatic: boolean
  low_space_gb: number
  tool_budget_gb: number
  launch_at_login: boolean
  keep_in_tray: boolean
  notifications: boolean
}
export interface SchedulePreview {
  at: number; next_run: number|null; files: number; bytes: number; logs: number; tasks: number
  protected: number; warnings: string[]; skipped_restored: number; manual_bytes: number
}
export interface Candidate { id: string; group_id: string; path: string; bytes: number; modified: number }
export interface Usage { kind: string; bytes: number; files: number; older_bytes: number; largest: number; modified: number; session_activity?: Record<string, number[]> }
export interface UsageFiles { files: {id: string; name: string; bytes: number; modified: number}[]; truncated: boolean; skipped: number }
export interface Group { id: string; tool: string; category: string; path: string; kind: 'readonly'|'log'|'task'|'dev'|'browser'; files: number; bytes: number; eligible: number; usage?: Usage[] }
export interface Scan { id: string; at: number; groups: Group[]; candidates: Candidate[]; warnings: string[]; manual_truncated: boolean; free: number; total: number }
export interface Task { id: string; name: string; path: string; created_at: number; finished_at: number|null }
export interface EntryInfo { path: string; bytes: number; state: 'skipped'|'restored'|'staged'|'trash'|'unavailable'; trash_name: string|null }
export interface Receipt { scheduled: boolean; free_change: number|null; id: string; at: number; moved: number; restored: number; bytes: number; errors: string[]; recoverable: number }
export interface Point { at: number; free: number; tools: Record<string,number>; groups: Record<string,number> }
export interface Process { pid: number; ppid: number; tool: string; name: string; cpu: number; rss: number; elapsed: number; token: string; can_stop: boolean }
export interface Monitor { processes: Process[]; memory: number; swap: number; pressure: string }
export interface ScheduleRun { at:number; source:string; state:string; files:number; eligible:number; moved:number; warnings:number }
export interface Snapshot { runs:ScheduleRun[]; home: string; settings: Settings; latest: Scan|null; points: Point[]; receipts: Receipt[]; tasks: Task[]; next_run: number|null; unfinished_schedule: number|null }
export const api = {
  state: () => invoke<Snapshot>('state'),
  scan: () => invoke<Snapshot>('scan'),
  usageFiles: (scanId: string, groupId: string, kind: string) => invoke<UsageFiles>('usage_files', {scanId, groupId, kind}),
  revealUsageFile: (scanId: string, id: string) => invoke<void>('reveal_usage_file', {scanId, id}),
  configure: (settings: Settings, expected: Settings) => invoke<Snapshot>('configure',{settings,expected}),
  protect: (scanId:string,groupId:string) => invoke<Snapshot>('protect_group',{scanId,groupId}),
  schedulePreview: (settings: Settings) => invoke<SchedulePreview>('schedule_preview',{settings}),
  clean: (scanId:string, ids:string[]) => invoke<Receipt>('clean',{scanId,ids}),
  details: (id:string) => invoke<EntryInfo[]>('details',{id}),
  restore: (id:string) => invoke<Receipt>('restore',{id}),
  restoreOne: (id:string,index:number) => invoke<Receipt>('restore_one',{id,index}),
  monitor: () => invoke<Monitor>('monitor'),
  terminate: (pid:number,token:string) => invoke<void>('terminate',{pid,token}),
  createTask: (name:string) => invoke<Task>('create_task',{name}),
  finishTask: (id:string) => invoke<void>('finish_task',{id}),
  reopenTask: (id:string) => invoke<void>('reopen_task',{id}),
  reveal: (path:string) => invoke<void>('reveal',{path}),
  onRefresh: (cb:()=>void) => listen('afterrun-refresh',cb),
  onTrayScan: (cb:()=>void) => listen("afterrun-scan",cb),
  onScheduleError: (cb:()=>void) => listen("afterrun-schedule-error",cb),
}
