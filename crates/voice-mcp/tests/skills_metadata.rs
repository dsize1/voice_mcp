//! skills/ 的门禁：技能自身的一致性 + 服务兼容区间。
//!
//! 版本语义（见 ADR-0012「版本语义」）：
//!   · `metadata.version` —— 技能**内容**版本，独立演进；只校验形态（R1）
//!   · `metadata.serviceVersion` —— 适配的服务版本区间，必须包含 `CARGO_PKG_VERSION`（R3）
//!
//! 内容变了版本没变由 `tools/check.ps1` 的 R2 检查（需要 git diff，放在单测外）。
//! 技能版本**不**等于服务版本：服务升 patch 不打扰技能，跨 minor 才要求确认区间。

use std::fs;
use std::path::{Path, PathBuf};

use semver::{Version, VersionReq};

fn skills_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills")
}

fn frontmatter(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("---")?;
    let end = rest.find("\n---")?;
    Some(rest[..end].trim_start_matches(['\r', '\n']))
}

fn field<'a>(fm: &'a str, key: &str) -> Option<&'a str> {
    fm.lines()
        .find_map(|line| line.strip_prefix(&format!("{key}:")))
        .map(|value| value.trim().trim_matches('"'))
}

/// 取 `metadata:` 块下的某个键（缩进一层）。
fn metadata_field<'a>(fm: &'a str, key: &str) -> Option<&'a str> {
    let mut in_metadata = false;
    for line in fm.lines() {
        if line.trim_start().starts_with("metadata:") {
            in_metadata = true;
            continue;
        }
        if !in_metadata {
            continue;
        }
        if !line.starts_with(' ') && !line.starts_with('\t') {
            in_metadata = false;
            continue;
        }
        if let Some(value) = line.trim_start().strip_prefix(&format!("{key}:")) {
            return Some(value.trim().trim_matches('"'));
        }
    }
    None
}

#[test]
fn every_skill_declares_a_valid_content_version_and_service_range() {
    let root = skills_root();
    let service = Version::parse(env!("CARGO_PKG_VERSION")).expect("CARGO_PKG_VERSION 应是 semver");
    let mut checked = 0;

    for entry in fs::read_dir(&root).expect("skills/ 应存在") {
        let dir = entry.expect("可读目录项").path();
        if !dir.is_dir() {
            continue;
        }
        let file = dir.join("SKILL.md");
        if !file.is_file() {
            continue;
        }
        let text = fs::read_to_string(&file).expect("SKILL.md 可读");
        let fm =
            frontmatter(&text).unwrap_or_else(|| panic!("{} 缺少 frontmatter", file.display()));

        // ---- name / description（Agent Skills 规范） ----
        let name = field(fm, "name").unwrap_or_else(|| panic!("{} 缺少 name", file.display()));
        let dir_name = dir.file_name().unwrap().to_string_lossy();
        assert_eq!(
            name,
            dir_name,
            "{} 的 name 必须与目录名一致",
            file.display()
        );
        assert!(
            name.len() <= 64
                && !name.starts_with('-')
                && !name.ends_with('-')
                && !name.contains("--")
                && name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
            "{} 的 name 不符合 Agent Skills 命名规则",
            file.display()
        );

        let description = field(fm, "description")
            .unwrap_or_else(|| panic!("{} 缺少 description", file.display()));
        assert!(
            !description.is_empty(),
            "{} 的 description 不能为空",
            file.display()
        );
        assert!(
            description.chars().count() <= 1024,
            "{} 的 description 超过 1024 字符",
            file.display()
        );

        // ---- R1：技能内容版本（独立演进，只校验形态） ----
        let version = metadata_field(fm, "version")
            .unwrap_or_else(|| panic!("{} 缺少 metadata.version", file.display()));
        Version::parse(version).unwrap_or_else(|e| {
            panic!(
                "{} 的 metadata.version 不是合法 semver（{version}）：{e}",
                file.display()
            )
        });

        // ---- R3：服务兼容区间必须覆盖当前服务版本 ----
        let range = metadata_field(fm, "serviceVersion").unwrap_or_else(|| {
            panic!(
                "{} 缺少 metadata.serviceVersion（例如 \"{}.{} .x\"）",
                file.display(),
                service.major,
                service.minor
            )
        });
        let req = VersionReq::parse(range).unwrap_or_else(|e| {
            panic!(
                "{} 的 metadata.serviceVersion 不是合法版本区间（{range}）：{e}",
                file.display()
            )
        });
        assert!(
            req.matches(&service),
            "{} 声明适配 {range}，但当前服务版本是 {service}。\
             服务跨 minor/major 时请确认技能是否仍适用，并更新 metadata.serviceVersion",
            file.display()
        );

        checked += 1;
    }

    assert!(checked > 0, "skills/ 下应至少有一个技能");
}
