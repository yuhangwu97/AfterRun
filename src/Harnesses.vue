<script setup lang="ts">
import { computed, onMounted, ref, shallowRef } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { Plus, Search, ShieldCheck } from 'lucide-vue-next'
import { accept, ask, pending, run, scan, snapshot, announce } from './store'
import { bytes, t } from './display'
import type { Snapshot } from './api'

type Harness = { id: string; label: string; roots: string[] }
const catalog = shallowRef<Harness[]>([])
const filter = ref('')
const key = ref('')
const base = ref('Library/Application Support/')
const name = ref('')
const bases = ['Library/Application Support/', 'Library/Caches/', 'Library/Logs/', '.config/', '.cache/', '.local/share/']
const custom = computed(() => Object.entries(snapshot.value?.settings.harness_roots ?? {}))
const visible = computed(() => {
  const q = filter.value.trim().toLowerCase()
  return catalog.value.map(h => {
    const groups = scan.value?.groups.filter(g => g.tool === h.label) ?? []
    return { ...h, total: groups.length ? groups.reduce((sum,g) => sum + g.bytes,0) : null }
  }).filter(h => [h.label,h.id,...h.roots].some(v => v.toLowerCase().includes(q)))
    .sort((a,b) => (b.total ?? -1) - (a.total ?? -1) || a.label.localeCompare(b.label))
})
onMounted(() => run('catalog', async () => { catalog.value = await invoke<Harness[]>('harness_catalog') }))
async function change(id: string, previous: string|null = null) {
  const adding = previous === null
  const folder = adding ? (base.value === 'cli' ? '.' + id + '/' : base.value) + name.value.trim() : null
  if (!await ask({
    title: adding ? t('添加只读目录？','Track this folder?') : t('停止统计该目录？','Stop tracking?'),
    description: adding
      ? t('收工会在扫描时统计此目录的大小，包括已启用的定期扫描。请只添加工具专属目录。路径只在本机保存，文件始终只读。','Scans, including scheduled ones, will measure this folder. Only add a dedicated tool folder. The path stays local and its files remain read-only.')
      : t('不会修改原文件，历史趋势仍会保留。','Original files and historical measurements will be kept.'),
    confirm: adding ? t('添加','Add') : t('停止统计','Stop tracking'), files: ['~/' + (folder ?? previous)]
  })) return
  await run('track',async () => {
    accept(await invoke<Snapshot>('track_harness',{id, folder, previous}))
    if (adding) { name.value = ''; key.value = '' }
    announce(adding ? t('已加入扫描范围','Added to inventory') : t('已停止统计','Tracking stopped'))
  })
}
</script>
<template>
  <div class="panel integration">
    <h2>{{ t('接入任意命令行工具','Connect any CLI') }}</h2>
    <p>{{ t('用收工启动你的命令，把可重建文件写到 $AFTERRUN_TASK_DIR。进程退出后自动归档清单，默认保留文件。','Start a command with AfterRun. Write disposable files to $AFTERRUN_TASK_DIR. Exit archives the list and keeps files by default.') }}</p>
    <code>afterrun wrap my-task -- &lt;command&gt; [args…]</code>
    <p>{{ t('图形工具可从「进行中」复制专属目录。支持 MCP 的客户端可添加本机标准输入输出服务。','For GUI tools, copy a folder from Active. MCP clients can connect to the local stdio server.') }}</p>
    <code>afterrun mcp</code>
    <p>{{ t('用量汇总可在「模型成本 → 工具用量日报」导入。','Import usage totals in Model costs → Harness reports.') }}</p>
  </div>
  <details class="panel integration">
    <summary>{{ t('自定义只读目录','Custom read-only folders') }} · {{ custom.length }}</summary>
    <p>{{ t('选择已有工具数据目录。请使用简短工具 ID，勿填密钥、项目名或账号。','Choose an existing, dedicated data folder. Use a short tool ID without secrets, projects or account names.') }}</p>
    <form class="inline" @submit.prevent="change(key)">
      <input aria-label="Tool ID" v-model.trim="key" placeholder="my-agent" pattern="[a-z][a-z0-9\-]{0,39}" required maxlength="40" :disabled="!!pending"/>
      <select v-model="base" :aria-label="t('上级目录','Parent')" :disabled="!!pending" @change="name=base==='cli'?'logs':''">
        <option v-for="b in bases" :value="b" :key="b">~/{{ b }}</option>
        <option value="cli">~/.{{ key || 'my-agent' }}/</option>
      </select>
      <select v-if="base==='cli'" v-model="name" :aria-label="t('子目录名','Folder name')" :disabled="!!pending">
        <option v-for="v in ['logs','sessions','cache','tmp','worktrees']" :key="v">{{ v }}</option>
      </select>
      <input v-else v-model="name" :aria-label="t('子目录名','Folder name')" required :placeholder="t('子目录名','Folder name')" maxlength="120" :disabled="!!pending"/>
      <button :disabled="!!pending || !name.trim() || !key"><Plus/>{{ t('添加','Add') }}</button>
    </form>
    <div v-for="[id,path] in custom" :key="id" class="row">
      <span class="item-text"><strong>{{ id }}</strong><small class="path">~/{{ path }}</small></span>
      <button :disabled="!!pending" @click="change(id,path)">{{ t('停止统计','Stop tracking') }}</button>
    </div>
  </details>
  <div class="section-title">
    <h2>{{ t('内置目录预设','Built-in inventory') }} · {{ catalog.length }}</h2>
    <label class="inline"><Search :size="15"/><input type="search" v-model="filter" :placeholder="t('搜索工具或路径','Find tool or path')"/></label>
  </div>
  <p>{{ t('按上次扫描的文件占用排序。下方列出默认路径，可能只覆盖部分数据。未检出不代表未安装。','Sorted by last measured size. Default locations may cover only some data. Undetected apps may still be installed.') }}</p>
  <div class="panel">
    <div class="row" v-for="h in visible" :key="h.id">
      <div class="item-text">
        <strong>{{ h.label }}</strong> <small>{{ h.id }}</small>
        <div class="path" v-for="root in h.roots" :key="root">~/{{ root }}</div>
      </div>
      <small class="inline"><ShieldCheck :size="14"/>{{ ['claude','codex'].includes(h.id) ? t('仅指定旧日志可清理','Selected old logs only') : t('只读','Read-only') }}</small>
      <b>{{ h.total !== null ? bytes(h.total) : scan ? t('未检出','Undetected') : t('待扫描','No scan') }}</b>
    </div>
    <div v-if="!visible.length" class="row">{{ t('没有匹配的预设，可在上方添加工具专属目录。','No match. You can add a dedicated folder above.') }}</div>
  </div>
</template>
<style scoped>
.integration { padding: 15px 17px; margin-bottom: 12px }
code { display:block; padding:8px 11px; background:var(--muted); border-radius:7px; user-select:all; font-size:12px }
p { margin:8px 0; line-height:1.55 }
summary,b { font-weight:600 }
form { flex-wrap:wrap }
form input { width:115px; flex:1 }
b { text-align:right; min-width:82px }
</style>
