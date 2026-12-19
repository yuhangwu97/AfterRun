<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue'
import { ArchiveRestore, Trash2, History, CircleCheck, CircleAlert } from 'lucide-vue-next'
import { api, type Receipt, type EntryInfo } from './api'
import { accept, announce, ask, pending, run, snapshot, refreshAfterReceipt } from './store'
import { bytes, stamp, t, shortPath, delta } from './display'

const records = computed(() => [...snapshot.value!.receipts].sort((a,b) => b.at-a.at))
const waiting = computed(() => records.value.filter(r => r.recoverable > 0))
const onlyWaiting = ref(false)
const visible = computed(() => onlyWaiting.value ? waiting.value : records.value)
const opened = ref('')
const items = shallowRef<EntryInfo[]>([])
const query = ref('')
const limit = ref(40)
const active = computed(() => visible.value.find(r => r.id === opened.value))
const states = computed(() => ({
  restored: t('已恢复', 'Restored'), staged: t('等待恢复', 'Staged'), skipped: t('已跳过', 'Skipped'),
  trash: t('废纸篓', 'Trash'), unavailable: t('不可用', 'Unavailable'),
}))
function available(item: EntryInfo) {
  return item.state === 'trash' || item.state === 'staged'
}
// Preserve the journal position across filtering, search and pagination.
const matches = computed(() => {
  const text = query.value.trim().toLowerCase()
  return items.value.map((entry, index) => ({entry, index})).filter(({entry, index}) => {
    if (onlyWaiting.value && !available(entry)) return false
    if (!text) return true
    if (/^#\d+$/.test(text)) return text === '#' + (index + 1)
    return entry.path.toLowerCase().includes(text)
      || shortPath(entry.path).toLowerCase().includes(text)
      || !!entry.trash_name?.toLowerCase().includes(text)
  })
})

function closeFiles() {
  opened.value = ''
  items.value = []
  query.value = ''
  limit.value = 40
}
watch([query, onlyWaiting], () => { limit.value = 40 })
// A foreground refresh can report a change from the CLI or Finder. A local
// restore reloads its own manifest and leaves the search open for the next file.
watch(active, (next, previous) => {
  if (!next || (previous && pending.value !== 'restore' && JSON.stringify(next) !== JSON.stringify(previous))) {
    closeFiles()
  }
}, { flush: 'sync' })

async function showFiles(record: Receipt) {
  if (opened.value === record.id) { closeFiles(); return }
  await run('details', async () => {
    const files = await api.details(record.id)
    closeFiles()
    items.value = files
    opened.value = record.id
  })
}

function recoveryNote(message: string) {
  if (message === 'destination exists; nothing overwritten') {
    return t('原位置已有同名文件，请先另行保留它再重试。', 'Destination occupied. Preserve the existing file elsewhere and retry.')
  }
  if (message === 'file in use or activity check unavailable' || message === 'file busy, missing or inaccessible') {
    return t('文件正在使用或无法访问，请关闭相关应用并检查权限。', 'File busy or inaccessible. Close the related app and check permissions.')
  }
  if (message === 'interrupted; restore the staged file') {
    return t('整理中断，文件仍在暂存区。', 'Interrupted. The file is still in staging.')
  }
  return message
}
const notes = computed(() => {
  const map = new Map<number, string>()
  for (const message of active.value?.errors ?? []) {
    const match = /^#(\d+): (.*)$/.exec(message)
    if (match) map.set(Number(match[1]) - 1, recoveryNote(match[2]))
  }
  return map
})

async function restore(record: Receipt, index?: number) {
  const item = index === undefined ? undefined : items.value[index]
  if (index !== undefined && (opened.value !== record.id || !item || !available(item))) return
  const number = index === undefined ? '' : '#' + (index + 1)
  const accepted = await ask(item ? {
    title: t('仅恢复文件 ' + number + '？', 'Restore only file ' + number + '?'),
    description: stamp(record.at) + ' · ' + bytes(item.bytes) + '\n' +
      t('只恢复下方文件，原位置已有同名文件时不会覆盖。', 'Only the file below will be restored. Existing files will not be overwritten.'),
    files: [item.path], confirm: t('仅恢复此文件', 'Restore this file'),
  } : {
    title: t('恢复整批文件？', 'Restore the entire batch?'),
    description: t(
      '将尝试恢复 ' + stamp(record.at) + ' 批次中的全部 ' + record.recoverable + ' 个可恢复文件，包括查找结果之外的文件。原位置已有同名文件时不会覆盖。',
      'Try to restore all ' + record.recoverable + ' available file(s) from ' + stamp(record.at) + ', including those outside the search results. Existing files will not be overwritten.'
    ), confirm: t('恢复整批', 'Restore batch'),
  })
  if (!accepted) return
  await run('restore', async () => {
    let result: Receipt
    try {
      result = index === undefined ? await api.restore(record.id) : await api.restoreOne(record.id, index)
    } catch (error) {
      // A row may have become unavailable while the confirmation was open.
      closeFiles()
      try { accept(await api.state()) } catch { /* Keep the original error. */ }
      throw error
    }
    try {
      if (!await refreshAfterReceipt(result)) closeFiles()
      else if (opened.value === record.id) items.value = await api.details(record.id)
    } catch {
      closeFiles()
      throw new Error(t('恢复操作已记录，但清单刷新失败。请重新查看整理记录。', 'Recovery was recorded, but the list could not refresh. Reopen History.'))
    }
    if (index === undefined) {
      announce(t('本批次累计恢复 ' + result.restored + ' 个文件', result.restored + ' file(s) restored from this batch'))
    } else {
      const message = result.errors.find(s => s.startsWith(number + ': '))
      if (message) {
        throw new Error(number + ' · ' + recoveryNote(message.slice(number.length + 2)))
      }
      const name = item?.path.split('/').pop() ?? ''
      const label = name.length > 34 ? name.slice(0, 18) + '…' + name.slice(-12) : name
      announce(t('已单独恢复文件 ', 'Restored just file ') + number + ' · ' + label)
    }
  })
}
</script>

<template>
  <div class="scroll">
    <div class="section-title">
      <p>{{ t('文件移入废纸篓后仍占磁盘空间。清空废纸篓或手动移动文件后，恢复可能不可用。', 'Files still occupy space in Trash. Recovery may be unavailable if you empty the Trash or move the files yourself.') }}</p>
    </div>
    <div v-if="records.length" class="inline filters">
      <div class="segments" role="group" :aria-label="t('筛选整理记录', 'Filter cleanup history')">
        <button :aria-pressed="!onlyWaiting" :disabled="!!pending" @click="onlyWaiting = false">{{ t('全部记录','All batches') }} · {{ records.length }}</button>
        <button :aria-pressed="onlyWaiting" :disabled="!!pending" @click="onlyWaiting = true">{{ t('待恢复','Recoverable') }} · {{ waiting.length }}</button>
      </div>
      <small>{{ t('展开文件清单可单独恢复', 'Open Files to restore an individual item') }}</small>
    </div>
    <div v-if="!records.length" class="empty panel">
      <History :size="30"/><h2>{{ t('还没有整理记录','No cleanup history yet') }}</h2>
      <p>{{ t('执行整理后，在这里查看结果和恢复文件。','After cleanup, return here to review results and restore files.') }}</p>
    </div>
    <div v-else-if="!visible.length" class="empty panel">
      <CircleCheck :size="30"/><h2>{{ t('暂无待恢复文件', 'No recoverable files') }}</h2>
      <button class="link" @click="onlyWaiting = false">{{ t('查看全部记录', 'View all batches') }}</button>
    </div>
    <article v-for="record in visible" :key="record.id" class="panel">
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
        <button v-if="record.recoverable" :disabled="!!pending" @click="restore(record)"><ArchiveRestore/>{{ t('恢复整批','Restore batch') }} ({{ record.recoverable }})</button>
        <span class="tag" v-else>{{ record.moved > 0 && record.restored === record.moved ? t('已全部恢复','Restored') : t('暂无可恢复项','No items to restore') }}</span>
      </div>
      <div v-if="opened === record.id" class="manifest">
        <div class="inline search">
          <input v-model="query" type="search" :disabled="!!pending" :aria-label="t('查找本批次文件','Search this batch')" :placeholder="t('查找文件名、路径或 #序号', 'Search name, path or #number')" autocomplete="off" spellcheck="false"/>
          <small aria-live="polite">{{ t('匹配 ' + matches.length + ' / ' + items.length + ' 项', matches.length + ' / ' + items.length + ' matches') }}</small>
        </div>
        <div class="entries">
          <p v-if="!matches.length" class="caption">{{ t('没有符合条件的文件', 'No matching files') }}</p>
          <div v-for="{entry, index} in matches.slice(0,limit)" :key="index" class="file">
            <span class="caption">#{{ index + 1 }}</span>
            <span class="path">{{ shortPath(entry.path) }}<small v-if="entry.trash_name">{{ entry.trash_name }}</small>
              <small v-if="available(entry) && notes.has(index)" class="warning">{{ notes.get(index) }}</small>
            </span>
            <span class="size">{{ bytes(entry.bytes) }}</span>
            <span :class="{ good: entry.state === 'restored' }">{{ states[entry.state] }}</span>
            <button v-if="available(entry)" class="link" :disabled="!!pending"
              :aria-label="t('单独恢复文件 #', 'Restore file #') + (index + 1)" @click="restore(record, index)">
              <ArchiveRestore/>{{ t('恢复', 'Restore') }}
            </button>
          </div>
          <button v-if="limit < matches.length" class="link" @click="limit += 100">{{ t('显示更多','Show more') }}</button>
        </div>
      </div>
      <details v-if="record.errors.length">
        <summary class="warning">{{ t('查看操作提示','Operation notes') }} ({{ record.errors.length }})</summary>
        <div class="path" v-for="(message,i) in record.errors" :key="i">{{ message }}</div>
      </details>
    </article>
  </div>
</template>

<style scoped>
.filters { margin-bottom: 14px; justify-content: space-between; flex-wrap: wrap }
article { margin-bottom: 10px }
.manifest { padding: 0 16px 10px; user-select: text }
.search { padding-bottom: 8px; justify-content: space-between }
.search input { width: min(320px,70%); min-width: 0; font-size: 12px }
.entries { max-height: 288px; overflow: auto }
.entries p { text-align: center; padding: 12px 0 }
.file { display: grid; grid-template-columns: 42px minmax(0,1fr) 68px 78px 78px; align-items: center; gap: 10px; padding: 8px 0; font-size: 12px; border-top: 1px solid var(--rule) }
.file .path { white-space: pre-wrap; direction: ltr; unicode-bidi: isolate }
.file small { display: block; margin-top: 3px; font-size: 11px; font-family: -apple-system, system-ui, sans-serif }
.file button { justify-self: end }
.size { text-align: right; white-space: nowrap }
details { background: var(--muted); padding: 9px 16px; font-size: 12px; max-height: 180px; overflow: auto }
details div { margin-top: 5px }
</style>
