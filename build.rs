use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;

fn main() {
    println!("cargo:rerun-if-changed=Cargo.lock");
    println!("cargo:rerun-if-changed=Cargo.toml");
    let Some(manifest_dir) = env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from) else {
        eprintln!("build.rs: CARGO_MANIFEST_DIR is unset");
        process::exit(1);
    };
    let lock_path = manifest_dir.join("Cargo.lock");
    let lock = match fs::read_to_string(&lock_path) {
        Ok(lock) => lock,
        Err(err) => {
            eprintln!("build.rs: cannot read {}: {err}", lock_path.display());
            process::exit(1);
        }
    };
    let Some(rev) = rune_rev(&lock) else {
        eprintln!(
            "build.rs: {} has no rune package source with a rev",
            lock_path.display()
        );
        process::exit(1);
    };
    println!("cargo:rustc-env=RUNE_REV={rev}");
}

/// The `rev=` in the lock's `rune` package source line. Cargo exposes no
/// dependency revision to a build script (WA-007).
fn rune_rev(lock: &str) -> Option<String> {
    let mut in_rune = false;
    for line in lock.lines() {
        let line = line.trim();
        if line == "[[package]]" {
            in_rune = false;
        } else if let Some(name) = line.strip_prefix("name = \"") {
            in_rune = name.trim_end_matches('"') == "rune";
        } else if in_rune && let Some(source) = line.strip_prefix("source = \"") {
            let source = source.trim_end_matches('"');
            let (_, rest) = source.split_once("rev=")?;
            return Some(rest.split('&').next()?.split('#').next()?.to_owned());
        }
    }
    None
}
