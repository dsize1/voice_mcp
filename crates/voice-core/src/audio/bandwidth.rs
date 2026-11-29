//! 有效带宽 / 采样率档位估计（ADR-0008 D67）。
//!
//! 回答两个问题，**不**回答第三个：
//! - 能：文件“声明采样率”（解码器给的 `source_sr`）；
//! - 能：信号“有效带宽”（高频还剩多少能量）→ 推断最可能的原始采样率档位；
//! - 不能：还原“原始采样率”（上采样/重编码后信息已丢；低码率 mp3 的低通会伪装成低采样率）。
//!
//! 因此输出是 `likely_* + confidence`，不是断言。UI 必须显示置信度。

use serde::Serialize;

/// 估计置信度。`low` 时不要拿它下结论（静音/太短/太轻/贴 Nyquist）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Serialize)]
pub struct Bandwidth {
    /// 仍高于噪声底的有效带宽（Hz）。静音/太短时为 0。
    pub effective_bw_hz: u32,
    /// 高端（8–12 kHz；16 kHz 源退化为 6–8 kHz）相对低端（0–4 kHz）的能量比（dB）。
    pub band_ratio_db: f32,
    /// 最可能的原始采样率档位（标准档之一）。
    pub likely_source_sr: u32,
    /// 声明采样率明显高于有效带宽，且带宽贴合某个较低档的 Nyquist → 疑似上采样。
    pub likely_upsampled: bool,
    pub confidence: Confidence,
    /// 参与统计的帧数（10–40 ms 窗）。
    pub frames: usize,
}

const STANDARD_RATES: [u32; 7] = [8_000, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000];

fn empty(sr: u32) -> Bandwidth {
    Bandwidth {
        effective_bw_hz: 0,
        band_ratio_db: -120.0,
        likely_source_sr: sr.max(8_000),
        likely_upsampled: false,
        confidence: Confidence::Low,
        frames: 0,
    }
}

/// 估计有效带宽与最可能的采样率档位。
///
/// `samples` 必须是 **mono、按 `sr` 采样** 的原始 PCM（不要预加重）。
/// 纯函数、无模型；CI 可跑。
pub fn bandwidth(samples: &[f32], sr: u32) -> Bandwidth {
    if sr == 0 || samples.is_empty() {
        return empty(sr);
    }
    // <100 ms 不足以估计带宽
    let min_len = (sr as usize / 10).max(64);
    if samples.len() < min_len {
        return empty(sr);
    }
    let peak = samples.iter().fold(0f32, |m, s| m.max(s.abs()));
    // 低于约 −80 dBFS：静音/几乎无声
    if peak < 1e-4 {
        return empty(sr);
    }

    // 窗长取 ~40 ms，补齐到 2 的幂（16 k → 1024；44.1/48 k → 2048）
    let n_fft = (sr as usize / 25).next_power_of_two().clamp(512, 4096);
    let hop = n_fft / 2;
    let half = n_fft / 2;
    let window: Vec<f32> = (0..n_fft)
        .map(|k| {
            let x = std::f32::consts::PI * 2.0 * k as f32 / n_fft as f32;
            0.5 - 0.5 * x.cos() // Hann
        })
        .collect();

    let mut power = vec![0f64; half];
    let mut frames = 0usize;
    let mut re = vec![0f32; n_fft];
    let mut im = vec![0f32; n_fft];

    let mut start = 0usize;
    while start + n_fft <= samples.len() {
        for k in 0..n_fft {
            re[k] = samples[start + k] * window[k];
            im[k] = 0.0;
        }
        fft_in_place(&mut re, &mut im);
        for (b, p) in power.iter_mut().enumerate().take(half).skip(1) {
            *p += (re[b] * re[b] + im[b] * im[b]) as f64;
        }
        frames += 1;
        start += hop;
    }
    if frames == 0 {
        return empty(sr);
    }
    for p in power.iter_mut().skip(1) {
        *p /= frames as f64;
    }

    let max_p = power.iter().skip(1).copied().fold(0f64, f64::max);
    if max_p <= 0.0 {
        return empty(sr);
    }
    // 相对最大值（0 dB）的每 bin 功率 dB
    let db: Vec<f32> = power
        .iter()
        .map(|p| {
            if *p <= 0.0 {
                -120.0
            } else {
                (10.0 * (*p / max_p).log10()) as f32
            }
        })
        .collect();

    // 噪声底：bin 的 10 分位；阈值 = max(底 + 6 dB, −70 dB)
    //
    // 绝对下限（−70 dB，相对峰值）是必需的：合成/数字静音信号的 FFT 数值噪声
    // 可以低到 −120 dB，不设下限会把“数值毛刺”当成有效高频。
    let floor = percentile(&db[1..], 0.10);
    let thr = (floor + 6.0).max(-70.0);

    // 3-bin 平滑，避免单 bin 毛刺；从 Nyquist 往下找连续 2 个 bin 超阈值
    let smooth = |k: usize| -> f32 {
        let a = db[k.saturating_sub(1)];
        let b = db[k];
        let c = db[(k + 1).min(half - 1)];
        (a + b + c) / 3.0
    };
    let mut eff_bin = 0usize;
    let mut k = half - 2;
    while k >= 2 {
        if smooth(k) >= thr && smooth(k - 1) >= thr {
            eff_bin = k;
            break;
        }
        k -= 1;
    }
    let mut eff_hz = (eff_bin as f32 * sr as f32 / n_fft as f32).round() as u32;
    let band_ratio_db = band_ratio(&power, sr, n_fft);

    // 平坦宽带信号（白噪/呼吸/底噪）没有“带边”：阈值扫不到边，但频谱是平的。
    // 这种情况把有效带宽记为 Nyquist 附近（内容确实铺满），而不是 0。
    if eff_hz == 0 && band_ratio_db > -6.0 {
        eff_hz = (sr as f32 / 2.0 * 0.98).round() as u32;
    }

    if eff_hz == 0 {
        return Bandwidth {
            confidence: Confidence::Low,
            band_ratio_db,
            frames,
            ..empty(sr)
        };
    }

    let likely_source_sr = STANDARD_RATES
        .iter()
        .copied()
        .find(|r| (*r as f32 / 2.0) >= eff_hz as f32 * 1.02)
        .unwrap_or(48_000);

    // 疑似上采样，两条判据取或：
    // 1) 有效带宽贴合某个较低档的 Nyquist（±6% 或 400 Hz），且声明率 ≥ 该档 1.2×；
    // 2) 声明率 ≥ 24 kHz、有效带宽 ≤ 8.5 kHz、且 8–12 kHz 比 0–4 kHz 低 45 dB 以上
    //    （典型 16 k → 48 k：高频整段为空；覆盖 resampler 在 Nyquist 附近的自然滚降）。
    // 注意：低码率 mp3 的低通也会命中 1)，所以输出是“疑似”，必须带 confidence。
    let mut likely_upsampled = false;
    for r in STANDARD_RATES {
        if r >= sr {
            break;
        }
        let nyq = r as f32 / 2.0;
        let tol = (nyq * 0.06).max(400.0);
        if (eff_hz as f32 - nyq).abs() <= tol && sr as f32 >= r as f32 * 1.2 {
            likely_upsampled = true;
            break;
        }
    }
    if !likely_upsampled
        && sr >= 24_000
        && (5_500..=8_500).contains(&eff_hz)
        && band_ratio_db <= -45.0
    {
        likely_upsampled = true;
    }

    // 置信度：
    // - Low：太短/太轻/内容带宽极窄（<15% Nyquist，如单音），不足以判断采样率；
    // - High：有效带宽贴合某个标准档 Nyquist（±15%）；
    // - 其余 Medium（低码率 mp3 的低通、窄带内容就落在这里，不能当断言）。
    let nyq = sr as f32 / 2.0;
    let near_standard_nyquist = STANDARD_RATES.iter().any(|r| {
        let n = *r as f32 / 2.0;
        (eff_hz as f32 - n).abs() <= (n * 0.15).max(300.0)
    });
    let confidence = if frames < 5 || peak < 0.003 || (eff_hz as f32) < nyq * 0.15 {
        Confidence::Low
    } else if near_standard_nyquist {
        Confidence::High
    } else {
        Confidence::Medium
    };

    Bandwidth {
        effective_bw_hz: eff_hz,
        band_ratio_db,
        likely_source_sr,
        likely_upsampled,
        confidence,
        frames,
    }
}

fn band_ratio(power: &[f64], sr: u32, n_fft: usize) -> f32 {
    let bin =
        |hz: f32| -> usize { ((hz * n_fft as f32 / sr as f32) as usize).clamp(1, n_fft / 2 - 1) };
    let lo_end = bin(4_000.0);
    let (hi0, hi1) = if sr >= 32_000 {
        (bin(8_000.0), bin(12_000.0))
    } else {
        // 16 kHz 源没有 8–12 kHz：退化为 6 kHz → Nyquist
        (bin(6_000.0), (n_fft / 2 - 1).max(bin(6_000.0) + 1))
    };
    let sum = |a: usize, b: usize| power[a..b.max(a + 1)].iter().sum::<f64>();
    let lo = sum(1, lo_end);
    let hi = sum(hi0, hi1);
    if lo <= 0.0 || hi <= 0.0 {
        return -120.0;
    }
    (10.0 * (hi / lo).log10()) as f32
}

fn percentile(values: &[f32], q: f32) -> f32 {
    if values.is_empty() {
        return -120.0;
    }
    let mut v = values.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v[(((v.len() - 1) as f32) * q.clamp(0.0, 1.0)) as usize]
}

/// 迭代 radix-2 FFT（原地）。`re.len()` 必须是 2 的幂。
fn fft_in_place(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    debug_assert!(n.is_power_of_two());
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2usize;
    while len <= n {
        let ang = -2.0 * std::f32::consts::PI / len as f32;
        let (wr, wi) = (ang.cos(), ang.sin());
        let mut i = 0usize;
        while i < n {
            let mut cr = 1.0f32;
            let mut ci = 0.0f32;
            for k in 0..len / 2 {
                let (ur, ui) = (re[i + k], im[i + k]);
                let (vr, vi) = (
                    re[i + k + len / 2] * cr - im[i + k + len / 2] * ci,
                    re[i + k + len / 2] * ci + im[i + k + len / 2] * cr,
                );
                re[i + k] = ur + vr;
                im[i + k] = ui + vi;
                re[i + k + len / 2] = ur - vr;
                im[i + k + len / 2] = ui - vi;
                let nr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = nr;
            }
            i += len;
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn norm(v: &[f32]) -> Vec<f32> {
        let m = v.iter().fold(0f32, |a, b| a.max(b.abs())).max(1e-9);
        v.iter().map(|x| x / m * 0.2).collect()
    }

    fn tones(sr: u32, secs: f32, freqs: &[f32]) -> Vec<f32> {
        let n = (sr as f32 * secs) as usize;
        let mut seed = 0x1234_5678u32;
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let t = i as f32 / sr as f32;
            let mut s = 0.0f32;
            for (k, f) in freqs.iter().enumerate() {
                s += (0.2 / (k + 1) as f32) * (2.0 * std::f32::consts::PI * f * t).sin();
            }
            // 确定性底噪（约 −60 dBFS）
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = ((seed >> 16) as f32 / 32768.0 - 1.0) * 1e-3;
            out.push(s + noise);
        }
        norm(&out)
    }

    #[test]
    fn fft_finds_the_sine_bin() {
        let n = 512;
        let sr = 16_000.0;
        let mut re: Vec<f32> = (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / sr).sin())
            .collect();
        let mut im = vec![0.0; n];
        fft_in_place(&mut re, &mut im);
        let mag: Vec<f32> = (0..n / 2).map(|k| re[k].hypot(im[k])).collect();
        let peak = (1..n / 2)
            .max_by(|a, b| mag[*a].partial_cmp(&mag[*b]).unwrap())
            .unwrap();
        let hz = peak as f32 * sr / n as f32;
        assert!((hz - 1000.0).abs() < 40.0, "peak bin = {hz} Hz");
    }

    #[test]
    fn native_48k_keeps_high_band_and_is_not_upsampled() {
        let sig = tones(
            48_000,
            1.0,
            &[300.0, 700.0, 1_500.0, 3_000.0, 14_000.0, 20_000.0],
        );
        let bw = bandwidth(&sig, 48_000);
        assert!(bw.effective_bw_hz >= 17_000, "eff={}", bw.effective_bw_hz);
        assert!(!bw.likely_upsampled);
        assert!(bw.likely_source_sr >= 44_100);
        assert!(bw.frames >= 20);
    }

    #[test]
    fn upsampled_16k_to_48k_is_flagged() {
        let sig16 = tones(16_000, 1.0, &[300.0, 700.0, 1_500.0, 3_000.0, 7_000.0]);
        let sig48 = crate::audio::resample::resample(&sig16, 16_000, 48_000);
        let bw = bandwidth(&sig48, 48_000);
        assert!(bw.effective_bw_hz <= 8_600, "eff={}", bw.effective_bw_hz);
        assert_eq!(bw.likely_source_sr, 16_000);
        assert!(bw.likely_upsampled, "band_ratio={}", bw.band_ratio_db);
        assert_eq!(bw.confidence, Confidence::High);
    }

    #[test]
    fn native_16k_is_not_upsampled() {
        let sig = tones(16_000, 1.0, &[300.0, 700.0, 1_500.0, 3_000.0, 7_000.0]);
        let bw = bandwidth(&sig, 16_000);
        assert!(bw.effective_bw_hz <= 8_000);
        assert!(!bw.likely_upsampled);
        assert_eq!(bw.likely_source_sr, 16_000);
    }

    #[test]
    fn silence_and_short_are_low_confidence() {
        let silence = vec![0f32; 16_000];
        let bw = bandwidth(&silence, 16_000);
        assert_eq!(bw.confidence, Confidence::Low);
        assert_eq!(bw.effective_bw_hz, 0);

        let short = tones(48_000, 0.05, &[1_000.0]);
        let bw = bandwidth(&short, 48_000);
        assert_eq!(bw.confidence, Confidence::Low);
        assert_eq!(bw.effective_bw_hz, 0);
    }
}
