//! The clipboard of the browser. A page may write to it when the user has just done something, but
//! gets its text only with the browser's own paste ([`hand_over`]), or by asking for it, which
//! takes a moment and the user's consent.

use std::cell::{Cell, RefCell};

use super::Clipboard;

thread_local! {
    /// The text of a paste under way.
    static PASTED: RefCell<Option<String>> = const { RefCell::new(None) };
    /// The text the program copied last: what is pasted where the browser gives none.
    static COPIED: RefCell<Option<String>> = const { RefCell::new(None) };
    /// See [`paste_later_with`].
    static LATER: Cell<Option<fn(String)>> = const { Cell::new(None) };
}

/// Pastes into the window with the focus: what the browser hands out after it was asked.
pub(crate) fn paste_later_with(paste: fn(String)) {
    LATER.set(Some(paste));
}

/// The paste that comes now is one of `text`.
pub(crate) fn hand_over(text: String) {
    PASTED.set(Some(text));
    portable::after(std::time::Duration::ZERO, || PASTED.set(None));
}

/// The clipboard of the browser, `None` on a page that did not come over HTTPS.
fn board() -> Option<web_sys::Clipboard> {
    let board = web_sys::window()?.navigator().clipboard();
    (!board.is_undefined()).then_some(board)
}

/// The system's clipboard, through the browser.
#[derive(Default)]
pub struct SystemClipboard;

impl SystemClipboard {
    /// The picture on the clipboard: a page does not get it.
    pub fn get_image(&mut self) -> Option<(usize, usize, Vec<u8>)> {
        None
    }
}

impl Clipboard for SystemClipboard {
    /// The text of the paste under way. Without one (Paste of a menu) the browser is asked, and
    /// the paste comes again with its answer.
    fn get(&mut self) -> Option<String> {
        if let Some(text) = PASTED.with_borrow(Clone::clone) {
            return Some(text);
        }
        portable::spawn(async {
            let asked = match board() {
                Some(b) => wasm_bindgen_futures::JsFuture::from(b.read_text()).await.ok(),
                None => None,
            };
            let text =
                asked.and_then(|t| t.as_string()).or_else(|| COPIED.with_borrow(Clone::clone));
            if let Some(text) = text.filter(|t| !t.is_empty()) {
                if let Some(paste) = LATER.get() {
                    paste(text);
                }
            }
        });
        None
    }

    fn set(&mut self, text: &str) {
        COPIED.set(Some(text.to_string()));
        if let Some(b) = board() {
            let written = b.write_text(text);
            portable::spawn(async move {
                let _ = wasm_bindgen_futures::JsFuture::from(written).await;
            });
        }
    }

    /// (not known before the browser is asked)
    fn has_text(&mut self) -> bool {
        true
    }
}
