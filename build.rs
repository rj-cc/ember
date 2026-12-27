use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/ember-fire.ico");
    println!("cargo:rerun-if-changed=assets/ember.rc");
    println!("cargo:rerun-if-changed=build.rs");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let obj = out.join("ember_icon.o");
    let windres = match env::var("CARGO_CFG_TARGET_ENV").as_deref() {
        Ok("gnu") => "x86_64-w64-mingw32-windres",
        _ => "windres",
    };
    let status = Command::new(windres)
        .current_dir("assets")
        .args(["ember.rc", "-O", "coff", "-o"])
        .arg(&obj)
        .status()
        .unwrap_or_else(|e| panic!("failed to run {windres}: {e}"));
    assert!(status.success(), "{windres} failed to compile the icon resource");
    println!("cargo:rustc-link-arg-bins={}", obj.display());
}
