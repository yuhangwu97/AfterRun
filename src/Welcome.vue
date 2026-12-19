<script setup lang="ts">
import { HardDrive, ShieldCheck, Trash2, ScanLine, LoaderCircle, Settings2, LockKeyhole } from 'lucide-vue-next'
import { pending, rescan, snapshot } from './store'
import { t } from './display'

const emit = defineEmits<{ settings: [] }>()
</script>

<template>
  <div class="scroll welcome">
    <div class="hero">
      <div class="copy">
        <div class="eyebrow inline"><ShieldCheck :size="15"/>{{ t('本机只读扫描', 'Read-only scan on this Mac') }}</div>
        <h2>{{ t('哪些工具占了空间？', 'Where did your disk space go?') }}</h2>
        <p>{{ t('查看 Codex、Claude Code、Cursor 等工具的占用，分清哪些文件可以整理。首次扫描不会移动文件。', 'Compare Codex, Claude Code, Cursor and other tools. See which files qualify for cleanup. Your first scan moves nothing.') }}</p>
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
    <div class="section-title">
      <h2>{{ t('扫描范围与保护规则','Scan scope and safeguards') }}</h2>
      <button class="link" @click="emit('settings')" :disabled="!!pending"><Settings2/>{{ t('调整偏好','Settings') }}</button>
    </div>
    <div class="steps panel">
      <div class="row">
        <HardDrive :size="20"/>
        <div class="item-text"><strong>{{ t('AI 工具、开发缓存、浏览器与任务临时区', 'AI tools, developer caches, browsers and task folders') }}</strong><small>{{ t('只统计已支持的目录。可在「任务临时区 → 工具接入」添加其他只读目录。', 'Scans known folders. Add read-only locations in Task folders → Harnesses.') }}</small></div>
      </div>
      <div class="row">
        <LockKeyhole :size="19"/>
        <div class="item-text"><strong>{{ t('会话、工作树和配置受保护', 'Conversations, worktrees and settings stay protected') }}</strong><small>{{ t('按文件元数据统计大小，扫描时不读取对话正文。', 'Measures file metadata locally without reading your chats.') }}</small></div>
      </div>
      <div class="row">
        <Trash2 :size="20"/>
        <div class="item-text"><strong>{{ t('当前保留期至少 ' + snapshot?.settings.retention_days + ' 天', 'Current retention period · ' + snapshot?.settings.retention_days + '+ days') }}</strong><small>{{ t('手动整理需要勾选并确认。清空废纸篓前可从「整理记录」尝试恢复。', 'Review your selection before moving files. Try restoring from History before emptying Trash.') }}</small></div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.welcome { padding-top: clamp(18px,4vh,48px) }
.hero { position: relative; display: flex; align-items: center; padding: clamp(24px,3vw,42px); background: var(--tint); background: radial-gradient(ellipse at 90% 85%,color-mix(in srgb,var(--blue) 12%,transparent),transparent 62%),linear-gradient(115deg,color-mix(in srgb,var(--button) 6%,var(--canvas)),color-mix(in srgb,var(--button) 11%,var(--canvas))); border:1px solid color-mix(in srgb,var(--blue) 14%,transparent); border-radius: 19px; overflow: hidden }
.eyebrow { color: var(--link); font-weight: 600; font-size:12px; letter-spacing: .01em; margin-bottom: 8px; gap:6px }
.copy { max-width: 62%; z-index: 1 }
.copy h2 { font-size: clamp(20px,2.55vw,31px); line-height: 1.27; letter-spacing: -.04em }
.copy p { margin: 11px 0 19px; max-width: 440px }
.art { width: 35%; max-width: 250px; margin: -12px 0 -12px auto; filter: drop-shadow(2px 14px 14px #0c5cdb20) }
.row { gap: 14px; padding: 15px 17px }
.row svg { color: var(--blue); padding:7px; background:var(--tint); border-radius:10px; width:34px; height:34px }
.row:nth-child(2) svg { color:var(--green); background:color-mix(in srgb,var(--green) 10%,transparent) }
.row:nth-child(3) svg { color:var(--dim); background:var(--muted) }
@media(max-height:670px) {
  .welcome { padding-block:14px }
  .hero { padding:17px 21px }
  .copy p { margin:6px 0 12px }
  .art { max-width:195px }
  .section-title { margin:12px 0 6px }
  .row { padding:10px 14px }
}
</style>
