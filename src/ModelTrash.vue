<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { LoaderCircle, ShieldCheck } from 'lucide-vue-next'
import type { Receipt } from './api'
import type { LocalModel, ModelReport } from './resources'
import { bytes, stamp, t } from './display'
import { announce, ask, error, pending, run, snapshot } from './store'

interface Preview {
  stamp: string; path: string; bytes: number; logical: number
  modified: number; expires_at: number; retention_days: number
}

const props = defineProps<{ model: LocalModel; report: ModelReport }>()
const emit = defineEmits<{ changed: [receipt: Receipt] }>()
const busy = ref(false)
const issue = ref('')
let disposed = false
onUnmounted(() => { disposed = true })
const days = computed(() => Math.max(14, snapshot.value?.settings.retention_days ?? 14))
watch(() => props.report, () => { issue.value = '' })

const protectedReason = computed(() => {
  const { model, report } = props
  const file = model.largest[0]
  if (model.provider !== 'LM Studio') return t('仅供查看。请用原应用管理此模型。', 'Read-only. Manage this model in its original app.')
  if (report.skipped || report.missing) return t('清单不完整，暂时无法回收模型。', 'Incomplete inventory. Model removal is unavailable.')
  if (model.shared_bytes || file?.shared) return t('已保护共享权重。', 'Shared weights are protected.')
  if (model.files !== 1 || !file || !file.path.endsWith('.gguf') || !file.path.startsWith(model.path + '/')) {
    return t('仅支持独立的单文件 GGUF 模型。', 'Only standalone, single-file GGUF models are eligible.')
  }
  if (/[-_.]of[-_.]|shard|split|part|mmproj|adapter|lora|projector/i.test(file.path.split('/').pop() ?? '')) {
    return t('可能是分片或辅助文件，已保护。', 'Possible shard or companion file. Kept protected.')
  }
  return ''
})

async function request<T>(command: string, args: Record<string, unknown>) {
  let result: T | undefined
  await run(command, async () => { result = await invoke<T>(command, args) })
  return result
}

async function review() {
  const weight = props.model.largest[0]
  if (!weight || busy.value || pending.value || protectedReason.value) return
  busy.value = true
  issue.value = ''
  try {
    const preview = await request<Preview>('model_trash_preview', { path: weight.path })
    if (!preview) {
      issue.value = error.value
      return
    }
    function current(plan: Preview) {
      if (disposed) return false
      if (!protectedReason.value && props.model.largest[0]?.path === plan.path && plan.path === weight.path &&
          plan.bytes === weight.bytes && plan.logical === weight.logical && Date.now() < plan.expires_at * 1000) return true
      issue.value = t('预检已过期或清单已变化，请刷新后重新预检。', 'Preview expired or inventory changed. Refresh and check again.')
      return false
    }
    const files = [
      preview.path,
      t('磁盘占用 ', 'Allocated ') + bytes(preview.bytes) + ' · ' + t('文件大小 ', 'File size ') + bytes(preview.logical),
      t('修改于 ', 'Modified ') + stamp(preview.modified) + ' · ' + t('预检有效至 ', 'Valid until ') + stamp(preview.expires_at, true),
    ]
    if (!current(preview) || !await ask({
      title: t('核对单个 LM Studio 模型', 'Review one LM Studio model'),
      description: t(
        '此文件至少 ' + preview.retention_days + ' 天未修改，仍可能在使用。请先退出相关应用，确认其他项目也不再依赖它。',
        'Unmodified for at least ' + preview.retention_days + ' days, but it may still be needed. Quit related apps and check that no other project depends on it.',
      ),
      files, confirm: t('确认不再需要', 'I no longer need it'),
    })) return
    if (!current(preview) || !await ask({
      title: t('将这一个文件移入废纸篓？', 'Move this one file to Trash?'),
      description: t(
        '模型将暂时不可用。文件在废纸篓中仍占空间，清空前可尝试从「整理记录」恢复。清空后可能需要重新下载。',
        'The model will be unavailable. Trash still uses disk space. Try restoring from History before emptying Trash or you may need to download the model again.',
      ),
      files, caution: true, confirm: t('移入废纸篓', 'Move to Trash'),
    })) return
    if (!current(preview)) return
    const receipt = await request<Receipt>('model_trash', { stamp: preview.stamp, confirm: true })
    if (!receipt) {
      issue.value = error.value
      return
    }
    emit('changed', receipt)
    const name = preview.path.split('/').pop()
    if (receipt.moved === 1 && receipt.recoverable === 1 && receipt.errors.length === 0) {
      announce(t('已移入废纸篓，可从整理记录恢复', 'Moved to Trash. Restore from History') + ' · ' + name)
    } else {
      error.value = t('请检查整理记录', 'Check History') + ' · ' + name + ' · ' + receipt.errors.join(' · ')
    }
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <small v-if="protectedReason" class="reason">{{ protectedReason }}</small>
  <template v-else>
    <div class="review">
      <small>{{ t(
        '至少 ' + days + ' 天未修改方可回收。预检会在本机读取少量 GGUF 文件头，移入废纸篓前会再次核验。不会自动回收。',
        'Requires ' + days + ' days without changes. The check reads a limited GGUF header locally and repeats before moving. Manual only.',
      ) }}</small>
      <button :disabled="busy || !!pending" @click="review">
        <LoaderCircle v-if="busy" class="spin" /><ShieldCheck v-else />
        {{ t('预检模型回收', 'Review model removal') }}
      </button>
    </div>
    <small v-if="issue" class="reason warning" role="status">{{ issue }}</small>
  </template>
</template>

<style scoped>
.review { display: flex; gap: 12px; align-items: center; justify-content: space-between; margin-top: 10px }
.review button { flex-shrink: 0 }
.reason { display: block; margin-top: 8px; overflow-wrap: anywhere }
</style>
