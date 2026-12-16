//! Embeds Rune's revision and compiles the native windows in `swift/`.

use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command};

use serde::Deserialize;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Deserialize)]
struct Lockfile {
    package: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    source: Option<String>,
}

/// What `swiftc -print-target-info` says about linking its libraries.
#[derive(Deserialize)]
struct TargetInfo {
    paths: TargetPaths,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TargetPaths {
    runtime_library_paths: Vec<PathBuf>,
}

fn main() {
    if let Err(err) = build() {
        eprintln!("build.rs: {err}");
        process::exit(1);
    }
}

fn build() -> Result<()> {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rustc-env=RUNE_REV={}", locked_rune_rev(&root)?);
    compile_swift(&root.join("swift"))
}

fn locked_rune_rev(root: &Path) -> Result<String> {
    println!("cargo:rerun-if-changed=Cargo.lock");
    let path = root.join("Cargo.lock");
    let rev = fs::read_to_string(&path)
        .map_err(|err| err.to_string())
        .and_then(|text| toml::from_str::<Lockfile>(&text).map_err(|err| err.to_string()))
        .and_then(|lock| rune_rev(&lock));
    rev.map_err(|err| format!("{}: {err}", path.display()).into())
}

/// Compiles `swift/` into a static library and links it (WA-009). The objects
/// name the frameworks they need; only where Swift's own libraries live has to
/// be passed on.
fn compile_swift(sources: &Path) -> Result<()> {
    println!("cargo:rerun-if-changed={}", sources.display());
    println!("cargo:rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
    let arch = match env::var("CARGO_CFG_TARGET_ARCH")?.as_str() {
        "aarch64" => "arm64".to_owned(),
        arch => arch.to_owned(),
    };
    let target = format!(
        "{arch}-apple-macosx{}",
        env::var("MACOSX_DEPLOYMENT_TARGET")?
    );
    let out = PathBuf::from(env::var("OUT_DIR")?);
    let mut files = fs::read_dir(sources)?
        .map(|entry| Ok(entry?.path()))
        .collect::<Result<Vec<_>>>()?;
    files.retain(|file| {
        file.extension()
            .is_some_and(|extension| extension == "swift")
    });
    files.sort();

    let optimize = if env::var("PROFILE")? == "release" {
        "-O"
    } else {
        "-Onone"
    };
    run(swiftc(&target)
        .args(["-emit-library", "-static", "-parse-as-library"])
        .args([
            "-module-name",
            "MacbarWindows",
            "-whole-module-optimization",
        ])
        .args(["-swift-version", "6", "-default-isolation", "MainActor"])
        .args(["-warnings-as-errors", optimize, "-o"])
        .arg(out.join("libmacbar_windows.a"))
        .args(files))?;
    let info: TargetInfo =
        serde_json::from_slice(&run(swiftc(&target).arg("-print-target-info"))?)?;
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=macbar_windows");
    for path in info.paths.runtime_library_paths {
        println!("cargo:rustc-link-search=native={}", path.display());
    }
    Ok(())
}

fn swiftc(target: &str) -> Command {
    let mut command = Command::new("/usr/bin/xcrun");
    command.args(["--sdk", "macosx", "swiftc", "-target", target]);
    command
}

/// The command's output, or an error with what it printed.
fn run(command: &mut Command) -> Result<Vec<u8>> {
    let output = command.output()?;
    if !output.status.success() {
        let printed = String::from_utf8_lossy(&output.stderr);
        return Err(format!("{command:?} failed: {}\n{printed}", output.status).into());
    }
    Ok(output.stdout)
}

/// Cargo exposes no dependency revision to a build script (WA-007), so read
/// the `rev=` from the lock's `rune` package git source.
fn rune_rev(lock: &Lockfile) -> std::result::Result<String, String> {
    let Some(package) = lock.package.iter().find(|package| package.name == "rune") else {
        return Err("has no rune package".to_owned());
    };
    let Some(source) = package.source.as_deref() else {
        return Err("rune package has no source".to_owned());
    };
    let Some((_, rest)) = source.split_once("rev=") else {
        return Err(format!("rune package source has no rev: {source}"));
    };
    let rev = rest.split(['&', '#']).next().unwrap_or(rest);
    if rev.len() != 40 || !rev.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!(
            "rune package source has an invalid rev {rev:?}: {source}"
        ));
    }
    Ok(rev.to_owned())
}
