# 数据保留与清理策略（2026-11-29 确认）

> 状态：**已确认（2026-11-29，C1=A / C2=A / C3=A）**：默认 **90 天**；删除 `.raw*.wav` 与 `.16k.wav`（C2=A）；不提供“只保留证据全删音频”开关（C3=A）。对应 ADR-0008 **D25**、前置清单 **B6**。
> 范围：本仓库 `$VOICE_HOME` 下的**会话音频**。新项目的录音/素材保留是另一套（见文末）。

## 1. 原则

1. **默认不删**：`voice-cli clean` 默认 dry-run；必须显式 `--older-than <days>` + `--yes` 才真删。
2. **只删音频，不删证据**：`*.metrics.json` / `*.asr.json` / `*.md` / `manifest.jsonl` 一律保留。
3. **基线不删**：`*.ref.wav` / `*.ref_norm.wav` / `*.ref_slow.wav`（TTS/真人参考音）是复现旧结论的前提，**永远跳过**。
4. **幂等**：文件不存在视为已删；重复执行不报错。
5. **默认策略 90 天**；但命令仍要求显式 `--older-than`（防误删）。
5. **可审计**：先打印命中清单（前 20 条 + 总数/总大小），再决定是否删。

## 2. 范围与路径

```
$VOICE_HOME/
├── sessions/<date>/<session>/takes/*.wav|mp3|m4a|flac|ogg   ← 只处理这一层
└── manifest.jsonl / learner.json / bank/ / config.json      ← 不动
```

不处理：`bank/`（素材库）、`models/`、`cache/`（新项目自己的缓存）。

## 3. 命令

```bash
# 只查看（默认 dry-run）
voice-cli clean --sessions --older-than 90

# 真删（二次确认）
voice-cli clean --sessions --older-than 90 --yes
```

- `--older-than` **没有默认值**：避免“照默认值跑一次就删了”；
- `--yes` 才真删；不加时只打印；
- 默认阈值：**90 天**（2026-11-29 确认）。理由：`sessions/` 同时承担“趋势/复听”证据，
  与“录音热数据 7 天/30 天”不是一回事。

## 4. 与新项目的关系

| 数据 | 保留 | 删除方式 |
|---|---|---|
| 本仓库 `sessions/` 音频 | 90 天（草案） | 本策略 + `voice-cli clean` |
| 本仓库 metrics/asr/md | 长期 | 不自动删（人工归档） |
| 新项目录音（原始 48 k + 16 k） | 30 天（可配，Q4） | 软删 + 7 天恢复窗口 + purge 任务 |
| 新项目分析产物（矩阵缓存） | LRU/水位 | 可直接删，可重算 |
| 新项目素材 | 长期 | 仅显式删除（需权限） |

> 两边**不要互相清理**：新项目的 purge 只碰自己的 `data/`；本仓库的 `clean` 只碰 `sessions/`。

## 5. 已定（2026-11-29）

1. 默认 **90 天**；
2. `.raw*.wav`（原始）与 `.16k.wav`（派生）**都删**，`*.ref*.wav` 保留；
3. 不提供“只保留证据、音频全删”的开关；
4. `--older-than` 仍必填，默认 dry-run。
