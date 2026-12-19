<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue'
import { ArchiveRestore, Trash2, History, CircleCheck, CircleAlert } from 'lucide-vue-next'
import { api, type Receipt, type EntryInfo } from './api'
import { accept, announce, ask, pending, run, snapshot } from './store'
import { bytes, stamp, t, shortPath, delta } from './display'

const records = computed(() => [...snapshot.value!.receipts].sort((a,b) => b.at-a.at))
const opened = ref('')
const items = shallowRef<EntryInfo[]>([])
const limit = ref(40)
// An external restore may change an expanded receipt while the window is away.
watch(records, (next, previous) => {
  if (!opened.value) return
  const batch = (list: Receipt[]) => list.find(record => record.id === opened.value)
  if (JSON.stringify(batch(next)) !== JSON.stringify(batch(previous))) {
    opened.value = ''
    items.value = []
  }
})
const states = computed(() => ({
  restored: t('已恢复', 'Restored'), staged: t('等待恢复', 'Staged'), skipped: t('已跳过', 'Skipped'),
  trash: t('废纸篓', 'Trash'), unavailable: t('不可用', 'Unavailable'),
}))
async function showFiles(record: Receipt) {
  if (opened.value === record.id) { opened.value = ''; return }
  await run('details', async () => {
    items.value = await api.details(record.id)
    opened.value = record.id
    limit.value = 40
  })
}
async function restore(record: Receipt) {
  if (!await ask({
    title: t('恢复这批文件？', 'Restore this batch?'),
    description: t(
      '将尝试恢复 ' + stamp(record.at) + ' 批次中的 ' + record.recoverable + ' 个文件。原路径有同名文件时跳过，不覆盖。',
      'Try to restore ' + record.recoverable + ' file(s) from ' + stamp(record.at) + '. Existing files at the original paths will never be overwritten.'
    ), confirm: t('恢复原位置', 'Restore files'),
  })) return
  await run('restore', async () => {
    const result = await api.restore(record.id)
    opened.value = ''
    accept(await api.state())
    announce(t('本批次累计恢复 ' + result.restored + ' 个文件', result.restored + ' file(s) restored from this batch'))
  })
}
</script>

<template>
  <div class="scroll">
    <div class="section-title">
      <p>{{ t('文件移入废纸篓后仍占磁盘空间。清空废纸篓或手动移动文件后，恢复可能不可用。', 'Files still occupy space in Trash. Recovery may be unavailable if you empty the Trash or move the files yourself.') }}</p>
    </div>
    <div v-if="!records.length" class="empty panel">
      <History :size="30"/><h2>{{ t('还没有整理记录','No cleanup history yet') }}</h2>
      <p>{{ t('执行整理后，在这里查看结果和恢复文件。','After cleanup, return here to review results and restore files.') }}</p>
    </div>
    <article v-for="record in records" :key="record.id" class="panel">
      <div class="row">
        <Trash2 v-if="record.recoverable" :size="18"/>
        <CircleAlert v-else-if="record.errors.length" class="warning" :size="18"/>
        <CircleCheck v-else class="good" :size="18"/>
        <div class="item-text">
          <strong :title="record.id">{{ stamp(record.at) }} · {{ record.scheduled ? t('定期','Scheduled') : t('手动','Manual') }} · {{ bytes(record.bytes) }}</strong>
          <small>{{ t('已移动 ' + record.moved + ' 个文件 · 已恢复 ' + record.restored + ' 个', 'Moved ' + record.moved + ' · Restored ' + record.restored) }}</small>
          <small v-if="record.free_change != null">{{ t('操作期间全盘可用空间变化', 'Volume free space change during move') }} {{ delta(record.free_change) }}</small>
        </div>
        <button class="link" :aria-expanded="opened === record.id" :disabled="!!pending" @click="showFiles(record)">{{ opened === record.id ? t('收起','Hide') : t('文件清单','Files') }}</button>
        <button v-if="record.recoverable" :disabled="!!pending" @click="restore(record)"><ArchiveRestore/>{{ t('尝试恢复','Try restore') }} ({{ record.recoverable }})</button>
        <span class="tag" v-else>{{ record.moved > 0 && record.restored === record.moved ? t('已全部恢复','Restored') : t('暂无可恢复项','No items to restore') }}</span>
      </div>
      <div v-if="opened === record.id" class="manifest">
        <div v-for="(entry,i) in items.slice(0,limit)" :key="i" class="file">
          <span>#{{ i+1 }}</span>
          <span class="path">{{ shortPath(entry.path) }}<small v-if="entry.trash_name">{{ entry.trash_name }}</small></span>
          <span>{{ bytes(entry.bytes) }}</span>
          <span>{{ states[entry.state] }}</span>
        </div>
        <button v-if="limit < items.length" class="link" @click="limit += 100">{{ t('显示更多','Show more') }}</button>
      </div>
      <details v-if="record.errors.length">
        <summary class="warning">{{ t('查看操作提示','Operation notes') }} ({{ record.errors.length }})</summary>
        <div class="path" v-for="(message,i) in record.errors" :key="i">{{ message }}</div>
      </details>
    </article>
  </div>
</template>

<style scoped>
article { margin-bottom: 10px }
.manifest { padding: 0 16px 10px; max-height: 270px; overflow: auto; user-select: text }
.file { display: grid; grid-template-columns: 44px minmax(0,1fr) 80px 75px; align-items:center; gap: 9px; padding: 7px 0; font-size:12px; border-top: 1px solid var(--rule) }
.file .path { overflow-wrap: anywhere; white-space: normal }
.file small { display: block; margin-top: 3px }
details { background: var(--muted); padding: 9px 16px; font-size: 12px; max-height: 180px; overflow: auto }
details div { margin-top: 5px }
</style>
