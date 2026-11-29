# 影子跟读可视化 Web App —— 落地方案（独立项目 / 多用户 / 队列版）

> 状态：**Proposed / 未开工**。本文件是产品与架构方案，**不含代码改动**；前置技术债务与模块调整已拆到独立文档。
> **前置门禁：[`shadowing-prerequisites.md`](shadowing-prerequisites.md) — B0（债表脚本）+ B1（并发=1 的 `EngineOwner` 契约）均已完成。N1 可以开始。**
> 本仓库文档改动：新增本文件与前置文档，另按现状修复了 `docs/adr/0008-technical-debt.md`。
> 输入：`D:/download/影子跟读应用架构设计方案.md`（v1.0）+ `D:/download/compressed-images-1795705037067/`（4 张参考截图）
> 基线：`voice_mcp_service@47ad2ce`（2026-11-28），债务表已按现状重排为 D01–D69。
> 性能数字全部来自本仓库既有实测（`docs/STATE.md` / ADR）；**本轮没有重跑基准**，需要新测的项见前置文档 B4 审计（带宽）与 N4（冷启动、并发、RSS）及 plan N3（DSP 性能）。

---

## 1. 已定决策（本次需求）与本稿结论

| # | 决策 | 本稿落法 |
|---|---|---|
| 1 | **另起独立项目**，不放进 `voice_mcp_service` | 新仓库（暂名 `shadow-app`），前后端 + worker 同仓；本仓库只作为**库依赖**与素材/回归来源 |
| 2 | **多用户** | 从第一天就有 `user` 与所有权隔离；MVP = **单节点多用户**（多用户 ≠ 多节点） |
| 3 | MVP 用 **SQLite**；Redis/Docker 先跑通 | 正确性只依赖 SQLite + 本地磁盘；`docker-compose` 在 N1 立骨架、N7 跑通；**Redis 默认只做缓存/进度广播，不做队列**（若要求 Redis 队列，+3–5 人日，见 Q1） |
| 4 | **需要持久化** | 录音（48 kHz 原始 + 16 kHz 派生）、转写、指标、词级 diff、GOP/韵律**全部落盘落库**；波形/频谱矩阵**也落盘**（内容寻址缓存，可重算、可清） |
| 5 | 复用 MCP 服务已有能力，**先清理前置债务** | 复用 `voice-core` **库**，不调 MCP 进程；债务与模块调整见 [`shadowing-prerequisites.md`](shadowing-prerequisites.md)（B0–B6），完成前不启动 N1 |
| 6 | **素材支持添加** | 共享目录（从 `bank` 一次性导入 5 028 条，只读）+ 用户私有素材（上传/切句/审核）；管理员可发布到共享 |
| 7 | 采样率能否从音频判断 | **能判断“声明采样率”和“有效带宽”，不能还原“原始采样率”**（详见 §4） |
| 8 | 跟读录音用 **48 kHz** | 浏览器按 48 kHz 采集并**原样保存**；分析前由服务端重采样到 16 kHz（ASR/VAD/GOP 的唯一输入域） |
| 9 | 前端栈随意，**仅 Web** | 建议 Vue 3 + TS（与参考截图的应用同栈）或 React；不引 SSR、不做移动端；构建产物由 Rust 服务静态托管 |
| 10 | 分析**支持队列** | `analysis_task` 表 + 租约/代次 + worker 池 + 进度/取消/重试；客户端提交拿 `task_id`，轮询或 SSE（SSE 可后置） |
| 11 | 双轨对齐 | 见 Q6：MVP 手动偏移 + onset 差；自动 DTW 放后 |

**一句话结论**：把「测量内核（`voice-core`）」和「多用户 Web 产品」切开——前者补服务化原语后当库复用，后者新仓库从零建（HTTP/DB/队列/账号/存储/前端/DSP），素材与录音**持久化**，分析**异步化**。

---

## 2. 项目形态

### 2.1 仓库与部署

```
shadow-app/                       # 新仓库（Rust workspace + web/）
├── crates/
│   ├── app-core/                 # 领域模型、DB、存储、队列、权限（不依赖 axum）
│   ├── app-api/                  # axum：HTTP + 静态资源 + auth 中间件
│   ├── app-worker/               # 分析 worker（同进程线程池 MVP；可独立进程后续）
│   └── app-cli/                  # 导入/巡检/备份/清理运维命令
├── web/                          # Vue3+TS+Vite（或 React），构建产物由 app-api 托管
├── migrations/                   # SQLite 迁移（sqlx/rusqlite，后续可换 PG）
├── docker/                       # Dockerfile + compose（app + redis 可选）
└── docs/                         # ADR / 验收 / 运维
```

- **MVP 部署**：`docker compose up`（单节点：`app`（api+worker 同进程）+ 可选 `redis`），卷挂载 `data/` 与 `models/`（模型只读）。
- **扩容路径**：worker 拆进程 → 独立节点；SQLite → PostgreSQL；本地盘 → S3/MinIO。**接口按这个方向留，不要提前实现**。
- **模型**：直接挂载本机 `C:/voice_models`（1.58 GB）或镜像内只读复制；GOP 模型 1.2 GB 不默认加载（按需开关）。
- **依赖本仓库**：`voice-core` 用 `path`/`git` 依赖固定 commit；**升级只能由前置文档 B1–B6 的契约测试把关**。

### 2.2 多用户边界（MVP 必须有，不能“预留字段”）

| 项 | MVP 做法 |
|---|---|
| 账号 | 本地账号：`username + password(argon2id)`；邀请码注册；`role = admin/user`；无 OAuth/无邮箱（见 Q2） |
| 会话 | `HttpOnly; Secure(生产); SameSite=Lax` Cookie + CSRF token（写操作） |
| 隔离 | 所有查询强制 `user_id`；**API 只接受 ID，不接受路径**；对象不存在与无权限统一返回 404（不泄露存在性） |
| 配额 | 每用户 `max_recordings` / `max_bytes` / 并发任务数；超限 429/413 + 明确文案 |
| 素材可见性 | 共享目录（admin 导入/发布，只读）+ 用户私有（默认私有） |
| 审计 | 登录、上传、删除、发布素材、清理写 `audit_log` |

> 设计文档明确“不含登录鉴权（仅预留 user_id）”，与“多用户”直接冲突，**必须改**（见 §9 C13）。

---

## 3. 事实基线（可复用的东西到底有多少）

### 3.1 本仓库能力（决定复用边界）

| 层 | 现状 | 复用判断 |
|---|---|---|
| 解码 | 纯 Rust symphonia（wav/m4a/mp3/flac/ogg，6 s ≈ 1.8 ms） | ✅ 直接复用 |
| 重采样 | 自实现 Kaiser sinc（48k/44.1k/24k → 16k，含抗混叠） | ✅ 直接复用 |
| VAD | Silero（`Vad::segments/trim_silence/pause_stats`） | ✅ 复用，但**实例有状态**，并发需锁/池（D65） |
| ASR | SenseVoice int8（RTF 0.013）+ whisper；`transcribe_long` 已处理 >30 s 截断 | ✅ 复用；**并发 1**（单实例） |
| TTS | Kokoro-82M（RTF 0.21，54 音色，140 wpm 校准） | ✅ 复用（只作示范音，L-B/L-C） |
| G2P→IPA | CMUdict + 形态规则 + LTS + 同形异音变体 | ✅ 复用（素材 IPA 现算） |
| 中文拼音 | 内置表 26 703 字 / 7 310 多音字 | ✅ 直接复用 |
| 评测 | `assess()`：ASR + 语流 + 词级 diff + 拼音层 + GOP + 韵律 + 降级闸门 | ✅ 复用（纯计算，无落盘） |
| GOP | 音素 CTC + 强制对齐（词级 AUROC 0.887） | ✅ 复用，但**全局静态锁 + 1.2 GB**，串行 |
| 素材库 | `index.jsonl` 5 028 条：NCE 4 997 真人 16 k 切片 / IELTS 听力 14 / prompt 10（无音频）/ Peppa 7 | ⚠️ **一次性导入**到新库；不在运行时解析 JSONL |
| 留证 | `sessions/<date>/<id>/takes/` + `manifest.jsonl` | ⚠️ 结构可借鉴；多用户需按 user 分区（新项目实现） |
| 训练档案 | `learner.json` + `readiness` + `bank plan` | 🟡 后续接入（N8 之后）；schema 需先加版本（D27） |
| 门禁 | `check.ps1`（fmt/clippy/test）+ GH Actions（无模型） | ✅ 新仓库沿用同一套思路 |
| **没有** | HTTP、DB、队列、账号、前端、FFT/Mel、波形包络、浏览器录音、清理任务、限流、可观测 | ❌ 新项目实现 |

### 3.2 数据画像（本次实读，2026-11-28）

| 项 | 值 |
|---|---|
| 条目 | 5 028 条 / 7.18 h / 磁盘 990 MB |
| 构成 | NCE 4 997（native+lrc）、IELTS 听力 14（native+asr）、IELTS prompt 10（tts+book，**`dur=0`、`src=""`**）、Peppa 7（native+srt） |
| 切片 | **16 kHz / mono / s16le**（实测头）；频谱上限 8 kHz |
| 中文 | 5 007 条有；缺 21 条（= IELTS 14 + Peppa 7） |
| IPA | **0 条落库**（可现算） |
| 逐词/音素时间戳 | **0 条落库**；只有整句 `t0/t1` |
| 慢速示范 | `ref_slow` 0 / 5 028 |
| 预生成体积 | 全量频谱 **0.83 GB** + 波形 **96.5 MB**；单条 5 s ≈ 157 KB + 19 KB |
| 索引成本 | 2.9 MB JSONL / 5 028 行；`bank stats` 冷启动 57 ms，Python 解析 32 ms |

**结论**：素材导入后，目录/搜索/分页必须走 SQLite（不要运行时解析 JSONL）；"三行文本 + 词块"要补齐 IPA 现算、中文缺译策略、词级对齐（D68）。

### 3.3 资源预算（并发=1，**估算，待实测**）

| 场景 | 常驻 RSS | 5 s take CPU | 触发 |
|---|---|---|---|
| 默认渲染（波形/频谱，不调 `assess`） | ~0.8 GB | ~10–50 ms | 所有分析 |
| 评分（`assess` + 词级 diff） | **~1.9 GB** | 0.4–1.1 s | 带参考文本 → D49 自动加载 whisper（+1.1 GB） |
| 深度（再开 GOP） | **~3.2 GB** | 0.6–1.4 s | 显式 `with_gop`（+1.3 GB） |

单请求瞬时 10–60 MB；每次 ASR/GOP 用 `num_threads=4`；磁盘 30 s take ≈ 3.9 MB。
明细与推导见前置文档 §2.11；**本轮未采样 RSS**，N4 开工前补 `bench_web` 实测。

---

## 4. 采样率能不能从音频判断？（直接回答）

**能判断两件事，不能判断第三件：**

1. **声明采样率（容器/编码头）**：`wav.fmt.sample_rate`、mp3 frame header、m4a `esds`、flac `STREAMINFO`。本仓库 `symphonia` 解码后直接给 `DecodedAudio.sample_rate` —— **这是权威的“文件采样率”**，服务端一律以它为准（浏览器采集也一样，见 §5）。
2. **有效带宽（信号里真的有多少高频）**：分帧 FFT → 功率谱 → 从 Nyquist 向下找“仍高于噪声底”的最高频率 `f_eff`；同时算带比 `R = 10·log10(E[8–12k] / E[0–4k])`。
   - 16 k 原生 / 16 k→48 k 上采样：8 kHz 以上基本为空 → `R` 很低（经验阈值约 < −50 dB，需 N2 用 fixture 标定），`f_eff ≈ 7.5–8 kHz`；
   - 44.1 k / 48 k 原生麦克风录音：12–18 kHz 仍有齿音/底噪能量 → `R` 明显更高；
   - mp3/aac 低码率：编码器自己会低通（11–16 kHz），会**伪装成低采样率**。
3. **原始采样率（不可还原）**：一旦被上采样/重编码，原始信息已丢；只能给“**最可能的档位** + 置信度”，不能给一个假的精确值。

**建议的输出字段（不要只给一个数）**：

```json
{
  "declared_sr": 48000,
  "effective_bandwidth_hz": 7900,
  "likely_source_sr": 16000,
  "likely_upsampled": true,
  "confidence": "medium",
  "evidence": { "band_ratio_db": -58.2, "rolloff_hz": 7850, "codec": "pcm_s16le" }
}
```

**用途**：① 素材入库时提示“素材有效带宽只有 8 kHz，摩擦音对比要打折”；② UI 标注双轨带宽（§5）；③ 阻止“拿 16 k 上采样素材当 48 k 高保真”这类结论。**不用于评分、不用于静默重采样决策**（重采样统一在服务端做，见 §5）。
**边界（必须写进 UI/文档）**：语音本身高频能量少、录得很轻、强降噪、mp3 低通都会让估计偏低；因此只在入库审核页展示 + 人工确认一次（N2 验收项）。

---

## 5. 48 kHz 录音与分析口径

| 环节 | 口径 | 理由 |
|---|---|---|
| 采集 | `AudioContext({sampleRate: 48000})`；**实际值以 `ctx.sampleRate` 为准**（浏览器可能忽略） | Safari/Firefox 行为不同 |
| 落盘 | `*.src.wav`：**原始采样率、mono、s16le**（30 s ≈ 2.9 MB） | 证据不丢（与仓库“原始文件永不覆盖”一致） |
| 派生 | `*.16k.wav`：Kaiser 重采样到 16 kHz | ASR/VAD/GOP 的唯一输入域 |
| 分析 | 用 **16 k 派生** + `source_sr=48000` 调 `assess` | `band_limited` 按源采样率判定；否则 GOP 会被误跳过 |
| 播放 | 播 `*.src.wav`（48 k） | 跟读听感 |
| 频谱（对比） | 两轨都用 **0–8 kHz / Mel 80**（从 16 k 算） | 素材只有 16 k；同带宽才可比 |
| 频谱（录音宽频，可选） | 48 k 单轨 **0–24 kHz**（Mel 128 或线性），**不与素材同屏对比** | 满足“48 k 能看到齿音”的需求；避免跨带宽误读 |
| 峰值波形 | 两轨都用 16 k PCM（预加重前） | 与 ASR 输入一致 |
| 缓存键 | `params_hash(sr, n_fft, hop, win, n_mels, fmax, db_range) + audio_sha256` | 换参数不污染旧图 |

**必须保留的限制文案**：素材只有 8 kHz 带宽；录音 8–24 kHz 的差异**不能**证明发音错误（D52 的 NCE 16 k vs 录音 48 k 偏差仍在）。

---

## 6. 架构

### 6.1 组件

```
浏览器（Web，多用户）
  ├─ 登录/会话 ─────────────┐
  ├─ 素材列表/搜索/添加 ────┤
  ├─ 双轨视图 + 播放器 ─────┤  HTTPS 或 localhost
  ├─ 录音（Worklet）→ WAV ──┤
  └─ 分析任务 → 轮询/SSE ───┘
                │
        ┌───────▼──────────────────────────────────────────┐
        │ app-api（axum）                                  │
        │  auth/权限 · 素材 · 录音 · 任务 · 静态资源 · 限流  │
        ├──────────────────────────────────────────────────┤
        │ app-core：SQLite(WAL) + 本地存储 + 队列 + 审计     │
        ├──────────────────────────────────────────────────┤
        │ app-worker（同进程线程池；后续可拆进程）           │
        │  ├─ EngineOwner(voice-core)：独占 Engines（并发 1）  │
        │  ├─ DSP：waveform / mel（新写）                   │
        │  └─ ingest：切句 / 校验 / IPA / tier（新写）       │
        └──────────────────────────────────────────────────┘
                │
        模型目录（只读）· 数据目录（卷）· 可选 Redis（缓存/进度广播）
```

### 6.2 数据模型（MVP，SQLite；字段名即约束）

```sql
-- 账号与会话
user(id, username UNIQUE, password_hash, role TEXT, quota_bytes, max_recordings,
     created_at, disabled_at);
auth_session(id, user_id, token_hash UNIQUE, csrf_hash, created_at, expires_at, ua, ip);

-- 素材：owner_id IS NULL = 共享目录（只读）
material(id, owner_id, title, source_name, lang, visibility TEXT,  -- shared|private
         duration, declared_sr, effective_bw_hz, tier TEXT,        -- L-A|L-B|L-C
         status TEXT, created_at, deleted_at);
material_slice(id, material_id, seq, t0, t1, text, text_source,     -- lrc|srt|book|asr|manual
         zh, ipa, ipa_estimated INT, alignment TEXT,                -- sentence|forced|none
         instruction INT, audio_src_path, audio_16k_path, sr, sha256,
         UNIQUE(material_id, seq));

-- 录音（热数据，持久化 + 软删）
recording(id, user_id, material_id, slice_id, session_id,
         src_path, norm_path, sample_rate, duration, file_size, sha256,
         status TEXT,                    -- uploaded|queued|analyzed|failed
         analysis_version, analyzed_at, deleted_at, purge_at, created_at);

-- 队列（设计第 11 章落地；SQLite 版）
analysis_task(id, user_id, recording_id, kind,            -- analyze|ingest|tts
         state TEXT,                    -- pending|running|succeeded|failed|cancelled|expired
         priority INT, lease_owner, lease_epoch INT, lease_until,
         attempts, max_attempts, stage TEXT, progress INT,
         cancel_requested INT, run_after, result_json, error,
         idempotency_key, UNIQUE(user_id, idempotency_key),
         created_at, updated_at);

-- 渲染产物（内容寻址缓存；矩阵可重算，删了不影响正确性）
asset(kind, params_hash, sha256, scope_id, path, bytes, created_at, last_used_at,
      PRIMARY KEY(params_hash, sha256));
audit_log(id, user_id, action, target, detail_json, created_at);
```

**索引**：`recording(user_id, material_id) WHERE deleted_at IS NULL`、`recording(purge_at) WHERE deleted_at IS NOT NULL`、`task(state, run_after)`、`task(user_id, state)`、`slice(material_id, seq)`。
**迁移**：SQLite → PG 时保留同名表；SQL 只用两边都支持的子集（避免 `RETURNING` 依赖时可换 `UPDATE...; SELECT`，见 6.4）。

### 6.3 存储布局

```
data/
├── catalog/{material_id}/            # 共享素材（导入 + admin 发布）
│   ├── source.{wav|mp3}              # 原始（若导入时有）
│   ├── slices/0001.src.wav           # 原始采样率切片
│   └── slices/0001.16k.wav
├── users/{user_id}/
│   ├── library/{material_id}/...     # 私有素材
│   ├── recordings/{yyyy}/{mm}/{id}.src.wav
│   ├── recordings/{yyyy}/{mm}/{id}.16k.wav
│   └── evidence/{id}/metrics.json    # 转写/指标/反馈（不可重算的留证）
├── cache/{params_hash}/{sha256}.{wave|mel|wide_mel}.f32
└── tmp/{task_id}/                    # 任务临时文件，完成即删
```

- DB 只存相对路径（`users/{id}/...`），服务端拼根目录 → 杜绝路径穿越；
- 缓存可整目录删除；`asset` 行按 `last_used_at` LRU 清理；
- 备份 = `data/` + `app.db`（SQLite 用 `VACUUM INTO` 或在线备份 API）。

### 6.4 队列语义（多用户必须明确）

| 项 | MVP（SQLite） | 后续（PG/Redis） |
|---|---|---|
| 入队 | `INSERT analysis_task(state='pending', idempotency_key)`；`UNIQUE(user_id,key)` 保证重复提交不建第二个 | 同 |
| 领取 | 单写事务内 `UPDATE ... WHERE id=(SELECT ... state='pending' AND run_after<=now ORDER BY priority DESC,id LIMIT 1) AND state='pending'`，`lease_epoch+1`，`lease_until=now+120s` | `FOR UPDATE SKIP LOCKED` |
| 并发 | `PRAGMA journal_mode=WAL; busy_timeout=5000`；**单写者**（专用写连接/线程） | 多实例 |
| 续租 | worker 心跳 `UPDATE ... SET lease_until=now+120 WHERE id=? AND lease_epoch=?` | 同 |
| 崩溃恢复 | 扫描 `state='running' AND lease_until<now` → `pending`（attempts 达上限 → `failed`/`expired`） | 同 |
| 结果提交 | `UPDATE ... SET state='succeeded', result_json=? WHERE id=? AND lease_epoch=? AND state='running'`；**0 行 = 过期结果，丢弃** | 同 |
| 幂等 | 客户端 `Idempotency-Key`；已完成任务直接返回原结果 | 同 |
| 取消 | 置 `cancel_requested=1`；worker 在阶段边界检查；**ASR/GOP 单次调用不可中断** → 标记 `cancelled`，结果丢弃 | 同 |
| 进度 | `stage`（decode/asr/diff/gop/prosody/render）+ `progress`；每阶段更新一次（不要每帧写库） | Redis pub/sub / SSE |
| 公平 | 每用户并发任务上限（如 2）；全局 worker 数 = 1–2（受模型 1.2 GB 与 CPU 限制） | 按用户配额调度 |

**为什么 MVP 不做 Redis 队列**：队列正确性（租约/代次/幂等）与“存哪里”无关；SQLite 单节点足够，且少一个组件就少一个故障源。**若产品要求 Redis 为硬依赖**，见 Q1 的成本。

### 6.5 素材添加（新增需求）

```
上传音频（+ 可选文本/SRT） 
  → 解码（symphonia）→ 体检（时长/削波/SNR/带宽/采样率声明）
  → 若给了 SRT/VTT 或文本：文本权威，ASR 只复核时间轴（text_source=srt/manual）
  → 若没给文本：VAD 切句 + 段内停顿切分 + 双引擎一致率（text_source=asr，tier 降级）
  → 生成 16 k 派生 + 每句切片（原始采样率 + 16 k）
  → IPA（英文，G2P 现算 + LTS 标记）/ 拼音（中文）/ ZH（缺失则留空）
  → tier 判定（见下）+ 入库（status=pending_review|ready）
  → 人工审核页：听一句、改文本、确认 tier、发布到共享（admin）
```

**tier 判定（把 D57 变成代码）**：

| 音频来源 | 文本来源 | tier |
|---|---|---|
| 真人原声（用户上传 / NCE / IELTS 听力） | 人工确认 / SRT / 教材 | **L-A** |
| 真人原声 | ASR 派生（未人工确认） | **L-B**（可练，不作答案键） |
| TTS | 任意 | **L-C**（只作示范音，禁止当听力/答案键） |
| 未知/合成 | 任意 | **L-C** |

**必须有**：上传者确认“这是我合法拥有的音频/文本”；共享发布需 admin；版权提示与私有默认。

---

## 7. MCP/core 能力复用评估（三类）

> 复用对象是 **`voice-core` 库**，不是 MCP 工具/进程。**标 ⚠️ 的条目“算法可复用”，但并发/生命周期必须先完成前置文档的 B1（共享引擎/信号量）与 B2（VAD 实例隔离/配置注入）**——不能直接拿单实例给多线程并发调。MCP 只是 stdio 包装器，新项目直接链接库；跨进程调用会把并发、内存、超时问题都放大一层。

### 7.1 可以直接复用（不改代码）

| 能力 | 入口（证据） | 在新项目里的角色 |
|---|---|---|
| 解码（多格式） | `audio::decode_to_mono`（`audio/decode.rs:55`） | 上传/导入/切片 |
| 重采样 | `audio::resample::resample`（Kaiser sinc） | 48 k→16 k |
| WAV 读写 | `audio::wav::{write_wav_i16,f32}` | 切片/派生 |
| 音频体检 | `audio::info` / `snr_db` / `speech_span_sec` / `is_effectively_silent` | 入库校验、录音质量提示 |
| VAD ⚠️ | `engine::Vad::{segments,trim_silence,pause_stats}` | 切句、语流 |
| ASR（含长音频）⚠️ | `Engines::transcribe_long`（`engine/mod.rs`） | 转写 |
| TTS ⚠️ | `TtsEngine::synthesize_at_wpm` | 示范音（L-C） |
| G2P→IPA | `engine::g2p_ipa::{G2p,CmuBackend}` + `Phonemized::ipa()` | 素材 IPA 现算 |
| 中文拼音 | `assess::pinyin::{table,single_char,Accumulator}` | 中文诊断/展示 |
| 评测 | `assess::assess`（`assess/mod.rs:378`）+ diff/flow/prosody/normalize | 分析任务核心 |
| GOP ⚠️ | `gop::score_text`（经 `gop::with_engine`，全局锁） | 分析任务（可选） |
| SRT/VTT | `bank::subtitle::{parse,merge_cues}` | 素材导入 |
| LRC | `assess::lrc` | NCE 导入（一次性） |
| 留证目录 | `store::Store::open(root)`（`store.rs:59`） | 每用户一个 Store root |
| 回归断言 | `assess::cases`（`OneOrMany`） | 素材/评测回归 |
| 训练档案/计划 | `readiness` / `plan` / `learner.json`（后续） | 后续阶段接入（N8 之后） |

### 7.2 需要调整的模块与债务 → 独立文档

本文件**不重复**记录债务处置、模块级改动、契约签名与批次验收，统一放在：

> **[`shadowing-prerequisites.md`](shadowing-prerequisites.md)**（门禁 B0+B1 均 ✅；B4 ✅；B3/B5/B6 按阶段）

一句话版本：**并发=1** 只需 `voice-core::service::EngineOwner`（`&mut` 独占 + `Send`，已完成）；`pipeline` 去重（建议）；补 `audio::bandwidth`、`material_tier`、`instruction`、导入器与 CI fixture；保留策略与清理。配置注入/GOP 句柄化/VAD 池**不需要**。

**前置完成后**：把 §8 的状态改为 ✅，并更新 §12 的工作量。

### 7.3 必须在新项目实现

| 域 | 内容 | 说明 |
|---|---|---|
| 账号/权限 | 注册、登录、会话、CSRF、角色、审计 | 设计文档没有，需求新增 |
| DB | schema/迁移/SQLite→PG 兼容、备份 | 不复用 `learner.json` 当主库 |
| 队列 | 任务表、租约/代次、worker、进度、取消、重试、幂等 | 设计第 11 章；MVP 单进程 |
| 存储 | 多租户目录、配额、软删/purge、水位、对象化 | 现有 `Store` 只到“会话目录” |
| 素材域 | 导入器（从 bank）、上传、切句、审核、tier、IPA/ZH、发布 | 复用 core 的算法，不复用 `bank` 目录模型 |
| DSP | FFT/Mel/波形包络/colormap 生成 | core 没有；放新项目（只服务可视化） |
| API | 全部 HTTP 端点、错误码、分页、鉴权、限流 | — |
| 前端 | 双轨 Canvas、播放器、文本区、录音、任务进度、素材管理 | — |
| 录音 | Worklet、WAV 编码、48 k、回退、电平、上传 | 浏览器侧全新 |
| 观测 | 结构化日志、请求 ID、指标（队列深度/延迟/RSS）、告警 | — |
| 部署 | Dockerfile/compose、卷、健康检查、迁移脚本 | — |

---

## 8. 前置条件与实施阶段

### 8.1 前置条件（独立文档）

**门禁状态：B0 ✅ + B1 ✅ → 门禁完成，N1 可以开始；B3 ✅（pipeline）；B4 ✅（带宽/分级/导语）；B5a ✅（素材导出）；B6 🟨（清理工具+策略草案，默认天数待确认）。**

债务处置、模块级改动、契约签名与批次验收，统一见：

> **[`shadowing-prerequisites.md`](shadowing-prerequisites.md)**

- **全局门禁**：B0（债表脚本）+ B1（单线程契约，已完成）= 1d；
- **按阶段前置（不阻塞 N1）**：**B3 ✅**（pipeline 去重）；**B4 ✅**（带宽/分级/导语）；**B5a ✅**（导出/报告）→ N2；B5b（SQLite 导入器）随新项目；B5c fixtures → N3；**B6 🟨**（`clean` 工具 + 策略草案，默认天数待 C1）→ N7；
- 取消：原 B2（配置注入/GOP 句柄化/VAD 池）在并发=1 下不需要。

**落地后**：把本行状态改为 `✅ 已完成（YYYY-MM-DD，commit …）`，并按实际工时更新 §12。

### 8.2 新项目阶段（每阶段都有测试 + 验收 + 退出）

### 8.2 新项目阶段（每阶段都有测试 + 验收 + 退出）

#### N1 骨架与账号（≈2.5 人日）
交付：仓库/workspace、axum、SQLite 迁移、账号+会话+CSRF+角色、`/health`、结构化日志、CI、compose 骨架。
测试：`oneshot` 契约测试（注册/登录/登出/未登录 401/越权 404）；密码哈希参数断言；CSRF 负例；迁移 up/down。
验收：**M1（多用户隔离）**、M2（持久化重启）。
退出：无模型可跑全绿；`docker compose up` 能起空服务。

#### N2 素材域（≈3.5 人日）
交付：`bank` 一次性导入（5 028 条 + 切片路径映射）、素材列表/详情/搜索/分页、音频 Range、tier/IPA/pinyin/zh、素材上传与切句、审核页 API。
测试：导入计数与抽样一致性（5 028 / 21 缺 zh / 10 无音频）；路径穿越；Range；tier 矩阵单测；上传负例（超长/削波/非音频/伪造头）；带宽判定。
验收：**M3（素材三行文本/tier）**、M4（采样率判定）。
退出：共享目录可浏览 5 018 条可播素材；10 条无音频不出现（或单列 L-C）。

#### N3 DSP 与渲染产物（≈2.5 人日）
交付：Rust FFT/Mel/波形包络、参数单点、`params_hash`、懒生成 + 缓存、二进制端点（`ETag`/`immutable`）、wide 48 k profile。
测试：golden（一次性 Python 生成，入库）；峰值包络误差；参数漂移断言；空/超短/单声道边界；性能（5 s ≤50 ms）。
验收：**M5（数值）**、M6（视觉/带宽标注）。
退出：两轨数据同源同参数；缓存命中率与体积可观测。

#### N4 队列与分析（≈4 人日，**分析并发=1**）

**形态**：一个 worker 线程独占 `voice_core::service::EngineOwner`；队列在 SQLite；`Notify` 唤醒 + 1 s 兜底轮询。

```sql
analysis_task(
  id, user_id, recording_id, kind,          -- render | score | ingest
  state,                                    -- pending|running|succeeded|failed|cancelled|expired
  enqueue_seq INTEGER,                      -- 入队顺序（AUTOINCREMENT 或 id）
  priority INTEGER DEFAULT 0,               -- 0 普通 / 10 深度（GOP+whisper）
  attempts, max_attempts DEFAULT 2,
  run_after, lease_until, lease_epoch, heartbeat_at,
  stage, progress, cancel_requested,
  result_json, error_code, error_message,
  idempotency_key, created_at, started_at, finished_at);
-- 全局只允许 1 条 running
CREATE UNIQUE INDEX one_running ON analysis_task(state) WHERE state = 'running';
-- 同一录音不重复排队
CREATE UNIQUE INDEX one_active_per_recording ON analysis_task(recording_id)
  WHERE state IN ('pending','running');
```

- **为什么还要队列**：HTTP 不阻塞推理；多用户公平；任务落库、重启不丢。
- **默认任务只渲染**（波形/频谱，~50 ms），**不调 `assess`** → 常驻 ~0.8 GB；
  `score`（词级 diff）才触发 whisper（+1.1 GB）；`深度` 再加 GOP（+1.3 GB），见 §3.2 资源。
- **领取**：单写事务内 `UPDATE ... WHERE id=(SELECT ... WHERE state='pending' AND run_after<=now ORDER BY priority DESC, enqueue_seq ASC LIMIT 1) AND state='pending'`；`lease_epoch+1`、`lease_until=now+60`。单节点无租约竞争，epoch 只用于**拒绝超时/取消后的迟到写入**。
- **完成**：`WHERE id=? AND lease_epoch=? AND state='running'`；0 行=丢弃。先写产物文件，再在一个事务里写 `recording.status` + `task.state`。
- **公平**：每用户 `running ≤1`、`pending ≤2`；全局 `pending ≤100`（超限 429）。排序 `priority DESC, enqueue_seq ASC`。`深度` 每用户限 1 条/分钟。
- **取消**：pending → 直接 `cancelled`；running → 置 `cancel_requested`，**跑完丢结果**（不谎称中断）。
- **超时**：`deadline=60 s` → `failed(timeout)`，不重试；只对“模型未加载/磁盘临时满/DB busy”重试 1 次（`run_after=now+5s`）。
- **恢复**：启动时 `running → pending`（attempts 已 +1，超限 → failed）；单节点单 worker 不需要等租约。
- **进度**：只在阶段边界写（decode/render/asr/diff/gop），最多 5 次；`GET /tasks/{id}` 返回 `stage/progress/queue_position`。

**测试**：幂等（同 key → 1 行 1 结果）；kill worker 后重启 → 任务恢复且只有一份结果；epoch 过期提交被拒；取消 pending/running；超时；重试上限；两用户各排 2 条 → 交替完成（公平）。

**验收**：**M7（队列恢复）**、M8（延迟预算）、M9（失败/降级文案）。
**退出**：断网/重启/崩溃恢复演练通过；任务表无永久 `running`；单人连点 10 次不会超过 `pending=2`。

#### N5 前端（≈4.5 人日）
交付：登录、素材列表/搜索/详情、双轨 Canvas（波形+Mel）、共享时间轴/缩放/平移/游标、播放/暂停/音量/变速、三行文本、tier 徽章、手动偏移（Q6）、分析进度、录音列表。
测试：纯函数（视口/映射/LUT，Vitest）；E2E（Playwright）冒烟：登录→选素材→播放→上传 fixture→分析→渲染；截图基线。
验收：**M10（视觉/变速/对齐）**、M11（无出站请求）。
退出：固定 fixture + 截图归档；关键路径无控制台错误。

#### N6 浏览器录音（≈2.5 人日）
交付：Worklet 48 k 采集、WAV 编码、MediaRecorder 回退、电平/削波提示、上传、分析与重试、录音删除（软删）。
测试：WAV 编码 round-trip（Node）；上传校验；回退路径（禁用 Worklet）；两浏览器。
验收：**M12（实录三设备/浏览器）**、M13（48 k 头与派生一致）。
退出：录音→分析→渲染全链路 ≥3 轮无人工干预。

#### N7 生命周期与运维（≈2 人日）
交付：软删/恢复/物理删除（时钟注入）、配额与水位、`/status`、LRU 清缓存、备份/恢复命令、compose 成品（+可选 Redis）。
测试：purge 幂等/分批/部分失败；配额竞态；恢复演练；磁盘水位告警；Redis 不可用时的降级（若启用）。
验收：**M14（生命周期/配额）**、M15（备份恢复）。
退出：删→恢复→再删演练通过；磁盘水位可观测。

#### N8 评分叠加（可选，≈3 人日）
交付：词级 diff 高亮、`limitations` 面板、`delta_comparable` 语义、可选 GOP（英文 + native 基线）、韵律**关闭**（D50 未还）。
验收：**M16（不越界）**。
退出：中文无 GOP；TTS 材料不出“标准”结论；降级不出结论。

---

## 9. 设计文档需要修正的地方（C1–C16）

| # | 原文/问题 | 新口径 |
|---|---|---|
| C1 | F7“不持久化”+ Redis TTL 30 min + `result_json` | **全部持久化**（录音/转写/指标/评分）；矩阵落盘为可重算缓存；`result_json` 只存业务结果 |
| C2 | `recording_id` vs `task_id` | `POST /recordings` → `recording_id`；`POST /recordings/{id}/analyze` → `task_id`；`GET /tasks/{id}` 查询 |
| C3 | “仅 WAV” vs MediaRecorder Opus | 主通道 WAV；回退 webm/opus 由服务端 symphonia 解码；两者都存原始 |
| C4 | 16 kHz/Mel 0–8 k vs 截图 24/48 k 线性 | 对比视图统一 0–8 k；录音可另开 0–24 k 单轨；截图只参考配色/布局 |
| C5 | 页签关闭即软删 | 改为显式结束 + 保留期；崩溃只标记空闲（Q3） |
| C6 | `material_token.confidence` 来自强制对齐 | 去掉；改 `alignment: sentence/forced/none` + `estimated` |
| C7 | FFmpeg/librosa 运行时 | 删；用 symphonia + 自写 Rust DSP；golden 由一次性脚本生成 |
| C8 | “与 ASR 参数完全一致 = ASR 真实输入空间” | 改“近似 ASR 特征空间（未含 CMVN/LFR）”；参数单点是为两轨可比 |
| C9 | `sendBeacon` 保达 | beacon 只作“空闲标记”，删除不依赖它 |
| C10 | “analyze 幂等（按版本重算）” | `analysis_version = hash(params, audio_sha256, scorer_version)` |
| C11 | 吞吐数字（15 万 req/s、1.4 万并发） | 从验收删除；只看单条端到端延迟与队列深度 |
| C12 | IPA 对中文 | 英文 IPA；中文拼音；缺 zh 显示 `—` |
| **C13** | 设计“不含登录鉴权（仅预留 user_id）” | **必须实现账号/会话/权限**（多用户） |
| **C14** | 设计“素材线下预生成、素材固定” | 用户可添加素材 → 入库时异步生成 + 懒生成兜底 |
| **C15** | 设计“单队列、推理节点独立 GPU 池” | MVP 同进程 worker；接口按 task 化保留，不建独立推理服务 |
| **C16** | 设计“录音只存 16 k WAV” | 存**48 k 原始 + 16 k 派生**；播放原始，分析派生 |

---

## 10. 风险项

| ID | 风险 | 触发信号 | 影响 | 缓解 | 验证 |
|---|---|---|---|---|---|
| R1 | **跨用户越权/数据泄露**（IDOR、路径拼接、Range 越界） | 任意接口换 ID 能读到别人数据 | 严重合规事故 | 所有查询带 `user_id`；只收 ID；404 统一；E2E 越权用例 | N1/N2 |
| R2 | 材料分级被绕过（TTS 当答案键） | UI 出现“标准/正确示范”、prompt 无 L-C | 教错（D57 已发生） | tier 由代码派生 + API 强制 + 验收 M3 | N2/N5 |
| R3 | 用“ASR 回读”当验收证据（D58 教训） | 验收写“ASR 说对了” | 假通过 | 验收一律数值 + 人眼 + 队列证据 | 每阶段 |
| R4 | 48 k 与 16 k 素材跨带宽对比 | 用户说“/s/ 颜色差很多” | 错误结论 | 对比统一 0–8 k；宽频单轨 + 阴影标注 + 文案（D52） | N3/N5 |
| R5 | 采样率误判（mp3 低通/轻语音） | 入库页给出“48 k”但实际 8 k | 信任受损 | 只给“声明 + 带宽 + 置信度”；人工确认；fixture 标定 | N2 |
| R6 | 引擎并发/内存：GOP 1.2 GB + ASR 230 MB + TTS + worker 多份 | RSS > 3 GB / OOM | 服务不可用 | 单 `Engines` 共享；worker 线程不复制引擎；GOP 默认关；`/status` 暴露 RSS | N4/N7 |
| R7 | 队列饥饿/不公平：一个用户刷任务 | 别人的任务 5 min 不动 | 体验差 | 每用户并发上限 + 优先级 + `run_after`；观测队列等待分位数 | N4 |
| R8 | SQLite 写竞争（WAL 下仍单写） | `database is locked` | 任务卡住 | 单写连接/写线程；`busy_timeout`；批量写进度；PG 迁移预案 | N4 |
| R9 | 租约到期双写/重复结果 | 同一 take 两份 metrics | 数据错乱 | `lease_epoch` 条件更新；0 行即丢弃；唯一约束 | N4 |
| R10 | 删除语义不可逆 | 用户找不到旧录音 | 数据丢失 | 软删 7 天窗口 + 物理删需确认 + 审计；备份演练 | N7 |
| R11 | 磁盘增长（48 k 原始 + 缓存 0.93 GB + 用户上传） | 磁盘 <10% | 服务停摆 | 配额、水位告警、LRU、保留期、紧急清理脚本 | N7 |
| R12 | 浏览器采集差异（忽略 48 k、AGC、非安全上下文） | 采样率 44.1 k、波形削波 | 数据不可比 | 以实际 `sampleRate` 为准；记录 `declared_sr`；电平提示；localhost/HTTPS | N6 |
| R13 | 上传攻击（伪 WAV、超长解码、压缩炸弹） | 解码耗时 >30 s / 内存暴涨 | DoS | 大小/时长/采样率上限；解码在 worker + 超时；先读头再解码 | N2/N6 |
| R14 | 前端供应链 | 新依赖/构建脚本 | 与仓库离线校验原则冲突 | 锁版本 + `npm ci --ignore-scripts` + 依赖审计；产物入库 | N5 |
| R15 | Windows/Docker 卷/DLL 问题 | 容器内找不到 DLL/模型 | 起不来 | 模型只读挂载；DLL 随二进制；compose 冒烟测试 | N1/N7 |
| R16 | 范围蔓延（Part 2/3、多轨、A/B、WASM、移动端） | 需求单加项 | 延期 | §2/§12 的“不做清单” + Q 表 | 全程 |
| R17 | 首次分析超时（模型 1.7 s + GOP 1.2 GB） | 首点转圈 >10 s | 体验差 | 启动预热（可选）；任务进度；超时 60 s；GOP 默认关 | N4 |
| R18 | 音素级/韵律结论越界 | UI 出现“音素读错/语调不好” | 误导（D43/D50） | UI 只显示排序/数值；D50 未还前不显示韵律结论 | N8 |
| R19 | 版权/隐私（用户上传、声音生物特征） | 公开共享未经授权音频 | 法律风险 | 私有默认；上传确认；共享需 admin；保留期 + 彻底删除 | N2/N7 |
| R20 | Redis 若进入正确性链路 | Redis 挂 → 任务丢失 | 不可用 | Redis 只做缓存/广播；队列在 SQLite；断连降级文案 | N7 |
| R21 | **内存被“隐性加载”顶爆**：带参考的 `assess` 会自动加载 whisper（+1.1 GB），`with_gop` 再 +1.3 GB；两者叠加 ~3.2 GB | 容器 OOM / RSS 突增 | 服务不可用 | MVP 默认只渲染（不调 `assess`）；评分走 `score` 任务；`深度` 限流 1 条/分钟；`/status` 暴露 RSS | N4/N8 |

---

## 11. 人工验收项（机器测不了，必须签字）

> 证据落 `docs/audit/shadow-<date>.md`：命令输出 + 截图/录屏 + 采样数据。**不接受“看着差不多”**。

| # | 验收项 | 方法 | 通过标准 | 阶段 |
|---|---|---|---|---|
| M1 | 多用户隔离 | 用户 A 建录音/素材，用户 B 用 A 的 ID 访问所有端点 | 全部 404；无字段泄露；审计有记录 | N1 |
| M2 | 持久化与重启 | 上传/分析/删除 → 重启 app+DB | 数据与状态一致；`analyzed` 不撒谎（缓存丢失自动重算） | N1/N4 |
| M3 | 素材三行文本与 tier | 随机 20 条（NCE/IELTS 听力/peppa/prompt） | EN/IPA/ZH 正确；缺 zh 显示 `—`；tier 与来源一致；L-C 不出现“标准” | N2 |
| M4 | 采样率判定 | 5 个 fixture（16 k 原生、16 k→48 k 上采样、44.1 k mp3、48 k 录音、低码率 mp3） | 声明采样率 100% 正确；`likely_upsampled` 对 4/5 正确；置信度 <high 的有提示 | N2 |
| M5 | Mel/波形数值 | 3 段 fixture 与一次性 Python golden 对比 | 每帧每带 \|ΔdB\| ≤0.01；包络误差 ≤1e-6 | N3 |
| M6 | 视觉与带宽标注 | 并排参考截图；48 k 录音看宽频 | 颜色/布局/网格一致；带宽差异有阴影与文案 | N3/N5 |
| M7 | 队列故障恢复 | 两 worker；执行中 kill 其一 | 租约到期后另一 worker 恢复；只有一份结果；epoch 拒绝过期提交 | N4 |
| M8 | 延迟预算 | 5 s / 10 s take 各 5 次 | 无 GOP：P95 ≤2 s；有 GOP：P95 ≤4 s（不含首次加载） | N4 |
| M9 | 失败与降级文案 | 低 SNR/无语音/中文参考+英文录音/超长/取消 | 有 `degraded` 与重录建议；无发音结论；中文无 GOP | N4/N8 |
| M10 | 变速与游标 | 0.5×/1×/2× 录屏 | 时长误差 ≤1%；游标偏差 ≤100 ms；音调不明显变 | N5 |
| M11 | 无出站请求 | 抓包/断网跑 | 除本机外 0 请求；无 CDN | N5 |
| M12 | 实录 | Chrome/Edge/Firefox × 各 3 条（正常/很小/削波） | 提示正确；48 k 落盘；分析结果随质量降级 | N6 |
| M13 | 48 k 与派生一致 | 比对 `src.wav` 头 / `16k.wav` | 头 48000；时长一致（±1 采样）；重采样无削波 | N6 |
| M14 | 生命周期/配额 | 软删→恢复→purge（时钟注入）；超配额 | 文件与行一致；恢复可用；超限有明确错误；水位告警 | N7 |
| M15 | 备份恢复 | 备份 → 清空 → 恢复 | 素材/录音/任务/结果全回来；缓存可不恢复（自动重建） | N7 |
| M16 | 不越界 | 打开 GOP/评分面板 | 无音素判决；无基线时不出 Δ；韵律不显示结论 | N8 |

---

## 12. 分阶段与工作量

| 阶段 | 内容 | 人日（估） | 依赖 |
|---|---|---|---|
| **前置门禁** | B0（债表脚本）+ B1（单线程契约） | **1**（均已完成） | – |
| N1 | 新仓库骨架、账号/权限、CI、compose 骨架 | 2.5 | B1 ✅（B0 可并行） |
| N2 | 素材域（导入/上传/切句/审核/tier/带宽） | 3.5 | N1、B5a ✅、B5b（新项目） |
| N3 | DSP + 渲染产物 + 缓存 | 2.5 | N1、B5c（fixtures，可并行） |
| N4 | 队列 + 分析 + 持久化（并发=1） | 4 | N1/N3、B1 ✅ |
| N5 | 前端（双轨/播放/文本/进度） | 4.5 | N2/N3/N4 |
| N6 | 浏览器录音（48 k） | 2.5 | N5 |
| N7 | 生命周期/配额/运维/compose 成品 | 2 | N4/N6、B6（默认天数 C1） |
| N8 | 评分叠加（可选） | 3 | N5、Q5 |
| **合计** | N1–N7（不含 N8） | **≈22** | — |
| 并行 | B5c + B6 收尾（B3/B4/B5a ✅） | ≈1.5（见前置文档） | — |

> 估算前提：1 名熟悉本仓库的开发者；含测试与验收；不含需求反复与美术设计。Redis 若作为队列硬依赖 +3–5 人日（Q1）。

**明确不做（MVP）**：OAuth/邮箱找回、多节点、独立推理服务、K8s、WASM 端侧 DSP、录音裁剪、多轨叠加、A/B 循环、移动端适配、公开分享链接、支付/课程体系。

---

## 13. 待裁定（开工前必须回答）

> 与上一轮相比已消掉一半；下面每条都给了**默认值**。标 🔴 的必须回答，🟡 的可先按默认做但需在一阶段内确认。

| ID | 问题 | 建议默认 | 级别 |
|---|---|---|---|
| **Q1** | Redis 在 MVP 的角色：仅缓存/广播，还是**队列硬依赖**？ | 仅缓存/广播；队列在 SQLite | 🔴 |
| **Q2** | 账号模型：本地账号+邀请码 / 管理员建号 / 共享密码 / OAuth？ | 本地账号+邀请码+admin | 🔴 |
| **Q3** | 录音删除：显式删除 + 7 天恢复窗口 / 关闭页签即软删？ | 显式删除 + 恢复窗口；不做关闭即删 | 🔴 |
| **Q4** | 保留期：录音与结果多久？软删窗口多久？备份保留？ | 录音/结果 30 天（可配）、软删 7 天、备份 7 天 | 🔴 |
| **Q5** | 评分是否进 MVP（词级 diff/GOP/韵律）？ | MVP 只做“可视化 + 词级 diff 摘要”；GOP/韵律 N8 | 🔴 |
| **Q6** | 双轨对齐：手动偏移 / 自动 DTW / 只允许同起点？ | 手动偏移 + onset 差；DTW 后置 | 🔴 |
| **Q7** | 48 k 宽频视图是否 MVP？两轨带宽如何标注？ | 对比统一 0–8 k；录音可选 0–24 k 单轨 + 阴影 | 🟡 |
| **Q8** | 10 条无音频 prompt 是否进 MVP？ | 不进；单列“无真人音（L-C）” | 🟡 |
| **Q9** | 缺中文的 21 条：留空 `—` / 机器翻译+人工审核 / 人工补译？ | 留空；后期人工补译 | 🟡 |
| **Q10** | 素材可见性：共享目录 + 私有 / 全部私有？ | 共享只读目录（admin 发布）+ 私有上传 | 🔴 |
| **Q11** | 录音上限：时长/大小/每用户条数？ | 60 s / 20 MB / 500 条（可配） | 🟡 |
| **Q12** | 分析默认是否带 GOP？ | 默认关；“深度分析”显式开启（+1–2 s，+1.2 GB） | 🟡 |
| **Q13** | 是否需要匿名试用？ | 不需要（必须登录） | 🟡 |
| **Q14** | 前端框架：Vue3 还是 React？ | Vue3 + TS + Vite（参考截图同栈） | 🟡 |
| **Q15** | “深度分析”（whisper 复核 + GOP）的限流 | 同队列 + 每用户 1 条/分钟；普通任务不受影响 | 🟡 |

**最小裁定集（回答这 6 条即可开工前置/N1）**：**Q1、Q2、Q3、Q5、Q6、Q10**。
前置 B1–B6 本身不依赖产品细节（都是 core 服务化），可以在等待裁定时并行开工。

---

## 附录 A：可复现的画像命令

```bash
# 素材画像（本稿数据来源）
python - <<'PY'
import json, math
rows=[json.loads(l) for l in open(r'D:/voice_data/bank/index.jsonl', encoding='utf-8') if l.strip()]
print('n', len(rows), 'hours', round(sum(r['dur'] for r in rows)/3600, 2))
print('no audio', sum(1 for r in rows if not r['src']))
print('no zh', sum(1 for r in rows if not (r.get('zh') or '').strip()))
print('ref_slow', sum(1 for r in rows if r.get('ref_slow')))
print('cache GB', round(sum((int(math.ceil((r['dur'] or 0)*100))+1)*80*4 for r in rows)/1e9, 2))
PY

# 现有基线（需模型）
./target/release/voice-cli.exe doctor --load
powershell -File tools/check.ps1
```

## 附录 B：设计文档问题定位

| 行 | 内容 | 对应 |
|---|---|---|
| 40–42 | F7/F8/F9 持久化与删除 | C1/C5 |
| 206–260 | `material` / `material_asset` / `material_token` | C6/C14 |
| 283–302 | `analysis_task`（lease/epoch） | §6.4 |
| 326–350 | FFmpeg / 参数一致性 | C7/C8 |
| 351–380 | 三类文本 | C12 |
| 381–391 | base64 / Redis TTL | C1 |
| 415–480 | 录音、变速、渲染、缓存、beacon | C3/C5/C9 |
| 481–579 | 生命周期 | C5/Q3/Q4 |
| 580–603 | 吞吐数字 | C11 |
| 643–726 | 异步任务/租约 | §6.4/C15 |
| 727–776 | 技术栈/风险/扩展 | C13/C15 |

## 附录 C：与新仓库的接口约定

接口契约（`EngineOwner`，以及可选的 `pipeline`）已移到前置文档：
[`shadowing-prerequisites.md`](shadowing-prerequisites.md) §2.1–§2.2。

原否则不变：新项目只依赖这些门面；**不改 `assess` 的测量语义**，留证/持久化由新项目决定。
