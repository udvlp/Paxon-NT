//! The clipboard of a desktop system.

use super::Clipboard;

/// The system clipboard. Keep one for the program's lifetime: on X11 the copied text is only
/// available while it exists.
#[derive(Default)]
pub struct SystemClipboard(Option<arboard::Clipboard>);

impl SystemClipboard {
    fn board(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.0.is_none() {
            self.0 = arboard::Clipboard::new().ok();
        }
        self.0.as_mut()
    }

    /// The picture on the clipboard: width, height and its pixels as RGBA, row by row.
    pub fn get_image(&mut self) -> Option<(usize, usize, Vec<u8>)> {
        let i = self.board()?.get_image().ok()?;
        Some((i.width, i.height, i.bytes.into_owned()))
    }
}

impl Clipboard for SystemClipboard {
    fn get(&mut self) -> Option<String> {
        self.board()?.get_text().ok()
    }

    fn set(&mut self, text: &str) {
        let text = if cfg!(windows) { text.replace('\n', "\r\n") } else { text.to_string() };
        if let Some(b) = self.board() {
            let _ = b.set_text(text);
        }
    }
}
