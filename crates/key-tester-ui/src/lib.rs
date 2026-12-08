//! The Key Tester user interface, drawn with egui.
//!
//! This crate is host-agnostic: the native desktop host (`key-tester` binary) and the
//! WebAssembly host both create a [`KeyTesterApp`], feed it timestamped input and
//! call [`KeyTesterApp::ui`] once per frame.

pub mod anim;
mod app;
mod input;
mod pages;
mod shell;
pub mod text;
pub mod theme;
mod timefmt;
pub mod widgets;

pub use app::{AppConfig, KeyTesterApp};
pub use input::{InputEvent, Routing, TimedInput};
pub use pages::polling::PointerTiming;
pub use timefmt::{HourCycle, format_local_time};
