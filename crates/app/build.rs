//! Puts the manifest into the .exe: Windows' present-day controls, no administrator, sharp at every scaling.

use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=app.rc");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let here = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", here.join("app.manifest").display());
        // The linker would otherwise add its own, saying the same about rights.
        println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:NO");
    } else {
        let object = PathBuf::from(env::var_os("OUT_DIR").unwrap_or_default()).join("app.res.o");
        let made = Command::new("x86_64-w64-mingw32-windres").current_dir(&here).arg("app.rc").arg(&object).status();
        if made.is_ok_and(|s| s.success()) {
            println!("cargo:rustc-link-arg-bins={}", object.display());
        } else {
            println!("cargo:warning=windres not found: the program will have old-fashioned controls");
        }
    }
}
