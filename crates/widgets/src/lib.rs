//! Paxon's widget layer. Everything is drawn by our own code into a CPU framebuffer, so the
//! program looks the same on every system: like a classic desktop program on Windows 11.

#[cfg(not(target_family = "wasm"))]
pub mod access;
pub mod bars;
pub mod bitmap;
pub mod chart;
pub mod color;
pub mod console;
#[cfg(not(windows))]
mod desktop;
pub mod edit;
pub mod fon;
pub mod font;
pub mod form;
pub mod glyph;
pub mod hint;
pub mod images;
pub mod input;
pub mod inputline;
pub mod interact;
pub mod lists;
pub mod menu;
#[cfg(windows)]
mod ole_drop;
pub mod props;
pub mod retranslate;
pub mod rtf;
pub mod scale;
mod scrollbar;
pub mod smoothing;
pub mod status_mark;
pub mod theme;
pub mod toolbar;
mod tuning;
pub mod vector;
pub mod widget;
pub mod window;

pub use bitmap::{Bitmap, Rect};
pub use color::Rgb;
pub use font::{Face, Fonts, ScaledFonts};
pub use form::{Control, ControlId};
pub use scale::Scale;
