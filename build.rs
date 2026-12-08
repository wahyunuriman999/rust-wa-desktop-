use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=assets/icon_64.rgba");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let rc_path = manifest_dir.join("assets").join("app.rc");
    let obj_path = out_dir.join("app_icon.o");

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "gnu" {
        let status = Command::new("windres")
            .args([
                "-I",
                &manifest_dir.join("assets").to_string_lossy(),
                "-O",
                "coff",
                &rc_path.to_string_lossy(),
                "-o",
                &obj_path.to_string_lossy(),
            ])
            .status();
        if let Ok(st) = status {
            if st.success() {
                // Pass .o directly as a link arg so ld keeps the .rsrc icon section intact.
                println!("cargo:rustc-link-arg={}", obj_path.display());
            }
        }
    } else if target_env == "msvc" {
        let res_path = out_dir.join("app_icon.res");
        let status = Command::new("rc.exe")
            .args([
                "/fo",
                &res_path.to_string_lossy(),
                &rc_path.to_string_lossy(),
            ])
            .status();
        if let Ok(st) = status {
            if st.success() {
                println!("cargo:rustc-link-arg={}", res_path.display());
            }
        }
    }
}
