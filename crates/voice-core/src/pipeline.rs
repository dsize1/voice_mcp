//! 评测编排（B3）：把 MCP / CLI / Web 共用的「取参考→选基线→assess」抽成一处。
//!
//! 这里**不做**解码、不写留证：解码由调用方做（`audio::load_16k`），
//! 留证目录属于调用方（MCP/CLI/新项目各自决定）。只统一“参考文本与基线怎么选”，
//! 避免同一个 `bank_id` 在不同入口给出不同结论。

use std::path::Path;

use anyhow::{Result, anyhow};

use crate::assess::Assessment;
use crate::bank::{self, BankReference};
use crate::engine::Engines;

/// 一次评测的输入选项（对应 `assess` 的参考/基线相关参数）。
pub struct AssessSpec<'a> {
    /// 显式参考文本；**优先于** `bank_id` 带来的文本
    pub reference: Option<&'a str>,
    /// 素材库 id（自动填参考文本；native 时用真人切片当基线）
    pub bank_id: Option<&'a str>,
    pub lang: &'a str,
    pub engine: Option<&'a str>,
    pub with_gop: bool,
    pub with_prosody: bool,
    pub cross_check: bool,
    /// 是否允许用 TTS 合成基线（有真人 `baseline_audio` 时会被强制关掉）
    pub baseline_tts: bool,
    /// 参考音路径（韵律 DTW / 外部示范）
    pub reference_audio: Option<&'a str>,
}

/// 参考文本/基线的解析结果（单独暴露，便于无模型测试与调用方打印提示）。
#[derive(Debug, Clone)]
pub struct Resolved {
    pub reference: Option<String>,
    pub bank_ref: Option<BankReference>,
    pub baseline_audio: Option<String>,
    pub baseline_tts: bool,
}

pub struct PreparedAssess {
    pub assessment: Assessment,
    pub resolved: Resolved,
}

/// 解析 `bank_id` / 显式参考 / 基线。纯逻辑，不加载模型；找不到素材 id 时报错。
pub fn resolve(home: &Path, spec: &AssessSpec<'_>) -> Result<Resolved> {
    let bank_ref = match spec.bank_id {
        Some(id) => match bank::reference_for(home, id)? {
            Some(r) => Some(r),
            None => return Err(anyhow!("素材库里没有 id={id}（先跑 bank list）")),
        },
        None => None,
    };
    let reference = spec
        .reference
        .map(str::to_string)
        .or_else(|| bank_ref.as_ref().map(|r| r.text.clone()));
    let baseline_audio = bank_ref.as_ref().and_then(|r| r.native_audio.clone());
    let baseline_tts = spec.baseline_tts && baseline_audio.is_none();
    Ok(Resolved {
        reference,
        bank_ref,
        baseline_audio,
        baseline_tts,
    })
}

/// 统一的评测入口：`resolve` + `assess::assess`。
///
/// `samples` 必须是 **16 kHz**（`audio::load_16k` 的产物）；`source_sr` 传原始采样率，
/// 否则 `band_limited` 会判错、GOP 会被误跳过。
pub fn assess(
    engines: &Engines,
    samples: &[f32],
    sample_rate: u32,
    source_sr: u32,
    home: &Path,
    spec: &AssessSpec<'_>,
) -> Result<PreparedAssess> {
    let resolved = resolve(home, spec)?;
    let assessment = crate::assess::assess(
        engines,
        crate::AssessRequest {
            samples,
            sample_rate,
            lang: spec.lang,
            engine: spec.engine,
            reference: resolved.reference.as_deref(),
            source_sr: Some(source_sr),
            with_gop: spec.with_gop,
            baseline_tts: resolved.baseline_tts,
            with_prosody: spec.with_prosody,
            cross_check: spec.cross_check,
            baseline_audio: resolved.baseline_audio.as_deref(),
            reference_audio: spec.reference_audio,
        },
    )?;
    Ok(PreparedAssess {
        assessment,
        resolved,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn write_bank(home: &Path) {
        std::fs::create_dir_all(home.join("bank")).unwrap();
        std::fs::create_dir_all(home.join("nce1")).unwrap();
        std::fs::write(home.join("nce1/a.wav"), b"x").unwrap();
        let rows = [
            json!({
                "id": "nce1/001/001", "corpus": "nce", "kind": "read_aloud",
                "ref_audio": "native", "book": "NCE1", "lesson": "001", "seq": 1,
                "text": "Lesson 1 Excuse me!", "zh": "你好", "t0": 0.0, "t1": 3.0,
                "dur": 3.0, "words": 4, "wpm": 80.0, "level": 1,
                "src": "nce1/a.wav", "ref_slow": null,
                "quality": {"line_sim":1.0,"asr":"sense-voice","band_limited":false,"lrc_fit_scale":1.0,"speech_ratio":0.8},
                "tags": [], "text_source": "lrc"
            }),
            json!({
                "id": "ielts/custom/p1", "corpus": "ielts", "kind": "prompt",
                "ref_audio": "tts", "book": "IELTS", "lesson": "custom", "seq": 2,
                "text": "Where is your hometown?", "zh": "", "t0": 0.0, "t1": 0.0,
                "dur": 0.0, "words": 5, "wpm": 0.0, "level": 2,
                "src": "", "ref_slow": null,
                "quality": {"line_sim":0.0,"asr":"none","band_limited":false,"lrc_fit_scale":1.0,"speech_ratio":0.0},
                "tags": [], "text_source": "book"
            }),
        ];
        let body = rows
            .iter()
            .map(|r| r.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(home.join("bank/index.jsonl"), body).unwrap();
    }

    fn spec<'a>(reference: Option<&'a str>, bank_id: Option<&'a str>) -> AssessSpec<'a> {
        AssessSpec {
            reference,
            bank_id,
            lang: "en",
            engine: None,
            with_gop: false,
            with_prosody: false,
            cross_check: false,
            baseline_tts: false,
            reference_audio: None,
        }
    }

    #[test]
    fn native_bank_uses_native_baseline_and_bank_text() {
        let dir = tempfile::tempdir().unwrap();
        write_bank(dir.path());
        let r = resolve(dir.path(), &spec(None, Some("nce1/001/001"))).unwrap();
        assert_eq!(r.reference.as_deref(), Some("Lesson 1 Excuse me!"));
        assert!(r.baseline_audio.is_some());
        assert!(!r.baseline_tts, "有真人基线时不允许 TTS");
        assert_eq!(r.bank_ref.unwrap().ref_audio, "native");
    }

    #[test]
    fn explicit_reference_wins_over_bank_text() {
        let dir = tempfile::tempdir().unwrap();
        write_bank(dir.path());
        let r = resolve(dir.path(), &spec(Some("custom text"), Some("nce1/001/001"))).unwrap();
        assert_eq!(r.reference.as_deref(), Some("custom text"));
    }

    #[test]
    fn tts_bank_allows_tts_baseline_only_when_requested() {
        let dir = tempfile::tempdir().unwrap();
        write_bank(dir.path());
        let mut s = spec(None, Some("ielts/custom/p1"));
        let r = resolve(dir.path(), &s).unwrap();
        assert!(r.baseline_audio.is_none());
        assert!(!r.baseline_tts);
        s.baseline_tts = true;
        let r = resolve(dir.path(), &s).unwrap();
        assert!(r.baseline_tts);
    }

    #[test]
    fn unknown_bank_id_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        write_bank(dir.path());
        let err = resolve(dir.path(), &spec(None, Some("nce9/999/999"))).unwrap_err();
        assert!(format!("{err}").contains("素材库里没有 id="));
    }
}
