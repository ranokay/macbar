//! The one owner of the live settings: the declared settings plus the current
//! preferences, and the only writer of the preferences file.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use crate::settings::{Declared, Preferences, Settings};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Shared live settings; cheap to clone and safe to share between threads.
#[derive(Clone)]
pub struct SettingsStore {
    inner: Arc<Mutex<Inner>>,
}

struct Inner {
    declared: Declared,
    path: PathBuf,
    settings: Arc<Settings>,
    problem: Option<String>,
    snapshot: Option<Snapshot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Snapshot {
    Content(String),
    Absent,
    Unreadable(String),
}

impl SettingsStore {
    /// Creates the store with the defaults and reads the preferences file.
    /// A missing or invalid preferences file leaves the defaults published and
    /// records the problem; it does not fail.
    pub fn new(checkout: PathBuf, declared: Declared) -> Result<SettingsStore, String> {
        let preferences = declared.default_preferences();
        let settings = Settings::new(declared.clone(), preferences)?;
        let path = declared.preferences_path(&checkout);
        let mut inner = Inner {
            declared,
            path,
            settings: Arc::new(settings),
            problem: None,
            snapshot: None,
        };
        let snapshot = read_snapshot(&inner.path);
        evaluate(&mut inner, snapshot);
        Ok(SettingsStore {
            inner: Arc::new(Mutex::new(inner)),
        })
    }

    /// A store with the default declared settings and preferences, for a
    /// window state that is replaced before it runs.
    pub fn defaults(checkout: PathBuf) -> SettingsStore {
        let declared = Declared::default();
        let settings = Settings::default();
        let path = declared.preferences_path(&checkout);
        let mut inner = Inner {
            declared,
            path,
            settings: Arc::new(settings),
            problem: None,
            snapshot: None,
        };
        let snapshot = read_snapshot(&inner.path);
        evaluate(&mut inner, snapshot);
        SettingsStore {
            inner: Arc::new(Mutex::new(inner)),
        }
    }

    pub fn current(&self) -> Arc<Settings> {
        Arc::clone(&lock(&self.inner).settings)
    }

    pub fn problem(&self) -> Option<String> {
        lock(&self.inner).problem.clone()
    }

    pub fn state(&self) -> (Arc<Settings>, Option<String>) {
        let inner = lock(&self.inner);
        (Arc::clone(&inner.settings), inner.problem.clone())
    }

    pub fn preferences_path(&self) -> PathBuf {
        lock(&self.inner).path.clone()
    }

    /// Rereads the preferences file, comparing its content with what was last
    /// read. Returns whether the file content changed.
    pub fn reread(&self) -> bool {
        let mut inner = lock(&self.inner);
        reread_locked(&mut inner)
    }

    /// Validates and writes an edit to the preferences file, then publishes
    /// it. An edit equal to the current preferences writes nothing. If the
    /// file changed on disk since it was last read, it is reread and published
    /// instead of being overwritten.
    pub fn apply(&self, text: &str) -> Result<Arc<Settings>, String> {
        let mut inner = lock(&self.inner);
        let preferences =
            Preferences::parse(text).map_err(|err| format!("{}: {err}", inner.path.display()))?;
        let candidate = Settings::new(inner.declared.clone(), preferences)
            .map_err(|err| format!("{}: {err}", inner.path.display()))?;
        if let Some(problem) = &inner.problem {
            return Err(format!(
                "cannot save while the preferences file has a problem: {problem}; fix the file first"
            ));
        }
        let disk = read_snapshot(&inner.path);
        if inner.snapshot.as_ref() != Some(&disk) {
            evaluate(&mut inner, disk);
            return Err(format!(
                "{} changed on disk; try again",
                inner.path.display()
            ));
        }
        if candidate.preferences() == inner.settings.preferences() {
            return Ok(Arc::clone(&inner.settings));
        }
        let content = candidate.preferences().to_json();
        if let Err(err) = write_atomic(&inner.path, &content) {
            return Err(format!("{err}; check the file and folder permissions"));
        }
        inner.settings = Arc::new(candidate);
        inner.snapshot = Some(Snapshot::Content(content));
        inner.problem = None;
        Ok(Arc::clone(&inner.settings))
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn reread_locked(inner: &mut Inner) -> bool {
    let snapshot = read_snapshot(&inner.path);
    if inner.snapshot.as_ref() == Some(&snapshot) {
        return false;
    }
    evaluate(inner, snapshot);
    true
}

fn read_snapshot(path: &Path) -> Snapshot {
    match fs::read_to_string(path) {
        Ok(content) => Snapshot::Content(content),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Snapshot::Absent,
        Err(err) => Snapshot::Unreadable(err.to_string()),
    }
}

fn evaluate(inner: &mut Inner, snapshot: Snapshot) {
    let path = inner.path.display();
    match &snapshot {
        Snapshot::Content(text) => match Preferences::parse(text)
            .and_then(|preferences| Settings::new(inner.declared.clone(), preferences))
        {
            Ok(settings) => {
                inner.settings = Arc::new(settings);
                inner.problem = None;
            }
            Err(err) => inner.problem = Some(format!("{path}: {err}")),
        },
        Snapshot::Absent => {
            inner.problem = Some(format!(
                "{path}: the preferences file does not exist; restore it from git or save a change"
            ));
        }
        Snapshot::Unreadable(err) => {
            inner.problem = Some(format!("{path}: cannot read the preferences file: {err}"));
        }
    }
    inner.snapshot = Some(snapshot);
}

fn write_atomic(path: &Path, content: &str) -> Result<(), String> {
    let target = resolve_target(path).map_err(|err| format!("{}: {err}", path.display()))?;
    let directory = target
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let permissions = match fs::metadata(&target) {
        Ok(metadata) => Some(metadata.permissions()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => None,
        Err(err) => {
            return Err(format!(
                "{}: cannot read its permissions: {err}",
                target.display()
            ));
        }
    };
    let (temp_path, mut file) = create_temp(directory, &target).map_err(|err| {
        format!(
            "{}: cannot create a temporary file: {err}",
            target.display()
        )
    })?;
    let written = file
        .write_all(content.as_bytes())
        .and_then(|_| file.sync_all())
        .and_then(|_| match &permissions {
            Some(permissions) => file.set_permissions(permissions.clone()),
            None => Ok(()),
        });
    drop(file);
    if let Err(err) = written {
        let _ = fs::remove_file(&temp_path);
        return Err(format!(
            "{}: cannot write the temporary file: {err}",
            path.display()
        ));
    }
    if let Err(err) = fs::rename(&temp_path, &target) {
        let _ = fs::remove_file(&temp_path);
        return Err(format!(
            "{}: cannot replace the file: {err}",
            path.display()
        ));
    }
    Ok(())
}

fn resolve_target(path: &Path) -> io::Result<PathBuf> {
    let mut current = path.to_path_buf();
    for _ in 0..40 {
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                let link = fs::read_link(&current)?;
                current = if link.is_absolute() {
                    link
                } else {
                    match current.parent() {
                        Some(parent) => parent.join(link),
                        None => link,
                    }
                };
            }
            Ok(_) => return Ok(current),
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(current),
            Err(err) => return Err(err),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        "too many symbolic links",
    ))
}

fn create_temp(directory: &Path, target: &Path) -> io::Result<(PathBuf, File)> {
    let name = target.file_name().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "the preferences path has no file name",
        )
    })?;
    let mut attempts = 0;
    loop {
        let count = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut temp_name = OsString::from(".");
        temp_name.push(name);
        temp_name.push(format!(".tmp.{}.{count}", std::process::id()));
        let temp_path = directory.join(temp_name);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
        {
            Ok(file) => return Ok((temp_path, file)),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists && attempts < 100 => {
                attempts += 1;
            }
            Err(err) => return Err(err),
        }
    }
}
