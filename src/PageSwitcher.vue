<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Check, Search, X } from 'lucide-vue-next'
import { t } from './display'

// The switcher only searches static navigation labels and aliases, never files.
interface Destination {
  index: number
  title: string
  zh: string
  en: string
  keywords: string
  shortcut: string
  icon: typeof Search
}
const props = defineProps<{ pages: Destination[]; current: number }>()
const emit = defineEmits<{ dismiss: []; navigate: [index: number] }>()
const box = ref<HTMLDialogElement>()
const query = ref('')
const highlighted = ref(0)
const matches = computed(() => {
  const text = query.value.trim().toLowerCase()
  if (!text) return props.pages
  const words = text.split(/\s+/)
  function rank(item: Destination) {
    const names = (item.en + ' ' + item.zh).toLowerCase()
    if (names.includes(text)) return 0
    if (words.every(word => names.includes(word))) return 1
    return 2
  }
  return props.pages.filter(item => {
    const terms = [item.zh, item.en, item.keywords].join(' ').toLowerCase()
    return words.every(word => terms.includes(word))
  }).sort((a, b) => rank(a) - rank(b))
})
const active = computed(() => matches.value[highlighted.value])
function reveal() {
  void nextTick(() => {
    box.value?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' })
  })
}
watch(matches, () => {
  highlighted.value = 0
  reveal()
})
function onKey(event: KeyboardEvent) {
  if (event.isComposing || event.keyCode === 229 || event.metaKey || event.altKey || event.ctrlKey) return
  if (event.key === 'Enter') {
    event.preventDefault()
    if (active.value) emit('navigate', active.value.index)
    return
  }
  if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return
  event.preventDefault()
  const count = matches.value.length
  if (!count) return
  highlighted.value = (highlighted.value + (event.key === 'ArrowDown' ? 1 : -1) + count) % count
  reveal()
}
onMounted(() => box.value?.showModal())
onBeforeUnmount(() => box.value?.close())
</script>

<template>
  <dialog class="switcher" ref="box" :aria-label="t('查找页面', 'Find a page')"
    @cancel.prevent="emit('dismiss')" @click.self="emit('dismiss')">
    <div class="prompt inline">
      <Search :size="19" aria-hidden="true"/>
      <input v-model="query" role="combobox" aria-autocomplete="list" aria-expanded="true" aria-controls="destinations"
        :aria-activedescendant="active ? 'page-' + active.index : undefined"
        :aria-label="t('搜索页面或工具','Search pages and tools')" type="text" autofocus
        :placeholder="t('搜索页面或工具，例如 记忆、MCP、Docker','Find a page or tool, like memory, MCP or Docker')"
        spellcheck="false" autocomplete="off" autocapitalize="off" @keydown="onKey" />
      <button class="icon" :aria-label="t('关闭','Close')" @click="emit('dismiss')"><X/></button>
    </div>
    <ul id="destinations" role="listbox" :aria-label="t('页面','Pages')">
      <li v-for="(item, i) in matches" :key="item.index" role="option" :id="'page-' + item.index"
        :aria-selected="highlighted === i" :aria-current="current === item.index ? 'page' : undefined"
        @mousedown.prevent @click="emit('navigate', item.index)" @mousemove="highlighted = i">
        <component :is="item.icon" :size="17" aria-hidden="true"/>
        <span class="grow">{{ item.title }}</span>
        <small v-if="current === item.index" class="here"><Check :size="13"/>{{ t('当前页','Current') }}</small>
        <kbd>{{ item.shortcut }}</kbd>
      </li>
    </ul>
    <p v-if="!matches.length" role="status">{{ t('没有匹配的页面。试试「缓存」或「设置」。', 'No matching pages. Try “cache” or “settings”.') }}</p>
    <div class="tips inline">
      <small><kbd>↑ ↓</kbd> {{ t('选择','Select') }}</small>
      <small><kbd>↵</kbd> {{ t('打开','Open') }}</small>
      <small class="end"><kbd>Esc</kbd> {{ t('关闭','Close') }}</small>
    </div>
  </dialog>
</template>

<style scoped>
.switcher {
  width: min(484px, 84vw); max-width: none; margin: 11vh auto auto; padding: 0;
  box-shadow: 0 22px 64px #0d1d3d44, 0 3px 9px #0d1d3d12;
}
.switcher::backdrop { background: #10172732 }
.prompt { padding: 12px 14px 12px 18px; border-bottom: 1px solid var(--rule); color: var(--link) }
.prompt input { font-size: 15px; padding: 0; min-width: 0; flex: 1; border: 0; background: transparent; color: var(--ink); outline: none }
.prompt input::placeholder { color: var(--faint) }
ul { list-style: none; padding: 6px; max-height: min(64vh, 430px); overflow-y: auto }
li { padding: 0 12px; height: 38px; display: flex; align-items: center; gap: 10px; border-radius: 8px; cursor: pointer }
li svg { color: var(--link) }
li[aria-selected="true"] { background: var(--tint); color: var(--link); font-weight: 600 }
li kbd { text-align: right; width: 24px }
.here { display: inline-flex; align-items: center; gap: 4px; color: var(--link) }
p { padding: 22px 16px 34px; text-align: center }
.tips { padding: 10px 16px; border-top: 1px solid var(--rule); gap: 18px; background: var(--muted) }
kbd { font: 12px -apple-system, system-ui, sans-serif; color: var(--dim) }
.tips kbd { color: var(--ink); margin-right: 3px }
</style>
