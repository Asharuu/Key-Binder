use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=SafeKeyBinder.exe.manifest");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let res_obj = out_dir.join("app_res.o");

    let windres = ["x86_64-w64-mingw32-windres", "llvm-windres", "windres"]
        .iter()
        .find(|bin| Command::new(bin).arg("--version").output().is_ok())
        .copied();

    if let Some(bin) = windres {
        let status = Command::new(bin)
            .args([
                "-i",
                "assets/app.rc",
                "-O",
                "coff",
                "-o",
                res_obj.to_str().unwrap(),
            ])
            .status();

        if matches!(status, Ok(s) if s.success()) {
            println!("cargo:rustc-link-arg={}", res_obj.display());
        } else {
            println!("cargo:warning=windres gagal mengompilasi resource ikon.");
        }
    } else {
        println!("cargo:warning=windres tidak ditemukan; ikon .exe dilewati.");
    }
}
