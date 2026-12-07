//! Platform-independent domain logic for Key Tester.
//!
//! This crate holds everything that decides *what* the app measures and stores,
//! with no knowledge of windows, rendering or the platform:
//!
//! * the per-tool state machines ([`reaction`], [`click_speed`], [`polling`], [`refresh`],
//!   [`keyboard`]), driven by explicitly timestamped input so they are deterministic
//!   and testable without a GUI;
//! * the persisted state model ([`persist`]) and its two storage encodings (the original
//!   web app's `localStorage` keys, and the desktop JSON document);
//! * JavaScript-compatible numeric helpers ([`js`]) so that values computed and shown
//!   by the Rust app match what the original TypeScript produced.
//!
//! Time is represented as [`Timestamp`] — milliseconds on a monotonic clock, the same
//! unit and semantics as `performance.now()` in the original implementation.

pub mod click_speed;
pub mod history;
pub mod js;
pub mod keyboard;
pub mod persist;
pub mod polling;
pub mod reaction;
pub mod refresh;
pub mod theme;
pub mod time;
pub mod tool;

pub use history::{History, HistoryEntry};
pub use theme::{ResolvedTheme, ThemePreference};
pub use time::Timestamp;
pub use tool::{Tool, ToolAccent};
