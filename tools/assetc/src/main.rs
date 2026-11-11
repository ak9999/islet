//! Asset pipeline (PLAN.md §5.2). Implemented in M2; for now it only checks
//! that it is run from the repository root so `cargo xtask assets` is wired up.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    if !Path::new("assets").is_dir() {
        eprintln!("assetc: run from the repository root (no ./assets directory found)");
        return ExitCode::FAILURE;
    }
    println!("assetc: nothing to convert yet (pipeline arrives in M2)");
    ExitCode::SUCCESS
}
