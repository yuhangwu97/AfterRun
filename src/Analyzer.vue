<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue'
import { Files, FileSearch, FolderOpen, LoaderCircle, ScanSearch, ShieldCheck } from 'lucide-vue-next'
import { analyzeDisk, revealAnalysis, type DiskReport, type Scope } from './analyzer'
import { bytes, shortPath, stamp, t } from './display'
import { ask, pending, run } from './store'

const scope = ref<Scope>('downloads')
const minMb = ref<number | string>(100)
const duplicates = ref(false)
const report = shallowRef<DiskReport>()
const maxRows = ref(20)
const busy = computed(() => pending.value === 'analyze')
const invalid = computed(() => typeof minMb.value !== 'number' ||
  !Number.isInteger(minMb.value) || minMb.value < 1 || minMb.value > 100000)
const folders = computed(() => ({
  downloads: { name: t('下载', 'Downloads'), path: '~/Downloads' },
  movies: { name: t('影片', 'Movies'), path: '~/Movies' },
  scratch: { name: t('任务临时区', 'Task folders'), path: '~/Library/Application Support/AfterRun/scratch' },
}))
const selected = computed(() => folders.value[scope.value])
const count = computed(() => report.value?.groups.reduce((n, group) => n + group.length, 0) ?? 0)
const partial = computed(() => !!report.value && (report.value.entry_limit || report.value.read_limit ||
  report.value.result_limit || report.value.unavailable > 0))

watch([scope, minMb, duplicates], () => { report.value = undefined })

async function start() {
  if (invalid.value || pending.value) return
  const target = scope.value
  const minimum = Number(minMb.value)
  const compare = duplicates.value
  if (compare && !await ask({
    title: t('允许本次读取文件内容？', 'Allow reading file contents for this scan?'),
    description: selected.value.path + '\n\n' + t(
      '仅在所选目录中读取至少 ' + minimum + ' MB 且大小相同的文件，先计算哈希，再逐字节比对。最多读取 2,048 个文件、8 GB 数据。内容和哈希不会上传或保存。',
      'Only same-size files of at least ' + minimum + ' MB in this folder will be hashed and compared byte by byte. Limit of 2,048 files and 8 GB of reads. Contents and hashes are never saved or uploaded.'
    ),
    confirm: t('允许本次比对', 'Compare this time'),
  })) return
  await run('analyze', async () => {
    report.value = undefined
    maxRows.value = 20
    try {
      report.value = await analyzeDisk(target, minimum, compare)
    } catch (e) {
      if (String(e).includes('cloud downloads')) {
        throw new Error(t('未能阻止云文件下载，已停止分析。', 'Could not block cloud downloads. Analysis stopped.'))
      }
      throw new Error(t(
        '无法分析这个目录。请检查目录是否存在、是否位于本机且允许访问，或选择其他目录。',
        'Could not analyze this folder. Check that it exists, is local and accessible, or choose another folder.'
      ))
    }
  })
}

function reveal(path: string) {
  void run('reveal', async () => {
    try { await revealAnalysis(path) }
    catch { throw new Error(t('文件已改变或无法定位，请重新分析。', 'File changed or unavailable. Analyze the folder again.')) }
  })
}
</script>

<template>
  <div class="scroll analyzer" :aria-busy="busy">
    <div class="section-title">
      <div class="segments" role="group" :aria-label="t('分析方式', 'Analysis mode')">
        <button :disabled="!!pending" :aria-pressed="!duplicates" @click="duplicates = false"><FileSearch/>{{ t('大文件','Large files') }}</button>
        <button :disabled="!!pending" :aria-pressed="duplicates" @click="duplicates = true"><Files/>{{ t('重复文件','Duplicates') }}</button>
      </div>
      <small class="inline"><ShieldCheck :size="15" class="good"/>{{ t('只读 · 不参与自动整理', 'Read-only · Never scheduled') }}</small>
    </div>
    <form class="panel controls" @submit.prevent="start">
      <div class="inline fields">
        <label class="grow">
          <span>{{ t('分析目录', 'Folder') }}</span>
          <select v-model="scope" :disabled="!!pending">
            <option v-for="(folder, key) in folders" :value="key" :key="key">{{ folder.name }}</option>
          </select>
        </label>
        <label>
          <span>{{ t('最小文件大小', 'Minimum size') }}</span>
          <span class="inline"><input type="number" min="1" max="100000" step="1" required v-model.number="minMb" :disabled="!!pending"/>MB</span>
        </label>
        <button type="submit" class="primary" :disabled="invalid || !!pending">
          <LoaderCircle v-if="busy" class="spin"/><ScanSearch v-else/>
          {{ busy ? t('分析中…', 'Analyzing…') : report ? t('重新分析', 'Analyze again') :
            duplicates ? t('确认并比对', 'Review and compare') : t('开始分析', 'Analyze') }}
        </button>
      </div>
      <small class="path">{{ selected.path }}</small>
      <small v-if="invalid" class="error">{{ t('请输入 1 至 100000 之间的整数。','Enter a whole number from 1 to 100,000.') }}</small>
      <p v-else-if="duplicates">{{ t('每次比对前都需要确认。只在本机读取同等大小的文件，最多 2,048 个、合计 8 GB。', 'Each comparison requires confirmation. Reads same-size files locally, up to 2,048 files and 8 GB total.') }}</p>
      <p v-else>{{ t('仅读取文件属性，按文件大小降序列出。', 'Reads file metadata only. Largest files appear first.') }}</p>
    </form>

    <div v-if="busy" class="empty" role="status">
      <LoaderCircle class="spin" :size="26"/>
      <h2>{{ duplicates ? t('正在核对相同大小的文件', 'Comparing same-size files') : t('正在读取文件属性', 'Reading file metadata') }}</h2>
    </div>
    <template v-else-if="report">
      <div class="section-title">
        <h2 aria-live="polite">
          {{ report.duplicates
            ? t(report.groups.length + ' 组相同内容 · ' + count + ' 个文件', report.groups.length + ' matching groups · ' + count + ' files')
            : t('列出 ' + count + ' 个大文件', 'Showing ' + count + ' large files') }}
        </h2>
        <small>{{ stamp(report.at, true) }}</small>
      </div>
      <div class="caption stats">
        <span>{{ t('已检查 ', 'Checked ') + report.visited + t(' 项', ' entries') }}</span>
        <span>{{ t('达到大小条件 ', 'Above threshold ') + report.qualifying }}</span>
        <span>{{ t('按规则跳过 ', 'Excluded ') + report.skipped }}</span>
        <span v-if="report.duplicates">{{ t('读取量 ', 'Reads ') + bytes(report.bytes_read) }}</span>
      </div>
      <div class="limits warning" v-if="partial" role="status">
        <div v-if="report.unavailable">{{ t(report.unavailable + ' 项无法访问或已改变。', report.unavailable + ' items inaccessible or changed.') }}</div>
        <div v-if="report.entry_limit">{{ t('已达到目录深度或条目上限，只显示部分结果。', 'Entry or depth limit reached. Results are partial.') }}</div>
        <div v-if="report.read_limit">{{ t('读取额度不足以完成全部比对。部分文件未验证。', 'Read limit reached. Some files could not be verified.') }}</div>
        <div v-if="report.result_limit">{{ t('本次最多列出 200 个文件。', 'Up to 200 files are listed per scan.') }}</div>
      </div>
      <div v-if="!count" class="empty">
        <FileSearch :size="30"/>
        <h2>{{ duplicates ? t('已比对文件中未发现相同内容', 'No matches among compared files') : t('已检查的文件均未达阈值', 'No inspected files met this size') }}</h2>
        <p>{{ t('可以调整文件大小或切换目录再次分析。', 'Try a different minimum size or folder.') }}</p>
      </div>
      <template v-else>
        <p v-if="duplicates" class="caption guidance">{{ t('同组文件的主数据逐字节相同，其他属性可能不同。文件大小不等于可释放空间。','Data matches byte for byte within a group. Other attributes may differ. File sizes do not indicate reclaimable space.') }}</p>
        <div class="panel results">
          <div v-for="(group, index) in report.groups.slice(0, maxRows)" :key="group[0].path" class="match">
            <div v-if="report.duplicates" class="row heading">
              <strong>{{ t('第 ' + (index + 1) + ' 组', 'Group ' + (index + 1)) }}</strong>
              <small>{{ group.length }} × {{ bytes(group[0].bytes) }}</small>
            </div>
            <div v-for="item in group" :key="item.path" class="row">
              <div class="item-text">
                <strong dir="auto">{{ item.path.split('/').pop() }}</strong>
                <small class="path" dir="ltr">{{ shortPath(item.path) }}</small>
              </div>
              <div class="size"><strong>{{ bytes(item.bytes) }}</strong><small>{{ stamp(item.modified) }}</small></div>
              <button class="icon" :disabled="!!pending" :title="t('在访达中显示','Show in Finder')"
                :aria-label="t('在访达中显示 ', 'Show in Finder ') + shortPath(item.path)" @click="reveal(item.path)"><FolderOpen/></button>
            </div>
          </div>
          <button v-if="report.groups.length > maxRows" class="link more" @click="maxRows += 20">{{ t('显示更多', 'Show more') }}</button>
        </div>
      </template>
    </template>
    <div v-else class="empty">
      <component :is="duplicates ? Files : FileSearch" :size="30"/>
      <h2>{{ duplicates ? t('按内容查找重复文件', 'Find duplicates by content') : t('找出占用大空间的文件', 'Find your largest files') }}</h2>
      <p>{{ duplicates ? t('先按大小分组，再核对哈希并逐字节比对。不会上传或保存文件内容。','Groups files by size, then checks hashes and compares bytes. No content is saved or uploaded.') : t('选择一个目录即可开始。分析后可以在访达中查看原文件。','Choose a folder to get started. Reveal any result in Finder.') }}</p>
    </div>
    <p class="caption foot">{{ t('最多检查 50,000 个条目，跳过链接、隐藏项、云占位文件和已识别的敏感路径。结果仅在本次分析中使用。','Checks up to 50,000 entries. Skips symlinks, hidden items, cloud placeholders and recognized sensitive paths. Results stay in memory.') }}</p>
  </div>
</template>

<style scoped>
.controls { padding: 15px 16px }
.controls label > span:first-child, .controls > small { display:block; color:var(--dim); font-size:12px }
.controls label > span:first-child { margin-bottom: 5px }
.controls > small { margin-top: 10px }
.controls > small.error { color: var(--danger) }
.controls p { font-size: 12px; margin-top: 5px }
.fields { gap: 16px; align-items: flex-end }
select { width: 100% }
input { width: 96px }
.stats { display:flex; gap: 4px 15px; flex-wrap: wrap }
.limits, .guidance, .results { margin-top: 12px }
.limits { font-size:12px; line-height:1.7 }
.match + .match { border-top: 1px solid var(--rule) }
.heading { background: var(--muted); padding-block: 9px }
.size { white-space:nowrap; text-align:right }
.size strong { display:block; font-weight: 520 }
.more { margin: 7px 12px }
.foot { margin-top:16px }
.empty { min-height: 205px }
</style>
