<script setup lang="ts">
import { computed, ref } from 'vue'
import { ChevronRight } from 'lucide-vue-next'
import { snapshot } from './store'
import { bytes, stamp, t } from './display'

const runs = computed(() => snapshot.value?.runs ?? [])
const shown = ref(6)
const origins: Record<string, [string, string]> = {
  desktop: ['桌面端', 'Desktop'],
  background: ['后台', 'Background'],
  cli: ['命令行', 'CLI'],
}
const outcomes: Record<string, [string, string]> = {
  scanned: ['已扫描', 'Scanned'],
  moved: ['已移入废纸篓', 'Moved to Trash'],
  partial: ['有提示', 'With warnings'],
  failed: ['执行失败', 'Failed'],
  interrupted: ['执行中断', 'Interrupted'],
}
const origin = (key: string) => origins[key] ? t(...origins[key]) : key
const outcome = (key: string) => outcomes[key] ? t(...outcomes[key]) : key
const incomplete = (state: string) => state === 'failed' || state === 'interrupted'
</script>

<template>
  <details class="panel">
    <summary>
      <ChevronRight :size="15" aria-hidden="true"/>
      <span class="grow">{{ t('计划记录与本机数据', 'Run history and local data') }}</span>
      <small v-if="runs.length" :class="{warning: incomplete(runs[0].state) || runs[0].warnings}">
        {{ stamp(runs[0].at, true) }} · {{ outcome(runs[0].state) }}
      </small>
      <small v-else>{{ t('尚无计划记录', 'No runs yet') }}</small>
    </summary>
    <div class="info caption">
      <span class="path">~/Library/Application Support/AfterRun/</span>
      {{ t('本机保留最近 90 次计划记录、90 天的每日空间趋势和最新扫描清单。', 'This Mac keeps the last 90 scheduled runs, 90 days of daily storage trends and the latest scan.') }}
      <p v-if="runs.length">{{ t('候选占用包含只能手动整理的缓存。实际移动和恢复详情见「整理记录」。', 'Candidate sizes include manual-only caches. See History for moves and restores.') }}</p>
    </div>
    <div class="row" v-for="(run, i) in runs.slice(0, shown)" :key="i">
      <div class="item-text">
        <strong>{{ stamp(run.at) }} · {{ origin(run.source) }}</strong>
        <small v-if="incomplete(run.state)">{{ t('统计未完成，请核对整理记录。', 'Totals unavailable. Check History for any file moves.') }}</small>
        <small v-else>
          {{ t('候选 ' + run.files + ' 项', 'Candidates ' + run.files) }} ({{ bytes(run.eligible) }})
          · {{ t('已移入废纸篓 ', 'Moved to Trash ') + run.moved }}
          <span v-if="run.warnings" class="warning"> · {{ t('提示 ', 'Warnings ') + run.warnings }}</span>
        </small>
      </div>
      <span class="tag" :class="{error: incomplete(run.state), warning: run.state === 'partial'}">{{ outcome(run.state) }}</span>
    </div>
    <div v-if="runs.length > shown" class="row">
      <button type="button" class="link" @click="shown += 12">{{ t('显示更早的记录', 'Show earlier runs') }} ({{ runs.length - shown }})</button>
    </div>
  </details>
</template>

<style scoped>
.panel { margin-top: 12px }
summary { display: flex; align-items: center; gap: 8px; padding: 12px 16px }
summary::-webkit-details-marker { display: none }
details[open] summary svg { transform: rotate(90deg) }
.info { padding: 12px 16px; border-block: 1px solid var(--rule); background: var(--muted) }
.path { display: block; color: var(--ink); margin-bottom: 5px }
p { margin: 4px 0 0 }
.row { padding-block: 10px; font-variant-numeric: tabular-nums }
</style>
