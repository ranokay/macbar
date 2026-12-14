//! The fake `mac` program the integration tests read.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;

use macbar::mac::Mac;

pub struct FakeMac {
    pub dir: PathBuf,
}

impl FakeMac {
    pub fn new(name: &str, script: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("mac-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear scratch");
        }
        fs::create_dir_all(dir.join("checkout")).expect("checkout");
        let program = dir.join("mac");
        fs::write(&program, format!("#!/bin/sh\n{script}\n")).expect("script");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("chmod");
        FakeMac { dir }
    }

    pub fn mac(&self, timeout: Duration) -> Mac {
        Mac {
            program: self.dir.join("mac"),
            checkout: self.dir.join("checkout"),
            timeout,
        }
    }
}

impl Drop for FakeMac {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_dir_all(&self.dir) {
            eprintln!("could not remove {}: {err}", self.dir.display());
        }
    }
}
