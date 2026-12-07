//! One-time import of the Electron app's data.
//!
//! The Electron build kept its state in Chromium's `localStorage`, which lives in a
//! `LevelDB` database under the app's user-data directory:
//!
//! | build                 | directory                                         |
//! |-----------------------|---------------------------------------------------|
//! | packaged (`Key Tester`) | `<config>/Key Tester/Local Storage/leveldb`     |
//! | development (`key-tester`) | `<config>/key-tester/Local Storage/leveldb` |
//!
//! where `<config>` is `%APPDATA%`, `~/Library/Application Support` or
//! `$XDG_CONFIG_HOME` (`~/.config`). Chromium stores each item under the key
//! `_<origin>\0<encoded key>`, and encodes keys and values as a format byte followed
//! by the text: `0x01` for Latin-1, `0x00` for UTF-16LE.
//!
//! The database is never opened in place: it is copied to a temporary directory
//! first, because opening a `LevelDB` database may rewrite its files, and the original
//! must stay untouched (the user may still run the Electron app).

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use key_tester_core::Tool;
use key_tester_core::persist::{LoadIssue, PersistedState, SIDEBAR_KEY, THEME_KEY};

/// The origin of pages loaded by the packaged Electron app (`win.loadFile`).
const FILE_ORIGIN: &str = "file://";

/// Data found in an Electron profile.
#[derive(Debug)]
pub struct Imported {
    pub state: PersistedState,
    /// The `LevelDB` directory it came from.
    pub from: PathBuf,
    pub issues: Vec<LoadIssue>,
}

#[derive(Debug)]
pub enum ImportError {
    Io(io::Error),
    LevelDb(String),
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImportError::Io(err) => write!(f, "{err}"),
            ImportError::LevelDb(err) => write!(f, "unreadable LevelDB database: {err}"),
        }
    }
}

impl std::error::Error for ImportError {}

impl From<io::Error> for ImportError {
    fn from(err: io::Error) -> Self {
        ImportError::Io(err)
    }
}

/// Where the Electron app kept `localStorage`, most likely first.
pub fn candidate_dirs(user_data_dir: &Path, config_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs = vec![leveldb_dir(user_data_dir)];
    if let Some(config) = config_dir {
        let dev = leveldb_dir(&config.join("key-tester"));
        if !dirs.contains(&dev) {
            dirs.push(dev);
        }
    }
    dirs
}

fn leveldb_dir(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("Local Storage").join("leveldb")
}

/// Imports from the first candidate that holds Key Tester data. Problems are logged;
/// an unreadable profile is skipped, never modified.
pub fn import_first(candidates: &[PathBuf]) -> Option<Imported> {
    for dir in candidates {
        if !dir.is_dir() {
            continue;
        }
        match import_from(dir) {
            Ok(Some(imported)) => return Some(imported),
            Ok(None) => log::info!("no Key Tester data in {}", dir.display()),
            Err(err) => log::warn!(
                "could not import Electron data from {}: {err}",
                dir.display()
            ),
        }
    }
    None
}

/// Reads Key Tester's `localStorage` items from one `LevelDB` directory.
pub fn import_from(dir: &Path) -> Result<Option<Imported>, ImportError> {
    let origins = read_local_storage(dir)?;
    let Some(items) = pick_origin(origins) else {
        return Ok(None);
    };
    let loaded = PersistedState::from_local_storage(|key| items.get(key).cloned());
    Ok(Some(Imported {
        state: loaded.state,
        from: dir.to_owned(),
        issues: loaded.issues,
    }))
}

/// The keys the app uses.
fn is_app_key(key: &str) -> bool {
    key == THEME_KEY
        || key == SIDEBAR_KEY
        || Tool::ALL.iter().any(|tool| tool.history_key() == Some(key))
}

/// Picks the origin holding the app's data: the packaged app's `file://` if present,
/// otherwise the one with the most app keys (the dev server's `http://localhost:5173`).
fn pick_origin(
    origins: HashMap<String, BTreeMap<String, String>>,
) -> Option<BTreeMap<String, String>> {
    let mut candidates: Vec<(String, BTreeMap<String, String>)> = origins
        .into_iter()
        .map(|(origin, items)| {
            (
                origin,
                items.into_iter().filter(|(k, _)| is_app_key(k)).collect(),
            )
        })
        .filter(|(_, items): &(String, BTreeMap<String, String>)| !items.is_empty())
        .collect();
    candidates.sort_by(|(a_origin, a), (b_origin, b)| {
        let a_file = a_origin == FILE_ORIGIN;
        let b_file = b_origin == FILE_ORIGIN;
        b_file
            .cmp(&a_file)
            .then(b.len().cmp(&a.len()))
            .then(a_origin.cmp(b_origin))
    });
    candidates.into_iter().next().map(|(_, items)| items)
}

/// All `localStorage` items in a Chromium `LevelDB` directory, by origin.
pub fn read_local_storage(
    dir: &Path,
) -> Result<HashMap<String, BTreeMap<String, String>>, ImportError> {
    let copy = tempfile::Builder::new()
        .prefix("key-tester-import-")
        .tempdir()?;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            fs::copy(entry.path(), copy.path().join(entry.file_name()))?;
        }
    }

    let options = rusty_leveldb::Options {
        create_if_missing: false,
        ..rusty_leveldb::Options::default()
    };
    let mut db = rusty_leveldb::DB::open(copy.path(), options)
        .map_err(|err| ImportError::LevelDb(err.to_string()))?;
    let mut iter = db
        .new_iter()
        .map_err(|err| ImportError::LevelDb(err.to_string()))?;

    let mut origins: HashMap<String, BTreeMap<String, String>> = HashMap::new();
    while let Some((key, value)) = rusty_leveldb::LdbIterator::next(&mut iter) {
        let Some((origin, item_key)) = parse_key(&key) else {
            continue;
        };
        let Some(item_value) = decode_string(&value) else {
            log::warn!("skipping undecodable localStorage value for {item_key:?} ({origin})");
            continue;
        };
        origins
            .entry(origin)
            .or_default()
            .insert(item_key, item_value);
    }
    drop(iter);
    drop(db);
    Ok(origins)
}

/// Splits `_<origin>\0<encoded key>`. Metadata rows (`META:…`, `VERSION`) give `None`.
fn parse_key(raw: &[u8]) -> Option<(String, String)> {
    let rest = raw.strip_prefix(b"_")?;
    let split = rest.iter().position(|&b| b == 0)?;
    let origin = std::str::from_utf8(&rest[..split]).ok()?.to_owned();
    let key = decode_string(&rest[split + 1..])?;
    Some((origin, key))
}

/// Decodes Chromium's `localStorage` string encoding.
fn decode_string(raw: &[u8]) -> Option<String> {
    match raw.split_first()? {
        (0, utf16) => {
            if utf16.len() % 2 != 0 {
                return None;
            }
            let units: Vec<u16> = utf16
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect();
            String::from_utf16(&units).ok()
        }
        (1, latin1) => Some(latin1.iter().map(|&b| char::from(b)).collect()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn latin1(s: &str) -> Vec<u8> {
        let mut out = vec![1];
        out.extend(
            s.chars()
                .map(|c| u8::try_from(u32::from(c)).expect("latin-1")),
        );
        out
    }

    fn utf16(s: &str) -> Vec<u8> {
        let mut out = vec![0];
        for unit in s.encode_utf16() {
            out.extend(unit.to_le_bytes());
        }
        out
    }

    fn item_key(origin: &str, key: &[u8]) -> Vec<u8> {
        let mut out = b"_".to_vec();
        out.extend(origin.as_bytes());
        out.push(0);
        out.extend(key);
        out
    }

    #[test]
    fn decodes_both_string_formats() {
        assert_eq!(decode_string(&latin1("dark")).as_deref(), Some("dark"));
        assert_eq!(
            decode_string(&latin1("caf\u{e9}")).as_deref(),
            Some("caf\u{e9}")
        );
        assert_eq!(
            decode_string(&utf16("light \u{2014} \u{1f600}")).as_deref(),
            Some("light \u{2014} \u{1f600}")
        );
        assert_eq!(decode_string(&[0, 0x41]), None, "odd UTF-16 length");
        assert_eq!(decode_string(&[7, 0x41]), None, "unknown format byte");
        assert_eq!(decode_string(&[]), None);
    }

    #[test]
    fn parses_item_keys_and_skips_metadata() {
        let key = item_key("file://", &latin1("keytester-theme"));
        assert_eq!(
            parse_key(&key),
            Some(("file://".to_owned(), "keytester-theme".to_owned()))
        );
        assert_eq!(parse_key(b"META:file://"), None);
        assert_eq!(parse_key(b"VERSION"), None);
    }

    #[test]
    fn prefers_the_packaged_origin() {
        let mut origins = HashMap::new();
        origins.insert(
            "http://localhost:5173".to_owned(),
            BTreeMap::from([
                (THEME_KEY.to_owned(), "light".to_owned()),
                (SIDEBAR_KEY.to_owned(), "false".to_owned()),
            ]),
        );
        origins.insert(
            "file://".to_owned(),
            BTreeMap::from([
                (THEME_KEY.to_owned(), "dark".to_owned()),
                ("unrelated".to_owned(), "x".to_owned()),
            ]),
        );
        let items = pick_origin(origins).expect("found");
        assert_eq!(items.get(THEME_KEY).map(String::as_str), Some("dark"));
        assert!(!items.contains_key("unrelated"));
    }

    #[test]
    fn ignores_origins_without_app_data() {
        let origins = HashMap::from([(
            "file://".to_owned(),
            BTreeMap::from([("something-else".to_owned(), "1".to_owned())]),
        )]);
        assert!(pick_origin(origins).is_none());
    }

    /// Writes a database the way Chromium lays it out, then imports it.
    #[test]
    fn imports_from_a_leveldb_directory_without_touching_it() {
        let profile = tempfile::tempdir().expect("tempdir");
        let dir = profile.path().join("Local Storage").join("leveldb");
        fs::create_dir_all(&dir).expect("mkdir");
        {
            let mut db =
                rusty_leveldb::DB::open(&dir, rusty_leveldb::Options::default()).expect("open");
            db.put(b"VERSION", b"1").expect("put");
            db.put(b"META:file://", b"\x08\x01").expect("put");
            db.put(&item_key("file://", &latin1(THEME_KEY)), &latin1("dark"))
                .expect("put");
            db.put(&item_key("file://", &latin1(SIDEBAR_KEY)), &latin1("false"))
                .expect("put");
            let history = r#"[{"id":"9afa6d72-a3de-479a-9643-37a98cd484a9","value":59,"date":1796663259666}]"#;
            db.put(
                &item_key("file://", &latin1("keytester.pollingRate.history")),
                &utf16(history),
            )
            .expect("put");
            db.flush().expect("flush");
        }
        let before = snapshot(&dir);

        let candidates = candidate_dirs(profile.path(), None);
        let imported = import_first(&candidates).expect("imported");
        assert_eq!(imported.from, dir);
        assert!(imported.issues.is_empty(), "{:?}", imported.issues);
        assert_eq!(imported.state.theme, key_tester_core::ThemePreference::Dark);
        assert_eq!(imported.state.sidebar_open, Some(false));
        let polling = imported
            .state
            .histories
            .get(Tool::PollingRate)
            .expect("history");
        assert_eq!(polling.len(), 1);

        assert_eq!(
            snapshot(&dir),
            before,
            "the Electron profile must not change"
        );
    }

    /// A profile written by Chromium itself (see `tests/fixtures/README.md`).
    #[test]
    fn imports_a_real_chromium_profile() {
        let fixture =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/electron-userdata");
        let leveldb = leveldb_dir(&fixture);
        let before = snapshot(&leveldb);

        let origins = read_local_storage(&leveldb).expect("readable");
        assert_eq!(
            origins["file://"].get("unrelated-key").map(String::as_str),
            Some("caf\u{e9} \u{2014} \u{1f600}"),
            "UTF-16 values decode"
        );

        let imported = import_first(&candidate_dirs(&fixture, None)).expect("imported");
        assert!(imported.issues.is_empty(), "{:?}", imported.issues);
        let state = imported.state;
        assert_eq!(state.theme, key_tester_core::ThemePreference::Dark);
        assert_eq!(state.sidebar_open, Some(false));
        let reaction = state.histories.get(Tool::ReactionTimer).expect("history");
        let values: Vec<f64> = reaction.entries().iter().map(|e| e.value).collect();
        assert_eq!(values, [231.0, 198.0]);
        assert_eq!(
            reaction.entries()[0].id,
            "ca5679fe-8a8a-4997-85cb-f3901e695f23"
        );
        assert_eq!(reaction.entries()[0].date, 1_796_663_248_492);
        let clicks = state.histories.get(Tool::ClickSpeed).expect("history");
        assert!((clicks.entries()[0].value - 7.4).abs() < f64::EPSILON);
        assert_eq!(state.histories.total_entries(), 4);

        // Written back in the original format, values are byte-identical.
        let pairs: BTreeMap<&str, String> = state.to_local_storage().into_iter().collect();
        assert_eq!(
            pairs["keytester.pollingRate.history"],
            r#"[{"id":"9afa6d72-a3de-479a-9643-37a98cd484a9","value":59,"date":1796663259666}]"#
        );

        assert_eq!(snapshot(&leveldb), before, "the fixture must not change");
    }

    #[test]
    fn missing_profiles_import_nothing() {
        let profile = tempfile::tempdir().expect("tempdir");
        assert!(import_first(&candidate_dirs(profile.path(), Some(profile.path()))).is_none());
    }

    #[test]
    fn candidate_order() {
        let dirs = candidate_dirs(Path::new("/c/Key Tester"), Some(Path::new("/c")));
        assert_eq!(
            dirs,
            [
                PathBuf::from("/c/Key Tester/Local Storage/leveldb"),
                PathBuf::from("/c/key-tester/Local Storage/leveldb")
            ]
        );
    }

    fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
        let mut files: Vec<(String, Vec<u8>)> = fs::read_dir(dir)
            .expect("dir")
            .map(|e| {
                let e = e.expect("entry");
                (
                    e.file_name().to_string_lossy().into_owned(),
                    fs::read(e.path()).expect("read"),
                )
            })
            .collect();
        files.sort();
        files
    }
}
