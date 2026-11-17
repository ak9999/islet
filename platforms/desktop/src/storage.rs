//! Where the save blob lives: a file on desktop, `localStorage` in a browser.
//! The core decides what's in it; this only stores and returns bytes.

/// Read the stored save, if there is one.
pub fn read() -> Option<Vec<u8>> {
    imp::read()
}

/// Store a save (replacing the old one).
pub fn write(bytes: &[u8]) {
    imp::write(bytes);
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use std::path::PathBuf;

    /// `ISLET_SAVE` overrides the location (tests). Automated runs (replays,
    /// recordings, screenshots) don't touch the real save without it.
    fn path() -> Option<PathBuf> {
        if let Some(p) = std::env::var_os("ISLET_SAVE") {
            return Some(PathBuf::from(p));
        }
        let automated = ["ISLET_REPLAY", "ISLET_RECORD", "ISLET_SCREENSHOT"]
            .iter()
            .any(|v| std::env::var_os(v).is_some());
        if automated {
            return None;
        }
        data_dir().map(|d| d.join("islet").join("save.bin"))
    }

    /// The usual per-user data folder of each OS.
    fn data_dir() -> Option<PathBuf> {
        let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
        if cfg!(windows) {
            env("APPDATA")
        } else if cfg!(target_os = "macos") {
            env("HOME").map(|h| h.join("Library/Application Support"))
        } else {
            env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local/share")))
        }
    }

    pub fn read() -> Option<Vec<u8>> {
        std::fs::read(path()?).ok()
    }

    pub fn write(bytes: &[u8]) {
        let Some(path) = path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        // Write a temporary file, then rename: a crash can't leave half a save.
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, bytes).is_ok() && std::fs::rename(&tmp, &path).is_err() {
            eprintln!("could not save to {}", path.display());
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[allow(unsafe_code)] // calling the JavaScript functions in web/save.js
mod imp {
    unsafe extern "C" {
        /// Copies up to `max` saved bytes to `ptr`; returns the count, or -1.
        fn islet_storage_read(ptr: *mut u8, max: u32) -> i32;
        /// Stores `len` bytes from `ptr`.
        fn islet_storage_write(ptr: *const u8, len: u32);
    }

    pub fn read() -> Option<Vec<u8>> {
        let mut buf = vec![0u8; 1024];
        // SAFETY: the JS side writes at most `max` bytes into our buffer.
        let n = unsafe { islet_storage_read(buf.as_mut_ptr(), buf.len() as u32) };
        let n = usize::try_from(n).ok()?;
        buf.truncate(n);
        Some(buf)
    }

    pub fn write(bytes: &[u8]) {
        // SAFETY: the JS side only reads `len` bytes from the pointer.
        unsafe { islet_storage_write(bytes.as_ptr(), bytes.len() as u32) }
    }
}
