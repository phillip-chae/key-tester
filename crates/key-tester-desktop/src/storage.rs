//! The app's state on disk: one versioned JSON document, `state.json`.
//!
//! Guarantees:
//! * **Atomic saves.** The document is written to a temporary file, flushed to disk and
//!   renamed over the old one, so a crash or power loss leaves either the old or the
//!   new state, never a torn file.
//! * **A backup per session.** Before the first save of a session the previous
//!   document is copied to `state.json.bak`.
//! * **Nothing is silently discarded.** A document that cannot be parsed is moved
//!   aside (`state.json.corrupt-<time>`), one with damaged entries is copied aside
//!   (`state.json.damaged-<time>`) before the cleaned state is saved, and one written
//!   by a newer version of the app is never overwritten: the app runs without saving.
//! * **Saving never blocks a frame.** [`Saver`] writes on a background thread,
//!   coalescing bursts of changes into one write.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;

use key_tester_core::persist::{DocumentError, PersistedState};

use crate::clock::wall_clock_millis;
use crate::electron_import::Imported;

pub const STATE_FILE: &str = "state.json";
const BACKUP_FILE: &str = "state.json.bak";
const TEMP_FILE: &str = "state.json.tmp";

/// Where the loaded state came from.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// `state.json` from an earlier run.
    Saved,
    /// First run: copied from the Electron app's `localStorage`.
    Electron(PathBuf),
    /// Nothing saved yet (or the saved file was unusable).
    Fresh,
}

/// The state to start with, and whether it may be saved back.
#[derive(Debug)]
pub struct Startup {
    pub state: PersistedState,
    pub source: Source,
    /// `false` when saving would overwrite something this build cannot represent.
    pub writable: bool,
    /// Problems found while loading, for the log.
    pub warnings: Vec<String>,
}

/// The state document in a data directory.
#[derive(Clone, Debug)]
pub struct StateFile {
    dir: PathBuf,
}

impl StateFile {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    #[cfg(test)]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn path(&self) -> PathBuf {
        self.dir.join(STATE_FILE)
    }

    /// Loads the saved state. `import` is consulted only when nothing has been saved
    /// yet, so data from the Electron app is imported once, on first run.
    pub fn load(&self, import: impl FnOnce() -> Option<Imported>) -> Startup {
        let path = self.path();
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return first_run(import),
            Err(err) => {
                return Startup {
                    state: PersistedState::default(),
                    source: Source::Fresh,
                    writable: false,
                    warnings: vec![format!(
                        "could not read {}: {err}; this session will not be saved",
                        path.display()
                    )],
                };
            }
        };

        match PersistedState::from_document_json(&text) {
            Ok(loaded) => {
                let mut warnings: Vec<String> =
                    loaded.issues.iter().map(ToString::to_string).collect();
                if !warnings.is_empty() {
                    // The next save drops what could not be read; keep the original.
                    let aside = self
                        .dir
                        .join(format!("{STATE_FILE}.damaged-{}", wall_clock_millis()));
                    match fs::copy(&path, &aside) {
                        Ok(_) => warnings.push(format!("kept the original as {}", aside.display())),
                        Err(err) => {
                            warnings.push(format!(
                                "could not keep a copy of the damaged file ({err}); this session will not be saved"
                            ));
                            return Startup {
                                state: loaded.state,
                                source: Source::Saved,
                                writable: false,
                                warnings,
                            };
                        }
                    }
                }
                Startup {
                    state: loaded.state,
                    source: Source::Saved,
                    writable: true,
                    warnings,
                }
            }
            Err(err @ DocumentError::NewerSchema(_)) => Startup {
                state: PersistedState::default(),
                source: Source::Fresh,
                writable: false,
                warnings: vec![format!(
                    "{}: {err}. It was left untouched and this session will not be saved; \
                     update Key Tester to use it",
                    path.display()
                )],
            },
            Err(err @ DocumentError::Malformed(_)) => {
                let aside = self
                    .dir
                    .join(format!("{STATE_FILE}.corrupt-{}", wall_clock_millis()));
                match fs::rename(&path, &aside) {
                    Ok(()) => Startup {
                        state: PersistedState::default(),
                        source: Source::Fresh,
                        writable: true,
                        warnings: vec![format!(
                            "{}: {err}. Moved it to {} and started fresh",
                            path.display(),
                            aside.display()
                        )],
                    },
                    Err(rename_err) => Startup {
                        state: PersistedState::default(),
                        source: Source::Fresh,
                        writable: false,
                        warnings: vec![format!(
                            "{}: {err}. Could not move it aside ({rename_err}); this session will not be saved",
                            path.display()
                        )],
                    },
                }
            }
        }
    }

    /// Writes `state` atomically. With `backup`, the current document is first copied
    /// to `state.json.bak`.
    pub fn save(&self, state: &PersistedState, backup: bool) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let path = self.path();
        if backup && path.exists() {
            fs::copy(&path, self.dir.join(BACKUP_FILE))?;
        }
        let temp = self.dir.join(TEMP_FILE);
        {
            let mut file = File::create(&temp)?;
            file.write_all(state.to_document_json().as_bytes())?;
            file.sync_all()?;
        }
        fs::rename(&temp, &path)?;
        sync_dir(&self.dir);
        Ok(())
    }
}

fn first_run(import: impl FnOnce() -> Option<Imported>) -> Startup {
    match import() {
        Some(imported) => Startup {
            warnings: imported.issues.iter().map(ToString::to_string).collect(),
            state: imported.state,
            source: Source::Electron(imported.from),
            writable: true,
        },
        None => Startup {
            state: PersistedState::default(),
            source: Source::Fresh,
            writable: true,
            warnings: Vec::new(),
        },
    }
}

/// Makes a rename durable (POSIX needs the directory flushed too).
#[cfg(unix)]
fn sync_dir(dir: &Path) {
    if let Ok(handle) = File::open(dir) {
        // Best effort: some filesystems do not support syncing directories.
        let _ = handle.sync_all();
    }
}

#[cfg(not(unix))]
fn sync_dir(_dir: &Path) {}

/// Saves state on a background thread.
#[derive(Debug)]
pub struct Saver {
    tx: Option<Sender<PersistedState>>,
    thread: Option<JoinHandle<()>>,
}

impl Saver {
    /// Starts the writer. When `writable` is false, saves are dropped.
    pub fn spawn(file: StateFile, writable: bool) -> io::Result<Self> {
        if !writable {
            return Ok(Self {
                tx: None,
                thread: None,
            });
        }
        let (tx, rx) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("state-writer".to_owned())
            .spawn(move || write_loop(&file, &rx))?;
        Ok(Self {
            tx: Some(tx),
            thread: Some(thread),
        })
    }

    /// Queues a save. Returns immediately.
    pub fn save(&self, state: PersistedState) {
        if let Some(tx) = &self.tx {
            // The writer only stops once `tx` is dropped, so this cannot fail.
            let _ = tx.send(state);
        }
    }

    /// Writes anything still queued and stops the writer.
    pub fn finish(&mut self) {
        self.tx = None;
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            log::error!("the state writer thread panicked");
        }
    }
}

impl Drop for Saver {
    fn drop(&mut self) {
        self.finish();
    }
}

fn write_loop(file: &StateFile, rx: &Receiver<PersistedState>) {
    let mut backed_up = false;
    while let Ok(mut state) = rx.recv() {
        // Only the latest state matters.
        while let Ok(newer) = rx.try_recv() {
            state = newer;
        }
        match file.save(&state, !backed_up) {
            Ok(()) => {
                backed_up = true;
                log::debug!("saved state to {}", file.path().display());
            }
            Err(err) => log::error!("could not save state to {}: {err}", file.path().display()),
        }
    }
}

#[cfg(test)]
mod tests {
    use key_tester_core::persist::DOCUMENT_SCHEMA_VERSION;
    use key_tester_core::{HistoryEntry, ThemePreference, Tool};

    use super::*;

    fn sample_state() -> PersistedState {
        let mut state = PersistedState {
            theme: ThemePreference::Dark,
            sidebar_open: Some(false),
            ..PersistedState::default()
        };
        if let Some(history) = state.histories.get_mut(Tool::ReactionTimer) {
            history.push(HistoryEntry {
                id: "ca5679fe-8a8a-4997-85cb-f3901e695f23".to_owned(),
                value: 231.0,
                date: 1_796_663_248_492,
            });
        }
        state
    }

    fn files_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .expect("dir")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn first_run_without_electron_data_is_fresh() {
        let dir = tempfile::tempdir().expect("tempdir");
        let startup = StateFile::new(dir.path()).load(|| None);
        assert_eq!(startup.source, Source::Fresh);
        assert!(startup.writable);
        assert_eq!(startup.state, PersistedState::default());
        assert!(files_in(dir.path()).is_empty(), "loading must not write");
    }

    #[test]
    fn first_run_imports() {
        let dir = tempfile::tempdir().expect("tempdir");
        let imported = Imported {
            state: sample_state(),
            from: PathBuf::from("/electron/leveldb"),
            issues: Vec::new(),
        };
        let startup = StateFile::new(dir.path()).load(|| Some(imported));
        assert_eq!(
            startup.source,
            Source::Electron(PathBuf::from("/electron/leveldb"))
        );
        assert_eq!(startup.state, sample_state());
    }

    #[test]
    fn saves_round_trip_and_import_is_not_repeated() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file = StateFile::new(dir.path().join("nested"));
        file.save(&sample_state(), true).expect("save");
        let startup = file.load(|| panic!("must not import once state exists"));
        assert_eq!(startup.source, Source::Saved);
        assert!(startup.writable);
        assert_eq!(startup.warnings, &[] as &[String]);
        assert_eq!(startup.state, sample_state());
        assert_eq!(files_in(file.dir()), [STATE_FILE]);
    }

    #[test]
    fn first_save_of_a_session_keeps_a_backup() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file = StateFile::new(dir.path());
        file.save(&PersistedState::default(), true).expect("save");
        let before = fs::read_to_string(file.path()).expect("read");
        file.save(&sample_state(), true).expect("save");
        assert_eq!(
            fs::read_to_string(dir.path().join(BACKUP_FILE)).expect("bak"),
            before
        );
        assert_eq!(files_in(dir.path()), [STATE_FILE, BACKUP_FILE]);
    }

    #[test]
    fn corrupt_documents_are_moved_aside() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file = StateFile::new(dir.path());
        fs::write(file.path(), "{ not json").expect("write");
        let startup = file.load(|| panic!("a corrupt file is not a first run"));
        assert_eq!(startup.source, Source::Fresh);
        assert!(startup.writable);
        assert_eq!(startup.warnings.len(), 1);
        let names = files_in(dir.path());
        assert_eq!(names.len(), 1);
        assert!(names[0].starts_with("state.json.corrupt-"), "{names:?}");
        assert_eq!(
            fs::read_to_string(dir.path().join(&names[0])).expect("read"),
            "{ not json"
        );
    }

    #[test]
    fn newer_documents_are_never_overwritten() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file = StateFile::new(dir.path());
        let newer = format!(
            "{{\"schemaVersion\": {}, \"future\": true}}",
            DOCUMENT_SCHEMA_VERSION + 1
        );
        fs::write(file.path(), &newer).expect("write");
        let startup = file.load(|| None);
        assert!(!startup.writable);
        assert_eq!(startup.warnings.len(), 1);

        let mut saver = Saver::spawn(file.clone(), startup.writable).expect("spawn");
        saver.save(sample_state());
        saver.finish();
        assert_eq!(fs::read_to_string(file.path()).expect("read"), newer);
    }

    #[test]
    fn damaged_entries_are_dropped_but_the_original_is_kept() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file = StateFile::new(dir.path());
        let text = r#"{"schemaVersion":1,"theme":"light","history":{"clickSpeed":[{"id":"a","value":7.2,"date":5},"junk"]}}"#;
        fs::write(file.path(), text).expect("write");
        let startup = file.load(|| None);
        assert!(startup.writable);
        assert_eq!(startup.state.histories.total_entries(), 1);
        assert_eq!(startup.warnings.len(), 2, "{:?}", startup.warnings);
        let damaged: Vec<String> = files_in(dir.path())
            .into_iter()
            .filter(|n| n.starts_with("state.json.damaged-"))
            .collect();
        assert_eq!(damaged.len(), 1);
        assert_eq!(
            fs::read_to_string(dir.path().join(&damaged[0])).expect("read"),
            text
        );
    }

    #[test]
    fn the_saver_coalesces_and_flushes_on_finish() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file = StateFile::new(dir.path());
        let mut saver = Saver::spawn(file.clone(), true).expect("spawn");
        for open in [true, false, true] {
            saver.save(PersistedState {
                sidebar_open: Some(open),
                ..sample_state()
            });
        }
        saver.finish();
        let startup = file.load(|| None);
        assert_eq!(startup.state.sidebar_open, Some(true));
        assert!(!dir.path().join(TEMP_FILE).exists());
    }
}
