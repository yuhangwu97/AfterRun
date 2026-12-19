<script setup lang="ts">
import { ref, computed, nextTick } from 'vue'
import { FolderPlus, FolderOpen, Copy, ArchiveRestore, Check, Folder } from 'lucide-vue-next'
import { api, type Task } from './api'
import { accept, announce, ask, pending, reveal, run, snapshot } from './store'
import { shortPath, stamp, t } from './display'

const name = ref('')
const manualCopy = ref('')
const tasks = computed(() => snapshot.value!.tasks)
const finished = ref(false)
const list = computed(() => tasks.value.filter(task => !!task.finished_at === finished.value))
const days = computed(() => snapshot.value!.settings.retention_days)

async function create() {
  const value = name.value.trim()
  if (!value) return
  await run('task', async () => {
    await api.createTask(value)
    name.value = ''
    finished.value = false
    accept(await api.state())
    announce(t('已创建独立临时目录', 'Task folder created'))
  })
}
async function toggle(task: Task) {
  const reopen = !!task.finished_at
  if (!reopen && !await ask({
    title: t('标记任务结束并登记临时文件？', 'Finish the task and register temporary files?'),
    description: t(
      '请先移出交付物、源码和需要保留的文件。仅登记结束时已有的临时文件。满 ' + days.value + ' 天后，符合条件的文件可被移入废纸篓，包括定期自动整理。之后新增或改动的文件，需撤回标记并重新结束才可整理。含 .git 或 .afterrun-keep 的目录受保护。',
      'Move deliverables, source code and anything you want to keep elsewhere first. Only files present at finish are recorded. After ' + days.value + ' days, eligible files can move to Trash, including via scheduled cleanup. Reopen and finish again to include new or changed files. Directories containing .git or .afterrun-keep are protected.'
    ),
    files: [task.path], confirm: t('标记已结束', 'Mark finished'), caution: true,
  })) return
  await run('task', async () => {
    if (reopen) await api.reopenTask(task.id)
    else await api.finishTask(task.id)
    finished.value = !reopen
    accept(await api.state())
    announce(reopen ? t('已撤回整理标记', 'Folder protected') : t('已标记，下次扫描时检查', 'Marked for the next scan'))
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
    <div class="new panel">
      <h2>{{ t('为任务创建临时目录', 'Create an isolated task folder') }}</h2>
      <p>{{ t('仅存放可丢弃的临时文件。结束时登记已有文件，之后新增或改动的文件需要撤回标记并重新结束才可整理。含 .git 或 .afterrun-keep 的目录受保护。', 'Use for disposable files only. Finishing records the files present at that time. Reopen and finish again to include new or changed files. Folders containing .git or .afterrun-keep are protected.') }}</p>
      <form class="inline" @submit.prevent="create">
        <input class="grow" v-model="name" :disabled="!!pending" maxlength="100" required :aria-label="t('任务名称','Task name')" :placeholder="t('任务名称，如客户端构建','Task name, e.g. Desktop build')"/>
        <button class="primary" :disabled="!name.trim() || !!pending"><FolderPlus/>{{ t('创建目录','Create folder') }}</button>
      </form>
    </div>
    <div class="section-title">
      <div class="segments">
        <button :aria-pressed="!finished" @click="finished = false">{{ t('进行中','Active') }} · {{ tasks.filter(task => !task.finished_at).length }}</button>
        <button :aria-pressed="finished" @click="finished = true">{{ t('已结束','Finished') }} · {{ tasks.filter(task => task.finished_at).length }}</button>
      </div>
      <small>{{ t('结束后至少保留 ' + days + ' 天', 'Keep for at least ' + days + ' days after finishing') }}</small>
    </div>
    <div v-if="list.length" class="panel">
      <article class="row" v-for="task in list" :key="task.id">
        <Folder class="folder" :size="20" />
        <div class="item-text">
          <strong>{{ task.name }}</strong>
          <small>{{ task.finished_at ? t('已结束', 'Finished') : t('已创建', 'Created') }} · {{ stamp(task.finished_at || task.created_at) }}</small>
          <input v-if="manualCopy === task.id" class="path" :id="'path-' + task.id" readonly :value="task.path"
            :aria-label="t('完整路径', 'Full path')" @blur="manualCopy = ''"/>
          <div v-else class="path">{{ shortPath(task.path) }}</div>
        </div>
        <div class="inline">
          <button class="icon" @click="copyPath(task)" :title="t('复制路径','Copy path')"><Copy/></button>
          <button class="icon" @click="reveal(task.path)" :disabled="!!pending" :title="t('在访达中显示','Show in Finder')"><FolderOpen/></button>
          <button type="button" :disabled="!!pending" @click="toggle(task)">
            <ArchiveRestore v-if="finished"/><Check v-else/>
            {{ finished ? t('撤回标记', 'Reopen') : t('标记结束','Finish') }}
          </button>
        </div>
      </article>
    </div>
    <div class="empty panel" v-else>
      <Folder :size="30"/>
      <h2>{{ finished ? t('暂无已结束任务', 'No finished tasks') : t('暂无进行中的任务', 'No active tasks') }}</h2>
      <p>{{ finished ? t('可在整理前撤回标记。已移入废纸篓的内容请从整理记录中恢复。','Reopen a task before cleanup. To restore moved files, visit History.') : t('创建后，复制目录路径给编程助手使用。','Create a folder and share its path with your coding assistant.') }}</p>
    </div>
  </div>
</template>

<style scoped>
.new { padding: 19px; background: var(--muted) }
.new p { margin: 5px 0 14px; max-width: 640px; font-size: 12.5px }
.path { margin-top: 5px; user-select: all }
input.path { width: 100% }
.folder { color: var(--link) }
</style>
