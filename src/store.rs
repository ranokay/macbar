//! The live settings: the declared settings with the current preferences, and
//! the only code that writes the preferences file.

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rustix::fs::{CWD, RenameFlags, renameat_with};
use tempfile::NamedTempFile;

use crate::settings::{Declared, Edit, Preferences, Settings};

const CHANGED: &str = "Not saved: the file had changed. Try again.";

/// Shared live settings; a clone is the same store.
#[derive(Clone)]
pub struct SettingsStore {
    path: Arc<Path>,
    live: Arc<Mutex<Live>>,
}

struct Live {
    settings: Arc<Settings>,
    /// Why the file cannot be used; `settings` then holds the last good values.
    problem: Option<String>,
    /// The file as last read or written, to tell a change by its content.
    file: Contents,
}

/// What reading the file gave: its text, or why there is none.
type Contents = Result<String, String>;

impl SettingsStore {
    /// Reads the preferences file. A missing or invalid one is a problem, not
    /// an error: the defaults stand in for it.
    pub fn new(checkout: &Path, declared: Declared) -> Result<SettingsStore, String> {
        let path = declared.preferences_path(checkout);
        let defaults = declared.default_preferences();
        let mut live = Live {
            settings: Arc::new(Settings::new(declared, defaults)?),
            problem: None,
            file: Err(String::new()),
        };
        live.take(read(&path), &path);
        Ok(SettingsStore {
            path: path.into(),
            live: Arc::new(Mutex::new(live)),
        })
    }

    /// The defaults with no file behind them, for tests, renders and the state
    /// Rune asks for before the real one exists.
    pub fn defaults() -> SettingsStore {
        SettingsStore {
            path: Path::new("").into(),
            live: Arc::new(Mutex::new(Live {
                settings: Arc::default(),
                problem: None,
                file: Err(String::new()),
            })),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn current(&self) -> Arc<Settings> {
        Arc::clone(&self.live().settings)
    }

    /// The settings, and why the preferences file cannot be used if it cannot.
    pub fn state(&self) -> (Arc<Settings>, Option<String>) {
        let live = self.live();
        (Arc::clone(&live.settings), live.problem.clone())
    }

    /// Reads the file again; false when it says what it said before.
    pub fn reread(&self) -> bool {
        let mut live = self.live();
        let file = read(&self.path);
        if live.file == file {
            return false;
        }
        live.take(file, &self.path);
        true
    }

    /// Checks an [`Edit`] and saves it. One that changes nothing writes
    /// nothing, and one made before the file changed is refused, so neither
    /// the window nor an editor undoes what the other saved.
    pub fn apply(&self, edit: &str) -> Result<(), String> {
        let mut live = self.live();
        if let Some(problem) = &live.problem {
            return Err(format!("Not saved: {problem}."));
        }
        let not_saved = |err| format!("Not saved: {err}.");
        let edit = Edit::parse(edit).map_err(not_saved)?;
        let settings =
            Settings::new(live.settings.declared().clone(), edit.to).map_err(not_saved)?;
        if edit.from != *live.settings.preferences() {
            return Err(CHANGED.to_owned());
        }
        if settings == *live.settings {
            return Ok(());
        }
        let text = settings.preferences().to_json()?;
        let old = live.file.clone().map_err(not_saved)?;
        if !replace(&self.path, &old, &text).map_err(|err| not_saved(err.to_string()))? {
            live.take(read(&self.path), &self.path);
            return Err(CHANGED.to_owned());
        }
        live.settings = Arc::new(settings);
        live.file = Ok(text);
        Ok(())
    }

    fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Live {
    fn take(&mut self, file: Contents, path: &Path) {
        let read = file.as_deref().map_err(String::clone).and_then(|text| {
            Settings::new(self.settings.declared().clone(), Preferences::parse(text)?)
        });
        match read {
            Ok(settings) => {
                self.settings = Arc::new(settings);
                self.problem = None;
            }
            Err(problem) => {
                eprintln!("macbar: {}: {problem}", path.display());
                self.problem = Some(problem);
            }
        }
        self.file = file;
    }
}

fn read(path: &Path) -> Contents {
    fs::read_to_string(path).map_err(|err| match err.kind() {
        io::ErrorKind::NotFound => "the file is missing; restore it from git".to_owned(),
        _ => err.to_string(),
    })
}

/// Replaces the file if it still says `old`; false when it does not. The new
/// file and the old one trade places in one step, so nothing reads half a file
/// and an edit saved at the last moment is found and put back. The file keeps
/// its permissions, and a symlink to it stays one.
fn replace(path: &Path, old: &str, text: &str) -> io::Result<bool> {
    let path: PathBuf = path.canonicalize()?;
    let directory = path.parent().unwrap_or(Path::new("/"));
    let mut new = NamedTempFile::new_in(directory)?;
    new.write_all(text.as_bytes())?;
    new.as_file()
        .set_permissions(fs::metadata(&path)?.permissions())?;
    new.as_file().sync_all()?;
    swap(new.path(), &path)?;
    // The temporary name, deleted on return, now holds the file that was there.
    let replaced = fs::read(new.path()).is_ok_and(|was| was == old.as_bytes());
    if !replaced {
        swap(new.path(), &path)?;
    }
    Ok(replaced)
}

fn swap(one: &Path, other: &Path) -> io::Result<()> {
    Ok(renameat_with(CWD, one, CWD, other, RenameFlags::EXCHANGE)?)
}
