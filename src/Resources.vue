<script setup lang="ts">
import { computed, ref, shallowRef } from 'vue'
import { Box, Boxes, CircleAlert, FolderSearch, HardDrive, Layers, LoaderCircle, LockKeyhole, RotateCw, ScanLine } from 'lucide-vue-next'
import { bytes, shortPath, stamp, t } from './display'
import { resources, type DockerReport, type ModelReport } from './resources'
import { run, pending, refreshAfterReceipt } from './store'
import type { Receipt } from './api'
import ModelTrash from './ModelTrash.vue'
import DockerCleanup from './DockerCleanup.vue'

type Tab = 'docker' | 'models'
const page = ref<Tab>('docker')
const docker = shallowRef<DockerReport>()
const models = shallowRef<ModelReport>()
const current = computed(() => page.value === 'docker' ? docker.value : models.value)
const busy = ref(false)
const revealing = ref('')
const error = ref('')
const filter = ref<'all' | 'unused'>('all')
const provider = ref('')
const imageCount = ref(30)
const cacheCount = ref(15)
const modelCount = ref(30)
const images = computed(() => docker.value?.images.filter(i => filter.value === 'all' || i.unreferenced) ?? [])
const providers = computed(() => [...new Set(models.value?.models.map(m => m.provider))])
const rows = computed(() => models.value?.models.filter(m => !provider.value || m.provider === provider.value) ?? [])
const showAction = computed(() => current.value ? t('刷新', 'Refresh') : page.value === 'docker' ? t('读取 Docker', 'Read Docker') : t('扫描模型', 'Scan models'))
const shortId = (id: string) => id.replace(/^sha256:/, '').slice(0,12)
function modelLabel(name: string) {
  if (name === '[local files]') return t('其他本地文件', 'Other local files')
  if (name === '[unmatched blobs]') return t('未匹配到模型的文件', 'Unmatched blobs')
  return name
}
function selectTab(tab: Tab) {
  if (pending.value || busy.value || revealing.value) return
  page.value = tab
  error.value = ''
}
async function load() {
  if (busy.value || pending.value) return
  await run('resources', loadTab)
}
async function modelChanged(receipt: Receipt) {
  await run('resources', async () => {
    await refreshAfterReceipt(receipt)
    await loadTab()
  })
}
async function loadTab() {
  busy.value = true
  error.value = ''
  try {
    if (page.value === 'docker') {
      docker.value = await resources.docker()
      imageCount.value = 30
      cacheCount.value = 15
      filter.value = 'all'
    } else {
      models.value = await resources.models()
      modelCount.value = 30
      provider.value = ''
    }
  } catch (e) {
    if (page.value === 'docker') docker.value = undefined
    else models.value = undefined
    error.value = String(e)
  } finally {
    busy.value = false
  }
}
async function reveal(path: string) {
  if (revealing.value || busy.value) return
  revealing.value = path
  error.value = ''
  try { await run('reveal', () => resources.reveal(path)) }
  catch (e) { error.value = String(e) }
  finally { revealing.value = '' }
}
function isoStamp(value: string | null) {
  const time = value ? Date.parse(value) : NaN
  return time > 0 ? stamp(time/1000) : '—'
}
const locate = computed(() => t('在访达中显示', 'Reveal in Finder'))
</script>

<template>
  <div class="scroll resources">
    <div class="section-title tabs">
      <div class="segments" :aria-label="t('资源类型','Resource type')" role="group">
        <button :aria-pressed="page === 'docker'" :disabled="busy || !!revealing || !!pending" @click="selectTab('docker')"><Boxes/> Docker</button>
        <button :aria-pressed="page === 'models'" :disabled="busy || !!revealing || !!pending" @click="selectTab('models')"><Layers/> {{ t('本地模型','Local models') }}</button>
      </div>
      <div class="actions">
        <small v-if="current">{{ stamp(current.at, true) }}</small>
        <button v-if="current" :disabled="busy || !!revealing || !!pending" @click="load">
          <LoaderCircle v-if="busy" class="spin"/><RotateCw v-else/>{{ showAction }}
        </button>
      </div>
    </div>
    <div v-if="error" class="banner error" role="alert"><CircleAlert :size="16"/><span>{{ error }}</span></div>
    <div v-if="!current" class="empty panel intro" aria-live="polite">
      <span class="status-icon"><LoaderCircle v-if="busy" class="spin"/><Boxes v-else-if="page === 'docker'"/><HardDrive v-else/></span>
      <template v-if="!busy">
        <h2>{{ page === 'docker' ? t('核对镜像与构建缓存', 'Inspect images and build cache') : t('查找占空间的模型', 'Find large model files') }}</h2>
        <p v-if="page === 'docker'">{{ t('扫描会核对当前本机引擎的所有容器，包括已停止的容器。只有符合条件的旧悬空镜像才可逐个核对回收。构建缓存只读。', 'Check all local containers, including stopped ones. Only eligible old dangling images can be reviewed for individual removal. Build cache is read-only.') }}</p>
        <p v-else>{{ t('扫描默认目录的占用与共享关系。仅对独立的旧 LM Studio 权重提供回收预检，预检时会读取文件头。', 'Inspect usage and shared weights. Only independent older LM Studio files allow a separate check, which reads the file header.') }}</p>
        <button class="primary large" @click="load"><ScanLine/>{{ showAction }}</button>
      </template>
      <p v-else>{{ t('正在读取本机资源…','Reading local resources…') }}</p>
    </div>

    <template v-else-if="page === 'docker' && docker">
      <div class="metrics panel">
        <div><small>{{ t('镜像层占用','Image layers') }}</small><strong>{{ docker.layers_bytes === null ? '—' : bytes(docker.layers_bytes) }}</strong></div>
        <div><small>{{ t('无容器引用的独占空间','Unused unique layers') }}</small><strong>{{ bytes(docker.unique_estimate) }}</strong></div>
        <div><small>{{ t('构建缓存','Build cache') }}</small><strong>{{ bytes(docker.cache_bytes) }}</strong></div>
        <div><small>{{ t('闲置独占缓存估算','Idle private cache') }}</small><strong>{{ bytes(docker.cache_estimate) }}</strong></div>
      </div>
      <p class="caption"><LockKeyhole :size="13"/> {{ docker.context }} · API {{ docker.api }} · {{ t('运行中','Running') }} {{ docker.running }} · {{ t('其他状态（含已停止）','Other states incl. stopped') }} {{ docker.other }}</p>
      <p class="caption">{{ t('估算排除已知共享或大小未知的部分。未引用的镜像仍可能用于回滚。Docker 虚拟磁盘的占用和可释放空间可能不同。', 'Estimates exclude known shared or unknown sizes. Unreferenced images may still be needed for rollback. Docker VM disk savings may differ.') }}</p>
      <div v-if="docker.unmatched.length" class="panel warning row">
        <CircleAlert :size="16"/>
        <div class="item-text">{{ t('未匹配到镜像的容器','Containers not matched to an image') }}
          <small v-for="c in docker.unmatched" :key="c.id">{{ c.name || shortId(c.id) }} · {{ c.state }}</small>
        </div>
      </div>
      <div class="section-title">
        <h2>{{ t('镜像','Images') }} <small>({{ docker.images.length }})</small></h2>
        <div class="segments" role="group" :aria-label="t('容器引用','References')">
          <button :disabled="!!pending" :aria-pressed="filter==='all'" @click="filter='all'">{{ t('全部','All') }}</button>
          <button :disabled="!!pending" :aria-pressed="filter==='unused'" @click="filter='unused'">{{ t('无容器引用','Unreferenced') }} {{ docker.unreferenced }}</button>
        </div>
      </div>
      <div v-if="!images.length" class="panel row caption">{{ t('没有符合条件的镜像。','No matching images.') }}</div>
      <div v-else class="panel">
        <details v-for="image in images.slice(0,imageCount)" :key="image.id">
          <summary>
            <span class="info">
              <span class="identity grow">
                <strong class="truncate" :title="image.tags[0] || image.id">{{ image.tags[0] || shortId(image.id) }}</strong>
                <small>{{ shortId(image.id) }} · {{ t('共享','Shared') }} {{ image.shared === null ? '—' : bytes(image.shared) }}</small>
              </span>
              <span class="tag" :class="{warning:image.unreferenced}">
                {{ image.unreferenced ? t('无容器引用','Unreferenced') : image.reported === null || image.references.length !== image.reported ? t('需复核','Check references') : t('容器','Containers') + ' ' + image.references.length }}
              </span>
              <b>{{ bytes(image.bytes) }}</b>
            </span>
          </summary>
          <div class="detail">
            <div class="path">{{ image.id }}</div>
            <div v-for="tag in image.tags" :key="tag" class="path">{{ tag }}</div>
            <p>{{ t('独占大小','Unique size') }} {{ image.shared === null ? '—' : bytes(image.bytes - image.shared) }} · {{ t('引擎引用数','Reported references') }} {{ image.reported ?? '—' }}</p>
            <div v-for="c in image.references" :key="c.id" class="inline">
              <Box :size="14"/><span class="grow truncate">{{ c.name || shortId(c.id) }}</span><code>{{ shortId(c.id) }}</code><span class="tag">{{ c.state }}</span>
            </div>
            <DockerCleanup :image="image" :report="docker" @changed="load"/>
          </div>
        </details>
      </div>
      <button class="link more" v-if="imageCount<images.length" @click="imageCount+=30">{{ t('更多镜像','More images') }}</button>
      <div class="section-title"><h2>{{ t('构建缓存','Build cache') }} <small>({{ docker.cache.length }})</small></h2></div>
      <div class="panel">
        <div v-if="!docker.cache.length" class="row caption">{{ t('引擎未报告缓存记录。','No cache records reported by the engine.') }}</div>
        <div v-for="c in docker.cache.slice(0,cacheCount)" :key="c.id" class="row">
          <div class="item-text">
            <strong class="truncate" :title="c.id">{{ c.kind }} · {{ c.id }}</strong>
            <small>{{ t('上次使用','Last used') }} {{ isoStamp(c.last_used) }} · {{ t('使用次数','Uses') }} {{ c.uses }}</small>
          </div>
          <span v-if="c.shared" class="tag">{{ t('共享','Shared') }}</span>
          <span class="tag">{{ c.in_use ? t('使用中','Active') : t('闲置','Idle') }}</span>
          <b>{{ bytes(c.bytes) }}</b>
        </div>
      </div>
      <button class="link more" v-if="cacheCount<docker.cache.length" @click="cacheCount+=30">{{ t('更多缓存','More cache records') }}</button>
    </template>

    <template v-else-if="page === 'models' && models">
      <div class="metrics model-metrics panel">
        <div><small>{{ t('去重后占用','Allocated once') }}</small><strong>{{ bytes(models.bytes) }}</strong></div>
        <div><small>{{ t('已识别共享空间','Known shared data') }}</small><strong>{{ bytes(models.shared_bytes) }}</strong></div>
        <div><small>{{ t('实际文件','Distinct files') }}</small><strong>{{ models.files.toLocaleString() }}</strong></div>
      </div>
      <p class="caption"><LockKeyhole :size="13"/> {{ t('总量按文件身份去重。共享权重请用原应用管理。独立旧 GGUF 可展开预检，移入废纸篓后可从整理记录恢复。', 'Totals count shared files once. Manage shared weights in their source app. Eligible old GGUF files can be reviewed individually and restored from History.') }}</p>
      <div v-if="models.skipped || models.missing" class="banner warning"><CircleAlert :size="16"/><span>{{ t('跳过或无法解析','Skipped or unreadable') }} {{ models.skipped }} · {{ t('未找到的权重引用','Missing blob references') }} {{ models.missing }}</span></div>
      <div class="section-title">
        <h2>{{ t('模型与文件组','Models and file groups') }} <small>({{ rows.length }})</small></h2>
        <select v-if="providers.length>1" v-model="provider" :disabled="!!pending" :aria-label="t('模型来源','Model source')" @change="modelCount=30">
          <option value="">{{ t('全部来源','All sources') }}</option>
          <option v-for="p in providers" :key="p" :value="p">{{ p }}</option>
        </select>
      </div>
      <div class="panel">
        <div v-if="!rows.length" class="empty">
          <Layers :size="30"/><h2>{{ t('默认目录中没有发现模型文件','No model files found in default locations') }}</h2>
          <p>{{ t('已检查 Ollama、LM Studio 和 Hugging Face。自定义存储目录不在本次范围内。', 'Checked Ollama, LM Studio and Hugging Face. Custom storage locations are outside this scan.') }}</p>
        </div>
        <details v-for="m in rows.slice(0,modelCount)" :key="m.path+'|'+m.name">
          <summary>
            <span class="info">
              <span class="identity grow">
                <strong class="truncate" :title="modelLabel(m.name)">{{ modelLabel(m.name) }}</strong>
                <small>{{ m.provider }} · {{ t('文件','Files') }} {{ m.files }}</small>
              </span>
              <span v-if="m.shared_bytes" class="tag">{{ t('共享','Shared') }} {{ bytes(m.shared_bytes) }}</span>
              <b>{{ bytes(m.bytes) }}</b>
            </span>
          </summary>
          <div class="detail">
            <div class="inline">
              <div class="path grow">{{ shortPath(m.path) }}</div>
              <button :disabled="busy || !!revealing || !!pending" @click="reveal(m.path)"><LoaderCircle v-if="revealing===m.path" class="spin"/><FolderSearch v-else/>{{ locate }}</button>
            </div>
            <ModelTrash :model="m" :report="models" @changed="modelChanged"/>
            <p>{{ t('占用最大的文件','Largest files') }} · {{ m.largest.length }} / {{ m.files }}</p>
            <div v-for="w in m.largest" :key="w.path" class="inline">
              <span class="grow path truncate" :title="shortPath(w.path)">{{ w.path.split('/').pop() }}</span>
              <span class="tag" v-if="w.shared">{{ t('共享','Shared') }}</span>
              <b :title="t('逻辑大小 ','Logical size ') + bytes(w.logical)">{{ bytes(w.bytes) }}</b>
              <button class="icon" :aria-label="locate+' '+shortPath(w.path)" :title="locate" :disabled="busy || !!revealing || !!pending" @click="reveal(w.path)">
                <LoaderCircle v-if="revealing===w.path" class="spin"/><FolderSearch v-else/>
              </button>
            </div>
          </div>
        </details>
      </div>
      <button v-if="modelCount<rows.length" class="link more" @click="modelCount+=30">{{ t('更多模型','More models') }}</button>
      <div class="locations" v-if="models.roots.length">
        <h3>{{ t('已读取的目录','Directories inspected') }}</h3>
        <div class="path" v-for="path in models.roots" :key="path">{{ shortPath(path) }}</div>
      </div>
    </template>
  </div>
</template>

<style scoped>
.tabs { flex-wrap: wrap; margin-bottom: 17px }
.intro { padding: 42px 28px }
.intro h2 { margin-top: 8px }
.metrics { display: grid; grid-template-columns: repeat(4,minmax(0,1fr)); padding: 14px 16px; gap: 10px; background: var(--muted) }
.model-metrics { grid-template-columns: repeat(3,minmax(0,1fr)) }
.metrics strong { display:block; font-size:clamp(18px,2.1vw,25px); letter-spacing:-.035em; margin-top:4px }
.metrics small { display:block }
.resources > p { margin:10px 0 }
.banner { margin:12px 0 }
details + details { border-top:1px solid var(--rule) }
summary { padding:12px 15px }
summary:hover { background:var(--muted) }
.info { display:inline-flex; align-items:center; width:calc(100% - 22px); gap:12px; vertical-align:middle }
.identity strong,.identity small { display:block }
.info b,.row b,.detail b { min-width:84px; text-align:right; white-space:nowrap; font-weight:540 }
.detail { padding:11px 16px 14px 32px; background:var(--muted); border-top:1px solid var(--rule) }
.detail .inline + .inline,.detail p { margin-top:7px }
.detail p { margin-bottom:6px; font-size:12px }
.detail .tag { background:var(--canvas) }
.more { margin:9px 0 0 }
.locations { margin-top:22px }
.locations h3 { margin-bottom:7px }
@media (max-width:930px) { .metrics:not(.model-metrics) { grid-template-columns:repeat(2,minmax(0,1fr)) } }
</style>
