import { invoke } from '@tauri-apps/api/core'

export type Scope = 'downloads' | 'movies' | 'scratch'
export interface DiskFile {
  path: string
  bytes: number
  modified: number
}
export interface DiskReport {
  at: number
  scope: Scope
  min_mb: number
  duplicates: boolean
  visited: number
  qualifying: number
  skipped: number
  unavailable: number
  files_read: number
  bytes_read: number
  entry_limit: boolean
  read_limit: boolean
  result_limit: boolean
  groups: DiskFile[][]
}

export const analyzeDisk = (scope: Scope, minMb: number, duplicates: boolean) =>
  invoke<DiskReport>('analyze_disk', { scope, minMb, duplicates })
export const revealAnalysis = (path: string) => invoke<void>('reveal_analysis', { path })
