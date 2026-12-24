#[cfg(target_os = "macos")]
use std::{
    path::{Path, PathBuf},
    process::Command,
};

const COMMANDS: &[&str] = &[
    "register_listener",
    "remove_listener",
    "initialize",
    "get_products",
    "purchase",
    "restore_purchases",
    "get_purchase_history",
    "acknowledge_purchase",
    "consume_purchase",
    "get_product_status",
];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .ios_path("ios")
        .build();

    #[cfg(target_os = "macos")]
    {
        // Only run macOS-specific build steps when building for macOS
        if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() == "macos" {
            // Rebuild when target architecture or deployment target changes
            println!("cargo:rerun-if-env-changed=CARGO_CFG_TARGET_ARCH");
            println!("cargo:rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");

            let bridges = vec!["src/macos.rs"];
            for path in &bridges {
                println!("cargo:rerun-if-changed={path}");
            }

            println!("cargo:rerun-if-changed=macos/Sources/IapPlugin.swift");
            println!("cargo:rerun-if-changed=macos/Sources/bridging-header.h");

            swift_bridge_build::parse_bridges(bridges)
                .write_all_concatenated(swift_bridge_out_dir(), env!("CARGO_PKG_NAME"));

            compile_swift();

            println!("cargo:rustc-link-lib=static=tauri-plugin-iap");
            println!("cargo:rustc-link-search=native={}", out_dir().display());
        }
    }
}

/// Compiles the plugin's Swift sources into `OUT_DIR/libtauri-plugin-iap.a`.
///
/// This calls the compiler directly instead of `swift build`. The build system
/// `swift build` uses by default since Xcode 27 puts the library in another
/// folder and makes the `@_cdecl` functions Rust calls private to it, so the
/// link fails; the older one is deprecated. The plugin is a single module with
/// no dependencies, so it needs neither.
#[cfg(target_os = "macos")]
fn compile_swift() {
    let mut sources = Vec::new();
    collect_swift_sources(&swift_source_dir(), &mut sources);
    sources.sort();

    let mut cmd = Command::new("xcrun");

    cmd.args(["--sdk", "macosx", "swiftc"])
        .args(["-emit-library", "-static", "-parse-as-library"])
        .args(["-module-name", "tauri_plugin_iap"])
        .args(["-swift-version", "5"])
        .args(["-target", &swift_target_triple()])
        .arg("-import-objc-header")
        .arg(swift_source_dir().join("bridging-header.h"))
        .arg("-disable-bridging-pch");

    if is_release_build() {
        cmd.args(["-O", "-whole-module-optimization"]);
    } else {
        cmd.args(["-Onone", "-g"]);
    }

    cmd.arg("-o")
        .arg(out_dir().join("libtauri-plugin-iap.a"))
        .args(&sources);

    let status = cmd.status().expect("Failed to run swiftc");
    assert!(
        status.success(),
        "swiftc failed for {} ({status})",
        swift_target_triple()
    );
}

#[cfg(target_os = "macos")]
fn collect_swift_sources(dir: &Path, sources: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir).expect("Swift source folder must be readable");
    for entry in entries {
        let path = entry.expect("Swift source folder must be readable").path();
        if path.is_dir() {
            collect_swift_sources(&path, sources);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "swift")
        {
            sources.push(path);
        }
    }
}

#[cfg(target_os = "macos")]
fn out_dir() -> PathBuf {
    PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR must be set"))
}

#[cfg(target_os = "macos")]
fn swift_bridge_out_dir() -> PathBuf {
    generated_code_dir()
}

#[cfg(target_os = "macos")]
fn manifest_dir() -> PathBuf {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR must be set");
    PathBuf::from(manifest_dir)
}

#[cfg(target_os = "macos")]
fn is_release_build() -> bool {
    std::env::var("PROFILE").expect("PROFILE must be set") == "release"
}

#[cfg(target_os = "macos")]
fn swift_source_dir() -> PathBuf {
    manifest_dir().join("macos/Sources")
}

#[cfg(target_os = "macos")]
fn generated_code_dir() -> PathBuf {
    swift_source_dir().join("generated")
}

#[cfg(target_os = "macos")]
fn target_arch() -> String {
    std::env::var("CARGO_CFG_TARGET_ARCH").expect("CARGO_CFG_TARGET_ARCH must be set")
}

#[cfg(target_os = "macos")]
fn swift_arch() -> &'static str {
    match target_arch().as_str() {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        arch => panic!("Unsupported architecture for macOS: {arch}"),
    }
}

#[cfg(target_os = "macos")]
fn macos_deployment_target() -> String {
    std::env::var("MACOSX_DEPLOYMENT_TARGET").unwrap_or_else(|_| "13.0".to_string())
}

#[cfg(target_os = "macos")]
fn swift_target_triple() -> String {
    format!("{}-apple-macosx{}", swift_arch(), macos_deployment_target())
}
