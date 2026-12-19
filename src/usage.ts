import type { Group } from './api'
import { t, toolName } from './display'

// Compare on-disk allocations. The amounts here never become cleanup limits.
export function usageRows(groups: Group[]) {
  return groups.flatMap(group => (group.usage ?? []).map(part => ({
    ...part, group, key: group.id + '/' + part.kind,
  }))).filter(row => row.bytes > 0).sort((a,b) => b.bytes - a.bytes || a.key.localeCompare(b.key))
}
export type UsageRow = ReturnType<typeof usageRows>[number]

export function concentration(tools: { name:string; size:number }[], total:number) {
  if (!tools.length || total <= 0) return ''
  const leading = tools.slice(0,2)
  const percentage = leading.reduce((n,tool) => n + tool.size,0) * 100 / total
  const name = leading.map(tool => toolName(tool.name)).join(t('、', ' and '))
  const share = percentage.toFixed(1) + '%'
  return t(name + ' 占工具总用量的 ' + share + '。', name + ' ' + (leading.length === 1 ? 'uses ' : 'use ') + share + ' of tracked storage.')
}

export function guidance(row: UsageRow) {
  switch (row.kind) {
    case 'brain': return t('可能包含任务草稿、截图和交付物。先在 Antigravity 中核对任务，单独保存仍需使用的产物。','May include drafts, screenshots and deliverables. Review the task in Antigravity and keep needed outputs separately.')
    case 'database': return t('数据库与日志可能配套使用。请在原工具中管理历史记录，保留整组数据库文件。','Related database and journal files work together. Keep them intact and manage history in the original app.')
    case 'archive': return t('归档会话仍保存在本机。需要保留的上下文请先备份，再到原工具中管理。','Archived chats still occupy local storage. Back up important context before managing it in the app.')
    case 'sessions': return t('会话可能用于继续任务或恢复上下文。请在原工具中核对历史记录。','These conversations may be needed to resume work. Review history in the original app.')
    case 'visualizations': case 'artifacts': case 'images': case 'attachments':
      return t('先用访达定位较大的产物。核对所属任务和引用，保留交付物及原件。','Locate large outputs in Finder. Check which tasks use them and keep deliverables and originals.')
    case 'worktrees': case 'checkpoints': case 'scratch':
      return t('可能包含未合并代码或恢复数据。先核对任务是否结束、改动是否已提交。','Check for unfinished tasks and uncommitted changes. Recovery data may still be needed.')
    case 'skills': case 'plugins': case 'extensions':
      return t('优先在原工具里管理技能和插件。很久未更新的扩展也可能仍在使用。','Manage skills and plugins in the original tool. Older extensions may still be active.')
    case 'downloads': case 'cache': case 'temp':
      return t('部分缓存需重新下载或构建。先退出相关应用，只在整理清单中复核符合规则的项目。','Some caches need a download or rebuild. Quit related apps before reviewing eligible items in Storage.')
    case 'logs':
      return t('日志可以用于排查故障。只在整理清单中复核已过保留期且不再需要的项目。','Keep diagnostic logs needed for troubleshooting. Review only eligible old logs in Storage.')
    default: return t('这里可能同时存放偏好、索引和应用状态。建议在原工具中管理，保留无法识别的文件。','May contain preferences, indexes and app state. Manage these in the original app and keep unfamiliar files.')
  }
}
