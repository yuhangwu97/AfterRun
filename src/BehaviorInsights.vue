<script setup lang="ts">
import { computed } from 'vue'
import { ArrowRight } from 'lucide-vue-next'
import type { Scan } from './api'
import { t } from './display'
import { behavior } from './profile'
import { pending } from './store'

const props = defineProps<{ scan: Scan; tool: string; span: 7 | 30 }>()
defineEmits<{ navigate: [index: number] }>()
const insight = computed(() => behavior(props.scan, props.tool, props.span))
const signed = (n: number) => (n > 0 ? '+' : '') + n.toLocaleString()
const action = computed(() => {
  const d = insight.value
  if (!d || d.partial) return
  if (d.comparable && d.delta > 0) return {
    index: 15, label: t('磁盘归因', 'Disk attribution'),
    note: t('文件数差异无法说明占用变化。查看哪些项目和文件占用了更多空间。', 'File counts cannot explain disk usage. Check which projects and files grew.'),
  }
  if (d.overlap.length) return {
    index: 16, label: t('项目成本', 'Project costs'),
    note: t('多个工具在同一天有更新。按项目核对用量，看看支出集中在哪里。', 'Several tools wrote files on the same day. Review costs by project to see where spending concentrates.'),
  }
  if (d.comparable) return {
    index: 17, label: t('会话管理', 'Sessions'),
    note: t('整理前先核对最近更新的会话，保留仍在使用的任务。', 'Review recently updated sessions before archiving and keep active tasks intact.'),
  }
})
</script>

<template>
  <template v-if="insight">
    <div class="section-title">
      <h2>{{ t('AI 编程行为洞察', 'AI coding insights') }}</h2>
      <small>{{ tool || t('全部来源', 'All sources') }} · {{ t('近两周对比，不含扫描当天', 'Two full weeks before the scan date') }}</small>
    </div>
    <section class="panel insights">
      <div class="periods">
        <div v-for="(week, i) in [insight.recent, insight.prior]" :key="week.range">
          <small>{{ i === 0 ? t('最近 7 天', 'Last 7 days') : t('此前 7 天', 'Previous 7 days') }} · {{ week.range }}</small>
          <div class="measure">
            <b>{{ week.files.toLocaleString() }}</b>
            <span>{{ t('个文件', week.files === 1 ? 'file' : 'files') }}</span>
            <small>{{ t(`分布在 ${week.days} 天`, `Across ${week.days} ${week.days === 1 ? 'day' : 'days'}`) }}</small>
          </div>
        </div>
      </div>
      <p v-if="insight.partial">{{ t('部分来源缺少统计，仅列出已识别的文件。请重新扫描后再对比。', 'Coverage is incomplete. Only recorded files are shown. Rescan before comparing.') }}</p>
      <p v-else-if="!insight.comparable">{{ t('样本较少。两段时间各有至少 5 个文件、分布在至少 3 天时才比较差异。', 'Too few samples to compare. Each period needs at least 5 files across 3 or more days.') }}</p>
      <div v-else class="inline changes">
        <span class="tag">{{ t('文件数', 'Files') }} {{ signed(insight.delta) }}</span>
        <span class="tag">{{ t('更新天数', 'Days with updates') }} {{ signed(insight.recent.days - insight.prior.days) }}</span>
        <small v-if="insight.driver">{{ insight.delta > 0 ? t('文件数增加最多', 'Largest increase') : t('文件数减少最多', 'Largest decrease') }} · {{ insight.driver.name }} {{ signed(insight.driver.delta) }}</small>
      </div>
      <div v-if="insight.comparable && insight.prior.interval && insight.recent.interval && insight.prior.interval !== insight.recent.interval">
        {{ t('过半数文件最后写入的时段发生变化', 'Time window covering most last writes') }} · {{ insight.prior.interval }} → {{ insight.recent.interval }}
      </div>
      <p>{{ t('按本次扫描中文件的最后修改日期分组。再次写入会改变归属日期，无法还原每天的操作次数。', 'Files are grouped by last write in this scan. A later write moves the file to a new date, so these counts cannot measure daily actions.') }}</p>
      <details v-if="insight.overlap.length" :key="tool + span + scan.id">
        <summary>{{ t(`多工具同日更新 · 所选 ${span} 天中有 ${insight.overlap.length} 天`, `Days with writes from multiple tools · ${insight.overlap.length} of ${span}`) }}</summary>
        <p>{{ t('含扫描当天。同日更新不代表同时使用或处理同一个项目。', 'Includes the scan day. Same-day writes do not imply simultaneous use or work on the same project.') }}</p>
        <div class="dates">
          <div v-for="day in insight.overlap" :key="day.date" class="inline">
            <small>{{ day.date }}</small><span>{{ day.names.join(' · ') }}</span>
          </div>
        </div>
      </details>
      <p v-else-if="insight.multiple && !insight.partial">{{ t(`所选 ${span} 天内未见多个工具同日更新。`, `No same-day writes from multiple tools in the selected ${span} days.`) }}</p>
      <div v-if="action" class="inline next">
        <p>{{ action.note }}</p>
        <button class="link" :disabled="!!pending" @click="$emit('navigate', action.index)">{{ action.label }}<ArrowRight/></button>
      </div>
    </section>
  </template>
</template>

<style scoped>
.section-title, .changes, .next { flex-wrap: wrap; gap: 5px 10px }
.section-title { margin: 17px 0 8px }
.insights { padding: 12px 16px; display: grid; gap: 8px; font-size: 12px }
.periods { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(202px, 100%), 1fr)); gap: 8px }
.periods > div { background: var(--muted); border-radius: 8px; padding: 8px 11px }
.periods > div:first-child { background: var(--tint) }
.measure { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px; margin-top: 3px }
.measure b { font-size: 20px; letter-spacing: -.025em }
.measure small { margin-left: auto }
.changes .tag { font-weight: 550; color: var(--ink) }
summary { color: var(--link); font-weight: 550 }
details p { margin: 5px 0 }
.dates { max-height: 145px; overflow-y: auto }
.dates .inline { padding: 4px 0; border-top: 1px solid var(--rule) }
.dates small { flex-shrink: 0; font-variant-numeric: tabular-nums }
.next { border-top: 1px solid var(--rule); padding-top: 6px }
.next p { flex: 1 1 230px; color: var(--ink) }
.next button { margin-left: auto }
@media(max-width: 920px) {
  .insights { padding-inline: 12px }
}
</style>
