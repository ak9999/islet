//! Asset pipeline library (PLAN.md §5.2). `main.rs` is a thin command-line
//! wrapper; keeping the logic in a library lets tests call it directly.

pub mod audio;
pub mod compose;
pub mod gba;
pub mod gba_out;
pub mod generate;
pub mod image;
pub mod manifest;
pub mod maps;
pub mod ui_text;

use std::path::{Path, PathBuf};

/// Loads images from a real `assets/` directory.
pub struct DirSource {
    /// The `assets/` directory.
    pub assets: PathBuf,
}

impl generate::ImageSource for DirSource {
    fn load(&self, rel: &str) -> Result<image::Image, String> {
        image::Image::load(&self.assets.join(rel))
    }

    fn load_text(&self, rel: &str) -> Result<String, String> {
        let path = self.assets.join(rel);
        std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn load_bytes(&self, rel: &str) -> Result<Vec<u8>, String> {
        let path = self.assets.join(rel);
        std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// Read and parse a TOML file into `T`.
pub fn read_toml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}
