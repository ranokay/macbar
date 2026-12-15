use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;

use serde::Deserialize;

#[derive(Deserialize)]
struct Lockfile {
    package: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    source: Option<String>,
}

fn main() {
    println!("cargo:rerun-if-changed=Cargo.lock");
    println!("cargo:rerun-if-changed=Cargo.toml");
    let Some(manifest_dir) = env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from) else {
        eprintln!("build.rs: CARGO_MANIFEST_DIR is unset");
        process::exit(1);
    };
    let lock_path = manifest_dir.join("Cargo.lock");
    let text = match fs::read_to_string(&lock_path) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("build.rs: cannot read {}: {err}", lock_path.display());
            process::exit(1);
        }
    };
    let lock: Lockfile = match toml::from_str(&text) {
        Ok(lock) => lock,
        Err(err) => {
            eprintln!("build.rs: cannot parse {}: {err}", lock_path.display());
            process::exit(1);
        }
    };
    let rev = match rune_rev(&lock) {
        Ok(rev) => rev,
        Err(error) => {
            eprintln!("build.rs: {}: {error}", lock_path.display());
            process::exit(1);
        }
    };
    println!("cargo:rustc-env=RUNE_REV={rev}");
}

/// Cargo exposes no dependency revision to a build script (WA-007), so read
/// the `rev=` from the lock's `rune` package git source.
fn rune_rev(lock: &Lockfile) -> Result<String, String> {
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
