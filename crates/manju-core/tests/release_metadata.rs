use std::fs;
use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    // CARGO_MANIFEST_DIR is <root>/crates/manju-core
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn test_version_consistency_across_cargo_package_and_tauri_config() {
    let root = workspace_root();

    let pkg_raw = fs::read_to_string(root.join("package.json")).expect("read package.json");
    let pkg_json: serde_json::Value = serde_json::from_str(&pkg_raw).expect("parse package.json");
    let pkg_version = pkg_json["version"].as_str().expect("package.json version");

    let tauri_raw = fs::read_to_string(root.join("src-tauri/tauri.conf.json"))
        .expect("read src-tauri/tauri.conf.json");
    let tauri_json: serde_json::Value =
        serde_json::from_str(&tauri_raw).expect("parse tauri.conf.json");
    let tauri_version = tauri_json["version"]
        .as_str()
        .expect("tauri.conf.json version");

    let cargo_version = env!("CARGO_PKG_VERSION");

    assert_eq!(
        cargo_version, pkg_version,
        "Cargo.toml workspace version must match package.json"
    );
    assert_eq!(
        tauri_version, pkg_version,
        "src-tauri/tauri.conf.json version must match package.json"
    );
}

#[test]
fn test_changelog_has_verified_v1_checksum_and_no_placeholders() {
    let root = workspace_root();
    let changelog = fs::read_to_string(root.join("CHANGELOG.md")).expect("read CHANGELOG.md");

    assert!(
        changelog.contains("5a43bdb45861baa4c438a3ab1c3399ae476905bb179819aa9fab5be21da87b57"),
        "CHANGELOG.md should record the verified v1.0.0 NSIS installer SHA-256"
    );
    assert!(
        !changelog.contains("$hash"),
        "CHANGELOG.md must not contain unexpanded $hash placeholders"
    );
}
