use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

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
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=assets/icon_64.rgba");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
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
        println!("cargo:rustc-link-arg-bin=wa-desktop-rust={}", obj_path.display());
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
        println!("cargo:rustc-link-arg-bin=wa-desktop-rust={}", res_path.display());
    }
}
