# 带宽 / 采样率判定审计（B4，2026-11-29）

> 对应：ADR-0008 **D67**（采样率/带宽未落数据）、**D57**（材料分级）、**D40**（教材导语）。
> 代码：`crates/voice-core/src/audio/bandwidth.rs`、`bank::{material_tier,is_instruction}`；
> 命令：`voice-cli bandwidth <audio>`（按**源采样率**解码，不重采样）。

## 1. 方法

- 10–40 ms 帧、Hann 窗、radix-2 FFT；功率谱按帧平均；
- 噪声底 = 各 bin 的 **p10**；阈值 = `max(p10 + 6 dB, −70 dB)`（绝对下限防 FFT 数值毛刺）；
- `effective_bw_hz`：从 Nyquist 向下找连续 2 个（3-bin 平滑）超阈值的 bin；
- `band_ratio_db`：`E[8–12k] / E[0–4k]`（16 kHz 源退化为 `E[6k–Nyq] / E[0–4k]`）；
- `likely_source_sr`：内容带宽能容纳的**最低标准档**（8k/16k/22.05k/24k/32k/44.1k/48k）；
- `likely_upsampled`：① 带宽贴合较低档 Nyquist（±6% 或 400 Hz）且声明率 ≥ 该档 1.2×；或
  ② 声明率 ≥ 24 kHz、带宽 ≤ 8.5 kHz、且高频比低频低 ≥ 45 dB；
- `confidence`：`low` = 帧数 <5 / peak < −50 dBFS / 带宽 < 15% Nyquist；`high` = 贴合标准档
  Nyquist（±8%）或（≥24 kHz 且 band_ratio ≤ −50 dB）；其余 `medium`。

## 2. 真实文件（本机，2026-11-29）

| 文件 | 声明 SR | 有效带宽 | band_ratio | likely SR | upsampled | 置信度 |
|---|---|---|---|---|---|---|
| `bank/nce1/001-002-excuse-me/001.ref.wav`（NCE 真人切片） | 16000 | 6484 Hz | −21.6 dB | 16000 | false | medium |
| `sessions/2026-11-19/002508_dictate/.../001_read_third.m4a`（AAC） | 16000 | 6313 Hz | −19.2 dB | 16000 | false | medium |
| `cases_audio/nce2_l2.mp3`（教材 mp3） | 24000 | 9234 Hz | −20.0 dB | 22050 | false | medium |
| `cases_audio/mic48k_clean.wav`（蓝牙麦） | 48000 | 23859 Hz | −22.5 dB | 48000 | false | high |
| `sessions/2026-11-23/205337_assess/.../001_free_recorder_60s.m4a`（系统录音机） | 48000 | 23859 Hz | −24.1 dB | 48000 | false | high |
| `tmp_bw_test.wav`（1 kHz 纯音，自造） | 16000 | 1016 Hz | −93.1 dB | 8000 | false | **low** |

结论：
- 16 k 真实素材 → 判 16 k，**不会**误报“48 k 上采样”；
- 48 k 真人/录音 → 判 48 k、高置信；
- mp3 的低通让带宽落在 9 kHz 左右 → 判 22.05 k、**medium**（不当作断言）；
- 纯音 → 低置信（内容带宽太窄，无法判断采样率）。

## 3. 合成用例（`cargo test -p voice-core audio::bandwidth`，5/5）

| 用例 | 断言 |
|---|---|
| FFT 单音定位 | 1 kHz 正弦 → 峰值 bin 误差 <40 Hz |
| 原生 48 k（含 14 k/20 k 成分） | 带宽 ≥17 kHz、非上采样、likely ≥44.1 k |
| 16 k → 48 k（Kaiser 重采样） | 带宽 ≤8.6 kHz、likely=16000、**upsampled=true**、high |
| 原生 16 k | 带宽 ≤8 kHz、非上采样、likely=16000 |
| 静音 / <100 ms | 带宽 0、low |

> 说明：本机没有 44.1 k 原始素材与 32 kbps mp3，44.1 k 分支只由“标准档 Nyquist 匹配”逻辑覆盖，
> 未做真实文件校验；`likely_source_sr` 是**内容带宽能容纳的最低档**，不是“原始采样率断言”。

## 4. 材料分级 / 导语（全量索引实测）

| 项 | 值 |
|---|---|
| L-A（native + lrc/srt/book/manual） | **5004**（NCE 4997 + Peppa 7） |
| L-B（native + asr 派生） | **14**（IELTS 听力真人） |
| L-C（TTS / 未知来源） | **10**（IELTS prompt） |
| `is_instruction` 命中 | **106**（“Lesson N …”，含仅有 `Lesson 21` 的行） |

规则：`material_tier` 对未知来源**一律降级**；`not_for()` 保证 L-C 永远不允许“答案键/听力/估分”。
`is_instruction` 只认 `lesson/unit` + 数字；`Part 1`、`Lesson learned` 不命中。

## 5. 边界（写进 UI/文档）

1. 低码率 mp3/AAC 的编码低通会伪装成低采样率 → 只能给 `likely + confidence`；
2. 轻语音、强降噪、纯音会低估带宽 → 置信度 low/medium；
3. `likely_upsampled=true` 只表示“疑似”，不阻止播放，只影响“材料带宽”提示；
4. 阈值尚未用**人工标注语料**标定（本审计只用了 5 个合成 + 6 个真实文件）；
   后续素材入库若出现误判，按真实样本补 fixture 并更新常量注释。
