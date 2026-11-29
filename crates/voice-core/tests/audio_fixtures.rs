//! B5c：合成音频 fixture 的行为锁（无模型、CI 必跑）。
//!
//! 音频由 `tools/gen_fixtures.py` 生成（确定性）；期望区间在
//! `tools/fixtures/golden.json`。这里锁的是：
//! - 解码得到正确的源采样率/声道/时长；
//! - `audio::bandwidth` 的关键结论（有效带宽范围、likely_sr、是否疑似上采样、置信度）；
//! - `load_16k` 统一重采样到 16 kHz，时长不漂。

use std::path::{Path, PathBuf};

use serde_json::Value;
use voice_core::audio;

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/fixtures")
}

fn in_range(v: f32, range: &Value, what: &str, file: &str) {
    let lo = range[0].as_f64().unwrap() as f32;
    let hi = range[1].as_f64().unwrap() as f32;
    assert!(v >= lo && v <= hi, "{file}: {what}={v} 不在 [{lo}, {hi}]");
}

#[test]
fn fixtures_match_golden_and_resample_to_16k() {
    let dir = fixtures_dir();
    let raw = std::fs::read_to_string(dir.join("golden.json"))
        .expect("缺 tools/fixtures/golden.json；先跑 python tools/gen_fixtures.py");
    let golden: Value = serde_json::from_str(&raw).expect("golden.json 不是合法 JSON");
    let files = golden["files"].as_array().expect("golden.files 必须是数组");
    assert!(files.len() >= 5, "至少 5 个 fixture");

    for f in files {
        let name = f["file"].as_str().unwrap();
        let path = dir.join(name);
        assert!(
            path.is_file(),
            "缺 fixture: {name}（跑 python tools/gen_fixtures.py）"
        );

        let d = audio::decode_native(&path).unwrap_or_else(|e| panic!("{name} 解码失败: {e}"));
        let want_sr = f["source_sr"].as_u64().unwrap() as u32;
        assert_eq!(d.sample_rate, want_sr, "{name}: 源采样率");
        assert_eq!(
            d.info.source_channels,
            f["channels"].as_u64().unwrap() as u32,
            "{name}: 声道"
        );
        let want_dur = f["duration"].as_f64().unwrap() as f32;
        assert!(
            (d.info.duration - want_dur).abs() < 0.02,
            "{name}: duration={} 期望 {want_dur}",
            d.info.duration
        );
        assert_eq!(
            d.info.band_limited,
            f["band_limited"].as_bool().unwrap(),
            "{name}: band_limited"
        );
        in_range(d.info.peak_dbfs, &f["peak_dbfs"], "peak_dbfs", name);

        let bw = audio::bandwidth(&d.samples, d.sample_rate);
        in_range(
            bw.effective_bw_hz as f32,
            &f["effective_bw_hz"],
            "effective_bw_hz",
            name,
        );
        in_range(bw.band_ratio_db, &f["band_ratio_db"], "band_ratio_db", name);
        assert_eq!(
            bw.likely_source_sr,
            f["likely_source_sr"].as_u64().unwrap() as u32,
            "{name}: likely_source_sr"
        );
        assert_eq!(
            bw.likely_upsampled,
            f["likely_upsampled"].as_bool().unwrap(),
            "{name}: likely_upsampled"
        );
        let conf = serde_json::to_value(bw.confidence).unwrap();
        assert_eq!(
            conf.as_str().unwrap(),
            f["confidence"].as_str().unwrap(),
            "{name}: confidence"
        );

        // 16 k 派生：统一重采样、时长不漂
        let d16 = audio::decode_to_mono(&path, 16_000)
            .unwrap_or_else(|e| panic!("{name} 16k 重采样失败: {e}"));
        assert_eq!(d16.sample_rate, 16_000, "{name}: 派生采样率");
        assert!(
            (d16.info.duration - want_dur).abs() < 0.02,
            "{name}: 派生时长 {} 期望 {want_dur}",
            d16.info.duration
        );
    }
}
