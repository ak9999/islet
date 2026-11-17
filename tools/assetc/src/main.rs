//! `assetc`: the asset pipeline command (PLAN.md §5.2).
//!
//! ```text
//! assetc [build]   validate assets and (re)write all generated files
//! assetc check     fail if any generated file is missing or out of date
//! assetc compose   rebuild assets/src/ from the vendor packs (needs them)
//! ```
//! Run from the repository root (`cargo xtask assets` does this).

use assetc::generate::generate;
use assetc::manifest::{Compose, Manifest};
use assetc::{DirSource, compose, read_toml};
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let cmd = std::env::args().nth(1).unwrap_or_else(|| "build".into());
    let result = match cmd.as_str() {
        "build" => build(false),
        "check" => build(true),
        "compose" => run_compose(),
        other => Err(vec![format!("unknown command `{other}` (use build, check or compose)")]),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(errs) => {
            eprintln!("assetc {cmd}: {} problem(s):", errs.len());
            for e in errs {
                eprintln!("  - {e}");
            }
            ExitCode::FAILURE
        }
    }
}

fn build(check_only: bool) -> Result<(), Vec<String>> {
    let assets = Path::new("assets");
    if !assets.is_dir() {
        return Err(vec!["run from the repository root (no ./assets directory)".into()]);
    }
    let manifest: Manifest = read_toml(&assets.join("manifest.toml")).map_err(|e| vec![e])?;
    let out = generate(&manifest, &DirSource { assets: assets.into() })?;

    let mut changed = Vec::new();
    for (path, bytes) in &out.files {
        let path = Path::new(path);
        if std::fs::read(path).ok().as_deref() == Some(bytes.as_slice()) {
            continue;
        }
        changed.push(path.display().to_string());
        if !check_only {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)
                    .map_err(|e| vec![format!("{}: {e}", dir.display())])?;
            }
            std::fs::write(path, bytes).map_err(|e| vec![format!("{}: {e}", path.display())])?;
        }
    }

    print!("{}", out.summary);
    if check_only {
        if !changed.is_empty() {
            return Err(changed
                .into_iter()
                .map(|p| format!("{p} is out of date; run `cargo xtask assets` and commit"))
                .collect());
        }
        println!("all {} generated files are up to date", out.files.len());
    } else {
        println!("{} generated files, {} updated", out.files.len(), changed.len());
        for p in changed {
            println!("  wrote {p}");
        }
    }
    Ok(())
}

fn run_compose() -> Result<(), Vec<String>> {
    let assets = Path::new("assets");
    let c: Compose = read_toml(&assets.join("compose.toml")).map_err(|e| vec![e])?;
    let mut out = compose::compose(&c, &DirSource { assets: assets.into() })?;
    for f in &c.file {
        let bytes = std::fs::read(assets.join(&f.from))
            .map_err(|e| vec![format!("{}: {e}", assets.join(&f.from).display())])?;
        out.insert(f.out.clone(), bytes);
    }
    for (rel, bytes) in out {
        let path = assets.join(&rel);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| vec![format!("{}: {e}", dir.display())])?;
        }
        std::fs::write(&path, bytes).map_err(|e| vec![format!("{}: {e}", path.display())])?;
        println!("composed {}", path.display());
    }
    Ok(())
}
