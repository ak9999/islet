//! `cargo xtask <command>`: project build helper (PLAN.md §7).
//!
//! The "xtask" pattern is a plain Rust program in the workspace used instead
//! of shell scripts/Makefiles, so it works the same on every OS. Run
//! `cargo xtask help` for the list of commands.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// Every step returns `Ok(())` or a human-readable error message.
type Result<T = ()> = std::result::Result<T, String>;

const HELP: &str = "\
usage: cargo xtask <command> [options]

commands:
  check            fmt, clippy, tests, no_std build, wasm build, GBA build
  assets [--compose]
                   validate assets and regenerate data (tools/assetc);
                   --compose first rebuilds assets/src from the vendor packs
  run [args..]     run the desktop build (args go to the game)
  web [--no-serve] build the browser version into dist/web/ and serve it on :8080
  windows [--run]  cross-compile the Windows .exe and zip it into dist/
  gba              build the GBA ROM into dist/islet.gba
  gba-run          build the GBA ROM and open it in mGBA
  gba-replay       play the golden replay in mGBA and compare its state hash
  gba-snapshot TICK OUT.png [WAIT_SECONDS] [--demo-fight|--demo-talk|--demo-dungeon|--demo-continue]
                   run the M3 tour (or M5 fight) on the GBA (in mGBA), freeze at
                   TICK and save the screen rebuilt from video memory
  dist             build every release artifact that can be made on Linux
";

const WASM_TARGET: &str = "wasm32-unknown-unknown";
const WINDOWS_TARGET: &str = "x86_64-pc-windows-gnu";
const NO_STD_TARGET: &str = "thumbv6m-none-eabi";
const GBA_TARGET: &str = "thumbv4t-none-eabi";
const WINE_FLATPAK: &str = "org.winehq.Wine";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let (cmd, rest) = match args.split_first() {
        Some((c, r)) => (c.as_str(), r),
        None => ("help", &[][..]),
    };
    let root = workspace_root();
    if let Err(e) = env::set_current_dir(&root) {
        eprintln!("xtask: cannot enter {}: {e}", root.display());
        return ExitCode::FAILURE;
    }

    let result = match cmd {
        "check" => check(),
        "assets" => assets(rest.iter().any(|a| a == "--compose")),
        "run" => run_desktop(rest),
        "web" => web(!rest.iter().any(|a| a == "--no-serve")),
        "windows" => windows(rest.iter().any(|a| a == "--run")),
        "gba" => gba().map(|_| ()),
        "gba-run" => gba_run(),
        "gba-replay" => gba_replay(),
        "gba-snapshot" => gba_snapshot(rest),
        "dist" => dist(),
        "help" | "-h" | "--help" => {
            print!("{HELP}");
            Ok(())
        }
        other => Err(format!("unknown command `{other}`\n\n{HELP}")),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("\nxtask {cmd}: FAILED: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The repository root: the parent of this crate's directory.
fn workspace_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().map(Path::to_path_buf).unwrap_or(manifest)
}

// ---------------------------------------------------------------- commands

fn check() -> Result {
    step("rustfmt (workspace)")?;
    cargo(&["fmt", "--all", "--check"])?;

    step("generated asset files are up to date")?;
    cargo(&["run", "--quiet", "-p", "assetc", "--", "check"])?;

    step("clippy (native, -D warnings)")?;
    cargo(&["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"])?;

    step("tests")?;
    cargo(&["test", "--workspace"])?;

    step(&format!("no_std build of core crates ({NO_STD_TARGET})"))?;
    cargo(&["build", "-p", "game-core", "-p", "game-data", "--target", NO_STD_TARGET])?;

    step(&format!("clippy + build desktop for the web ({WASM_TARGET})"))?;
    cargo(&["clippy", "-p", "islet-desktop", "--target", WASM_TARGET, "--", "-D", "warnings"])?;
    cargo(&["build", "-p", "islet-desktop", "--target", WASM_TARGET])?;

    step("GBA: rustfmt, clippy, release build (nightly)")?;
    gba_cargo(&["fmt", "--check"])?;
    gba_cargo(&["clippy", "--release", "--all-features", "--", "-D", "warnings"])?;
    gba_cargo(&["build", "--release"])?;

    println!("\nxtask check: all checks passed");
    Ok(())
}

fn assets(compose: bool) -> Result {
    if compose {
        if !Path::new("assets/vendor/ninja_adventure/LICENSE.txt").is_file() {
            return Err("--compose needs the vendor packs; see assets/vendor/README.md".into());
        }
        cargo(&["run", "--quiet", "-p", "assetc", "--", "compose"])?;
    }
    cargo(&["run", "--quiet", "-p", "assetc", "--", "build"])
}

fn run_desktop(args: &[String]) -> Result {
    let mut a = vec!["run", "-p", "islet-desktop", "--"];
    a.extend(args.iter().map(String::as_str));
    cargo(&a)
}

fn web(serve: bool) -> Result {
    step("building wasm (release)")?;
    cargo(&["build", "--release", "-p", "islet-desktop", "--target", WASM_TARGET])?;

    let out = Path::new("dist/web");
    recreate_dir(out)?;
    copy(format!("target/{WASM_TARGET}/release/islet.wasm"), &out.join("islet.wasm"))?;
    for f in ["index.html", "mq_js_bundle.js", "save.js"] {
        copy(format!("platforms/desktop/web/{f}"), &out.join(f))?;
    }
    println!("web build written to {}", out.display());

    if serve {
        println!("serving on http://localhost:8080 (Ctrl+C to stop)");
        run(Command::new("python3").args(["-m", "http.server", "-d", "dist/web", "8080"]))?;
    }
    Ok(())
}

fn windows(smoke_run: bool) -> Result {
    // Cross-linking for Windows needs a MinGW-compatible linker. We use zig
    // (via cargo-zigbuild) because it installs without root; a system MinGW
    // (`x86_64-w64-mingw32-gcc`) works too. See docs/DECISIONS.md D-005.
    step(&format!("cross-compiling for Windows ({WINDOWS_TARGET})"))?;
    let build = ["--release", "-p", "islet-desktop", "--target", WINDOWS_TARGET];
    if have("x86_64-w64-mingw32-gcc") {
        let mut a = vec!["build"];
        a.extend(build);
        cargo(&a)?;
    } else if have("cargo-zigbuild") {
        let mut a = vec!["zigbuild"];
        a.extend(build);
        cargo(&a)?;
    } else {
        return Err("no Windows linker found. Install one of:\n  \
             cargo install cargo-zigbuild && python3 -m pip install --user ziglang\n  \
             (or the system package mingw64-gcc / mingw-w64)"
            .into());
    }

    let stage = Path::new("dist/windows/islet");
    recreate_dir(stage)?;
    let exe = stage.join("islet.exe");
    copy(format!("target/{WINDOWS_TARGET}/release/islet.exe"), &exe)?;
    copy("docs/CREDITS.md", &stage.join("CREDITS.md"))?;
    let zip = Path::new("dist/islet-windows-x86_64.zip");
    remove_file_if_exists(zip)?;
    run(Command::new("python3").args(["-m", "zipfile", "-c"]).arg(zip).arg(stage))?;
    println!("wrote {}", zip.display());

    if smoke_run {
        step("smoke-running under Wine (screenshot after 10 frames)")?;
        let dist = fs::canonicalize("dist").map_err(io_err("dist"))?;
        let shot = dist.join("windows-smoke.png");
        remove_file_if_exists(&shot)?;
        let exe = fs::canonicalize(&exe).map_err(io_err(&exe))?;
        // Inside Wine, drive Z: is the Linux root directory.
        let win_shot = format!("Z:{}", shot.display()).replace('/', "\\");
        let mut cmd = if have("wine") {
            let mut c = Command::new("wine");
            c.env("ISLET_SCREENSHOT", &win_shot);
            c
        } else if have("flatpak") && run_quiet(Command::new("flatpak").args(["info", WINE_FLATPAK]))
        {
            let mut c = Command::new("flatpak");
            c.args(["run", "--branch=stable-26.08"])
                .arg(format!("--filesystem={}", dist.display()))
                .arg(format!("--env=ISLET_SCREENSHOT={win_shot}"))
                .arg(WINE_FLATPAK);
            c
        } else {
            return Err(format!(
                "Wine not found. Install it without root via \
                 `flatpak install --user flathub {WINE_FLATPAK}//stable-26.08`"
            ));
        };
        run(cmd.arg(&exe))?;
        if !shot.is_file() {
            return Err(format!("the game ran but did not write {}", shot.display()));
        }
        println!("Wine run OK, screenshot: {}", shot.display());
    }
    Ok(())
}

/// Builds the release ROM into dist/islet.gba and returns its path.
fn gba() -> Result<PathBuf> {
    build_rom(&[], Path::new("dist/islet.gba"))
}

/// Builds the GBA crate with the given cargo features and fixes the header.
fn build_rom(features: &[&str], rom: &Path) -> Result<PathBuf> {
    step("building GBA ROM (nightly, release)")?;
    let joined = features.join(",");
    let mut args = vec!["build", "--release"];
    if !features.is_empty() {
        args.extend(["--features", joined.as_str()]);
    }
    gba_cargo(&args)?;
    if !have("agb-gbafix") {
        return Err("`agb-gbafix` not found: run `cargo install agb-gbafix`".into());
    }
    if let Some(dir) = rom.parent() {
        fs::create_dir_all(dir).map_err(io_err(dir))?;
    }
    run(Command::new("agb-gbafix")
        .arg(format!("platforms/gba/target/{GBA_TARGET}/release/islet-gba"))
        .arg("-o")
        .arg(rom))?;
    println!("wrote {}", rom.display());
    fs::canonicalize(rom).map_err(io_err(rom))
}

/// An mGBA command that prints `agb::println!` output to stdout.
fn mgba_command() -> Result<Command> {
    // Prefer an explicit choice, then a native mGBA, then the Flatpak.
    let mut cmd = if let Ok(m) = env::var("MGBA") {
        Command::new(m)
    } else if have("mgba-qt") {
        Command::new("mgba-qt")
    } else if have("mgba") {
        Command::new("mgba")
    } else if have("flatpak") && run_quiet(Command::new("flatpak").args(["info", "io.mgba.mGBA"])) {
        let mut c = Command::new("flatpak");
        c.args(["run", "--filesystem=host", "io.mgba.mGBA"]);
        c
    } else {
        return Err("mGBA not found. Install it (`flatpak install --user flathub io.mgba.mGBA`, \
             or your distro's mgba-qt) or set MGBA=/path/to/emulator"
            .into());
    };
    cmd.args(["-C", "logToStdout=1", "-C", "logLevel.gba.debug=127"]);
    Ok(cmd)
}

fn gba_run() -> Result {
    let rom = gba()?;
    run(mgba_command()?.arg(rom))
}

/// Runs every golden replay on the GBA (in mGBA) and checks each state hash
/// matches the one the desktop tests recorded: proves the ARM build
/// simulates bit-for-bit like x86.
fn gba_replay() -> Result {
    use std::io::{BufRead, BufReader};
    use std::sync::mpsc;
    use std::time::Duration;

    let names = ["m1_walk", "m3_tour", "m5_fight", "m6_talk", "m7_dungeon"];
    let mut expected = Vec::new();
    for name in names {
        let path = format!("crates/game-core/tests/replays/{name}.replay");
        let text = fs::read_to_string(&path).map_err(io_err(&path))?;
        let hash = text
            .lines()
            .find_map(|l| l.strip_prefix("#! hash "))
            .map(|h| h.trim().to_owned())
            .ok_or_else(|| format!("{path} has no `#! hash` line"))?;
        expected.push((name, hash));
    }

    let rom = build_rom(&["replay-check"], Path::new("target/gba-replay-check.gba"))?;
    step("running the replays in mGBA (window opens briefly)")?;
    let mut cmd = mgba_command()?;
    // Silent: this is a check, not a play session.
    cmd.args(["-C", "mute=1"]);
    cmd.arg(&rom).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    let mut child = cmd.spawn().map_err(|e| format!("could not start mGBA: {e}"))?;
    let stdout = child.stdout.take().ok_or("no stdout from mGBA")?;

    // Read the log on a thread so we can give up after a timeout.
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(std::result::Result::ok) {
            if line.contains("replay-check") && tx.send(line).is_err() {
                break;
            }
        }
    });
    let mut lines = Vec::new();
    while lines.len() < expected.len() {
        match rx.recv_timeout(Duration::from_secs(60)) {
            Ok(l) => lines.push(l),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();

    let mut failed = Vec::new();
    for (name, hash) in &expected {
        let line = lines.iter().find(|l| l.contains(&format!("replay-check {name}:")));
        match line {
            Some(l) if l.contains(&format!("state hash {hash}")) => {
                println!("{name}: GBA hash matches {hash}");
            }
            Some(l) => failed.push(format!("{name}: expected {hash}, GBA said: {}", l.trim())),
            None => failed.push(format!("{name}: no result from the GBA within 60 s")),
        }
    }
    if failed.is_empty() { Ok(()) } else { Err(failed.join("\n")) }
}

fn gba_snapshot(args: &[String]) -> Result {
    let demo = if args.iter().any(|a| a == "--demo-fight") {
        "fight"
    } else if args.iter().any(|a| a == "--demo-talk") {
        "talk"
    } else if args.iter().any(|a| a == "--demo-dungeon") {
        "dungeon"
    } else if args.iter().any(|a| a == "--demo-continue") {
        "continue"
    } else {
        "tour"
    };
    let args: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    let (Some(tick), Some(out)) = (args.first(), args.get(1)) else {
        return Err(
            "usage: cargo xtask gba-snapshot TICK OUT.png [WAIT_SECONDS] [--demo-fight]".into()
        );
    };
    let tick: u32 = tick.parse().map_err(|_| format!("TICK must be a number, got `{tick}`"))?;
    // The demo runs in real time; wait until well past the freeze tick.
    let wait =
        args.get(2).map_or_else(|| (u64::from(tick) / 60 + 4).to_string(), |w| w.to_string());
    step(&format!("building the demo ROM frozen at tick {tick}"))?;
    let mut cmd = Command::new("cargo");
    cmd.current_dir("platforms/gba")
        .args(["build", "--release", "--features", "replay-input"])
        .env("ISLET_FREEZE_TICK", tick.to_string())
        .env("ISLET_DEMO", demo);
    for var in
        ["RUSTUP_TOOLCHAIN", "CARGO", "RUSTC", "RUSTDOC", "RUSTC_WRAPPER", "CARGO_TARGET_DIR"]
    {
        cmd.env_remove(var);
    }
    run(&mut cmd)?;
    let rom = "target/gba-snapshot.gba";
    run(Command::new("agb-gbafix")
        .arg(format!("platforms/gba/target/{GBA_TARGET}/release/islet-gba"))
        .args(["-o", rom]))?;
    run(Command::new("python3").args([
        "-I",
        "tools/gba_snapshot.py",
        rom,
        out.as_str(),
        "--wait",
        &wait,
    ]))
}

fn dist() -> Result {
    step("Linux release build")?;
    cargo(&["build", "--release", "-p", "islet-desktop"])?;
    let stage = Path::new("dist/linux/islet");
    recreate_dir(stage)?;
    copy("target/release/islet", &stage.join("islet"))?;
    copy("docs/CREDITS.md", &stage.join("CREDITS.md"))?;
    run(Command::new("tar").args([
        "-C",
        "dist/linux",
        "-czf",
        "dist/islet-linux-x86_64.tar.gz",
        "islet",
    ]))?;

    web(false)?;
    windows(false)?;
    gba()?;
    println!("\nartifacts are in dist/ (macOS builds come from CI)");
    Ok(())
}

// ----------------------------------------------------------------- helpers

fn step(name: &str) -> Result {
    println!("\n==> {name}");
    Ok(())
}

/// Run `cargo` with the root workspace's toolchain.
fn cargo(args: &[&str]) -> Result {
    run(Command::new(cargo_bin()).args(args))
}

/// Run `cargo` inside platforms/gba. That directory has its own
/// rust-toolchain.toml (nightly); we must drop the variables that the outer
/// `cargo xtask` invocation set, or they would force the stable toolchain.
fn gba_cargo(args: &[&str]) -> Result {
    let mut cmd = Command::new("cargo");
    cmd.current_dir("platforms/gba").args(args);
    for var in
        ["RUSTUP_TOOLCHAIN", "CARGO", "RUSTC", "RUSTDOC", "RUSTC_WRAPPER", "CARGO_TARGET_DIR"]
    {
        cmd.env_remove(var);
    }
    run(&mut cmd)
}

fn cargo_bin() -> String {
    env::var("CARGO").unwrap_or_else(|_| "cargo".into())
}

fn run(cmd: &mut Command) -> Result {
    let shown = describe(cmd);
    println!("$ {shown}");
    let status = cmd.status().map_err(|e| format!("could not start `{shown}`: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("`{shown}` exited with {status}")) }
}

fn run_quiet(cmd: &mut Command) -> bool {
    cmd.stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn describe(cmd: &Command) -> String {
    let mut s = cmd.get_program().to_string_lossy().into_owned();
    for a in cmd.get_args() {
        s.push(' ');
        s.push_str(&a.to_string_lossy());
    }
    if let Some(dir) = cmd.get_current_dir() {
        s = format!("(cd {} && {s})", dir.display());
    }
    s
}

/// Is `program` on the PATH?
fn have(program: &str) -> bool {
    let Some(paths) = env::var_os("PATH") else { return false };
    env::split_paths(&paths).any(|dir| {
        let p = dir.join(program);
        p.is_file() || p.with_extension("exe").is_file()
    })
}

fn recreate_dir(dir: &Path) -> Result {
    if dir.exists() {
        fs::remove_dir_all(dir).map_err(io_err(dir))?;
    }
    fs::create_dir_all(dir).map_err(io_err(dir))
}

fn remove_file_if_exists(path: &Path) -> Result {
    match fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("{}: {e}", path.display()))
        }
        _ => Ok(()),
    }
}

fn copy(from: impl AsRef<Path>, to: &Path) -> Result {
    let from = from.as_ref();
    fs::copy(from, to)
        .map(|_| ())
        .map_err(|e| format!("copy {} -> {}: {e}", from.display(), to.display()))
}

/// Turns an `io::Error` into our error string, mentioning the path involved.
fn io_err<P: AsRef<OsStr> + ?Sized>(path: &P) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", Path::new(path).display())
}
