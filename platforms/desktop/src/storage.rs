//! Where the save blob and the settings live: files on desktop,
//! `localStorage` in a browser. This only stores and returns bytes.

/// What is being stored.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    /// The game's save blob (made by the core).
    Save = 0,
    /// Desktop settings (text).
    Settings = 1,
}

/// Read a stored slot, if there is anything.
pub fn read(slot: Slot) -> Option<Vec<u8>> {
    imp::read(slot)
}

/// Store a slot (replacing the old contents).
pub fn write(slot: Slot, bytes: &[u8]) {
    imp::write(slot, bytes);
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::Slot;
    use std::path::PathBuf;

    /// `ISLET_SAVE` overrides the location (tests). Automated runs (replays,
    /// recordings, screenshots) don't touch the real save without it.
    fn path(slot: Slot) -> Option<PathBuf> {
        let file = match slot {
            Slot::Save => "save.bin",
            Slot::Settings => "settings.txt",
        };
        if let Some(p) = std::env::var_os("ISLET_SAVE") {
            // Tests: the settings go next to the given save file.
            let p = PathBuf::from(p);
            return Some(if slot == Slot::Save { p } else { p.with_file_name(file) });
        }
        let automated = ["ISLET_REPLAY", "ISLET_RECORD", "ISLET_SCREENSHOT"]
            .iter()
            .any(|v| std::env::var_os(v).is_some());
        if automated {
            return None;
        }
        data_dir().map(|d| d.join("islet").join(file))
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

    pub fn read(slot: Slot) -> Option<Vec<u8>> {
        std::fs::read(path(slot)?).ok()
    }

    pub fn write(slot: Slot, bytes: &[u8]) {
        let Some(path) = path(slot) else { return };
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
    use super::Slot;

    unsafe extern "C" {
        /// Copies up to `max` bytes of `slot` to `ptr`; returns the count, or -1.
        fn islet_storage_read(slot: u32, ptr: *mut u8, max: u32) -> i32;
        /// Stores `len` bytes from `ptr` in `slot`.
        fn islet_storage_write(slot: u32, ptr: *const u8, len: u32);
    }

    pub fn read(slot: Slot) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; 4096];
        // SAFETY: the JS side writes at most `max` bytes into our buffer.
        let n = unsafe { islet_storage_read(slot as u32, buf.as_mut_ptr(), buf.len() as u32) };
        let n = usize::try_from(n).ok()?;
        buf.truncate(n);
        Some(buf)
    }

    pub fn write(slot: Slot, bytes: &[u8]) {
        // SAFETY: the JS side only reads `len` bytes from the pointer.
        unsafe { islet_storage_write(slot as u32, bytes.as_ptr(), bytes.len() as u32) }
    }
}
