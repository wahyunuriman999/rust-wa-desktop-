use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

const FRONTEND_MODULES: &[&str] = &[
    "pure.js",
    "selectors.js",
    "core.js",
    "vault_idb.js",
    "categorize.js",
    "smart_search.js",
    "multiselect.js",
    "palette.js",
    "bootstrap.js",
];

fn js_string_literal(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 32);
    out.push('"');
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn bundle_frontend(manifest_dir: &Path, out_dir: &Path) {
    let frontend_dir = manifest_dir.join("frontend");
    let css_path = frontend_dir.join("styles.css");
    println!("cargo:rerun-if-changed=frontend/styles.css");
    let css = std::fs::read_to_string(&css_path).expect("read frontend/styles.css");

    let mut bundle = String::with_capacity(180_000);
    bundle.push_str("// Auto-assembled from modular frontend/ sources at compile time.\n");
    bundle.push_str("// Every DOM and IndexedDB hook is strictly read-only on WhatsApp state.\n");
    bundle.push_str("(() => {\n");
    bundle.push_str("  if (window.__wadReady) return;\n");
    bundle.push_str("  window.__wadReady = true;\n");
    bundle.push_str("  const css = ");
    bundle.push_str(&js_string_literal(&css));
    bundle.push_str(";\n\n");

    for module in FRONTEND_MODULES {
        let rel = format!("frontend/{module}");
        println!("cargo:rerun-if-changed={rel}");
        let src = std::fs::read_to_string(frontend_dir.join(module))
            .unwrap_or_else(|e| panic!("failed to read {rel}: {e}"));
        bundle.push_str(&format!("\n  // === {rel} ===\n"));
        bundle.push_str(&src);
        bundle.push('\n');
    }

    bundle.push_str("})();\n");

    let dest = out_dir.join("inject.bundle.js");
    std::fs::write(&dest, bundle).expect("write OUT_DIR/inject.bundle.js");
}

fn find_rc_exe() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let entries = std::fs::read_dir(kits_bin).ok()?;
    let mut versions: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    versions.sort();
    for dir in versions.into_iter().rev() {
        let candidate = dir.join("x64").join("rc.exe");
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));

    bundle_frontend(&manifest_dir, &out_dir);

    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=assets/icon_64.rgba");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let assets_dir = manifest_dir.join("assets");
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    if target_env == "gnu" {
        let obj_path = out_dir.join("app_icon.o");
        // Run windres inside assets/ with a relative input path so spaces in USERPROFILE
        // never break windres's internal preprocessor invocation.
        let status = Command::new("windres")
            .current_dir(&assets_dir)
            .args(["-i", "app.rc", "-O", "coff", "-o"])
            .arg(&obj_path)
            .status()
            .expect("failed to execute windres");
        assert!(status.success(), "windres failed to compile assets/app.rc");
        println!(
            "cargo:rustc-link-arg-bin=wa-desktop-rust={}",
            obj_path.display()
        );
    } else if target_env == "msvc" {
        let Some(rc_exe) = find_rc_exe() else {
            println!("cargo:warning=rc.exe not found; building without embedded .ico resource");
            return;
        };
        let res_path = out_dir.join("app_icon.res");
        let status = Command::new(rc_exe)
            .current_dir(&assets_dir)
            .args(["/nologo", "/fo"])
            .arg(&res_path)
            .arg("app.rc")
            .status()
            .expect("failed to execute rc.exe");
        assert!(status.success(), "rc.exe failed to compile assets/app.rc");
        println!(
            "cargo:rustc-link-arg-bin=wa-desktop-rust={}",
            res_path.display()
        );
    }
}
