use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/plastiline.rc");
    println!("cargo:rerun-if-changed=assets/plastiline.ico");
    println!("cargo:rerun-if-changed=assets/icon_256.png");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let rc_file = manifest_dir.join("assets").join("plastiline.rc");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let res_file = out_dir.join("plastiline.res");

    let rc_bin = find_rc_exe();
    let status = Command::new(&rc_bin)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_file)
        .arg(&rc_file)
        .status();

    match status {
        Ok(s) if s.success() => {
            println!("cargo:rustc-link-arg-bin=plastiline={}", res_file.display());
        }
        Ok(s) => {
            panic!("rc.exe failed with exit code {:?} (using {:?})", s.code(), rc_bin);
        }
        Err(e) => {
            panic!(
                "Failed to run Windows Resource Compiler ({:?}): {}. Ensure Windows SDK (rc.exe) is installed.",
                rc_bin, e
            );
        }
    }
}

fn find_rc_exe() -> PathBuf {
    // 1. Prefer rc.exe already on PATH (e.g. inside vcvars64.bat)
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return PathBuf::from("rc.exe");
    }
    // 2. Fallback: search standard Windows 10/11 SDK locations
    let kits_bin = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(&kits_bin) {
        let mut versions: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        for dir in versions.into_iter().rev() {
            let candidate = dir.join("x64").join("rc.exe");
            if candidate.exists() {
                return candidate;
            }
        }
    }
    PathBuf::from("rc.exe")
}
