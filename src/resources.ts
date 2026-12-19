import { invoke } from '@tauri-apps/api/core'

export interface DockerContainer {
  id: string; name: string; state: string
}
export interface DockerImage {
  candidate: boolean
  id: string; tags: string[]; bytes: number; shared: number | null
  references: DockerContainer[]; reported: number | null; unreferenced: boolean
}
export interface BuildCache {
  id: string; kind: string; bytes: number; in_use: boolean; shared: boolean
  last_used: string | null; uses: number
}
export interface DockerReport {
  engine: string
  at: number; context: string; api: string; layers_bytes: number | null
  images: DockerImage[]; unmatched: DockerContainer[]; running: number; other: number
  unreferenced: number; unique_estimate: number; cache: BuildCache[]
  cache_bytes: number; cache_estimate: number
}
export interface Weight {
  path: string; bytes: number; logical: number; shared: boolean
}
export interface LocalModel {
  provider: string; name: string; path: string; bytes: number; shared_bytes: number
  files: number; largest: Weight[]
}
export interface ModelReport {
  at: number; bytes: number; files: number; shared_bytes: number; skipped: number
  missing: number; models: LocalModel[]; roots: string[]
}

export const resources = {
  docker: () => invoke<DockerReport>('docker_report'),
  models: () => invoke<ModelReport>('model_report'),
  reveal: (path: string) => invoke<void>('reveal_model', { path }),
}
