//! Build script (runs on the build machine before compiling this crate).
//!
//! macroquad's Linux audio links against ALSA with `-lasound`, which needs the
//! file `libasound.so`. That file comes from the ALSA *development* package
//! (`alsa-lib-devel` / `libasound2-dev`); the library itself
//! (`libasound.so.2`) is on every Linux desktop. If only the library is
//! present, we make a `libasound.so` symlink to it inside cargo's own output
//! directory and point the linker there. Nothing outside `target/` changes.
//! See docs/DECISIONS.md D-030.

use std::path::Path;

const LIB_DIRS: [&str; 5] =
    ["/usr/lib64", "/usr/lib/x86_64-linux-gnu", "/usr/lib/aarch64-linux-gnu", "/usr/lib", "/lib64"];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // Only when building *for* Linux (not the Windows or browser builds).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }
    if LIB_DIRS.iter().any(|d| Path::new(d).join("libasound.so").exists()) {
        return; // the dev package is installed: nothing to do
    }
    let Some(runtime) =
        LIB_DIRS.iter().map(|d| Path::new(d).join("libasound.so.2")).find(|p| p.exists())
    else {
        println!("cargo:warning=ALSA (libasound.so.2) not found; audio will fail to link");
        return;
    };
    let Ok(out) = std::env::var("OUT_DIR") else { return };
    let link = Path::new(&out).join("libasound.so");
    let _ = std::fs::remove_file(&link);
    #[cfg(unix)]
    if std::os::unix::fs::symlink(&runtime, &link).is_ok() {
        println!("cargo:rustc-link-search=native={out}");
    }
}
