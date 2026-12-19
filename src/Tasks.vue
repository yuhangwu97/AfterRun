<script setup lang="ts">
import { computed, nextTick, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import {
  FolderPlus, FolderOpen, Copy, ArchiveRestore, Archive, Check, Folder, ChevronRight,
  RotateCw, LoaderCircle, CircleAlert, X,
} from 'lucide-vue-next'
import { api, type Task } from './api'
import { accept, announce, ask, pending, reveal, run, snapshot } from './store'
import { bytes, shortPath, stamp, t } from './display'

interface ArchiveRecord {
  id: string; task_id: string; name: string; created_at: number; finished_at: number
  reopened_at: number | null; sequence: number; files: number; bytes: number
  outcome: 'manual' | 'success' | 'failed' | 'signaled' | 'launch_failed' | 'interrupted'
  exit_code: number | null; disposable: boolean
}
interface ArchiveItem { path: string; size: number; bytes: number; modified: number }

import Harnesses from './Harnesses.vue'

const name = ref('')
const manualCopy = ref('')
const tasks = computed(() => snapshot.value!.tasks)
const tab = ref<'active' | 'finished' | 'archives' | 'tools'>('active')
const finished = computed(() => tab.value === 'finished')
const list = computed(() => tasks.value.filter(task => !!task.finished_at === finished.value))
const days = computed(() => snapshot.value!.settings.retention_days)

const archives = shallowRef<ArchiveRecord[]>([])
const loading = ref(false)
const failure = ref('')
const query = ref('')
const archiveLimit = ref(30)
const openId = ref('')
const files = shallowRef<ArchiveItem[]>([])
const filter = ref('')
const fileLimit = ref(40)
let revision = 0
const counts = computed(() => {
  const byTask = new Map<string,number>()
  for (const item of archives.value) byTask.set(item.task_id, (byTask.get(item.task_id) ?? 0) + 1)
  return byTask
})
const currentArchives = computed(() => {
  const byTask = new Map<string,ArchiveRecord>()
  for (const item of archives.value) if (item.reopened_at === null) byTask.set(item.task_id, item)
  return byTask
})
function outcome(record: ArchiveRecord) {
  const label = {
    manual: t('显式结束', 'Explicit finish'),
    success: t('正常退出', 'Succeeded'),
    failed: t('非零退出', 'Failed'),
    signaled: t('被信号终止', 'Terminated by signal'),
    launch_failed: t('启动失败', 'Launch failed'),
    interrupted: t('收到中断', 'Interrupted'),
  }[record.outcome]
  return record.exit_code === null ? label : label + ' · ' + t('退出码 ', 'Exit code ') + record.exit_code
}
function policy(record: ArchiveRecord) {
  if (record.reopened_at) return t('已重开', 'Reopened')
  return record.disposable ? t('允许到期整理', 'Cleanup after retention') : t('仅归档 · 受保护', 'Archive only · Protected')
}
function status(task: Task) {
  if (!task.finished_at) return t('已创建', 'Created')
  const record = currentArchives.value.get(task.id)
  if (!record || record.finished_at !== task.finished_at) return t('已结束', 'Finished')
  return outcome(record) + ' · ' + policy(record)
}
const filteredArchives = computed(() => {
  const q = query.value.trim().toLowerCase()
  return q ? archives.value.filter(r => r.name.toLowerCase().includes(q) || r.task_id.includes(q) || r.id.includes(q)) : archives.value
})
const filteredItems = computed(() => {
  const q = filter.value.trim().toLowerCase()
  return q ? files.value.filter(i => i.path.toLowerCase().includes(q)) : files.value
})
function closeDetails() {
  openId.value = ''
  files.value = []
  filter.value = ''
  fileLimit.value = 40
}
function showArchives(id = '') {
  closeDetails()
  query.value = id
  archiveLimit.value = 30
  tab.value = 'archives'
}
async function refreshArchives() {
  const current = ++revision
  loading.value = true
  failure.value = ''
  try {
    const records = await invoke<ArchiveRecord[]>('task_archives')
    if (current !== revision) return
    archives.value = records
    if (!records.some(r => r.id === openId.value)) closeDetails()
  } catch (e) {
    if (current !== revision) return
    failure.value = String(e)
    archives.value = []
    closeDetails()
  } finally {
    if (current === revision) loading.value = false
  }
}
// A foreground snapshot also picks up work completed outside the GUI by CLI/MCP.
watch(tasks, () => { void refreshArchives() }, { immediate: true })
watch(query, () => { archiveLimit.value = 30; closeDetails() })
watch(filter, () => { fileLimit.value = 40 })
watch(tab, () => { closeDetails(); manualCopy.value = '' })

async function expand(record: ArchiveRecord) {
  if (openId.value === record.id) { closeDetails(); return }
  await run('archive-details', async () => {
    closeDetails()
    const entries = await invoke<ArchiveItem[]>('task_archive_details', { id: record.id })
    files.value = entries
    openId.value = record.id
  })
}
async function create() {
  const value = name.value.trim()
  if (!value) return
  await run('task', async () => {
    await api.createTask(value)
    name.value = ''
    tab.value = 'active'
    accept(await api.state())
    announce(t('已创建独立临时目录', 'Task folder created'))
  })
}
async function toggle(task: Task) {
  const reopen = !!task.finished_at
  if (!reopen && !await ask({
    title: t('标记任务结束并归档清单？', 'Finish and archive the file list?'),
    description: t(
      '请先移出交付物、源码和需要保留的文件。仅归档已登记文件的相对路径、大小和时间，不备份正文。满 ' + days.value + ' 天后，符合条件的文件可被移入废纸篓，包括定期自动整理。新增或改动的文件需重新结束任务才可登记。含 .git 或 .afterrun-keep 的目录受保护。',
      'Move deliverables, source code and anything to keep elsewhere first. The archive records relative paths, sizes and dates only. It cannot restore contents. After ' + days.value + ' days, eligible files may move to Trash, including via scheduled cleanup. Reopen and finish again to include new or changed files. Folders with .git or .afterrun-keep remain protected.'
    ),
    files: [task.path], confirm: t('标记已结束', 'Mark finished'), caution: true,
  })) return
  await run('task', async () => {
    if (reopen) await api.reopenTask(task.id)
    else await api.finishTask(task.id)
    tab.value = reopen ? 'active' : 'finished'
    accept(await api.state())
    announce(reopen ? t('已重开任务，历史归档仍保留', 'Task reopened. Past archives are kept.') : t('已结束任务并归档文件清单', 'Task finished and file list archived'))
  })
}
async function copyPath(task: Task) {
  try {
    await navigator.clipboard.writeText(task.path)
    announce(t('已复制目录路径','Folder path copied'))
  } catch {
    manualCopy.value = task.id
    await nextTick()
    const node = document.getElementById('path-' + task.id) as HTMLInputElement | null
    if (!node) return
    node.focus()
    node.select()
    announce(t('已选中路径，按 ⌘C 复制','Path selected. Press ⌘C to copy.'))
  }
}
</script>

<template>
  <div class="scroll">
    <div class="section-title tabs">
      <div class="segments" role="group" :aria-label="t('任务视图','Task views')">
        <button :aria-pressed="tab === 'active'" :disabled="!!pending" @click="tab = 'active'">{{ t('进行中','Active') }} · {{ tasks.filter(task => !task.finished_at).length }}</button>
        <button :aria-pressed="finished" :disabled="!!pending" @click="tab = 'finished'">{{ t('已结束','Finished') }} · {{ tasks.filter(task => task.finished_at).length }}</button>
        <button :aria-pressed="tab === 'archives'" :disabled="!!pending" @click="showArchives()"><Archive/>{{ t('归档','Archives') }} · {{ failure ? '—' : archives.length }}</button>
        <button :aria-pressed="tab === 'tools'" :disabled="!!pending" @click="tab = 'tools'">{{ t('工具接入','Harnesses') }}</button>
      </div>
      <small v-if="tab !== 'archives' && tab !== 'tools'">{{ t('结束后至少保留 ' + days + ' 天', 'Keep for at least ' + days + ' days after finishing') }}</small>
      <button v-else-if="tab === 'archives'" :disabled="loading || !!pending" @click="refreshArchives"><LoaderCircle v-if="loading" class="spin"/><RotateCw v-else/>{{ t('刷新归档','Refresh archives') }}</button>
    </div>
    <Harnesses v-if="tab === 'tools'"/>
    <template v-else-if="tab !== 'archives'">
      <div class="new panel">
        <h2>{{ t('为任务创建临时目录', 'Create an isolated task folder') }}</h2>
        <p>{{ t('只在临时目录内存放可重建文件。手动标记结束会允许到期整理。用 afterrun wrap 运行工具时，默认只归档清单，只有指定 --disposable 且正常退出才允许到期整理。归档不备份正文。', 'Keep only reproducible files here. Marking a task finished permits cleanup after retention. By default, afterrun wrap archives a file list only. Cleanup requires --disposable and a successful exit. File contents are never backed up.') }}</p>
        <form class="inline" @submit.prevent="create">
          <input class="grow" v-model="name" :disabled="!!pending" maxlength="100" required :aria-label="t('任务名称','Task name')" :placeholder="t('任务名称，如客户端构建','Task name, e.g. Desktop build')"/>
          <button class="primary" :disabled="!name.trim() || !!pending"><FolderPlus/>{{ t('创建目录','Create folder') }}</button>
        </form>
      </div>
      <div v-if="list.length" class="panel">
        <article class="row task" v-for="task in list" :key="task.id">
          <Folder class="folder" :size="20" />
          <div class="item-text">
            <strong>{{ task.name }}</strong>
            <small>{{ status(task) }} · {{ stamp(task.finished_at || task.created_at) }}</small>
            <input v-if="manualCopy === task.id" class="path" :id="'path-' + task.id" readonly :value="task.path"
              :aria-label="t('完整路径', 'Full path')" @blur="manualCopy = ''"/>
            <div v-else class="path">{{ shortPath(task.path) }}</div>
          </div>
          <div class="inline controls">
            <button v-if="counts.has(task.id)" class="link" :disabled="!!pending" @click="showArchives(task.id)"><Archive/>{{ t('归档','Archives') }} · {{ counts.get(task.id) }}</button>
            <button class="icon" @click="copyPath(task)" :title="t('复制路径','Copy path')"><Copy/></button>
            <button class="icon" @click="reveal(task.path)" :disabled="!!pending" :title="t('在访达中显示','Show in Finder')"><FolderOpen/></button>
            <button type="button" :disabled="!!pending" @click="toggle(task)">
              <ArchiveRestore v-if="finished"/><Check v-else/>
              {{ finished ? t('重新打开', 'Reopen') : t('标记结束','Finish') }}
            </button>
          </div>
        </article>
      </div>
      <div class="empty panel" v-else>
        <Folder :size="30"/>
        <h2>{{ finished ? t('暂无已结束任务', 'No finished tasks') : t('暂无进行中的任务', 'No active tasks') }}</h2>
        <p>{{ finished ? t('可在整理前撤回标记。已移入废纸篓的内容请从整理记录中恢复。','Reopen a task before cleanup. To restore moved files, visit History.') : t('创建后，复制目录路径给编程助手使用。','Create a folder and share its path with your coding assistant.') }}</p>
      </div>
    </template>
    <template v-else>
      <h2>{{ t('任务完成归档','Task completion archives') }}</h2>
      <p class="intro">{{ t('每次结束任务，自动保存当时登记的文件清单。重开后历史记录仍保留。归档不含文件正文，恢复已移动文件请前往整理记录。', 'Each finish saves a list of registered files. Earlier lists survive reopening. Archives do not contain file contents. Use History to restore moved files.') }}</p>
      <div v-if="failure" class="banner error" role="alert"><CircleAlert :size="16"/><span>{{ failure }}</span></div>
      <div v-else-if="loading && !archives.length" class="empty"><LoaderCircle :size="24" class="spin"/></div>
      <div v-else-if="!archives.length" class="empty panel">
        <Archive :size="30"/>
        <h2>{{ t('还没有归档','No archives yet') }}</h2>
        <p>{{ t('用 afterrun wrap 运行工具，或在桌面端、CLI 或 MCP 明确结束任务时创建记录。旧版本的已结束任务不会补建清单。','Use afterrun wrap or finish a task in the app, CLI or MCP to create its archive. Older completions are not backfilled.') }}</p>
      </div>
      <template v-else>
        <div class="inline search">
          <input v-model="query" class="grow" type="search" :disabled="!!pending" :aria-label="t('查找归档','Find archives')" :placeholder="t('搜索任务名称、任务 ID 或归档 ID','Search task name, task ID or archive ID')" />
          <button v-if="query" :disabled="!!pending" class="link" @click="query = ''"><X/>{{ t('清空','Clear') }}</button>
          <small>{{ filteredArchives.length }} / {{ archives.length }}</small>
        </div>
        <div class="empty panel" v-if="!filteredArchives.length">{{ t('没有匹配的归档。','No matching archives.') }}</div>
        <article class="panel record" v-for="record in filteredArchives.slice(0,archiveLimit)" :key="record.id">
          <button class="summary" :disabled="!!pending || loading" :aria-expanded="record.id === openId" @click="expand(record)">
            <ChevronRight :class="{expanded:openId===record.id}"/>
            <span class="item-text">
              <strong>{{ record.name }}</strong>
              <small>{{ stamp(record.finished_at) }} · {{ t('第 ' + record.sequence + ' 次归档', 'Archive #' + record.sequence) }} · {{ outcome(record) }}</small>
            </span>
            <span class="tag" :class="{good:!record.disposable && !record.reopened_at}">{{ policy(record) }}</span>
            <span class="stat">{{ bytes(record.bytes) }}<small>{{ t(record.files + ' 个文件', record.files + ' files') }}</small></span>
          </button>
          <div v-if="openId === record.id" class="manifest">
            <p>{{ record.reopened_at
              ? t('本次完成记录已保留。重开任务后，本次归档无法授权整理。', 'This record was kept. Reopening the task withdrew any cleanup permission from this completion.')
              : record.disposable
                ? t('符合条件的文件在保留期满后才可整理。仍需满足当前设置和文件核对条件。', 'Only eligible files can be cleaned after retention. Current preferences and file checks still apply.')
                : t('本次只记录清单，文件不会因本次归档被整理。若确认文件可以丢弃，可重开任务并手动标记结束。', 'This archive gives no cleanup permission. To allow cleanup, review the files, reopen the task and mark it finished.') }}</p>
            <p class="caption">{{ t('任务创建','Task created') }} · {{ stamp(record.created_at) }}
              <span v-if="record.reopened_at"> · {{ t('重开','Reopened') }} {{ stamp(record.reopened_at) }}</span>
            </p>
            <div class="path">{{ t('任务 ID', 'Task ID') }} · {{ record.task_id }}</div>
            <div class="path">{{ t('归档 ID', 'Archive ID') }} · {{ record.id }}</div>
            <p v-if="!record.files" class="empty-list">{{ t('本次未登记文件。','No files were recorded at finish.') }}</p>
            <template v-else>
              <div class="inline search">
                <input class="grow" type="search" v-model="filter" :placeholder="t('搜索相对路径','Search relative paths')" :aria-label="t('搜索清单','Search file list')" />
                <small>{{ filteredItems.length }} / {{ record.files }}</small>
              </div>
              <div class="entries">
                <div class="file caption"><span>{{ t('相对路径','Relative path') }}</span><span>{{ t('修改时间','Modified') }}</span><span>{{ t('逻辑大小','Logical size') }}</span><span>{{ t('磁盘占用','Allocated') }}</span></div>
                <div v-for="item in filteredItems.slice(0,fileLimit)" :key="item.path" class="file">
                  <span class="path">{{ item.path }}</span>
                  <small>{{ stamp(item.modified) }}</small>
                  <span :title="item.size + ' B'">{{ bytes(item.size) }}</span>
                  <span :title="item.bytes + ' B'">{{ bytes(item.bytes) }}</span>
                </div>
                <p class="empty-list" v-if="!filteredItems.length">{{ t('没有匹配的文件。','No matching files.') }}</p>
                <button v-if="filteredItems.length > fileLimit" class="link" @click="fileLimit += 40">{{ t('查看更多文件','Show more files') }}</button>
              </div>
            </template>
          </div>
        </article>
        <button v-if="filteredArchives.length > archiveLimit" class="link" @click="archiveLimit += 30">{{ t('查看更多归档','Show more archives') }}</button>
      </template>
    </template>
  </div>
</template>

<style scoped>
.tabs,.task,.controls { flex-wrap:wrap }
.new { padding: 19px; background: var(--muted); margin-bottom:16px }
.new p,.intro { margin: 5px 0 14px; max-width: 640px; font-size: 12.5px }
.path { margin-top: 5px; user-select: text }
.task .path { user-select:all }
.task .item-text { min-width:170px }
.controls { margin-left:auto; gap:5px }
input.path { width: 100% }
.folder { color: var(--link) }
.banner { margin:12px 0 }
.search { margin: 13px 0 10px; flex-wrap:wrap }
.search input { min-width:150px; font-size:12.5px }
.record { margin-bottom:10px }
.summary { width:100%; min-height:64px; padding:12px 14px; text-align:left; justify-content:flex-start; border:0; box-shadow:none; gap:12px; white-space:normal; background:var(--canvas) }
.summary:focus-visible { outline-offset:-3px }
.summary .stat { text-align:right; white-space:nowrap; min-width:82px }
.summary small { display:block; font-weight:400; margin-top:2px }
.summary svg { color:var(--dim) }
.summary svg.expanded { transform:rotate(90deg) }
.manifest { padding:0 16px 12px; user-select:text }
.entries { max-height:300px; overflow:auto }
.file { display:grid; align-items:center; grid-template-columns:minmax(0,1fr) 140px 86px 86px; gap:8px; border-top:1px solid var(--rule); padding:8px 0; font-size:12px }
.file.caption { position:sticky; top:0; background:var(--canvas) }
.file .path { white-space:pre-wrap; direction:ltr; unicode-bidi:isolate; margin-top:0 }
.file > :nth-last-child(-n+2) { text-align:right }
.empty-list { text-align:center; margin:12px 0 5px }
</style>
