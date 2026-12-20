# Project costs · 项目成本

Open **Project costs** to compare projects, tools and models. Choose a local calendar period, filter to one project, and expand a row for its breakdown. The bar measures its share of the selected tokens. **Priced tokens** measures the share covered by a reported amount or a usable rate. The dollar total excludes unpriced tokens. Always check your provider bill for actual charges.

The ledger, one-off session analysis, [daily tool reports and AfterRun requests](COSTS.md) can overlap. Each has its own totals. AfterRun never allocates an unassigned cost to projects by token count, file size or task directory.

## Import a project ledger

Choose **Ledger → Preview JSON**. Save the following example as `rows.json`. The numbers are illustrative.

```json
{
  "rows": [
    {"date":"2026-01-01","project":"demo","tool":"codex","model":"gpt-5","tokens":1500,"usd":0.012},
    {"date":"2026-01-01","project":"demo","tool":"claude-code","model":"claude-sonnet-4","tokens":500}
  ]
}
```

With these two rows alone, **All time** shows 2,000 tokens, USD 0.012 reported and 75% priced. The remaining 500 tokens are unpriced. The preview shows how many rows already match. Confirming the same import again replaces both rows and keeps the total at 2,000.

- Supply one complete daily total per date, project, tool and model. Aggregate across accounts first. A repeated key within a file rejects the whole import. On later imports the key replaces the earlier row, including its price. Omitted keys keep their earlier values.
- Use a local date from 2020-01-01 through today, 1–10 billion whole tokens, and a positive USD amount up to 10 billion if known. Omit `usd` or use `null` for an unpriced row. Additional fields are rejected.
- Use short public aliases. Project and model labels accept ASCII letters, digits and common Chinese characters separated by single dots, underscores or hyphens. Maximum 72 UTF-8 bytes per label and 24 characters per segment. Tool IDs must start with a lowercase ASCII letter, followed by lowercase letters, digits or hyphens, up to 40 characters. The ID `all` and secret-like labels are rejected. Never include secrets, paths, email addresses or session contents.
- UTF-8 JSON up to 4 MB and 4,096 rows per import, up to 25,000 rows in the local ledger. Only validated fields are stored in the unencrypted `project_costs` table of `costs.sqlite3`. Clearing the ledger removes all project rows across filters. It leaves source files and other ledgers untouched.

## Analyze sessions once

Choose **Sessions → Analyze local usage** and confirm the read. Opening this page, changing the period, scheduled cleanup and regular scans do not trigger session parsing. Only fixed metadata and usage fields are extracted. AfterRun never sends the files to a model or saves their contents. The page retains results and any temporary rates in memory until you leave. CLI output can disclose project and model names. Keep it private.

| Source | Included by default layout | Accounting |
| --- | --- | --- |
| Codex | `~/.codex/sessions/YYYY/MM/DD/rollout-<timestamp>-<uuid>.jsonl` | Positive differences between [cumulative input, cached input and output counters](https://github.com/openai/codex/blob/main/codex-rs/tui/src/token_usage.rs). Repeated snapshots add zero. Earlier counters establish the baseline for the selected dates. Files with counter resets or fork metadata are excluded. |
| Claude Code | `~/.claude/projects/<project>/<uuid>.jsonl` | Assistant input, cache reads, cache creation and output. For [repeated message IDs](https://github.com/ccusage/ccusage/issues/888) the largest observed usage snapshot in the period counts once. Nested subagent files are excluded. |

Project labels use the final working directory name when suitable plus a short fingerprint of the working directory. An unrecognized label can appear as a generic project ID. Separate working directories, including worktrees, can produce separate groups. The working directory is never opened. Event timestamps select local dates. Coverage depends on log availability, format and modification time. Only recognized model names can have a temporary rate. Enter USD per million tokens for all used categories. Cache writes use one user-specified rate. Ambiguous cache splits stay unpriced. CLI session reports provide counters only.

The walk covers at most 20,000 directory entries, then considers up to 128 recent primary files with a total read budget of 256 MiB, an 8 MiB line limit and 50,000 usage samples. Symlinks, multiply linked files, other owners or volumes, protected subtrees and files changed during the read are skipped. The report exposes skipped entries, invalid records and limits. Even **All time** uses these bounds. Archived copies and custom roots are outside this scan.

## CLI

```sh
afterrun project-costs --import < rows.json
afterrun project-costs --import --confirm < rows.json
afterrun project-costs --days 0
afterrun project-costs --days 7
afterrun project-costs --sessions --days 7 --confirm
```

The first command previews an import. The second saves it. The last command explicitly permits a local session read. Allowed periods are 7, 30 and 0 for all time. To permanently remove the entire imported project ledger, run `afterrun project-costs --clear --confirm`.

## 中文操作说明

在「项目成本 → 项目账本」预览上面的 JSON，确认后切换到全部日期。示例共 2,000 个 Token，有价格的占 75%，已知金额为 0.012 美元。每个日期、项目、工具和模型组合限一条，重复导入会替换原值。不同账号请先合并成当日汇总。未知费用省略 `usd`，不要用零代替。只使用简短别名，避免写入路径、密钥和会话内容。导入数据在本机明文数据库中保存，清除账本会一并清除筛选范围以外的项目记录。

在「本机会话」单独确认读取后，可按工作目录、工具和模型查看用量。短码用于区分同名目录。Codex 取累计用量的增量，Claude Code 对同一消息保留用量最大的记录。按本地自然日筛选，默认目录内最多检查 128 个近期主会话文件，共 256 MiB。若触及上限、记录无法解析或文件读取时变化，结果只覆盖可确认的部分。会话正文不会上传或保存，统计结果和临时单价离开本页后清除。命令行输出可能含项目和模型名称，请妥善保管。

按每百万 Token 的美元价格填写实际用到的类别，缓存写入使用统一估算价。缺少单价或缓存分类不完整时，保留用量并标为未定价。账本、会话、工具日报和收工请求分别统计，避免重复计费。实际费用请核对供应商账单。
