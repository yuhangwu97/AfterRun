<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { ShieldCheck, AlertTriangle } from 'lucide-vue-next'
import { answer, question } from './store'
import { shortPath, t } from './display'

const box = ref<HTMLDialogElement>()
const limit = ref(40)
onMounted(() => box.value?.showModal())
</script>

<template>
  <dialog ref="box" aria-labelledby="question" aria-describedby="description" @cancel.prevent="answer(false)">
    <template v-if="question">
      <div class="status-icon" :class="{ warning: question.caution }">
        <component :is="question.caution ? AlertTriangle : ShieldCheck" :size="25" />
      </div>
      <h2 id="question">{{ question.title }}</h2>
      <p id="description">{{ question.description }}</p>
      <div v-if="question.files?.length" class="confirm-files">
        <div v-for="(file, index) in question.files.slice(0, limit)" :key="index" class="path">{{ shortPath(file) }}</div>
        <button v-if="question.files.length > limit" class="link" @click="limit += 100">{{ t('显示更多', 'Show more') }}</button>
      </div>
      <div class="actions">
        <button autofocus @click="answer(false)">{{ t('取消', 'Cancel') }}</button>
        <button :class="question.caution ? 'danger' : 'primary'" @click="answer(true)">{{ question.confirm }}</button>
      </div>
    </template>
  </dialog>
</template>
