# 影子跟读 App —— 前置技术债务与模块调整（B0–B6；本仓库已完成）

> 状态：**本仓库前置全部收口**：B0/B1/B3/B4 ✅；B5a 导出 ✅、B5c fixtures ✅；B6 保留策略+工具 ✅。**B5b（SQLite 导入器）属新项目**，不在本仓库范围。
> 结论：**并发=1 下，D65 不再是“服务化原语”大礼包**——core 只需“单线程独占引擎”的契约（已还）；
> 队列/超时/取消/进度/错误分类全部归新项目 N4；配置注入、GOP 句柄化、VAD 池**不再需要**（单进程单线程）。
>
> 本文件是 [`shadowing-app-plan.md`](shadowing-app-plan.md) 的前置条件。**不含**新项目功能。
> 已落地：`service`（EngineOwner）、`pipeline`、`audio::bandwidth`、`bank::{Tier,export_rows}`、`store` 清理、`tools/fixtures`；状态见 §7。

---

## 0. 判定口径

一个批次算「完成」必须同时满足：

1. **代码**：`cargo fmt` / `clippy -D warnings` 无新增告警；
2. **测试**：新增单测（**无模型也能跑**）+ 现有单测全绿（当前 `voice-core` 226 条 + golden/doctest）；
3. **行为不变**：MCP 工具名/参数/返回字段不破坏；CLI 现有命令关键字段不变；
4. **证据**：§7 记录 commit、命令、关键数字；
5. **文档**：ADR-0008 对应行更新。

**三类批次**（关键区分）：

| 类型 | 含义 | 是否阻塞 N1 |
|---|---|---|
| **门禁** | 不做就无法安全复用 core | 是 |
| **按阶段** | 只阻塞某个功能阶段（N2/N3/N7） | 否（可与 N1 并行） |
| **取消/转出** | 并发=1 后不需要，或归新项目 | 否 |

---

## 1. 债务 → 障碍 → 处置

> 编号以 `docs/adr/0008-technical-debt.md` 为准。D65 已按并发=1 拆分：D65a 已还、D65b 转 N4。

| 债务 | 障碍（现状） | 挡住 | 处置 | 类型 | 状态 |
|---|---|---|---|---|---|
| **D65a** 引擎并发契约缺失 | `Engines` 内有状态；`assess` 直接用 `Engines.vad`；只在 MCP 整段 `Mutex` 里用过 | N4 | **B1（已做）**：`voice-core::service::EngineOwner`（`&mut self` 独占 + `Send` 断言 + `Engines` 文档约束） | 门禁 | ☑ |
| **D65b** 任务超时/取消/进度/错误分类/队列 | 属于 job 层，不是 core 能力 | N4 | **转出**：新项目 N4（SQLite 队列 + 单 worker；取消=丢结果；进度=阶段边界；错误在 API 层映射） | 转出 | ➡️ N4 |
| **D16** `record`/`play` 无取消 | CLI 阻塞 | 不挡 Web | **拆分**：分析超时/取消→N4；`record`/`play` 的取消仍属 CLI（单独排期） | 转出/延后 | ➡️ |
| **D17** 加载失败不缓存 | 每次失败重付加载 | 不挡 | **转出**：`EngineOwner` 由适配器持有，重试/退避在适配器（N4） | 转出 | ➡️ |
| **D15** 全局 `Mutex<Engines>` | 串行 | 不挡（并发=1 就是串行） | **不还**：保持现状；新项目用 `EngineOwner` 独占，不经过 MCP 的锁 | 取消 | ⏹ |
| **D22** assess 编排重复 | MCP/CLI 各 ~80 行 | 不挡 | **B3（已做）**：`voice-core::pipeline`；MCP/CLI 共用 | 按阶段 | ☑ |
| **D21** CI 无音频 fixture | CI 只能跑无音频 | N3 的 DSP/带宽 | **B5c（已做）**：6 个合成 wav + `golden.json` + 集成测试 + `gen_fixtures --check` | 按阶段 | ☑ |
| **D67** 采样率/带宽未落数据 | 只有 `source_sr`；素材只 16 k | N2/N3 | **B4（已做）**：`audio::bandwidth` + `AudioInfo` 字段 + `decode_native` + CLI | 按阶段 | ☑ |
| **D57** 材料分级 | 素材侧无 tier | N2/N5 | **B4（已做）**：`material_tier()` + `allowed_use/not_for` | 按阶段 | ☑ |
| **D40** 教材导语噪声 | “Lesson X”进正文，影响 MCP diff | N2/N8 | **B4（已做）**：`is_instruction` 规则；B5 导入落标记 | 按阶段 | ☑ |
| **D66** 索引全量解析 | 每请求解析 2.9 MB | N2 | **B5b（新项目）**：导入 SQLite；本仓库不改 `read_index` | 按阶段 | ☐ |
| **D68** 素材数据缺口 | 21 条无 zh；0 IPA；10 条无音频 | N2/N5 | **B5a（已做）**：导出报告 + `has_audio/zh/tier/instruction`；IPA/词级时间戳仍缺（按需） | 按阶段 | 🟨 |
| **D25** 无保留策略 | `sessions/` 无轮转 | N7 | **B6 已做**：清理工具 + `docs/retention.md`（90 天/只删音频/跳过 ref）；manifest 轮转仍未做 | 按阶段 | ☑（策略/工具） |
| **D24** 输出无 schema | `detail: Option<Value>` | N1 客户端 | **转出**：API 层用 serde 模型；MCP 契约不动 | 转出 | ➡️ |
| **D27** profile 无 schema | `learner.json` 仅散文 | 不挡 MVP | **延后**（N8 接入档案时） | 延后 | 🅿️ |
| **D59** 登记页误删 | 31 条正文丢失 | – | **已完成**（2026-11-28） | 门禁 | ☑ |

---

## 2. 模块调整（只列真实需要动 core 的）

### 2.1 `voice-core::service`：单线程引擎所有权（B1，**已完成**）

并发=1 的结论：**不需要** `VoiceService`/信号量/`JobCtx`/`AnalyzeError`。只需要把“一个线程独占 `Engines`”写进类型：

```rust
pub struct EngineOwner { engines: Engines }
impl EngineOwner {
    pub fn load(cfg: Config) -> Result<Self>;
    pub fn engines(&self) -> &Engines;                 // 只读；禁止跨线程做推理
    pub fn with<T>(&mut self, f: impl FnOnce(&Engines) -> Result<T>) -> Result<T>;
}
```

- `&mut self` ⇒ 同一时刻只有一个调用方；`EngineOwner: Send` ⇒ 可 move 进专用 worker 线程；
- `Engines` 文档加警告：**不要** `Arc` 跨线程并发（类型上 `Sync` 能过，但推理未验证可重入、VAD 有状态）；
- 证据：`crates/voice-core/src/service.rs`、`engine/mod.rs` 文档；
- 测试：`service::tests::engine_owner_is_send`、`with_is_exclusive_but_reusable`（2 条，`cargo test -p voice-core` 已过）；
- **明确不做**（归 N4）：并发配额、超时、取消、进度、类型化错误、队列。

### 2.2 `voice-core::pipeline`（B3，**已完成**）

`AssessSpec` + `resolve()` + `assess()`：统一“显式文本优先 / bank_id 取文本 / native 基线优先 / TTS 兜底”。
**留证不进 pipeline**（由调用方写 `Store`）；解码仍由调用方做（MCP/CLI/新项目各自决定）。
测试：4 条无模型单测；9 条录音回归 9/9；CLI 实测 native 基线。

### 2.3 `engine/mod.rs`：只加文档约束（**已完成**）

`Engines` 结构体注释写明“同一时刻一个线程；长驻服务用 `EngineOwner`；不要 `Arc` 跨线程”。
不新增信号量、不改 GOP 静态、不改配置加载。

### 2.4 `engine/vad.rs`：不需要改

并发=1 时 VAD 天然不并发；`EngineOwner` 独占已经覆盖。**不引入池**。
（若未来并发>1，再按“每 worker 一个 Vad / 注入”处理，并重开一条债。）

### 2.5 `config.rs` / `gop/mod.rs`：不需要改

单进程单线程下，`VOICE_*` 环境变量 + 进程级 GOP 静态都成立；容器部署在进程启动前设 env 即可。
**取消原 B2**（配置注入/GOP 句柄化/预热）：等真要多实例或多 worker 时再立项。

### 2.6 `assess/mod.rs`：不需要改

并发=1 + 取消=“跑完丢结果” ⇒ 不需要 `assess_with_ctx`。
若 N4 后来要求“ASR 阶段/音素阶段”细粒度进度，再单独评估（会动 MCP/CLI 调用点）。

### 2.7 `audio/`：采样率与带宽（B4，**已完成**）

`audio::bandwidth(samples, sr) -> Bandwidth` + `audio::decode_native(path)`（按源采样率解码）：

- ~40 ms 帧、Hann 窗、自实现 radix-2 FFT；
- 噪声底 = bin 功率 dB 的 p10；阈值 = `max(p10+6 dB, −70 dB)`（绝对下限防 FFT 数值毛刺）；
- `f_eff`：从 Nyquist 向下找连续 2 个（3-bin 平滑）超阈值 bin；
- `band_ratio_db = 10log10(E[8k,12k]/E[0,4k])`（sr<32k 退化为 `E[6k,Nyq]/E[0,4k]`）；
- 输出 `effective_bw_hz / band_ratio_db / likely_source_sr / likely_upsampled / confidence / frames`；
- `AudioInfo` 新增三个 `Option` 字段（默认 `None`，`serde(skip_serializing_if)` → 不改现有 JSON）；
- 纯函数、无模型、CI 可跑（5 个合成用例）；
- 真实文件实测与边界见 [`docs/audit/bandwidth-2026-11-29.md`](audit/bandwidth-2026-11-29.md)。

### 2.8 `bank/`：分级 + 导语 + 导出（B4 已完成；导出 B5）

- `material_tier(ref_audio, text_source) -> Tier`（L-A/L-B/L-C 矩阵）；
- `is_instruction(text) -> bool`（`Lesson \d+` 开头等）；
- `export_rows(home) -> Vec<ExportRow>`：给新项目一次性导入（含 `has_audio / tier / instruction / ipa_estimated`）——**B5a 已做；B5b 导入器属新项目**；
- **不改** `read_index` 语义（D66 由导入绕过）。

### 2.9 `store.rs`：清理扫描（B6，**已完成；90 天**）

- `Store::open(root)` 已支持自定义根，多租户不需要改结构；
- 新增 `scan_audio_older_than(root, days)` + `remove_candidates(items, dry_run)`；只扫 `sessions/*/*/takes/` 音频，**跳过 `*.ref*.wav`**；
- CLI `voice-cli clean --sessions --older-than <days> [--yes]`：`--older-than` 必填、默认 dry-run。

### 2.10 `tools/` 与 CI（B0/B5c）

| 工具 | 作用 | 批次 |
|---|---|---|
| `tools/check_debt_register.py` | 断言 D01–D69 在登记章节各出现一次（§11 映射/状态表不计） | B0 |
| `tools/fixtures/` | 6 个合成 wav + `golden.json`（带宽/解码/16k 派生） | B5c |
| `tools/gen_fixtures.py` | 生成/校验上述 wav（`--check` 进 CI） | B5c |
| `check.ps1` | 调 `check_debt_register` + `gen_fixtures --check`；`-Models` 跑本地含模型回归 | B0/B5c |

### 2.11 资源预算（并发=1，**估算，待实测**）

> 来自模型体积 + STATE 的 RTF 实测；本轮**没有**采样 RSS。N4 开工前补一条 `tools/bench_web.ps1` 测峰值 RSS 与端到端延迟。

| 项 | 值 | 说明 |
|---|---|---|
| SenseVoice int8 | 239 MB 文件 / ~0.25–0.30 GB RSS | 启动加载 |
| Kokoro + voices | 354 MB / ~0.38–0.42 GB | 启动加载 |
| Silero VAD | 2 MB / ~10 MB | 启动加载 |
| ONNX Runtime + 代码 | ~0.1 GB | — |
| **基础常驻** | **~0.75–0.85 GB** | 无参考文本 |
| **Whisper turbo（第二引擎）** | 1 035 MB / **~1.05–1.1 GB** | **首次 `assess` 带 reference 且非中文自动加载（D49）** |
| **GOP 音素 CTC** | 1 260 MB / ~1.3 GB | 首次 `with_gop=true` |
| **全部常驻** | **~3.1–3.3 GB** | 深度分析 |
| 单请求瞬时 | 10–60 MB | 60 s 音频 + fbank + 对齐矩阵 |
| CPU / 5 s take | SenseVoice ~65 ms；whisper 未标定（粗估 0.3–1.0 s）；GOP 0.2–0.25 s；VAD/flow/diff 30–80 ms | 默认跟读 ~0.4–1.1 s CPU；+GOP ~0.6–1.4 s |
| 线程 | 每次 ASR/GOP `num_threads=4` | 单 worker 下不抢核 |
| 磁盘 / 次 | 48 k 30 s ≈ 2.9 MB + 16 k ≈ 0.96 MB + 频谱 ~0.16 MB/5 s | 配额与保留期相关 |

**结论**：并发=1 的瓶颈是 **CPU 与 whisper 的隐性加载（1.1 GB）**，不是 worker 数。
默认分析建议只跑 SenseVoice；`深度分析`（whisper 复核 + GOP）显式开启，串行走同一 worker。

---

## 3. 批次：门禁 vs 按阶段

### 3.1 全局门禁（N1 前）

| 批次 | 内容 | 预估 | 状态 |
|---|---|---|---|
| **B0** | `check_debt_register.py` + `check.ps1` 接入 | 0.5d | ☑ 完成（69/69） |
| **B1** | `EngineOwner` 单线程契约 + 文档 + 2 单测 | 0.5d | ☑ 完成（`check.ps1` 全绿） |
| **合计** | – | **1d** | ☑ 全部完成 |

> B0 + B1 均已完成 ⇒ **门禁完成**；B3–B6 也已完成（B5b 属新项目）。

### 3.2 按阶段前置（不阻塞 N1，可与 N1 并行）

| 批次 | 内容 | 预估 | 阻塞 | 状态 |
|---|---|---|---|---|
| **B3** | `pipeline` 抽离 + MCP/CLI 迁移 | 2d | N4/N8 | ☑（见 §4） |
| **B4** | `audio::bandwidth` + `material_tier` + `instruction` | 2d | N2/N3 | ☑（见 §4） |
| **B5** | **a** `export_rows` + 报告 ✅；**b** SQLite 导入器（新项目）；**c** fixtures/golden ✅ | 2d | N2/N3 | ✅（a/c 已做；b 属新项目） |
| **B6** | 保留策略 + `voice-cli clean`（dry-run 默认） | 1d | N7 | ☑（90 天已确认；manifest 轮转另记） |
| ~~B2~~ | ~~Config 注入/GOP 句柄化/VAD 池~~ | 0 | **取消**（并发=1 不需要；移 N4 适配器） | ⏹ |

> **按阶段批次已全部完成**；B5b 随新项目。

---

## 4. 每批次的测试与验收

### B0 债表完整性（0.5d）

- 交付：`tools/check_debt_register.py`；`check.ps1` 调用；ADR-0008 状态同步。
- 测试：临时构造缺条/重号文件 → 非零；真实文件 → 0。
- 验收：输出 `69/69`；CI 绿。
- 退出：**任何提交都不能在“表缺行”的状态下进 main**。

### B1 单线程契约（0.5d，已完成）

- 交付：`crates/voice-core/src/service.rs`（`EngineOwner`）、`lib.rs` 导出、`Engines` 文档警告。
- 测试：`cargo test -p voice-core service::` → 2 passed；`cargo clippy --all-targets --release -- -D warnings` → 0 警告。
- 验收：`EngineOwner: Send` 编译断言通过；`&mut self` 独占；无行为变更（MCP/CLI 未改）。
- 门禁：`check.ps1` 全绿（226 单测 + golden + `skills_metadata` 新契约 + `service.rs` doctest）。

### B3 pipeline（2d，**已完成**）

- 代码：`voice-core::pipeline`（`AssessSpec`/`resolve`/`assess`）；MCP 与 CLI 的“取参考→选基线→assess”共用一处。
- 测试：4 条无模型单测（native 基线 / 显式文本优先 / TTS 兜底 / 未知 id 报错）。
- 验收：**9 条录音回归 9/9**；CLI 实测 `--bank-id` + `--with-gop` → `gop_baseline_source=native`；MCP 编译/工具 schema 不变。
- 退出：两处重复的 bank/基线逻辑已删除。

### B4 带宽/分级/导语（2d，**已完成**）

- 代码：`audio/bandwidth.rs`（FFT/带宽/置信度）、`decode_native`、`AudioInfo` 三个可选字段、`bank::{Tier,material_tier,is_instruction}`、`voice-cli bandwidth`。
- 测试：5 个带宽用例 + tier 矩阵 + 导语 6 例 + AudioInfo 序列化；`voice-core` 全绿（数量见 §7）。
- 真实文件：6 个（16k 素材 / 16k AAC / 24k mp3 / 48k 麦 / 48k 录音机 / 纯音）判对，纯音低置信；见 [`audit/bandwidth-2026-11-29.md`](audit/bandwidth-2026-11-29.md)。
- 验收：**只新增字段**（默认 `None` 时 JSON 不变）；无模型 CI 可跑。
- 遗留：44.1k 与 32kbps mp3 无真实样本（仅逻辑覆盖）；B5 负责把带宽/tier/导语写进素材元信息。

### B5 导入器 + fixtures（2d，**a/c 已完成；b 属新项目**）

- **B5a（☑）**：`bank::export_rows` / `export_summary` + `voice-cli bank export --out ... --summary ...`；
  实测 5 028 行：L-A 5004 / L-B 14 / L-C 10、缺 zh 21、无音频 10、导语 106、7.18 h。
  不生成 IPA（按需现算）；JSONL 一行一条，字段含 `tier/instruction/has_audio/src_rel`。
- **B5b（☐，新项目）**：SQLite schema + 导入器（幂等、抽样校验）；本仓库不做。
- **B5c（☑）**：`tools/gen_fixtures.py` 生成 6 个合成 wav（1 kHz 纯音 / 静音 / 白噪 / 原生 48 k /
  带限 48 k / 44.1 k 立体声）+ `tools/fixtures/golden.json`；`crates/voice-core/tests/audio_fixtures.rs`
  锁“源采样率/声道/时长/band_limited/有效带宽/likely_sr/上采样/置信度 + 16 k 派生时长”；
  `check.ps1` 增 `gen_fixtures.py --check`（防二进制漂移）。无模型、CI 可跑。

### B6 保留策略 + 清理（1d，**已完成**）

- 代码：`store::{scan_audio_older_than, remove_candidates}` + `voice-cli clean --sessions --older-than N [--yes]`；
  策略草案 [`docs/retention.md`](retention.md)。
- 安全：默认 dry-run；`--older-than` 必填；只删 `sessions/*/*/takes/` 音频；**永久跳过 `*.ref*.wav`**；
  metrics/asr/md/manifest 不动；文件不存在幂等。
- 测试：临时目录 + 回拨 mtime → 只命中旧录音、dry-run 不删、`--yes` 只删音频、参考音保留、二次删除 0。
- 实测 dry-run（本机 7 天）：175 个音频 / 79.8 MB（已排除 25 个 `*.ref*` 参考音）。
- 已定（C1–C3，2026-11-29）：默认 **90 天**；`.raw*` 与 `.16k` **都删**；不提供“只删证据/全删音频”开关；`--older-than` 仍必填、默认 dry-run。

---

## 5. 回归与回滚

### 5.1 每批必跑

```bash
powershell -File tools/check.ps1
VOICE_CASES_DIR=/d/voice_data/cases_audio ./target/release/voice-cli.exe cases   # 9 条，需模型
./target/release/voice-cli.exe assess <take> --bank-id nce2/02/003 --with-gop     # 冒烟
./target/release/voice-cli.exe bandwidth <audio>                                  # 带宽/档位（B4）
```

回滚：每批一个独立 commit；B1 是新增模块 + 文档，回滚不影响任何现有路径。
数据兼容：`metrics.json` 只增字段；`learner.json` 不在本清单内改动。

### 5.2 版本契约问题（已解决，D69）

2026-11-28 曾出现：`skills_metadata` 断言 `SKILL.metadata.version == CARGO_PKG_VERSION`，而 `87dfe6c` 把 SKILL 升到 0.2.0、workspace 仍是 0.1.0 → `cargo test` 红。

- 解决：`47ad2ce` 把契约改为 **“内容版本（semver）+ 服务兼容区间”**，测试名
  `every_skill_declares_a_valid_content_version_and_service_range`；不再要求两个版本号相等。
- 现状：`Cargo.toml` 0.1.0、SKILL 0.2.0 保持不变，`check.ps1` **全绿**。
- 本文不再有“已知既有失败”；B1 的验收可写“全绿”。

---

## 6. 交付给新项目的交接物

1. `voice-core` 固定 commit **`9c37a75`**（B0/B1/B3/B4/B5a/B5c/B6 完成；B5b 属新项目）；
2. **`EngineOwner` 契约**（§2.1）：worker 线程独占；不要 `Arc<Engines>`；
3. 资源预算（§2.11）：默认 ~0.8 GB / 5 s take ~0.4–1.1 s CPU；深度（whisper+GOP）~3.2 GB；
   （带宽/分级实测见 `docs/audit/bandwidth-2026-11-29.md`）
4. `tools/fixtures/` + `golden.json`（B5c）+ 导入报告（B5a）；
5. 保留策略（B6）。

---

## 7. 状态看板

| 批次 | 状态 | commit | 完成日期 | 证据（命令/文件） |
|---|---|---|---|---|
| B0 债表完整性 | ☑ 完成（69/69） | `ee836f7` | 2026-11-28 | `python tools/check_debt_register.py` → OK；`--selftest` 5/5；已接入 `check.ps1` |
| B1 单线程契约 | ☑ 完成（门禁全绿，D69 已还） | `71438bd` | 2026-11-28 | `crates/voice-core/src/service.rs`；`check.ps1` 全绿（226 单测 + audio_fixtures + doctest） |
| ~~B2~~ | ⏹ 取消（并发=1 不需要） | – | 2026-11-28 | 本文 §2.5 |
| B3 pipeline | ☑ 完成（9/9 回归） | `8caebde` | 2026-11-29 | `voice-core/src/pipeline.rs`；`voice-cli cases` 9/9 |
| B4 带宽/分级/导语 | ☑ 完成（226 单测；真实文件审计） | `ff21519` | 2026-11-29 | `audio/bandwidth.rs`；`cargo test -p voice-core`；`docs/audit/bandwidth-2026-11-29.md` |
| B5 导入器 + fixtures | ✅ a/c 完成；b 属新项目 | `8caebde` + `ca7bc13` | 2026-11-29 | `voice-cli bank export`；`cargo test -p voice-core --test audio_fixtures`；`gen_fixtures --check` |
| B6 保留策略 + 清理 | ☑ 完成（90 天/只删音频/跳过 ref） | `8caebde` | 2026-11-29 | `voice-cli clean` dry-run；`docs/retention.md`（已确认） |

**门禁状态**：B0 ☑ + B1 ☑ ⇒ **门禁完成，N1 可以开始**。

---

## 8. 与 plan 的边界

| 内容 | 放哪 |
|---|---|
| 债务编号、处置、模块级改动、契约、批次、回归 | **本文件** |
| 产品形态、数据模型、队列语义、HTTP API、前端、验收 M1–M16、风险 R1–R21、待裁定 Q1–Q15 | `shadowing-app-plan.md` |
| 每条债的证据/触发条件/历史 | `docs/adr/0008-technical-debt.md` |

> ID 约定：债务 `Dxx`，批次 `Bx`，新项目阶段 `Nx`，验收 `Mx`，风险 `Rx`，待裁定 `Qx`。
