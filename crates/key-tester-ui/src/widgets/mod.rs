//! The design-system primitives (the original `components/ui`).

mod badge;
mod button;
mod glass;
mod icon;
mod overlay;
mod segmented;

pub use badge::{Badge, BadgeTone};
pub use button::{Button, ButtonSize, ButtonVariant};
pub use glass::{Elevation, Shadow, paint_glass, paint_shadow};
pub use icon::{Icon, paint_icon};
pub use overlay::{
    ConfirmDialog, DialogAction, Popover, PopoverState, close_button, focus_visible,
    paint_default_outline, paint_focus_ring, title_tooltip, tooltip, update_focus_visible,
};
pub use segmented::{SegmentedControl, SegmentedOption};
