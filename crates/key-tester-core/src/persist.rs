//! Persisted state and its storage encodings.
//!
//! The original app kept everything in `localStorage` under these keys:
//!
//! | key                                | value                                   |
//! |------------------------------------|-----------------------------------------|
//! | `keytester-theme`                  | bare string `light` / `dark` / `system` |
//! | `keytester.sidebarOpen`            | bare string `true` / `false`            |
//! | `keytester.<tool>.history`         | JSON array of `{id, value, date}`       |
//!
//! [`PersistedState::from_local_storage`] / [`PersistedState::to_local_storage`] read and
//! write exactly that layout (the web build uses it directly, and the desktop build
//! uses it to import data from the Electron app). The desktop build stores the same
//! information as one versioned JSON document ([`PersistedState::to_document_json`]).
//!
//! Reading is lenient in the way the original was: unreadable values fall back to
//! defaults instead of failing, and every problem is reported as a [`LoadIssue`] so
//! callers can log it (and, on desktop, keep a backup before overwriting).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::history::History;
use crate::{ThemePreference, Tool};

pub const THEME_KEY: &str = "keytester-theme";
pub const SIDEBAR_KEY: &str = "keytester.sidebarOpen";

/// Version of the desktop state document written by this build.
pub const DOCUMENT_SCHEMA_VERSION: u32 = 1;

/// Everything the app remembers between sessions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PersistedState {
    pub theme: ThemePreference,
    /// `None` until the user (or first launch) decides; the UI then defaults to open on
    /// wide windows and closed on narrow ones, like the original.
    pub sidebar_open: Option<bool>,
    pub histories: Histories,
}

/// The four run histories.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Histories {
    reaction_timer: History,
    click_speed: History,
    polling_rate: History,
    refresh_rate: History,
}

impl Histories {
    /// The history of `tool`; `None` for the keyboard tester, which keeps none.
    pub fn get(&self, tool: Tool) -> Option<&History> {
        match tool {
            Tool::ReactionTimer => Some(&self.reaction_timer),
            Tool::ClickSpeed => Some(&self.click_speed),
            Tool::PollingRate => Some(&self.polling_rate),
            Tool::RefreshRate => Some(&self.refresh_rate),
            Tool::KeyboardTester => None,
        }
    }

    pub fn get_mut(&mut self, tool: Tool) -> Option<&mut History> {
        match tool {
            Tool::ReactionTimer => Some(&mut self.reaction_timer),
            Tool::ClickSpeed => Some(&mut self.click_speed),
            Tool::PollingRate => Some(&mut self.polling_rate),
            Tool::RefreshRate => Some(&mut self.refresh_rate),
            Tool::KeyboardTester => None,
        }
    }

    pub fn total_entries(&self) -> usize {
        Tool::WITH_HISTORY
            .iter()
            .filter_map(|&tool| self.get(tool))
            .map(History::len)
            .sum()
    }
}

/// A problem found while reading stored state. Loading still succeeds.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadIssue {
    /// Which value was affected (a `localStorage` key or document field).
    pub location: String,
    pub problem: String,
}

impl std::fmt::Display for LoadIssue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.location, self.problem)
    }
}

/// The result of reading stored state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loaded {
    pub state: PersistedState,
    pub issues: Vec<LoadIssue>,
}

/// Why a desktop state document could not be used.
#[derive(Debug)]
pub enum DocumentError {
    /// Not JSON, or not an object at the top level.
    Malformed(String),
    /// Written by a newer build; reading it could lose fields that build relies on.
    NewerSchema(u32),
}

impl std::fmt::Display for DocumentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DocumentError::Malformed(reason) => write!(f, "malformed state document: {reason}"),
            DocumentError::NewerSchema(v) => write!(
                f,
                "state document has schema version {v}, newer than supported version {DOCUMENT_SCHEMA_VERSION}"
            ),
        }
    }
}

impl std::error::Error for DocumentError {}

/// The desktop document as read. History arrays stay raw JSON until validated per tool.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StateDocument {
    schema_version: u32,
    #[serde(default)]
    theme: Option<String>,
    #[serde(default)]
    sidebar_open: Option<bool>,
    #[serde(default)]
    history: BTreeMap<String, Value>,
}

/// The desktop document as written. Borrowing the histories keeps each entry's fields
/// in the original `id, value, date` order.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StateDocumentOut<'a> {
    schema_version: u32,
    theme: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    sidebar_open: Option<bool>,
    history: BTreeMap<&'static str, &'a History>,
}

/// Field name of a tool's history inside the desktop document.
fn document_slug(tool: Tool) -> &'static str {
    match tool {
        Tool::ReactionTimer => "reactionTimer",
        Tool::ClickSpeed => "clickSpeed",
        Tool::PollingRate => "pollingRate",
        Tool::RefreshRate => "refreshRate",
        Tool::KeyboardTester => "keyboardTester",
    }
}

impl PersistedState {
    /// Reads the original `localStorage` layout through `get` (key → stored string).
    pub fn from_local_storage(get: impl Fn(&str) -> Option<String>) -> Loaded {
        let mut issues = Vec::new();
        let theme = ThemePreference::parse_stored(get(THEME_KEY).as_deref());
        // Like `useSidebar`: any stored value other than "true" means closed.
        let sidebar_open = get(SIDEBAR_KEY).map(|v| v == "true");

        let mut histories = Histories::default();
        for tool in Tool::WITH_HISTORY {
            let Some(key) = tool.history_key() else {
                continue;
            };
            // `item ? JSON.parse(item) : []` — a missing or empty value is an empty history.
            let Some(text) = get(key).filter(|text| !text.is_empty()) else {
                continue;
            };
            let slot = histories.get_mut(tool);
            match (History::parse_json(&text), slot) {
                (Ok(parsed), Some(slot)) => {
                    if parsed.skipped > 0 {
                        issues.push(LoadIssue {
                            location: key.to_owned(),
                            problem: format!("dropped {} malformed entries", parsed.skipped),
                        });
                    }
                    *slot = parsed.history;
                }
                (Err(err), _) => issues.push(LoadIssue {
                    location: key.to_owned(),
                    problem: format!("unreadable history ({err}); starting empty"),
                }),
                (Ok(_), None) => {}
            }
        }

        Loaded {
            state: PersistedState {
                theme,
                sidebar_open,
                histories,
            },
            issues,
        }
    }

    /// The `localStorage` key/value pairs for this state, in the original format.
    pub fn to_local_storage(&self) -> Vec<(&'static str, String)> {
        let mut pairs = vec![(THEME_KEY, self.theme.as_str().to_owned())];
        if let Some(open) = self.sidebar_open {
            pairs.push((SIDEBAR_KEY, open.to_string()));
        }
        for tool in Tool::WITH_HISTORY {
            if let (Some(key), Some(history)) = (tool.history_key(), self.histories.get(tool)) {
                pairs.push((key, history.to_json()));
            }
        }
        pairs
    }

    /// Reads the desktop state document.
    pub fn from_document_json(text: &str) -> Result<Loaded, DocumentError> {
        let document: StateDocument =
            serde_json::from_str(text).map_err(|err| DocumentError::Malformed(err.to_string()))?;
        if document.schema_version > DOCUMENT_SCHEMA_VERSION {
            return Err(DocumentError::NewerSchema(document.schema_version));
        }

        let mut issues = Vec::new();
        let theme = ThemePreference::parse_stored(document.theme.as_deref());
        if let Some(raw) = &document.theme
            && ThemePreference::parse_stored(Some(raw)).as_str() != raw
        {
            issues.push(LoadIssue {
                location: "theme".to_owned(),
                problem: format!("unknown theme {raw:?}; using system"),
            });
        }

        let mut histories = Histories::default();
        for tool in Tool::WITH_HISTORY {
            let slug = document_slug(tool);
            let (Some(value), Some(slot)) = (document.history.get(slug), histories.get_mut(tool))
            else {
                continue;
            };
            match History::from_json_value(value) {
                Ok(parsed) => {
                    if parsed.skipped > 0 {
                        issues.push(LoadIssue {
                            location: format!("history.{slug}"),
                            problem: format!("dropped {} malformed entries", parsed.skipped),
                        });
                    }
                    *slot = parsed.history;
                }
                Err(err) => issues.push(LoadIssue {
                    location: format!("history.{slug}"),
                    problem: format!("unreadable history ({err}); starting empty"),
                }),
            }
        }

        Ok(Loaded {
            state: PersistedState {
                theme,
                sidebar_open: document.sidebar_open,
                histories,
            },
            issues,
        })
    }

    /// Serializes the desktop state document (pretty-printed, newline-terminated).
    pub fn to_document_json(&self) -> String {
        let history = Tool::WITH_HISTORY
            .iter()
            .filter_map(|&tool| Some((document_slug(tool), self.histories.get(tool)?)))
            .collect();
        let document = StateDocumentOut {
            schema_version: DOCUMENT_SCHEMA_VERSION,
            theme: self.theme.as_str(),
            sidebar_open: self.sidebar_open,
            history,
        };
        let mut text = serde_json::to_string_pretty(&document).unwrap_or_default();
        text.push('\n');
        text
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::HistoryEntry;

    /// `localStorage` contents captured from the original app running in Chromium.
    fn captured_local_storage() -> HashMap<&'static str, &'static str> {
        HashMap::from([
            (
                "keytester.clickSpeed.history",
                r#"[{"id":"1ff1ce7a-9dd4-470f-8540-279457a2cb28","value":1.6,"date":1796663255309}]"#,
            ),
            (
                "keytester.refreshRate.history",
                r#"[{"id":"efc026c4-8d9f-4601-9121-6fef5da9131b","value":60,"date":1796663267749}]"#,
            ),
            (
                "keytester.pollingRate.history",
                r#"[{"id":"9afa6d72-a3de-479a-9643-37a98cd484a9","value":59,"date":1796663259666}]"#,
            ),
            (
                "keytester.reactionTimer.history",
                r#"[{"id":"ca5679fe-8a8a-4997-85cb-f3901e695f23","value":1429,"date":1796663248492}]"#,
            ),
            ("keytester.sidebarOpen", "true"),
            ("keytester-theme", "dark"),
        ])
    }

    #[test]
    fn reads_the_original_local_storage_layout() {
        let storage = captured_local_storage();
        let loaded =
            PersistedState::from_local_storage(|key| storage.get(key).map(|v| (*v).to_owned()));
        assert!(loaded.issues.is_empty(), "{:?}", loaded.issues);
        let state = loaded.state;
        assert_eq!(state.theme, ThemePreference::Dark);
        assert_eq!(state.sidebar_open, Some(true));
        assert_eq!(state.histories.total_entries(), 4);
        let clicks = state.histories.get(Tool::ClickSpeed).expect("history");
        assert_eq!(
            clicks.entries(),
            &[HistoryEntry {
                id: "1ff1ce7a-9dd4-470f-8540-279457a2cb28".to_owned(),
                value: 1.6,
                date: 1_796_663_255_309,
            }]
        );
    }

    #[test]
    fn writes_back_byte_identical_values() {
        let storage = captured_local_storage();
        let state =
            PersistedState::from_local_storage(|key| storage.get(key).map(|v| (*v).to_owned()))
                .state;
        for (key, value) in state.to_local_storage() {
            assert_eq!(storage.get(key).copied(), Some(value.as_str()), "{key}");
        }
    }

    #[test]
    fn empty_storage_gives_defaults() {
        let loaded = PersistedState::from_local_storage(|_| None);
        assert_eq!(loaded, Loaded::default());
    }

    #[test]
    fn bad_values_fall_back_like_the_original() {
        let storage = HashMap::from([
            ("keytester-theme", "purple"),
            ("keytester.sidebarOpen", "yes"),
            ("keytester.reactionTimer.history", "{not json"),
            ("keytester.clickSpeed.history", "null"),
            (
                "keytester.pollingRate.history",
                r#"[{"id":"a","value":1,"date":2}, 5]"#,
            ),
            ("keytester.refreshRate.history", ""),
        ]);
        let loaded =
            PersistedState::from_local_storage(|key| storage.get(key).map(|v| (*v).to_owned()));
        assert_eq!(loaded.state.theme, ThemePreference::System);
        assert_eq!(loaded.state.sidebar_open, Some(false));
        assert_eq!(loaded.state.histories.total_entries(), 1);
        let locations: Vec<&str> = loaded.issues.iter().map(|i| i.location.as_str()).collect();
        assert_eq!(
            locations,
            [
                "keytester.reactionTimer.history",
                "keytester.clickSpeed.history",
                "keytester.pollingRate.history"
            ]
        );
    }

    #[test]
    fn document_round_trips() {
        let storage = captured_local_storage();
        let state =
            PersistedState::from_local_storage(|key| storage.get(key).map(|v| (*v).to_owned()))
                .state;
        let text = state.to_document_json();
        let loaded = PersistedState::from_document_json(&text).expect("valid");
        assert!(loaded.issues.is_empty());
        assert_eq!(loaded.state, state);
        assert!(text.contains("\"schemaVersion\": 1"));
        assert!(text.contains("\"value\": 1429,"), "{text}");
        assert!(text.find("\"id\"") < text.find("\"value\""), "{text}");
    }

    #[test]
    fn document_tolerates_missing_and_unknown_fields() {
        let loaded = PersistedState::from_document_json(
            r#"{"schemaVersion":1,"futureField":{"x":1},"history":{"clickSpeed":"oops"}}"#,
        )
        .expect("valid");
        assert_eq!(loaded.state.theme, ThemePreference::System);
        assert_eq!(loaded.state.sidebar_open, None);
        assert_eq!(loaded.issues.len(), 1);
        assert_eq!(loaded.issues[0].location, "history.clickSpeed");
    }

    #[test]
    fn document_rejects_garbage_and_newer_schemas() {
        assert!(matches!(
            PersistedState::from_document_json("[]"),
            Err(DocumentError::Malformed(_))
        ));
        assert!(matches!(
            PersistedState::from_document_json(r#"{"theme":"dark"}"#),
            Err(DocumentError::Malformed(_))
        ));
        assert!(matches!(
            PersistedState::from_document_json(r#"{"schemaVersion":2}"#),
            Err(DocumentError::NewerSchema(2))
        ));
    }
}
