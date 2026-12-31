//! The clipboard of a desktop system.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::Clipboard;

type Board = RefCell<Option<arboard::Clipboard>>;

thread_local! {
    /// The clipboard all windows share while one of them is there.
    static SHARED: RefCell<Weak<Board>> = const { RefCell::new(Weak::new()) };
}

/// The system clipboard. On X11 the copied text is only available while the clipboard it was
/// copied with exists: all of the thread's are one, so that what a dialog copied is still there
/// when the dialog has closed. It ends with the last of them.
pub struct SystemClipboard(Rc<Board>);

impl Default for SystemClipboard {
    fn default() -> Self {
        SHARED.with_borrow_mut(|shared| {
            let board = shared.upgrade().unwrap_or_default();
            *shared = Rc::downgrade(&board);
            SystemClipboard(board)
        })
    }
}

impl SystemClipboard {
    /// Runs `f` on the clipboard, opened when it is first used.
    fn with<T>(&self, f: impl FnOnce(&mut arboard::Clipboard) -> Option<T>) -> Option<T> {
        let mut board = self.0.borrow_mut();
        if board.is_none() {
            *board = arboard::Clipboard::new().ok();
        }
        f(board.as_mut()?)
    }

    /// The picture on the clipboard: width, height and its pixels as RGBA, row by row.
    pub fn get_image(&mut self) -> Option<(usize, usize, Vec<u8>)> {
        let i = self.with(|b| b.get_image().ok())?;
        Some((i.width, i.height, i.bytes.into_owned()))
    }
}

/// Text as the system's clipboard has it: with CR LF on Windows, whatever its lines end with.
fn for_system(text: &str) -> String {
    match cfg!(windows) {
        true => text.replace("\r\n", "\n").replace('\n', "\r\n"),
        false => text.to_string(),
    }
}

impl Clipboard for SystemClipboard {
    fn get(&mut self) -> Option<String> {
        self.with(|b| b.get_text().ok())
    }

    fn set(&mut self, text: &str) {
        self.with(|b| b.set_text(for_system(text)).ok());
    }

    /// On Windows asked without fetching it. On Linux text is taken to be there: fetching it
    /// waits for the program that has it, seconds if that one hangs.
    fn has_text(&mut self) -> bool {
        #[cfg(windows)]
        {
            #[link(name = "user32")]
            unsafe extern "system" {
                fn IsClipboardFormatAvailable(format: u32) -> i32;
            }
            const CF_UNICODETEXT: u32 = 13;
            // SAFETY: only asks for a format; the clipboard need not be open
            unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) != 0 }
        }
        #[cfg(target_os = "macos")]
        {
            self.get().is_some_and(|s| !s.is_empty())
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_clipboards_are_one_and_lines_end_as_the_system_has_them() {
        let (a, b) = (SystemClipboard::default(), SystemClipboard::default());
        assert!(Rc::ptr_eq(&a.0, &b.0));
        drop(a);
        assert!(Rc::ptr_eq(&b.0, &SystemClipboard::default().0));
        let want = if cfg!(windows) { "a\r\nb\r\nc" } else { "a\r\nb\nc" };
        assert_eq!(for_system("a\r\nb\nc"), want);
    }
}
