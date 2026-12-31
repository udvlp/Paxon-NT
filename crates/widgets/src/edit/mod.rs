//! Text editing for edit boxes and memos: caret, selection, undo, clipboard, keyboard and mouse
//! as the Windows EDIT control handles them, and painting.
//!
//! The text is a `String` with `\n` line breaks; positions are char indices (a line break is one
//! char). Layout (wrapping, x positions) is computed from the text and kept apart from it, and
//! every change is reported as a `Splice`, so the main window's input line can build on this
//! model with per-character colours.
//!
//! Positions and areas are logical pixels; `area` is the rectangle `theme::edit` returns.

mod bars;
mod clipboard;
mod editor;
mod layout;
mod menu;
mod model;
mod options;
mod paint;
mod state;
mod text;
mod view;

#[cfg(test)]
mod tests;

pub use bars::{Areas, paint_bars};
pub use clipboard::*;
pub use editor::*;
pub use layout::*;
pub use menu::*;
pub use model::Edit;
pub use options::*;
pub use paint::*;
pub use state::*;
pub(crate) use text::put_edited;
pub use text::{normalize_newlines, set_text};
pub use view::{Geometry, text_area};
