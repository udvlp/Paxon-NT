//! The clipboard: the system's, or one in memory.

/// The clipboard, behind a trait so tests run without one.
pub trait Clipboard {
    fn get(&mut self) -> Option<String>;
    fn set(&mut self, text: &str);

    /// Whether there is text to paste.
    fn has_text(&mut self) -> bool {
        self.get().is_some_and(|s| !s.is_empty())
    }
}

/// A clipboard in memory (tests, or no system clipboard).
#[derive(Debug, Clone, Default)]
pub struct MemoryClipboard(pub Option<String>);

impl Clipboard for MemoryClipboard {
    fn get(&mut self) -> Option<String> {
        self.0.clone()
    }

    fn set(&mut self, text: &str) {
        self.0 = Some(text.to_string());
    }
}

#[cfg(target_family = "wasm")]
#[path = "clipboard/browser.rs"]
mod system;
#[cfg(not(target_family = "wasm"))]
#[path = "clipboard/native.rs"]
mod system;

pub use system::SystemClipboard;
#[cfg(target_family = "wasm")]
pub(crate) use system::{hand_over, paste_later_with};
