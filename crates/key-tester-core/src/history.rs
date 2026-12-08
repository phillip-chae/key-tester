//! Run history (the original `HistoryEntry[]` kept in `localStorage`).

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};
use serde_json::Value;

/// Largest integer a JS number holds exactly (`Number.MAX_SAFE_INTEGER`).
const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// One recorded result.
///
/// Serializes to exactly the JSON the original wrote, `{"id":"…","value":245,"date":1733…}`:
/// integral values are written without a trailing `.0`, as `JSON.stringify` does.
#[derive(Clone, Debug, PartialEq)]
pub struct HistoryEntry {
    /// A UUID string (`crypto.randomUUID()` in the original).
    pub id: String,
    /// The measured value; its unit depends on the tool.
    pub value: f64,
    /// Wall-clock time of the run, in milliseconds since the Unix epoch (`Date.now()`).
    pub date: i64,
}

impl Serialize for HistoryEntry {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut s = serializer.serialize_struct("HistoryEntry", 3)?;
        s.serialize_field("id", &self.id)?;
        if self.value.fract() == 0.0 && self.value.abs() <= MAX_SAFE_INTEGER {
            s.serialize_field("value", &(self.value as i64))?;
        } else {
            s.serialize_field("value", &self.value)?;
        }
        s.serialize_field("date", &self.date)?;
        s.end()
    }
}

impl HistoryEntry {
    /// Validates one element of a stored history array. Returns `None` for elements the
    /// app cannot display (not an object, missing id, non-numeric value or date).
    fn from_value(value: &Value) -> Option<Self> {
        let obj = value.as_object()?;
        let id = match obj.get("id")? {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            _ => return None,
        };
        let entry_value = obj.get("value")?.as_f64().filter(|v| v.is_finite())?;
        let date = obj.get("date")?.as_f64().filter(|d| d.is_finite())?;
        Some(Self {
            id,
            value: entry_value,
            date: date.trunc() as i64,
        })
    }
}

/// Why a stored history could not be read at all.
#[derive(Debug)]
pub enum HistoryParseError {
    Json(serde_json::Error),
    NotAnArray,
}

impl std::fmt::Display for HistoryParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HistoryParseError::Json(err) => write!(f, "invalid JSON: {err}"),
            HistoryParseError::NotAnArray => f.write_str("expected a JSON array"),
        }
    }
}

impl std::error::Error for HistoryParseError {}

/// A tool's results in insertion (chronological) order.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(transparent)]
pub struct History {
    entries: Vec<HistoryEntry>,
}

/// The outcome of leniently reading a stored history.
#[derive(Debug, Default, PartialEq)]
pub struct ParsedHistory {
    pub history: History,
    /// Elements that were present but malformed and therefore dropped.
    pub skipped: usize,
}

impl History {
    /// An empty history, usable in `static`s.
    pub const EMPTY: History = History {
        entries: Vec::new(),
    };

    pub fn new(entries: Vec<HistoryEntry>) -> Self {
        Self { entries }
    }

    pub fn entries(&self) -> &[HistoryEntry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn push(&mut self, entry: HistoryEntry) {
        self.entries.push(entry);
    }

    /// Removes every entry with the given id (the original filtered by id).
    pub fn delete(&mut self, id: &str) {
        self.entries.retain(|entry| entry.id != id);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Entries newest first, as the history panel lists them. The sort is stable, so
    /// entries with equal dates keep insertion order like `Array.prototype.sort`.
    pub fn newest_first(&self) -> Vec<&HistoryEntry> {
        let mut sorted: Vec<&HistoryEntry> = self.entries.iter().collect();
        sorted.sort_by_key(|entry| std::cmp::Reverse(entry.date));
        sorted
    }

    /// Reads a history from its JSON text, keeping every well-formed entry.
    pub fn parse_json(text: &str) -> Result<ParsedHistory, HistoryParseError> {
        let value: Value = serde_json::from_str(text).map_err(HistoryParseError::Json)?;
        Self::from_json_value(&value)
    }

    /// Reads a history from an already-parsed JSON value.
    pub fn from_json_value(value: &Value) -> Result<ParsedHistory, HistoryParseError> {
        let items = value.as_array().ok_or(HistoryParseError::NotAnArray)?;
        let entries: Vec<HistoryEntry> =
            items.iter().filter_map(HistoryEntry::from_value).collect();
        Ok(ParsedHistory {
            skipped: items.len() - entries.len(),
            history: History { entries },
        })
    }

    /// The JSON text the original app would have stored for this history.
    pub fn to_json(&self) -> String {
        // Serializing plain strings and numbers cannot fail.
        serde_json::to_string(self).unwrap_or_else(|_| "[]".to_owned())
    }
}

/// Formats 16 random bytes as an RFC 4122 version-4 UUID string, the format of
/// `crypto.randomUUID()`. Callers supply the randomness so this stays deterministic.
pub fn format_uuid_v4(mut bytes: [u8; 16]) -> String {
    bytes[6] = (bytes[6] & 0x0f) | 0x40; // version 4
    bytes[8] = (bytes[8] & 0x3f) | 0x80; // RFC 4122 variant
    let hex: String = bytes.iter().fold(String::with_capacity(32), |mut acc, b| {
        use std::fmt::Write;
        let _ = write!(acc, "{b:02x}");
        acc
    });
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, value: f64, date: i64) -> HistoryEntry {
        HistoryEntry {
            id: id.to_owned(),
            value,
            date,
        }
    }

    #[test]
    fn serializes_exactly_like_json_stringify() {
        let history = History::new(vec![
            entry(
                "ca5679fe-8a8a-4997-85cb-f3901e695f23",
                1429.0,
                1_796_663_248_492,
            ),
            entry(
                "1ff1ce7a-9dd4-470f-8540-279457a2cb28",
                1.6,
                1_796_663_255_309,
            ),
        ]);
        // Byte-for-byte what the original app stored (captured from Chromium).
        assert_eq!(
            history.to_json(),
            r#"[{"id":"ca5679fe-8a8a-4997-85cb-f3901e695f23","value":1429,"date":1796663248492},{"id":"1ff1ce7a-9dd4-470f-8540-279457a2cb28","value":1.6,"date":1796663255309}]"#
        );
    }

    #[test]
    fn round_trips_through_json() {
        let history = History::new(vec![entry("a", 7.4, 1), entry("b", 60.0, 2)]);
        let parsed = History::parse_json(&history.to_json()).expect("valid");
        assert_eq!(parsed.history, history);
        assert_eq!(parsed.skipped, 0);
    }

    #[test]
    fn keeps_valid_entries_and_counts_malformed_ones() {
        let text = r#"[
            {"id":"ok","value":245,"date":1700000000000},
            {"id":"no-value","date":1},
            {"value":3,"date":1},
            "garbage",
            {"id":7,"value":"12","date":1},
            {"id":8,"value":12.5,"date":1.7e12,"extra":true}
        ]"#;
        let parsed = History::parse_json(text).expect("array");
        assert_eq!(parsed.skipped, 4);
        assert_eq!(
            parsed.history.entries(),
            &[
                entry("ok", 245.0, 1_700_000_000_000),
                entry("8", 12.5, 1_700_000_000_000)
            ]
        );
    }

    #[test]
    fn rejects_non_arrays_and_bad_json() {
        assert!(matches!(
            History::parse_json("{}"),
            Err(HistoryParseError::NotAnArray)
        ));
        assert!(matches!(
            History::parse_json("[1,"),
            Err(HistoryParseError::Json(_))
        ));
    }

    #[test]
    fn sorts_newest_first_stably() {
        let history = History::new(vec![
            entry("a", 1.0, 5),
            entry("b", 2.0, 9),
            entry("c", 3.0, 5),
        ]);
        let ids: Vec<&str> = history
            .newest_first()
            .iter()
            .map(|e| e.id.as_str())
            .collect();
        assert_eq!(ids, ["b", "a", "c"]);
    }

    #[test]
    fn delete_and_clear() {
        let mut history = History::new(vec![entry("a", 1.0, 1), entry("b", 2.0, 2)]);
        history.delete("a");
        assert_eq!(history.len(), 1);
        history.delete("missing");
        assert_eq!(history.len(), 1);
        history.clear();
        assert!(history.is_empty());
    }

    #[test]
    fn uuid_has_version_and_variant_bits() {
        let id = format_uuid_v4([0xff; 16]);
        assert_eq!(id, "ffffffff-ffff-4fff-bfff-ffffffffffff");
        assert_eq!(
            format_uuid_v4([0; 16]),
            "00000000-0000-4000-8000-000000000000"
        );
    }
}
