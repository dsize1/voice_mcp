# ADR-0008: 技术欠债登记（Debt Register）

<!-- debt-register: D01-D69 -->

- 状态：Accepted（活文档，每还一条就更新；最后更新 **2026-11-29（三）**：**B5c fixtures 收口，本仓库前置全部完成**；此前 B3/B5a/B6、B4、D65a 与登记页还原已收口。已还：D01–D03/D05/D07/D08/D12/D13/D18/D19/D20/**D21**/D22/D23/D28/D32/D37/D39/D45/D46/D47/D48/D49/D51/D54/D56/**D59（登记页误删事故）**/**D60（Sidecar 生命周期）**/**D62（LTS）**/**D65a（单线程引擎所有权契约）**/**D69（门禁版本契约）**；部分偿还：D04/D25（B6 工具+策略；manifest 未轮转）/D40（B4 规则）/D52/D53/D57（B4 core 规则）/D67（B4 检测+字段）/D68（B5a 导出）；暂不偿还：D58（验证链路）/D63（多音字音素门禁）；已转出（新项目）：D16（分析超时/取消）/D17（加载失败重试）/D24（API schema）/D66（SQLite 导入）；未还：D06/D09/D10/D11/D14/D26/D27/D29–D31/D33/D34/D35/D36/D38/D41/D42/D43/D44/D50/D55/**D61（混说音质）**/**D64（sidecar 与 100% Rust）**（D15 因并发=1 取消；D69 已随 `47ad2ce` 收口）
- 日期：2026-11-19（2026-11-28 修复登记页并重排编号）
- 相关：ADR-0001（运行时路线）、ADR-0006（评测边界）、ADR-0007（韵律与 GOP）、ADR-0011（TTS 前端）

> **编号变更（2026-11-28，必读）**：`caf6580` 误删了本文件 131 行，随后 `abb2c60` 又用**同号** D55/D56 登记了新的债（中文无音素打分 / 录音回归），造成 D55–D59 一号两义。
> 本次修复把**旧 D55–D59**（TTS/LTS/多音字）重排为 **D60–D64**，新含义保持不变；D59 用于记录“登记页被误删”这一事故本身。
> `docs/adr/0011-tts-open-vocab-frontend.md` 与 `docs/audit/tts-2026-11-27-frontend.md` 里的旧编号已于 2026-11-29 修正（C4），对照表见 §11。

## 背景

这套系统在 3 天内从 0 建到可跑通训练闭环，过程中有大量**"先能跑、后补正确性"**的取舍。
如果不把欠债显式登记，会有两个后果：

1. 后来者（包括三个月后的我）不知道哪些地方是"验证过的"、哪些是"看起来对但没测过"；
2. LLM 在 Skill 里会按"能力完备"的假设说话，而实际能力有洞。

**登记规则**：每条债必须写清 **证据**（怎么发现的）+ **触发偿付条件**（什么时候必须还）。
没有触发条件的不许登记——那是牢骚，不是债。

## 严重度定义

| 级别 | 含义 |
|---|---|
| **S1** | 会产出**错误结论**或让某条主路径（中文/录音/纠音）不可用 |
| **S2** | 影响可用性、可维护性、可分发性，但不会直接误导用户 |
| **S3** | 整洁度/一致性，随时可修 |

---

## 一、正确性（S1 为主）

| ID | 欠债 | 证据 | 级别 | 触发偿付条件 | 预估 |
|---|---|---|---|---|---|
| D01 | `assess` 在 manifest 写的 `feedback_ref` 曾指向**不存在的 .md**（只算路径不建文件） | 提交前自查发现；已修（现在会写入带模板的空反馈文件） | ~~S1~~ ✅已还 | – | – |
| D02 | VAD 静默失败时（`speech_duration≈0` 但转写出词）仍照常输出语流指标，`speech_rate`/`articulation_rate` 会变成荒谬值 | 实测曾出现 `articulation_rate=1891 wpm`（VAD 状态 bug 的次生现象）。现已在 `assess` 里检测 `words≥2 且 speech_duration<0.2` → `degraded=true` + limitations 追加警告 | ~~S1~~ ✅已还 | – | – |
| D03 | 词时间戳 → 规范化词序列曾用**按比例映射**，缩写展开/数字转词后静默错位 | **已修**：`normalize::Unit` 带来源 token 序号；token 数与 ASR 词数一致时按序号精确取时间，同一 token 展开的多个词在其时间窗内均分，否则才退回比例估算并标 `estimated`。新增 `timestamp_alignment`(exact/estimated/missing) 与 `reference_surface`（`I'm` 不再拆成 2 条问题）。6 个新单测 + 真机回归（`third→straight` 仍是 exact @4.50–5.04） | ~~S1~~ ✅已还 | – | – |
| D04 | whisper 路径：token→词合并、标点、`enable_token_timestamps=false` 的降级路径缺乏回归；`mixed` 首次调用惰性加载 1.6 s | **部分偿还（2026-11-25）**：抽出纯函数 `route_engine()` + `routes_lang_to_engine` 单测（zh/mixed/en/auto/强制/未知引擎回落）；新增 3 个 fixture 单测（whisper `Ġ` 前缀+标点、被下一个词截断的子词、无 token → 空词表 + degraded）。**仍缺**：真机 whisper 音频端到端回归（需要模型，CI 里跑不了） | S1（对中英混说用户）→ 降为 S2 | 出现真实中英混说场景时需要端到端证据 | 0.3d：`cases` 里加一条 `--engine whisper` 用例 |
| D05 | 中文 TTS 从未实测（`lang` 字段在 sherpa-onnx ≥2.0 已被忽略，只认 lexicon） | **已实测**：`zf_xiaobei`(sid 46) 合成 3.73 s / RTF 0.26；回读校验 `我觉得这个句子读得不错，再练一次。` → ASR 得 `…你再连一次。`（14/15 字一致）。`zm_yunjian`(sid 50) 同样正常。中文合成可用 | ~~S1~~ ✅已还 | – | – |
| D06 | Kokoro 的 音色名↔sid 表按 hexgrad 官方 voices 目录**字典序推断**，仅 `af_heart→sid=3` 一处自洽，未人耳校准 | 无 | S2 | 用户抱怨音色不对，或要用特定音色做人设 | 1h：跑 `voice-cli tts-probe` 逐个试听 |
| D07 | `record` 全链路实测 | **已还**：真机 48 kHz 单声道 F32 采集 → 重采样 16 kHz → 自适应阈值自动停止（5.74 s 停、语音段 1.92 s）→ VAD 精修 → ASR（41 ms，accuracy 1.0）→ 原始 `.raw48000.wav` 留证，全链路跑通 | ~~S1~~ ✅已还 | – | – |
| D08 | 自动停止阈值原为固定 −45 dBFS，对不同麦克风增益失效 | **已还**：改为**开场 0.4 s 自适应校准**（噪声 p95 + 8 dB，夹到 [−60, −20]）。实测本机蓝牙端点噪声 p99 = −46.0 dBFS，固定阈值只高 1 dB，必然失灵 | ~~S2~~ ✅已还 | – | – |

## 二、评测精度（能力债，非 bug）

| ID | 欠债 | 证据 | 级别 | 触发偿付条件 | 预估 |
|---|---|---|---|---|---|
| D09 | 词级时间戳是 CTC token 级（±0.5 s）→ 词界停顿、连读判断可信度低 | – | S2 | ADR-0007 的 D12 上线时自然解决；或先换带 cross-attention 的 whisper 导出 | 见 ADR-0007 |
| D10 | 音形编码不区分**元音长短**（bit/beat、bad/bed 同 key） | – | S2 | 同上（需音素级） | 见 ADR-0007 |
| D11 | 停顿 250 ms / 词界 200 ms / 语速区间 80–190 wpm 全是**经验值**，未用真实数据校准 | – | S2 | ≥10 次真实训练后（ADR-0007 的同一触发条件） | 0.5d：用 manifest 分布反推分位数 |
| D12 | 无 F0/重音/升降调（韵律完全空缺），`tone_flat` 这类问题只能靠人耳定性 | **已还**：2026-11-23 韵律上线（YIN + 半音域 + 句末升降/平调/音域/重音候选/DTW），见 ADR-0007；12 条人工标注验收仍未做 | ~~S2~~ ✅已还 | – | – |
| D13 | 中文只做**字级** diff，无拼音层 | **已还（2026-11-28）**：`assess::pinyin` —— 汉字 → 拼音（`crates/voice-core/data/pinyin-zh.txt`，26 703 字 / 7 310 多音字，pypinyin 0.55 派生、内置二进制、runtime 无模型依赖）；按**声母/韵母/声调**三层诊断，多音字取"最接近的一读"；`hint=likely_homophone`（同音不同字不算错，`accuracy_pinyin` 单独给口径）；已知混淆对（平翘舌/前后鼻音/n-l/尖团音）进 `confusions[]`；中文 `with_gop` 明确跳过并写 limitation；附带修掉中文数字未归一（`26`→`二十六`）。实测 10 句 TTS→ASR：字级 0.922 / 拼音层 0.933、**误报 0**（`docs/audit/pinyin-2026-11-28.md`）。残留：中文**声学**级音素打分（中文 GOP）仍未做；声调结论只能到 `unclear/medium`。见 `docs/pinyin.md` | ~~S2~~ ✅已还 | – | – |
| D14 | `accuracy = 1-(S+D+I)/N_ref` 对长句不公平（分母大），且不区分错误类型权重 | – | S3 | 用户开始练长句/Part 2 时 | 0.5d：改用 WER + 关键错误加权 |
| D41 | 英美拼写/发音变体表 `US_UK_VARIANTS` 需人工维护，只覆盖 50 对高频词；遇到表外变体仍会误报 | 训练中 `theatre/theater` 类误报 | S3 | 出现新的表外变体误报 | 0.5d/次：按真实误报补表，并加回归用例 |
| D42 | **蓝牙耳机麦克风增益自动漂移**：同一小时内 peak 在 −11.8 ~ −33.5 dBFS 之间漂 | 2026-11-24 真机训练记录 | S2 | 用绝对电平做任何判据（重音/是否读出声）；换设备/换耳机 | 已加绝对电平闸门与 `rec` 即时提示；**无法根治**（设备侧行为）。缓解：录音前先 `mic` 看底噪；新项目用相对电平 + `degraded` 而不是绝对阈值 |
| D43 | **音素级精确率被基率锁死**：FP=10% 时精确率上限 0.45，继续训更大模型收益≈0 | so762 标定（`docs/phoneme-gop.md`、`docs/mdd.md`） | S2 | 任何“音素读错”的对外结论 | 方向改为“可疑词定向重录”降基率 + 词级口径对外；新项目 UI 不显示音素级判决（`GOP_LIMITATION` 已有文案） |
| D44 | **`bank` 的 tag 是关键词启发式，召回偏低**：`theta_to_s` 只命中 237/4 997 | 2026-11-22 素材库统计 | S3 | 按 tag 组卷/定向训练的比例上升 | 已用 so762 统计做 tag 权重；覆盖仍靠人工维护变体表（与 D41 同源） |
| D46 | G2P 同形异音（`live`/`read`/`use`/`record`/`tomorrow`…）只取第一变体 → 读对也可能被判错 | 长期存在；2026-11-28 收口 | S2 | 所有跟读/朗读评分 | **已还（2026-11-28）**：`Gop::word_variants()` + `score_span()`——对多发音词用它自己的帧区间把每个变体各对齐一次、取平均 GOP 最高者，换变体时写 `gop.words[].variant`（证据）。实测 `tomorrow` 自动选中 `T UW M AA R OW`。单测 `score_span_prefers_the_variant_that_was_actually_spoken`（合成 log-prob，无模型） |
| D47 | 短语音（<2 s）SNR 估计误杀单词 drill | **已还（2026-11-25）**：`snr_verdict(snr, speech_duration, peak)` 纯函数 + 4 个单测。VAD 语音跨度 <3 s 且 peak ≥−25 dBFS → `SnrVerdict::LowButShort`：**不置 degraded、照跑 GOP**，只在 `limitations` 写明“SNR 会被低估”。历史失败样本（1.8 s word drill、SNR 12.6）已被覆盖 | ~~S2~~ ✅已还 | – | – |
| D48 | **readiness/free-speech gate 只读 JSON 标志，未自动从 history 计算** | `stage`/`missing` 手写会与真实历史漂移，`bank plan` 的提示话术跟着失真 **已还（2026-11-28）**：`voice-core::readiness` —— 从 `history` 算「连续 N 条 acc / 语速带 / 停顿密度」三态判据（`met`/`not_met`/**`unknown`**，缺数据不当通过），`word` 单词 drill 与 `free` 无稿不参与连续统计；CLI `voice-cli learner readiness [--write] [--confirm-free-speech]`：写回只动 `readiness`（保留人工写的 evidence，写前留 `.prev`），开自由说需 L4 达标 + 显式确认。核心音素回归仍标 `unknown` 交 Skill 判读（避免把 ASR 误听当发音错）。9 个单测；真机 `learner.json` 已复算（L2+，missing 由 4 条手写改为 2 条明确未达标 + 3 条 unknown） | ~~S2~~ ✅已还 | – | – |
| D49 | 声学闸门通过 ≠ 文本可用 | **已还（2026-11-25）**：`assess.text_agreement`（词级 LCS 一致率 `2·\|LCS\|/(\|a\|+\|b\|)`）。给了 `reference` 且非中文时用另一个引擎复核，`<0.7` → `degraded=true` + limitation（只出 flow/prosody）；第二引擎不可用只记 limitation。3 个单测 + 9 条录音回归零误杀（clean case agreement=1.0） | ~~S2~~ ✅已还 | – | – |
| D50 | 韵律的 12 条人工标注验收未做（升降/平/重音一致率 ≥80%）；短句窗口与 `unreliable` 已加，但无真值标定 | ADR-0007 验收项；目前只有 10 单测 + 少量真机 | S2 | **已触发（2026-11-29：MVP 含韵律展示，Q5=B）** | 0.5d + 标注 2h；未完成前 UI 只显示数值 + “未验收”，不显示“升降/重音”结论 |
| D51 | TTS 参考音未验证就当基准 | **已还（2026-11-24/25）**：OOV 预检 + 项目 overlay + `tts-verify`（双 ASR/音素/WPM/3 次）+ `gop_baseline_valid`；**`bank refs` 把同一套验证接进批量材料生成**（失败自动换目标语速 → 换音色，只有 verified 落盘）；10/10 IELTS prompt verified 3/3（含音素）。另修：WPM 改按语音跨度、语速校正保留最优候选、`onset_gap_ms` 起始伪影检测。见 `docs/audit/tts-2026-11-24.md` §12 | ~~S1~~ ✅已还 | – | – |
| D52 | **TTS 产出被当成“标准/基线”**：① `assess(baseline_tts=true)` 的 GOP 基线一律是合成音，且只做**内容**回读自检（词对就算过），音素读坏的基线会被当标准；② 韵律 DTW 的参考音大量是 `synthesize` 产出的 `.ref_norm/.ref_slow`，等于拿合成音的语调当人标准；③ `bank` 里的 `ref_audio=tts` 只在 plan 文本里提一句，代码不区分；④ 素材库 4 997 条 NCE 明明带**真人原声切片**，却没人用它当基线 | 2026-11-25 复盘 TTS 审计：TTS 自己会读错（country/thank/tokyo 回读不一致）、与 G2P 共用同一套音素变体（同形异音无法自救，D46）、合成语调不是人标准 | S1 | 任何“比标准示范低 X 分”的结论（已发生） | **部分偿还（2026-11-28 补）**：①`Assessment.delta_comparable` 字段——只有「基线存在 + 来源 `native` + 自检通过」才 `true`，落盘进 `metrics.json`、也进 MCP/CLI 输出；②`tools/audit_baseline.py`（只读）清点历史：280 条 metrics 里 `native` 5 / `tts` 6 / `absent` 35 / 无基线 234 → **Δ 可跨期比较的只有 5 条**，报告见 `docs/audit/d52-baseline-audit.md`；③用 `assess --bank-id`（NCE 真人切片）实跑验证：`source=native / valid=true / delta_comparable=true`。**残留**：IELTS prompt 10 条仍无真人参考音（`ref_audio=tts`）→ 其 Δ 一律不可比，需补录真人示范；历史 TTS 基线记录按需重跑（不改旧文件）。原记录（2026-11-25）：`assess(bank_id=…)` 真人原声优先（`gop_baseline_source=native`），韵律 `reference.source` 标注 native/tts/unknown，基线**加音素自检**（最差词级 GOP < −1.5 → invalid），CLI `--bank-id` + MCP `bank_id` + SKILL 口径。**新偏差**：NCE 原生切片 16 kHz vs 用户录音 48 kHz 的带宽不一致，摩擦音 GOP 会偏（要严格比需两侧同带宽） |
| D53 | **SenseVoice 的 `lang` 参数不生效**：`language` 是加载期配置，per-call `lang` 不传给识别器 → 英文素材偶尔被解成中文/日文（佩奇 S01E01 实测「マディ puddles。」「はいマ。」「おここ。」） | 2026-11-26 `bank ingest-audio` 实测 | S2 | 所有英文/中文评测与素材入库 | **已还（2026-11-28）**：`AsrEngine::load_locked()` + `Asr::sense_for()` —— en / zh 各懒加载一份**语言锁定**的 SenseVoice 实例（首次用到才建，每份额外 ~230 MB），其余语言仍走 auto 实例；`VOICE_SENSE_LANG_LOCK=0` 可关闭。实测同一段佩奇 90 s：CJK 字符 **30 → 0**，关掉锁定又回到 30；中文 `lang=zh` 结果不变。`wrong_lang()` 守卫保留作双保险 |
| D54 | **`synthesize_at_wpm` 语速标定落错**：同目标 140 wpm，实测 96–190 wpm | 2026-11-27 前端改造后逐句实测 | S2 | “140 wpm / 130–160 在带内”的承诺；雅思语速结论 | **已还（2026-11-27）**：①`rank()` 第一键由 0/1 的 `off_band` 改为**离带宽的连续距离**（旧键让 190 wpm 与 128 wpm 并列，第二键“无起始伪影”把 190 wpm 抬成最优）；②重试条件由“仅当有伪影”改为“**只要还没进带宽**就继续换速度”，上限 9 个候选点。复测 wl04 136.4 / wl06 142.0 / wl08 136.1 / wl01 140.2 / wl02 138.1 / wl10 139.5 —— **全部落在 130–160**，且仅 wl10 有 20 ms 起始伪影。另修口径：混说句 wpm 中文按字计（`spoken_units()`） |
| D55 | **中文没有声学级发音打分**：现有音素 CTC 模型是英/多语 espeak 音素，中文未标定 → 中文只能用**文本层**拼音诊断（D13），声调/音素的实际声学实现无法判断 | D13 上线时明确划出边界；`with_gop` + 中文参考会跳过并写 limitation | S2 | 中文纠音要求"具体哪个音不对"（不只是"哪一层不对"）时 | 3–5d：中文音素 CTC（espeak-ng zh 音素集）微调 + 少量标注；兜底方案是中文音节级 GOP（拼音串当参考序列） |
| D56 | **录音回归用例 2/9 失败**（`r01_third_16k` / `r06_nce2_l2_native`） | ASR 输出随模型/语言锁定/数字归一演进漂移：`third` 从 `straight` 变 `three`、导语 `Lesson2` 从一个粘连 token 变成 `lesson` + `two` **已还（2026-11-28）**：`cases::OneOrMany` —— `said` / `hint` / `severity` 可写**等价集合**（命中任一即过，单字符串写法向后兼容），r01 改 `said:[straight,three]`、r06 导语改 `[lesson2,lesson]`；`voice-cli cases` **9/9 全绿**（复测 3 次稳定）+ 2 个单测。判据：集合里每项必须能用"同一现象"解释，不许为了绿而乱放宽 | ~~S2~~ ✅已还 | – | – |
| D60 | **`SidecarBackend` 子进程生命周期**：无健康检查/无单次超时，崩溃不自愈、某行卡住会阻塞管道 | 2026-11-27 评审 | S2 | 长驻 MCP server 的全部 TTS 请求 | **已还（2026-11-27）**：`check_program()` 启动即验路径（含 PATH+PATHEXT）；单次调用**超时**（默认 5 s，`VOICE_G2P_TIMEOUT_MS`）超时即 `kill` 并报错；stdin/stdout/stderr 各独立线程，子进程不读 stdin 也不会挂住调用方；失败**一次重启重试**；连续失败 3 次**熔断**（快速失败，不再每次白等超时）；任何失败都**不退回闭集词表**。6 条单测覆盖（用 python 当假 sidecar：成功/行数不符/非零退出/超时被杀/程序不存在/熔断） |
| D61 | **中英混说音质**：分段合成后拼接，单音色下另一语言口音不纯 | 2026-11-27 听测 | S3 | 混说句的实际可用性（英语教学材料不受影响） | **已缓解（2026-11-27 深夜）**：①产品入口默认拒答混说；②**misaki-zh 接入验证完成**（`tools/g2p_misaki.py` + `VOICE_G2P_CMD_ZH`，中文走 `phoneme_codepoints`，与英文同一链路），中文 5 句实测字符级准确率 **misaki 0.939 vs lexicon-zh 0.903**（zf_xiaoni）；③顺带测出**音色差异极大**：同一批句子 `zf_xiaobei` 的 codepoint 路径只有 **0.515**，`zf_xiaoni` 0.939 → 中文示范音应优先 `zf_xiaoni`。残留：混说的双语音色问题（Kokoro 无双语 voice）仍需换声学模型或做音色拼接 |
| D62 | **未见词根的读音（LTS）**：CMUdict/形态规则都查不到的生造专名、品牌名、人名（`Zorbly's`、`Nvidia`）此前直接 `ok:false`，等于“功能残缺” | 2026-11-27 前端改造复盘 | S2 | 任何含未见专名的句子 | **已还（2026-11-27）**：新增规则 LTS（多字母组合→单字母→末尾 e 静音→双写合流→首元音重音），**必打标记**（`PhoneSource::Lts` / `Synthesized.lts_words` / MCP `lts_words` / `tts-regress` 的 `expect=lts` 用例），材料侧可据此人工复听或拒收；`VOICE_LTS=0` 可退回“直接报 OOV”。局限：只为“读得出来”负责，不为“读得对”负责（重音/元音质量不如 CMUdict） |
| D63 | **字符级门禁对多音字是盲的**：`tts-regress`/`tts-audit` 比的是 ASR 回读的**汉字**，ASR 语言模型会把错读音“纠正”成正确的字（实测 银行 xíng 也回读成「银行」）→ 多音字读错抓不到 | 2026-11-28 多音字 A/B | S2 | 中文材料正确性 | **搁置（2026-11-28 决定）**：当前风险已由「misaki-zh 默认前端」+ 人耳抽样覆盖，暂不投入。下次动中文前端/换音色/换声学模型前必须补：把“多音字最小对”（银行/重庆/长城/音乐/空调/便宜/行长/还钱）在语料里存 `expect_phonemes`，`tts-regress` 加一条**音素级**断言分支（比音素串，不比汉字） |

## 三、工程韧性

| ID | 欠债 | 证据 | 级别 | 触发偿付条件 | 预估 |
|---|---|---|---|---|---|
| D15 | 全局 `Mutex<Option<Engines>>` 在 ASR/TTS 期间持锁，**并发调用串行化** | `voice-mcp/src/main.rs` 的 `with_engines` | ~~S2~~ ⏹ 取消（2026-11-28） | 分析并发=1 已定：串行是**期望行为**，不再改锁 | – |
| D16 | 无**取消/中断**：`record` 阻塞最长 30 s、`play` 阻塞到播完，都只能靠客户端超时兜底 | – | S2 | **分析任务**的超时/取消属于新项目 N4（并发=1 时=“跑完丢结果”，不改 core）；`record`/`play` 的取消仍属 CLI，不阻塞 Web | 1d（CLI 部分） |
| D17 | 引擎加载**失败不缓存**：每次调用都会重试并重新付出加载代价（whisper 1.6 s） | `With_engines` 只缓存成功 | S3 | 出现一次引擎加载失败 | 0.5d ｜**转出（新项目 N4）**：`EngineOwner` 由适配器持有，重试/退避在适配器做，不改 core |
| D18 | 原生 DLL 需**手工** `cp .cache/sherpa/lib/*.dll target/release/`，忘掉就启动即崩；且 MCP 进程占用 DLL 时 `cargo build` 直接 panic（os error 32，报错像编译器错误） | 2026-11-27 实测两次（本轮改 TTS 时被咬） | **已还（2026-11-28）**：新增 `tools/build.ps1`——① 先检测 `voice-mcp`/`voice-cli` 进程并给出「先停进程 / 或用 -AltTarget」两条明确路径（退出码 2）；② `-AltTarget` 自动切到 `%TEMP%` target + 临时 lib 副本，**不动运行中的产品进程**；③ 构建后幂等补 3 个 DLL 并校验产物大小/时间。README 构建段同步 | – | – |
| D19 | 无 `rust-toolchain.toml`、无 MSRV 声明 | **已还**：`rust-toolchain.toml`（stable + rustfmt/clippy）+ `Cargo.toml` `rust-version = "1.99"`（实测版本；edition 2024 理论下限 1.85 未验证） | ~~S3~~ ✅已还 | – | – |
| D20 | 无 CI：`cargo test`/`clippy`/`fmt` 都没有门禁 | **已还（2026-11-25）**：`tools/check.ps1` + `.github/workflows/ci.yml`；GitHub Actions 在 `windows-latest` 上绿两次（`530e668` 2026-11-24、`3cf8736` 2026-11-25，run 45643953511），148 单测 + clippy `-D warnings` + fmt 全过。残留：CI 里没有音频 fixture（另记 D21） | ~~S2~~ ✅已还 | – | – |
| D45 | **没有门禁导致 HEAD 编译失败无人发现**：`{peak_dbfs:.1f}` 在 `4f57a36` 引入后陪着 3 个提交 | `cargo build --release` 报 `unknown format trait f` | ~~S1~~ ✅已还 | – | – |
| D21 | 回归用例 | **2026-11-28 补**：新增 `crates/voice-core/tests/tts_frontend_golden.rs` —— 用**随仓库提交的 66 条 mini CMUdict** + `cases/tts-word-loss.phonemes.jsonl` golden，在 CI（无任何模型/ASR）就能抓住“某词丢了音素”（实测人为删掉 `client's` 的音素会立刻红）。原始说明：`cases/*.json` 只存断言（音频留本机，`VOICE_CASES_DIR` 指过去），`voice-cli cases` 一条命令跑全部；已覆盖 16k/48k/TTS/自由说/漏词 5 个场景。**B5c 收口（2026-11-29）**：`tools/gen_fixtures.py` 生成 6 个合成 wav（纯音/静音/白噪/原生 48k/带限 48k/44.1k 立体声）+ `tools/fixtures/golden.json`；`crates/voice-core/tests/audio_fixtures.rs` 锁解码与带宽结论；`check.ps1` 增 `gen_fixtures --check`。CI 现在有音频 fixture（仍不跑模型） | ~~S2~~ ✅已还 | – | – |
| D22 | `assess` 的 MCP 版与 CLI `assess_cmd` **逻辑重复**，两处维护 | 两个文件各 ~80 行 | ~~S3~~ ✅已还（2026-11-29） | – | **B3**：`voice-core::pipeline`（`AssessSpec`/`resolve`/`assess`）——统一“显式文本优先 / bank_id / native 基线 / TTS 兜底”；解码与留证仍归调用方。4 条无模型单测；9/9 录音回归；CLI 实测 native 基线 |
| D23 | `spike` crate 在 workspace 默认成员里，`cargo build --release` 会编译 8 个二进制 | 曾提交；已用 `default-members` 修复 | ~~S3~~ ✅已还 | – | – |
| D24 | `OkResult.detail: Option<Value>` 丢类型，输出无 schema 约束（只能在文档里写契约） | – | S3 | **已触发（HTTP API 需要响应 schema）** | 1d |
| D59 | **债务登记页被误删**：`caf6580` 删掉 131 行（D15–D40、D42–D45、D54 与工程/运维/分发/偿付顺序等章节），导致 31 条正文消失、D55–D59 编号随后被复用（一号两义），而 `STATE.md`/`GOALS.md` 仍引用 D25/D26/D27 | 用 `git show caf6580^:docs/adr/0008-technical-debt.md` 导出后统计行首 D 编号：56 条 vs HEAD 24 条；`git log --stat` 显示该提交 -131 行 | **已还（2026-11-28）**：按 `caf6580^` 还原丢失正文，旧 D55–D59 重排为 D60–D64，补编号映射（§11），并用 `tools/check_debt_register.py` 断言 D01–D68 每条恰好出现一次（后续新增：D59 事故本身） | – | – |
| D69 | **门禁在 HEAD 上常红**：`skills_metadata` 曾断言 SKILL 的 `metadata.version` 必须等于 `CARGO_PKG_VERSION`；`87dfe6c` 把 SKILL 升到 0.2.0 而 workspace 仍 0.1.0 → `cargo test` 必红 | 当时 `cargo test -p voice-mcp --test skills_metadata`：left "0.2.0" / right "0.1.0" | ~~S2~~ ✅已还（2026-11-28） | – | **已还**：`47ad2ce` 把契约改为“内容版本（semver）+ 服务兼容区间”，测试改名 `every_skill_declares_a_valid_content_version_and_service_range`；不再要求与 `CARGO_PKG_VERSION` 相等。`check.ps1` 全绿（211 单测 + 该测试 + doctest） |

## 四、数据与运维

| ID | 欠债 | 级别 | 触发偿付条件 | 预估 |
|---|---|---|---|---|
| D25 | `manifest.jsonl` 无轮转；`sessions/` 无保留策略（ADR-0004 提过"仅保留最近 N 天派生文件"，未实现） | ~~S3~~ 🟨 部分偿还（B6） | **已触发（新项目要软删/物理删/配额）** | **B6**：`store::scan_audio_older_than` + `remove_candidates` + `voice-cli clean`（`--older-than` 必填、默认 dry-run、只删 `takes/` 音频、永久跳过 `*.ref*.wav`）；策略草案 `docs/retention.md`。**残留**：`manifest.jsonl` 仍不轮转（策略已定 90 天/只删音频/跳过 ref，2026-11-29 C1） |
| D40 | 教材导语不在 LRC 里 → 每课固定 10–12 条 `extra` 噪声（`accuracy` 被拉低，需人工/规则剔除） | ~~S2~~ 🟨 部分偿还（B4） | **已触发（新项目素材区展示/评分）** | **B4**：`bank::is_instruction` + `BankEntry::instruction()`（全量实测命中 106 条）；B5 导入时落标记、N8 评分时排除 |
| D26 | `watch_state.json` 只增不减，源文件删除后条目仍在 | S3 | 同上 | 1h |
| D27 | `learner.json` 的 schema 只存在于 SKILL.md 的散文里，**无代码校验、无版本迁移** | S2 | **已触发（多用户档案写入）** | 2h：`voice-core::profile` + `version` 字段 + 迁移 |
| D28 | `docs/security-hashes.txt` 覆盖不全 | ~~S3~~ ✅已还：`verify_models.py --write-baseline` 全量输出（12 个模型文件 + 3 个 DLL + 1 个轮子 = 22 条） | – | – |

## 五、分发（**2026-11-28 起调低优先级**：单用户本地跑通优先，对外分发暂缓）

| ID | 欠债 | 证据 | 级别 | 触发偿付条件 | 预估 |
|---|---|---|---|---|---|
| D29 | Skill 靠 `tools/install_skills.ps1` 建 junction 装到 `~/.pi/agent/skills`；项目 `.pi/settings.json` 又需项目授信。**没有真正的安装包形态** | – | S2 | 第二个人要用 | 0.5d：打成 Pi package（见 `docs/packages.md`） ｜**优先级下调（2026-11-28）**：分发类统一降级 |
| D30 | Windows-only 假设（默认路径、录音机目录名、DLL 名、`mklink /J`） | – | S2 | 出现 mac/linux 用户 | 1d ｜**优先级下调（2026-11-28）**：同上 |
| D31 | 无预编译二进制 / 无 GitHub Release，新用户必须本地装 Rust + MSVC | – | S2 | 出现非 Rust 用户 | 1d（CI 矩阵） ｜**优先级下调（2026-11-28）**：同上 |
| D32 | 无 `LICENSE` 文件（README 只写了许可说明） | – | ~~S3~~ ✅已还 | – | – |
| D33 | 项目级 `.pi/mcp.json`、`.pi/settings.json` 因未授信被忽略，与实际生效的全局配置存在**双份真相** | 每次 `pi mcp list` 都会提示 | S3 | 下次交接 | 1h：README 写清"哪个是权威" ｜**优先级下调（2026-11-28）**：同上 |
| D38 | 分块边界仍可能切断词：超长连续朗读（无 VAD 停顿）会按 20 s 硬切，跨块的词会被拆成两条转写 | – | S3 | 出现长独白（Part 2）素材时 | 0.5d：块间加 0.3 s 重叠 + 末尾词去重 |
| D39 | `record` 起始等待硬编码 8 s，真机上“人已经在说、工具报没检测到说话” | **已还**：`RecordOptions.start_timeout_sec` + CLI `--start-timeout` + MCP `start_timeout_sec`（默认仍 8，建议自由说 20） | ~~S2~~ ✅已还 | – | – |
| D37 | 功能词 `omitted` 没有交叉验证：旧实现只按“是不是短功能词”猜一个 `LikelyAsrMiss`，既不确认也不定罪 | 2026-11-24 起 | S2 | 跟读评分的误报 | **已还（2026-11-28）**：`assess(cross_check=true)`——对疑似 ASR 漏听的 omitted 项跑 whisper 复核：听到 → `severity=low` + 注明“不算漏读”；也没听到 → `severity=high` + 清空 hint（提示复听）。证据字段 `issues[].cross_checked` / `other_engine_heard`；`auto/mixed` 下按 en 复核。**连带修掉一个真 bug**：`CONTRACTIONS` 表缺 `we'll`/`they'll`/`he'll`/`she'll`/`it'll`/`*'d`/`where's`/`how's` 等 20 条，导致 "we'll" 与 ASR 的 "we will" 对不上（既误报漏读，又让交叉复核失效）；已补齐 + 单测 |
| D36 | 蓝牙耳机端点底噪高达 **p50 = −54.7 / p99 = −46.0 dBFS**（正常麦克风自噪约 −70 dBFS），说明设备侧 AGC/降噪在强推电平。后果：能量（intensity）维度不能用于重音判断，韵律只能靠时长 + 音高 | – | S2 | P2.5 韵律上线前必须定口径 | 0.5d（改为时长+音高为主，能量仅作参考并标注设备） |
| D35 | 蓝牙耳机（A2DP 端点）在 WASAPI 下"可打开、回调在跑、数据是稀疏零值"；cpal 只枚举到该端点，无法选中未激活的 HFP 端点，只能靠文案引导用户去系统设置切换 | – | S2 | 有第二个蓝牙麦用户 | 1d（用 windows crate 直接走 WASAPI 端点枚举 + MMDevice 选择） |
| D34 | 中文 TTS 回读出现 1 处字词偏差（`再练一次`→`你再连一次`），未确定是 TTS 声调/连读问题还是 ASR 误听；中文音色自然度也未经人耳确认 | 上表 D05 的实测输出 | S3 | 用户反馈"中文讲解听不清" | 1h：人工听 + 若确认是 TTS 则换 `lexicon-zh` 或改分段 |
| D64 | **中文默认 G2P 依赖 Python sidecar，与 L6「100% Rust 运行时」冲突**：2026-11-28 起中文默认走 `tools/g2p_misaki.py`（misaki 0.7.4 + pypinyin + jieba + cn2an），默认路径因此需要一个 python 解释器，且每次中文合成 +~0.7 s | 2026-11-28 多音字 A/B 后设为默认 | S2 | **已部分触发（新 Web 项目部署需要 python 运行时）**；完整分发仍需二选一 | 3–5d：① 把 misaki-zh 移植 Rust（`jieba-rs` + `pinyin` crate + 自写数字/变调）；② sidecar 作为可选件随包分发并明确降级行为（`phonemes` 里 `⟨zh⟩` 前缀可判别来源）。缓解已有：`VOICE_G2P_CMD_ZH=off` 回退 `lexicon-zh`、sidecar 失败自动回退、D60 超时/熔断 |

---

## 六、材料可信度与验证链路（2026-11-28 登记，**暂不偿还**）

> 起因：Day 13 复习块冷测（`up-main/.memory/private/2026-11-28/review/r1–r6`）出现 3 次「听到的内容 ≠ 答案键」：
> r1 开头听成 "dito"（实为 `The two`）、r2 `files` 词尾 `-z` 在音频里不存在、r3 `updated` 的 `-ed` 被怀疑丢失。
>
> 排查方法：**phoneme-CTC 自由解码**（无词表、无 LM）+ 4–8 kHz 擦音能量，与既有 GOP（forced alignment）交叉验证。
> 结论：r3 的 `-ed` **在**（`… ʌ p d eɪ t ɪ d b aɪ …`）；r2 的 `-z` **确实不在**（TTS 丢的，不是 ASR 吞的）；r1 的 `The` 被读成 **/ðiː/**（材料缺陷）。

| ID | 欠债 | 级别 | 触发偿付条件 | 预估 |
|---|---|---|---|---|
| **D57** | **TTS 生成物不能当听力素材**：前端无弱读、声学层丢词尾、难度与真人错位 | S1 → 🟨 部分偿还（B4） | 把 TTS 产出放进 `bank`/复习块当听力材料；用于难度校准或估分；学员报告「听到不存在的词 / 听不清词尾」 | **B4**：`material_tier` + `Tier::allowed_use/not_for`（L-A 5004 / L-B 14 / L-C 10）；UI/API 强制显示在 N2/N5；见下 |
| **D58** | **ASR 词级结果不能证明 TTS 音频正确**：`tts-verify` 的 `usable` 是「任一引擎逐词对即过」，音素判据是词级均值 → 结构性假通过 | S1 | 每次生成/复核材料；任何「材料已验证」的声明；`bank refs` 批量落盘 | 见下 |

### D57 详情（证据）

1. **前端词表只有强读形式**（`C:/voice_models/kokoro-multi-lang/lexicon-us-en.txt`）：
   `the ð i`(L168882)、`to t u`(L169741)、`and æ n d`(L100468)、`a A`(= /eɪ/，L93395)、`for f ɔ ɹ`(L124319)、
   `him h ˌ ɪ m`(L129720，**带次重音**)。GB 词表有 `the ð ə`，但工程固定「美音优先」
   （`crates/voice-core/src/engine/tts.rs:276–284`），GB 只填空缺 → **所有含 the 的英文素材都是 /ði/**。
   实测：句首 `The` = /ðiː/（F1 245–290 Hz、F2 2100–2600 Hz、100–160 ms）；`to` ≈ 300 ms、`and` ≈ 460 ms（真人弱读 60–120 ms）。
2. **声学层吞词尾**：`Several files were missing…` 的 G2P 是 `fˈIlz`，音频里没有 /z/；
   110 wpm 与 140 wpm **都缺**（`files` 尾段 4–8 kHz 相对 0–1 kHz 最大值 **−23.6 / −23.7 dB**，同句句首 /s/ 对照 **+16.8 dB**）；
   CTC 自由解码两速都是 `… f aɪ l │ w ɜ …`。**慢速不补尾音**（否决「0.75×/0.5× 慢放」这条产品兜底）。
3. **难度错位**：TTS 140 wpm、干净单声道；入库 IELTS 听力真人 180–214 wpm、有弱化与连读。

**影响**：听力输入量不足、无法自审的学员会把材料缺陷当语言事实（把 `/ði/` 学成 the 的读法；把缺 -z 的 `files` 记成自己的词尾错误）；
且 TTS 的「清楚」会抬高听力正确率，换真人即崩。

**处置（暂不实施）**：材料三级 —— **L-A 真人原声**（唯一可信答案键）> **L-B TTS 且已过音素门禁**（自由解码 + 擦音/浊音能量）>
**L-C 未审 TTS**（只给自己练，禁止进训练计划/复习块/听力题）。词尾辨析题（`-ed/-s/-z/-t/-d`）只用 L-A/L-B。
可选修法（数据层，一行一类）：`tts-lexicon.txt` 加 `the ð ə`、`to t ə`、`a ə`、`and ə n`、`for f ɚ`、`him ɪ m`；
代价是元音前 "the" 也变 /ðə/（属轻微不标准，优于教错强读形式）。慢速只用于跟读、不进听力训练；难度校准只用真人集。

### D58 详情（证据）

**双向失效**（同一个门禁既假通过、也假拒绝）：

- 补音：孤立 `open`（G2P `ˈOpᵊn`，无 /d/；自由解码 `oʊ b ɛ n t`）→ whisper 输出 **"are opened."**；
  `He open the parcel…` / `…were very surprise…` → **双引擎**都补 `-ed`；r3 截到 1960 ms（只剩 `… ʌ p d eɪ`）→ whisper 仍输出 "updated."。
- 吞音：r2 `files` 的 /z/ → 双引擎都听成 "file"。
- 规律：`-ed` 独立成音节（/ɪd/，`updated`/`wanted`）双引擎判**对**；退化成单个 `/d,t/`（`open`/`surprise`/`walk`）双引擎都**补**。

**代码层根因**（`crates/voice-cli/src/main.rs::verify_synthesized`）：

- `usable = (sv_ok || wh_ok) && !wpm_extreme && !phone_suspect` —— **任一引擎逐词对即通过**；
- 音素判据 `min(word.gop_mean) < −1.5` 是**词级均值**：r2 的 `Z` 是整句最差音素（`gop −7.53 / z −6.22`），
  但被 `files` 的词均值 1.28 稀释，全句最小词均值仅 −0.19 → `phone_suspect=false`；
- **forced alignment 必塞满参考音素**：r2 没有 /z/，对齐器仍输出 `Z heard=z`（分数烂但音标在）→「对齐成功」≠「音存在」。

**处置（暂不实施，先做两个实验再定投入）**：

- 三层判据：**L0 前端音素串**（0 成本，直接看 `files[].phonemes` 抓强读 / `-ed` 规则 / 漏词）/
  **L1 音频**（自由解码「参考有、解码无」+ 擦音 4–8 kHz、`/d/` voice-bar 能量）/
  **L2 双 ASR**（只判整词漏 / 多 / 序）。
- 实验 A：多段 `phoneme_codepoints`（`Vec<Vec<i32>>`，每 inner 一句）+ `silence_scale` = **无 SSML 的 break**，看能否补出 /z/。
  已排除两条捷径：加逗号无效（`phonemes` 与时长逐位相同：4.051 s / 141.360992 wpm）、慢速无效（见 D57）。
- 实验 B：`blank_penalty` / `ctc_fst_decoder(graph)` 能否压低 SenseVoice 的 `-ed` 补偿。

### 记录：两套方案与取舍（2026-11-28，暂不实施）

外部评审提出的方案：①SSML `<break>/<phoneme>` 强制发音 ②关 / 降 ASR 语言模型权重 ③引 AED（音素强制对齐）④慢速 + UI 高亮词尾。
本仓库方案：L0/L1/L2 三层判据 + 材料分级 + 学员答案反审材料。

| 外部方案 | 在本栈的取舍 |
|---|---|
| SSML 强制发音 | sherpa-onnx **不解析 SSML**（绑定无该 API），但 `GenerationConfig.phoneme_codepoints`（每 inner 一句）+ `silence_scale` 可**等价实现** break；`<phoneme>` 等价物已经存在（我们就是 phonemizer）。属**实验 A** |
| 关 / 降 LM 权重 | whisper 配置**没有** LM/beam/temperature 旋钮；SenseVoice 是 **CTC，没有 LM**，照样补 `-ed` → 关 LM 治不了。存在且可用的旋钮是 `blank_penalty` / `decoding_method` / `ctc_fst_decoder_config{graph}`（= 传统 CTC+FST 解码入口）→ **实验 B** |
| 引入 AED | **已经有**（`crates/voice-core/src/gop`，AUROC 0.769，`GOP_LIMITATION` 已写明「只能排序、不能单独判定」）；且有「必塞满」盲点，必须配自由解码 |
| 慢速 / UI 高亮 | 慢速**已被实测证伪**（见 D57）；UI 高亮在听力题里等于替学员解码（反教学） |

**关键取舍**：生成侧「修」与校验侧「审」正交 —— 但**没有度量之前无法判断「修好了」**（r2 就是活例：ASR 全对、音频是错的），
所以顺序是**先立 L0/L1，再谈修**。另：外部方案的「强制清晰 / 慢速」会进一步抬高正确率、
**恶化与真人语流的效度**，因此 TTS 的角色限定为「发音示范 / 跟读 / 听写提示音」，**不作为听力素材**。

**已同步**：MCP 工具说明（`synthesize` / `assess`）+ `docs/CONTRACT.md §synthesize` 已写入材料分级与「不要当听力素材」。

**证据文件**：`D:/voice_data/sessions/2026-11-28/` 下 `203452_tts`(110/140 wpm)、`203503_tts`(逗号无效)、
`202454_tts`(功能词句)、`202416_tts`(r1 复现)、`200332–200735_tts*`(open/opened、surprise(d)、want/wanted 等最小对)；
分析脚本 `C:/temp/r3check/greedy2.py`（仓库外，独立跑同一 phoneme-CTC 模型做自由解码，不改仓库代码）。

---

## 七、服务化前置（2026-11-28 登记；触发条件已满足：独立 Web 项目 / 多用户 / 队列）

> 这四条**不是**本仓库的 bug，而是“把库当服务用”时缺的原语。**2026-11-28 按分析并发=1 收口**：D65a 已还（`EngineOwner`），D65b 转新项目 N4；D66–D68 仍按阶段/待裁（D69 已随 47ad2ce 收口）。
> 处置与批次见 [`shadowing-prerequisites.md`](../shadowing-prerequisites.md)；产品侧见 `docs/shadowing-app-plan.md`。

| ID | 欠债 | 证据 | 级别 | 预估 |
|---|---|---|---|---|
| **D65** | **服务化原语缺失**（2026-11-28 按**并发=1** 拆分收口）：① **D65a**：`Engines` 的有状态/不可并发契约没有落到类型与文档——只在 MCP 整段 `Mutex` 里用过，未验证“长驻 worker 线程独占”可行；② **D65b**：任务超时/取消/进度/错误分类/队列属于**上层 job 语义**，不是 core 能力 | ①`voice-mcp/src/main.rs::with_engines` 全程 `Mutex`；`assess` 直接复用有状态的 `Engines.vad`；②`assess` 同步返回，无进度/取消 | ~~S2~~ ✅已还（D65a）｜转出（D65b→新项目 N4） | **D65a**：新增 `voice-core::service::EngineOwner`（`&mut` 独占 + `Send` 断言 + `Engines` 文档约束）；2 单测 + doctest。**D65b**：并发=1 的队列/N4，不做 core 改动 |
| **D66** | **素材索引全量解析 + 单库不分租户**：`read_index` 每次调用解析整份 `index.jsonl`（2.9 MB / 5 028 行，`bank stats` 冷启动 57 ms），且 `bank` 目录模型默认单用户 | `crates/voice-core/src/bank/mod.rs::read_index`；实测见 `docs/shadowing-app-plan.md` §3.2 | S3 | 1d（内存索引 + `mtime` 重载 + 租户/共享目录约定）。**注**：新 Web 项目通过“一次性导入 SQLite”绕过，不改 `read_index`；本行仍对 CLI/直读 JSONL 的场景有效 |
| **D67** | **采样率/带宽未落数据，素材只有 16 kHz**：NCE 切片实测 16 k/mono/s16le，`quality.band_limited` 记的是“源解码是否窄带”而不是“切片带宽”；没有 `original_sr` / `effective_bandwidth_hz` 字段 → 48 kHz 录音与素材无法做带宽可比的双轨图 | 切片头实测 16000 Hz；`BankEntry` 无采样率字段；48 k 录音的 `band_limited` 依赖 `source_sr` 传入 | ~~S2~~ 🟨 部分偿还（B4） | **B4**：`audio::bandwidth`（FFT + p10 底 + 绝对 −70 dB 下限）+ `AudioInfo.{effective_bw_hz,likely_source_sr,likely_upsampled}` + `decode_native` + `voice-cli bandwidth`；实测见 `docs/audit/bandwidth-2026-11-29.md`。**B5**：ingest 把结果写进素材元信息 |
| **D68** | **素材侧数据缺口，撑不起“三行文本 + 词块”**：21 条无中文（14 IELTS 听力 + 7 Peppa）、`ref_slow` 0/5 028、10 条无音频（`dur=0`、`src=""`）、0 条 IPA 落库、0 条逐词/音素时间戳（`BankEntry` 只有整句 `t0/t1`） | 本次实读 `D:/voice_data/bank/index.jsonl`（见 `docs/shadowing-app-plan.md` §3.2） | S2 → 🟨 部分偿还（B5a） | 2–3d（IPA 现算+缓存、词级对齐评估、zh 显式留空或补译流程、无音源条目分组） |

---

## 八、偿付顺序（2026-11-28 修订）

不是为了"看起来整洁"，而是按**会误导用户的程度 + 新项目阻塞度**排：

| 顺序 | 债 | 为什么先还 | 何时 |
|---|---|---|---|
| 1 | ~~D03 / D07 / D18 / D19 / D20 / D21（部分）/ D39 / D45~~ | 已完成 | – |
| 2 | **D65a（✅ 已还）+ D22** | 并发=1 下 core 只需“单线程独占”契约（已做）；剩余价值是 pipeline 去重（建议，不阻塞） | 已完成 / N4 并行 |
| 3 | **D25 + D27 + D67 + D68** | 多用户/持久化的数据策略与素材数据缺口 | 新项目 P0–P1 |
| 4 | **D21 剩余（合成 fixture）+ D24** | 新项目 CI 要能无模型跑 DSP/API 契约 | 新项目 P0 |
| 5 | **D40 + D66** | 素材展示与列表性能 | 新项目 P1 |
| 6 | **D50 + D42 + D11** | 韵律/阈值需要真值与真实数据标定 | 训练量上来后 |
| 7 | 暂不偿付 | D06/D14/D16/D17/D26/D29–D31/D33/D34/D35/D36/D38/D41/D43/D44/D55/D57/D58/D61/D63/D64 | 按各自触发条件 |

## 九、已还清（保留记账）

| 债 | 怎么还的 |
|---|---|
| VAD 一次性喂整段只返回最后一段 | 改为按 `window_size=512` 分块（`engine/vad.rs`） |
| VAD `clear()` 累积采样偏移（第 2 次调用时间戳 +6 s） | 改用 `reset()`；`vad_probe` 永久保留对比证据 |
| VAD 越界时间戳污染语流指标 | `flow::analyze` 增加防御性裁剪 |
| sherpa-onnx 原生库拉不下来（GitHub 不可用） | 改从 PyPI 轮子取 + `dumpbin`/`lib` 补 import library（ADR-0005） |
| 模型下载 122 MB 要 15 分钟 | hf-mirror 8 路分段并发（~1.1 MB/s） |
| whisper 无 token 时间戳 | 确认该权重未导出 cross-attention → 降为副通道，默认用 SenseVoice |
| espeak-ng 375 个无用文件 | 确认 sherpa-onnx ≥2.0 已不用 espeak-ng，从下载清单剔除 |
| `assess` 悬空 `feedback_ref` | 现在会先落盘带模板的 `.md`，Agent 再追加内容 |
| VAD 静默失败无检测 | `assess` 增加 `words≥2 且 speech_duration<0.2` 判定 → `degraded` + limitations |
| 无 LICENSE / spike 进默认构建 | 补 MIT LICENSE；workspace 加 `default-members` |
| 哈希基线只有 8 条 | `--write-baseline` 全量输出（22 条：12 模型 + 3 DLL + 1 轮子） |
| 中文 TTS 未验证 | 实测可用（RTF 0.26，回读 14/15 字），残留质性问题另立 D34 |
| 词时间戳比例映射静默错位（D03） | 规范化词携带 token 序号，精确对齐；同 token 合并上报；新增 `timestamp_alignment` |
| 采集到假音频却当正常处理（蓝牙零值） | `is_effectively_silent`：峰值 <−60 dBFS **或** 过半 10 ms 帧全零 → 报错并给 4 条可操作指引（含 Hands-Free 端点提示） |
| `capture_sr` 是死配置（从不生效） | 新增 `preferred_config()`：设备支持时主动要单声道 48 kHz F32，否则退回默认 |
| `band_limited` 恒为 true（拿 16 kHz 分析域当源采样率判） | `AssessRequest.source_sr` + `apply_source()`，按**源**采样率判定；R7 复测 24 kHz → `band_limited: false` |
| 无法指定输入设备 | `RecordOptions`/CLI `--device`/MCP `record.device`/环境变量 `VOICE_MIC`（按名称子串匹配） |
| 固定 −45 dBFS 自动停止阈值 | 开场 0.4 s 自适应校准（噪声 p95 + 8 dB，夹到 [−60,−20]），阈值会打印出来便于排查 |
| 录音只存 16k 派生，原始证据丢失 | 现在先落 `{prefix}.raw{device_sr}.wav`（如 `.raw48000.wav`）作 `src`，16k 才是派生；`assess(path="last")` 因此能拿到真实源采样率（band_limited 不再误报） |
| 一直不说话也返回一段噪声当录音 | 未检测到说话直接报错，并提示先跑 `voice-cli mic` 看底噪 |
| 自动停止被尾部环境噪声拖住（实测多录 1.1 s） | 第二段相对判据：`stop_threshold = max(底噪阈值, 语音峰值 − 12 dB)`，噪声一落就停；带 `silence_sec` 缓冲避免切词尾 |
| 录音文件的语速被前导/尾部静音稀释（150 wpm 被算成 73 wpm） | `flow.analysis_window` = 首末语音段跨度，语速/占比改用窗口做分母；文件时长另存 |
| **长音频单次解码静默截断 + 时间戳压缩 0.77**（81 s 音频只转出前 57 s 内容）| `Engines::transcribe_long`：VAD 分段 → 每块 ≤20 s 分块解码 → 时间戳加偏移 → 拼接；`plan_chunks` 有 3 个单测（合并小间隙 / 硬切超长段 / 全静音兜底） |
| ASR 把合成词拆开造成假问题（lunchtime → lunch time） | `merge_split_compounds`：拼接后是参考词且两部分都不是独立参考词时才合并 |
| ASR 漏掉弱读短功能词被误判成用户漏读 | `Hint::LikelyAsrMiss`（词长≤4 且在功能词表）+ severity 降为 medium，note 明确写"不能直接判定"，并要求复核 |
| 1.0 s 静音就判句尾，刻意停顿会丢后半句 | 默认 `silence_sec` 提到 2.0，Skill 里按场景给 1.2/1.8/2.2/2.5 |
| 没有构建门禁，HEAD 编译失败无人发现（D45） | `tools/check.ps1`（fmt → clippy -D warnings → test）+ `.github/workflows/ci.yml`；同时清掉 36 条 clippy、全仓 fmt |
| `record` 起始等待硬编码（D39） | `start_timeout_sec` 贯通 core/CLI/MCP（默认 8，自由说建议 20） |
| 无 toolchain/MSRV 声明（D19） | `rust-toolchain.toml`（stable + rustfmt/clippy）+ `rust-version = "1.99"`（实测） |
| 无韵律（D12） | 2026-11-23 纯 Rust 韵律上线：YIN + 半音域 + 句末升降/平调/音域/重音候选/DTW；`prosody.unreliable` 闸门 |
| 短语音 SNR 误杀单词 drill（D47） | `snr_verdict`：语音跨度 <3 s 且 peak ≥−25 → 只记 limitation，不降级、GOP 照跑 |
| 声学过闸但 ASR 听不清（D49） | `assess.text_agreement`（双引擎 LCS 一致率）<0.7 → degraded，只出 flow/prosody |
| TTS 材料未验证就当基准（D51） | `tts-verify` + `bank refs` 批量接入（换语速/换音色回退）；10/10 IELTS prompt 3/3（含音素） |
| TTS 语速口径：按总时长算导致 140→128、校正震荡 | WPM 改按语音跨度；校正保留最优候选；新增起始伪影 `onset_gap_ms` 检测与规避 |
| 会话目录同秒相撞（并行 `tts-verify` 覆盖 report） | `Store::new_session` 撞了就加 `-2` 序号 + 单测 |
| TTS 当基线/标准（D52，部分） | 真人原声优先基线 + 音素自检 + 参考音来源标签（`native`/`tts`/`unknown`） |
| **债务登记页被误删（D59）** | 按 `caf6580^` 还原 31 条正文、旧 D55–D59 重排为 D60–D64、补映射表 + 完整性脚本 |

## 十、维护约定

- 修一条就把对应行的级别改成 `~~S?~~ ✅已还`，**不要删行**（保留判断依据）。
- 新欠债必须先写"触发偿付条件"，否则不入表。
- **ID 永不复用**：删除/合并债条时保留编号并标注“已并入 Dxx”，新债从当前最大号 +1 开始。
- 本文件必须能被机器校验：`tools/check_debt_register.py` 断言**登记章节（§一–§七）**里 `D01–D68` 每条**恰好出现一次**（§11 映射表、状态更新表不计），且能被 `check.ps1` 调到。
- ADR-0001/0006/0007 已覆盖的能力缺口（音素级 GOP、韵律、100% Rust 迁移）**不在本表重复登记**，只引用。

## 十一、编号映射（2026-11-28 修复）

| 旧编号（`caf6580^` / ADR-0011 / audit-2026-11-27） | 新编号 | 含义 | 状态 |
|---|---|---|---|
| D55 | **D60** | Sidecar 生命周期（超时/熔断/自愈） | 已还 |
| D56 | **D61** | 中英混说音质 | 已缓解，残留 |
| D57 | **D62** | 未见词根 LTS 读音 | 已还 |
| D58 | **D63** | 多音字字符门禁盲 | 搁置 |
| D59 | **D64** | 中文默认 G2P 依赖 Python sidecar（与 100% Rust 冲突） | 未还（降级） |

> 新含义（2026-11-28 起，保持不变）：**D55** 中文无声学级音素打分、**D56** 录音回归断言等价集合、**D57/D58** 材料可信度/验证链路假通过、**D59** 登记页误删事故（已还）。

---

## 2026-11-22 状态更新（GOP / 素材库 / 数据集工作后）

| 债务 | 变化 |
|---|---|
| D09 词级时间戳 ±0.5 s | **部分偿还**：音素级 GOP 已可用（`gop.phones[].t0/t1`），但 CTC spike 使每个音素只有 1–2 帧，仍不能用于"元音时长" |
| D10 音形编码不区分元音长短 | **部分偿还**：`gop.phones[].heard` 能直接看出 /ɪ/ vs /iː/（本机实测 seat/sit 区分成功），但 GOP 分数本身仍不区分 |
| D12 无韵律（F0/重音/升降调） | **已还**（2026-11-23）：`assess(with_prosody=true)` 上线；12 条人工标注验收仍未做，另记 D50 |
| D21 回归用例 | **部分偿还**：9 条（含 r08 英美变体 / r09 用户确认真值）+ 前端 golden；仍缺合成 fixture 供 CI 无音频跑 |
| D27 learner.json 无 schema | 未偿还（字段已增至 history/error_stats/drill_queue/gop_words） |
| D38 分块边界切词 | 未偿还；实测 30.8 s TTS 仍丢 `hometown`/`universities`（`docs/phoneme-gop.md`） |
| **新增 D42** | 蓝牙耳机麦克风增益自动漂移（同一小时内 peak −11.8 ~ −33.5 dBFS）→ 已加绝对电平闸门与 rec 即时提示，但**无法根治**（用户侧设备行为） |
| **新增 D43** | 音素级精确率受基率锁死（上限 0.45）；下一步方向是"可疑词定向重录"降基率，而不是继续训更大的模型 |
| **新增 D44** | `bank` 的 tag 是关键词启发式，召回偏低（`theta_to_s` 只命中 237/4 997）；已用 so762 统计数据做权重，但覆盖仍靠人工维护变体表 |
| **新增 D45** | 无门禁 → HEAD 编译失败 3 个提交无人发现；**已还**（`check.ps1` + CI，Actions 已绿） |
| D19 / D39 | **已还**：toolchain+MSRV；`start_timeout_sec` 可配置 |
| D20 | **已还（2026-11-25）**：GitHub Actions 在 `windows-latest` 上绿（148 单测 + clippy -D warnings + fmt） |
| D11 / ADR-0007 触发条件 | **已满足**：`learner.json` history 14 条（含 2026-11-23 自由说） → 停顿/语速阈值校准与韵律分析可以开始 |

## 2026-11-28 增补（登记页修复 + 服务化前置）

1. **还原**：按 `caf6580^` 补回 D15–D40、D42–D45、D54 及被删章节（工程/运维/分发/偿付顺序/已还清/维护约定）；D52 断裂行合并为一条。
2. **重排**：旧 D55–D59 → D60–D64（见 §11），因为新含义已被 `abb2c60`/`283b4a0` 占用。
3. **新增 D59**：登记页误删事故本身（已还），并加完整性脚本要求。
4. **新增 D65–D68**：服务化前置（共享引擎/并发/超时/进度、素材索引缓存与租户、采样率与带宽字段、素材侧数据缺口）。
5. **触发条件更新**：D15/D16/D21/D22/D24/D25/D27/D40 的触发条件因“独立多用户 Web 项目”**已满足**；D52 的 IELTS prompt 残留仍在。
6. **不做**：未改动 `STATE.md`/`GOALS.md`/`CONTRACT.md`（本轮约定只更新本文件），它们的编号引用如与新表冲突，以本文件 §11 为准。
7. **新登记 D69（当日即还）**：SKILL 0.2.0 与 workspace 0.1.0 不一致导致 `cargo test` 常红；由 `47ad2ce` 解耦为“内容版本 + 兼容区间”，`check.ps1` 全绿。

## 2026-11-29 增补（B4：带宽 / 分级 / 导语）

1. **D67（部分）**：`audio::bandwidth` + `decode_native` + `AudioInfo` 三个可选字段 + `voice-cli bandwidth`；
   真实文件（16 k 素材/16 k AAC/24 k mp3/48 k 麦/48 k 录音机）判对，纯音低置信；见 `docs/audit/bandwidth-2026-11-29.md`。
2. **D57（部分）**：`bank::material_tier` + `Tier::{label,allowed_use,not_for}`；全量索引 L-A 5004 / L-B 14 / L-C 10。
3. **D40（部分）**：`bank::is_instruction`（`lesson/unit` + 数字）；全量命中 106 条；B5 导入落标记。
4. **遗留**：ingest 写入（B5）、UI/API 强制（N2/N5）、44.1 k 与 32 kbps mp3 真实样本缺失（仅逻辑覆盖）。
### 2026-11-29（二）B3 / B5a / B6

1. **D22 已还**：`voice-core::pipeline`；MCP/CLI 共用；9/9 回归；4 条单测。
2. **D68 部分（B5a）**：`bank::export_rows` + `export_summary` + `voice-cli bank export`；5 028 行、7.18 h、L-A 5004 / L-B 14 / L-C 10、缺 zh 21、无音频 10、导语 106；**不生成 IPA**。
3. **D25 部分（B6）**：清理工具 + `docs/retention.md` 草案；默认 dry-run、`--older-than` 必填、只删 `sessions/*/*/takes/` 音频、跳过 `*.ref*.wav`；本机 7 天 dry-run = 175 文件 / 79.8 MB。
4. **未做 / 范围外**：B5b（SQLite 导入器）属新项目；`manifest.jsonl` 轮转（D25 残留）。B5c 与 D25 保留天数已在同日收口。
### 2026-11-29（三）B5c fixtures

- 新增 `tools/gen_fixtures.py`（6 个合成 wav，确定性）+ `tools/fixtures/golden.json`；
  `crates/voice-core/tests/audio_fixtures.rs` 锁解码/带宽/16 k 派生；`check.ps1` 增 `--check`。
- **D21 已还**：CI 现在有无模型的音频 fixture（仍不跑 decode/flow 的模型部分，避免依赖模型）。
- 本仓库前置（B0/B1/B3/B4/B5a/B5c/B6）全部完成；B5b 属新项目。
