//! Notifications of the operating system: a note that something has happened while the program
//! is not in front. A click on one tells the program for which channel it was.
//!
//! Windows shows them by an icon in the notification area, which stays while there is something
//! not seen yet and works on every version of Windows without an entry in the start menu. On
//! macOS the notification centre shows them, for the program in its bundle only and once the
//! user has allowed it. Elsewhere the desktop's notification service does (D-Bus,
//! `org.freedesktop.Notifications`). A system without any shows nothing.
//!
//! Nothing here holds up the caller: each system has a thread of its own (macOS its centre).

#[cfg(any(all(unix, not(target_os = "macos")), test))]
mod dbus;
#[cfg(all(unix, not(target_os = "macos")))]
mod desktop;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[cfg(target_family = "wasm")]
mod browser;

#[cfg(target_family = "wasm")]
use browser::Shown;
#[cfg(all(unix, not(target_os = "macos")))]
use desktop::Shown;
#[cfg(target_os = "macos")]
use macos::Shown;
#[cfg(windows)]
use windows::Shown;

/// The longest title and text (characters) of a note; the systems show no more of them.
const MAX_TITLE: usize = 60;
const MAX_TEXT: usize = 240;

/// What a notification says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Note {
    pub title: String,
    pub text: String,
    /// What it is about, given back when the user clicks on it; a new note about the same
    /// takes the place of the one before.
    pub channel: usize,
}

/// Told by a click on a notification: its [`Note::channel`]. Called on any thread.
pub type Clicked = std::sync::Arc<dyn Fn(usize) + Send + Sync>;

/// Shows the notifications of a program.
pub struct Notifier {
    clicked: Clicked,
    /// Made with the first note: a program that shows none has no icon and no connection.
    shown: Option<Shown>,
}

/// The user wants notifications: a browser is asked whether the page may show them.
#[cfg(target_family = "wasm")]
pub fn wanted() {
    browser::ask();
}

impl Notifier {
    pub fn new(clicked: Clicked) -> Notifier {
        Notifier { clicked, shown: None }
    }

    pub fn show(&mut self, note: Note) {
        let note = Note {
            title: shorten(&note.title, MAX_TITLE),
            text: shorten(&note.text, MAX_TEXT),
            channel: note.channel,
        };
        self.shown.get_or_insert_with(|| Shown::new(self.clicked.clone())).show(note);
    }

    /// The user has seen them: the notifications still there go.
    pub fn clear(&mut self) {
        if let Some(s) = &mut self.shown {
            s.clear();
        }
    }
}

/// `text` on one line of `max` characters at most, control characters as blanks.
fn shorten(text: &str, max: usize) -> String {
    let mut line = String::new();
    for word in text.split(|c: char| c.is_whitespace() || c.is_control()) {
        if !word.is_empty() {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    match line.char_indices().nth(max) {
        None => line,
        Some(_) => line.chars().take(max - 1).chain(['…']).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_one_short_line() {
        assert_eq!(shorten("  Hallo\r\nWelt\t\x07 ! ", 60), "Hallo Welt !");
        assert_eq!(shorten("äöüß", 4), "äöüß");
        assert_eq!(shorten("äöüßx", 4), "äöü…");
        assert_eq!(shorten("\r\n", 4), "");
    }

    /// Shows a real notification for a few seconds, for a look at it (and a click):
    /// `cargo test -p services notify::tests::shown -- --ignored --nocapture`.
    #[test]
    #[ignore = "shows a notification on the desktop"]
    fn shown() {
        let clicked: Clicked = std::sync::Arc::new(|c| println!("clicked: {c}"));
        let mut n = Notifier::new(clicked);
        let note = |text: &str| Note { title: "DL1ABC".into(), text: text.into(), channel: 3 };
        n.show(note("Verbindung hergestellt"));
        std::thread::sleep(std::time::Duration::from_secs(2));
        n.show(note("Grüße <b>& mehr</b>"));
        std::thread::sleep(std::time::Duration::from_secs(8));
        n.clear();
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}
