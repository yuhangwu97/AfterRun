<script setup lang="ts">
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { LoaderCircle, ShieldCheck } from 'lucide-vue-next'
import type { DockerImage, DockerReport } from './resources'
import { bytes, stamp, t } from './display'
import { announce, ask, error, pending, run } from './store'

interface Preview {
  token: string; id: string; engine: string; context: string
  bytes: number; created: number; last_tag: number; expires: number
}
interface Removal {
  id: string; acknowledged: boolean; absent: boolean | null; at: number
}
const props = defineProps<{ image: DockerImage; report: DockerReport }>()
const emit = defineEmits<{ changed: [] }>()
const busy = ref(false)

async function request<T>(command: 'docker_preview' | 'docker_remove', args: Record<string, unknown>) {
  let result: T | undefined
  await run(command, async () => { result = await invoke<T>(command, args) })
  return result
}

async function review() {
  if (pending.value || busy.value || !props.image.candidate) return
  const { id } = props.image
  const { engine, context } = props.report
  busy.value = true
  try {
    const plan = await request<Preview>('docker_preview', { imageId: id, engine })
    if (!plan) return
    const current = () => plan.id === id && props.image.id === id && plan.engine === engine
      && props.report.engine === engine && plan.context === context && plan.bytes === props.image.bytes
      && plan.expires * 1000 > Date.now()
    const expired = () => { error.value = t('预览已过期或镜像已变更，请刷新。', 'Preview expired or image changed. Refresh first.') }
    if (!current()) return expired()
    const files = [context + ' · ' + bytes(plan.bytes), id,
      t('创建于 ', 'Created ') + stamp(plan.created) + ' · ' + t('上次添加标签 ', 'Last tagged ') + stamp(plan.last_tag)]
    if (!await ask({
      title: t('核对悬空镜像', 'Review a dangling image'),
      description: t('本机 Docker 报告零容器引用、零共享空间。请先暂停构建、部署和标签变更，确认没有任务或回滚计划依赖该镜像。预览 90 秒内有效。',
        'Docker reports zero container references and shared bytes. Pause builds, deployments and tag changes. Confirm no task or rollback depends on this image. Preview valid for 90 seconds.'),
      confirm: t('已暂停并确认无需保留', 'Paused and safe to remove'), files, caution: true,
    })) return
    if (!current()) return expired()
    if (!await ask({
      title: t('永久删除这一个镜像？', 'Permanently remove this image?'),
      description: t('操作无法撤销，镜像不会进入废纸篓。即使删除成功，Mac 可用空间也可能不变。若其他进程仍可能修改镜像，请取消。',
        'This cannot be undone. The image bypasses Trash. Mac free space may stay the same. Cancel if another process might modify this image.'),
      confirm: t('永久删除镜像', 'Delete permanently'), files, caution: true,
    })) return
    if (!current()) return expired()
    const receipt = await request<Removal>('docker_remove', { token: plan.token, imageId: id, confirmed: true })
    if (!receipt) return
    emit('changed')
    const item = context + ' · ' + id.slice(7, 19) + ' · ' + stamp(receipt.at, true)
    if (receipt.acknowledged && receipt.id === id && receipt.absent === true) {
      announce(t('删除后已核实镜像不存在', 'Removal verified') + ' · ' + item)
    } else {
      const state = receipt.absent === false
        ? t('回读时镜像仍在。', 'The image is still present.')
        : receipt.absent === true
          ? t('镜像已不在清单中，但未收到完整删除回执。', 'Image absent but no clean removal receipt.')
          : t('无法核实镜像状态。', 'Image state could not be verified.')
      error.value = item + ' · ' + state + t(' 请检查原引擎。未自动重试。', ' Check the original engine. No automatic retry.')
    }
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div v-if="image.candidate" class="review">
    <small>{{ t('仅限创建满 30 天的独立悬空镜像。删除不可恢复。', 'Only isolated dangling images at least 30 days old. Removal is permanent.') }}</small>
    <button :disabled="!!pending || busy" @click="review">
      <LoaderCircle v-if="busy" class="spin" /><ShieldCheck v-else />
      {{ t('预览单个镜像回收', 'Review image removal') }}
    </button>
  </div>
  <small v-else-if="image.unreferenced" class="reason">
    {{ t('已保护。仅接受创建满 30 天、无标签、无仓库摘要且不共享镜像层的独立镜像。引擎信息不全或有构建占用时跳过。',
      'Protected. Images need 30 days of age, no tags, repository digests, labels or shared layers. Incomplete engine data or active build cache also blocks removal.') }}
  </small>
</template>

<style scoped>
.review { display: flex; align-items: center; gap: 12px; justify-content: space-between; margin-top: 10px }
.review button { flex-shrink: 0 }
.reason { display: block; margin-top: 8px }
</style>
