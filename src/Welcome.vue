<script setup lang="ts">
import { HardDrive, ShieldCheck, Trash2, ScanLine, LoaderCircle } from 'lucide-vue-next'
import { pending, rescan } from './store'
import { t } from './display'
</script>

<template>
  <div class="scroll welcome">
    <div class="hero">
      <div class="copy">
        <div class="eyebrow">AfterRun</div>
        <h2>{{ t('看看开发工具用了多少空间', 'See where your disk space goes') }}</h2>
        <p>{{ t('查看 Codex、Claude Code、Cursor 等工具与缓存占用。首次扫描只统计大小。更多工具可在「任务临时区 → 工具接入」添加。', 'Review Codex, Claude Code, Cursor and other tools. The first scan only measures usage. Add more in Task folders → Harnesses.') }}</p>
        <button class="primary large" :disabled="!!pending" @click="rescan">
          <LoaderCircle class="spin" v-if="pending" /><ScanLine v-else/>
          {{ pending ? t('正在扫描…', 'Scanning…') : t('开始扫描', 'Start scan') }}
        </button>
      </div>
      <svg class="art" viewBox="0 0 240 220" aria-hidden="true">
        <defs>
          <linearGradient id="folder" x2=".2" y2="1"><stop stop-color="#8dd9ff"/><stop offset=".2" stop-color="#4ea8ff"/><stop offset="1" stop-color="#1b64ed"/></linearGradient>
          <linearGradient id="paper" x2=".35" y2="1"><stop stop-color="#fff"/><stop offset="1" stop-color="#d6e5ff"/></linearGradient>
        </defs>
        <g transform="rotate(-9 116 110)">
          <rect x="40" y="60" width="153" height="116" rx="14" fill="#1454ce"/>
          <rect x="40" y="48" width="70" height="48" rx="13" fill="#1454ce"/>
          <rect x="65" y="39" width="105" height="120" rx="10" fill="#90c7fc" transform="rotate(-4 90 96)"/>
          <g transform="rotate(13 130 63)">
            <rect x="79" y="31" width="104" height="117" rx="11" fill="url(#paper)"/>
            <path d="M95 48h48M95 58h67M95 68h56" stroke="#a2c6ef" stroke-width="4" stroke-linecap="round"/>
          </g>
          <path d="M36 92q-2-14 13-14h133q13 0 15 13l8 72q2 14-14 14H60q-13 0-15-12Z" fill="url(#folder)" stroke="#fff" stroke-opacity=".55"/>
          <path d="m84 110 16 14-13 15m26-2h26" stroke="#fff" fill="none" stroke-width="7" stroke-linecap="round" stroke-linejoin="round"/>
        </g>
        <path d="M196 25q1 22 22 23-21 2-22 23-2-21-23-23 21-1 23-23" fill="#4d9cfb"/>
        <path d="M32 29q1 12 13 13-12 1-13 13-1-12-13-13 12-1 13-13" fill="#65c9d2"/>
      </svg>
    </div>
    <div class="steps">
      <div class="row">
        <HardDrive :size="20"/>
        <div class="item-text"><strong>{{ t('按工具查看占用', 'Storage by tool') }}</strong><small>{{ t('查看各目录大小，连续扫描后可比较增长趋势。', 'Inspect individual folders and compare changes across scans.') }}</small></div>
      </div>
      <div class="row">
        <ShieldCheck :size="20"/>
        <div class="item-text"><strong>{{ t('会话与工作树只读', 'Conversations and worktrees are read-only') }}</strong><small>{{ t('仅根据本机文件元数据统计，不上传项目或对话。', 'File metadata stays on this Mac. Projects and chats are never uploaded.') }}</small></div>
      </div>
      <div class="row">
        <Trash2 :size="20"/>
        <div class="item-text"><strong>{{ t('整理前先核对', 'Review before moving') }}</strong><small>{{ t('只需勾选允许整理的文件。废纸篓清空前可从记录尝试恢复。', 'Choose which eligible files to move. You can try to restore them before the Trash is emptied.') }}</small></div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.welcome { display: flex; flex-direction: column; padding-top: clamp(18px,4vh,48px) }
.hero { position: relative; flex: none; display: flex; align-items: center; padding: clamp(24px,3vw,48px); background: var(--tint); background: linear-gradient(115deg,color-mix(in srgb,var(--button) 7%,var(--canvas)),color-mix(in srgb,var(--button) 15%,var(--canvas))); border-radius: 19px; overflow: hidden }
.eyebrow { color: var(--link); font-weight: 600; letter-spacing: .01em; margin-bottom: 5px }
.copy { max-width: 62%; z-index: 1 }
.copy h2 { font-size: clamp(20px,2.55vw,31px); line-height: 1.27; letter-spacing: -.04em }
.copy p { margin: 11px 0 19px; max-width: 440px }
.art { width: 35%; max-width: 250px; margin: -12px 0 -12px auto; filter: drop-shadow(2px 14px 14px #0c5cdb20) }
.steps { margin-top: 19px }
.row { gap: 16px; padding: 15px 10px }
.row svg { color: var(--blue) }
</style>
