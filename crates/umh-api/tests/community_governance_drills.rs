//! Community Governance, Internationalization & Security Program Drills.
//!
//! Governed by: FR-ADM-001, FR-ADM-002, NFR-SEC-001, NFR-QA-001, UMH-ARCH-BASELINE-V1.0

#![forbid(unsafe_code)]

use serde_json::Value;
use std::fs;
use std::path::Path;
use umh_core::i18n::I18nEngine;

#[test]
fn drill_1_i18n_translation_and_catalog_resolution() {
    let engine = I18nEngine::new();

    // 1. English default system messages
    let msg_en = engine.translate(
        "en-US",
        "system.storage_root_online",
        &[("name", "FastNVMe")],
    );
    assert_eq!(msg_en, "Storage root 'FastNVMe' is mounted and online.");

    // 2. Spanish translation
    let msg_es = engine.translate(
        "es-ES",
        "system.storage_root_online",
        &[("name", "DiscoRapido")],
    );
    assert_eq!(
        msg_es,
        "La raíz de almacenamiento 'DiscoRapido' está montada y en línea."
    );

    // 3. German translation
    let msg_de = engine.translate(
        "de-DE",
        "system.device_paired",
        &[("device", "Wohnzimmer TV")],
    );
    assert_eq!(msg_de, "Gerät 'Wohnzimmer TV' wurde erfolgreich gekoppelt.");

    // 4. Japanese translation
    let msg_ja = engine.translate("ja-JP", "system.ready", &[]);
    assert!(msg_ja.contains("オンラインで準備完了です"));

    // 5. Pluralization
    let zero = engine.translate_plural("en-US", "media.movies_count", 0, &[]);
    assert_eq!(zero, "No movies in library");
    let one = engine.translate_plural("en-US", "media.movies_count", 1, &[]);
    assert_eq!(one, "1 movie in library");
    let many = engine.translate_plural("en-US", "media.movies_count", 15, &[]);
    assert_eq!(many, "15 movies in library");

    // 6. Fallback cascade
    let fallback = engine.translate("es-AR", "system.ready", &[]);
    assert!(!fallback.is_empty());
}

#[test]
fn drill_2_spdx_sbom_schema_and_package_integrity() {
    let sbom_path = Path::new("../../SPDX-2.3-SBOM.json");
    assert!(sbom_path.exists(), "SPDX-2.3-SBOM.json must exist in root");

    let content = fs::read_to_string(sbom_path).expect("Read SBOM file");
    let sbom: Value = serde_json::from_str(&content).expect("Valid JSON SBOM");

    assert_eq!(sbom["spdxVersion"], "SPDX-2.3");
    assert_eq!(sbom["dataLicense"], "CC0-1.0");
    assert_eq!(sbom["SPDXID"], "SPDXRef-DOCUMENT");

    let packages = sbom["packages"].as_array().expect("Packages array");
    assert!(packages.len() >= 20, "At least 20 packages in SBOM");

    let pkg_names: Vec<&str> = packages.iter().filter_map(|p| p["name"].as_str()).collect();

    assert!(pkg_names.contains(&"universalmediahub"));
    assert!(pkg_names.contains(&"umh-core"));
    assert!(pkg_names.contains(&"umh-crypto"));
    assert!(pkg_names.contains(&"umh-storage"));
    assert!(pkg_names.contains(&"umh-api"));
    assert!(pkg_names.contains(&"umh-sdk"));
    assert!(pkg_names.contains(&"umh-pdk"));
    assert!(pkg_names.contains(&"umh-cli"));
    assert!(pkg_names.contains(&"@universalmediahub/sdk"));
    assert!(pkg_names.contains(&"universalmediahub-py"));
}

#[test]
fn drill_3_governance_and_security_documentation_presence() {
    let gov_files = [
        "../../GOVERNANCE.md",
        "../../CODE_OF_CONDUCT.md",
        "../../CONTRIBUTING.md",
        "../../SECURITY.md",
        "../../NOTICE.md",
        "../../.github/pull_request_template.md",
        "../../.github/dependabot.yml",
    ];

    for file in &gov_files {
        let p = Path::new(file);
        assert!(p.exists(), "Required file '{file}' must exist");
        let content = fs::read_to_string(p).expect("Read file");
        assert!(
            !content.trim().is_empty(),
            "File '{file}' must not be empty"
        );
    }
}

#[test]
fn drill_4_rfc_catalog_and_template_structure() {
    let rfc_readme = Path::new("../../docs/rfcs/README.md");
    let rfc_template = Path::new("../../docs/rfcs/RFC_TEMPLATE.md");
    let rfc_0001 = Path::new("../../docs/rfcs/0001-core-architecture-and-extensibility.md");

    assert!(rfc_readme.exists());
    assert!(rfc_template.exists());
    assert!(rfc_0001.exists());

    let rfc_0001_content = fs::read_to_string(rfc_0001).expect("Read RFC 0001");
    assert!(rfc_0001_content.contains("RFC 0001:"));
    assert!(rfc_0001_content.contains("IMPLEMENTED"));
}

#[test]
fn drill_5_troubleshooting_and_faq_documentation() {
    let ts_path = Path::new("../../docs/support/TROUBLESHOOTING.md");
    let faq_path = Path::new("../../docs/support/FAQ.md");

    assert!(ts_path.exists());
    assert!(faq_path.exists());

    let ts_content = fs::read_to_string(ts_path).expect("Read troubleshooting guide");
    assert!(ts_content.contains("EADDRINUSE"));
    assert!(ts_content.contains("Storage Root"));
    assert!(ts_content.contains("Transcoding"));
    assert!(ts_content.contains("Relay"));
    assert!(ts_content.contains("Lockout"));

    let faq_content = fs::read_to_string(faq_path).expect("Read FAQ");
    assert!(faq_content.contains("Plex"));
    assert!(faq_content.contains("Hardware"));
    assert!(faq_content.contains("Direct Play"));
}
