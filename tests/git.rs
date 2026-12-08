use std::fs;
use std::path::{Path, PathBuf};

use macbar::git::head;

const COMMIT: &str = "573f20015c198679003128dd3f3f12ecf938d56d";

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("macbar-git-{name}-{}", std::process::id()));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear scratch");
        }
        fs::create_dir_all(&dir).expect("scratch");
        Scratch(dir)
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
        fs::write(path, text).expect("write");
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_dir_all(&self.0) {
            eprintln!("could not remove {}: {err}", self.0.display());
        }
    }
}

#[test]
fn a_branch_head_reads_its_loose_ref() {
    let repo = Scratch::new("loose");
    repo.write(".git/HEAD", "ref: refs/heads/main\n");
    repo.write(".git/refs/heads/main", &format!("{COMMIT}\n"));
    assert_eq!(head(repo.path()).as_deref(), Some(COMMIT));
}

#[test]
fn a_branch_head_falls_back_to_packed_refs() {
    let repo = Scratch::new("packed");
    repo.write(".git/HEAD", "ref: refs/heads/main\n");
    repo.write(
        ".git/packed-refs",
        &format!("# pack-refs with: peeled fully-peeled sorted\n{COMMIT} refs/heads/main\n"),
    );
    assert_eq!(head(repo.path()).as_deref(), Some(COMMIT));
}

#[test]
fn a_detached_head_is_the_commit_itself() {
    let repo = Scratch::new("detached");
    repo.write(".git/HEAD", &format!("{COMMIT}\n"));
    assert_eq!(head(repo.path()).as_deref(), Some(COMMIT));
}

#[test]
fn a_worktree_reads_branches_from_the_common_dir() {
    let repo = Scratch::new("worktree");
    repo.write("main/.git/refs/heads/feature", &format!("{COMMIT}\n"));
    repo.write("main/.git/worktrees/tree/HEAD", "ref: refs/heads/feature\n");
    repo.write("main/.git/worktrees/tree/commondir", "../..\n");
    repo.write("tree/.git", "gitdir: ../main/.git/worktrees/tree\n");
    assert_eq!(head(&repo.path().join("tree")).as_deref(), Some(COMMIT));
}

#[test]
fn a_directory_without_a_repository_has_no_head() {
    let repo = Scratch::new("none");
    assert_eq!(head(repo.path()), None);
}
