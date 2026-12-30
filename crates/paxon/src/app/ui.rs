//! Helpers of the main window's actions and dialogs: the controls' properties, the message box
//! and what goes to the operating system (file dialogs, browser) behind a trait, so that tests
//! can drive the actions without windows.

use std::path::{Path, PathBuf};

use crate::forms::message_box::id as msg_box;
use widgets::widget::Kind;
use widgets::{Control, Fonts};

use crate::Forms;

/// What the actions ask of the system.
pub trait Host {
    /// An open dialog for several files: the files chosen, none if cancelled.
    fn pick_files(&mut self, title: &str, dir: &Path) -> Vec<PathBuf>;
    /// An open dialog for one file, `filter` as `text|pattern|…` pairs.
    fn pick_file(&mut self, title: &str, dir: &Path, filter: &str) -> Option<PathBuf>;
    /// The folder chosen, starting at `dir`.
    fn pick_folder(&mut self, title: &str, dir: &Path) -> Option<PathBuf>;
    /// A save dialog: the file chosen, `filter` as `text|pattern|…` pairs.
    fn pick_save(&mut self, title: &str, dir: &Path, name: &str, filter: &str) -> Option<PathBuf>;
    /// Opens a web page in the browser.
    fn open_url(&mut self, url: &str) -> std::io::Result<()>;
    /// The simple system beep.
    fn beep(&mut self);
    /// What makes the link to the core `choice` names for the settings file `settings`, run
    /// on a thread of its own (the core switcher).
    fn core_connector(
        &mut self,
        choice: &crate::link::CoreChoice,
        settings: &Path,
        wake: paxcore::Waker,
    ) -> super::core_switch::Connector;
    /// What tries the core on another computer `choice` names, run on a thread of its own
    /// (Add another computer).
    fn core_tryer(&mut self, choice: &crate::link::CoreChoice) -> super::core_dlg::Tryer;
    /// The text on the clipboard (an access line copied there).
    fn clipboard_text(&mut self) -> Option<String>;
    /// The picture on the clipboard: width, height and its pixels as RGBA.
    fn clipboard_image(&mut self) -> Option<(usize, usize, Vec<u8>)>;
    /// Shows a notification; `clicked` (that of the first one) hears of clicks on them.
    fn show_note(&mut self, note: services::notify::Note, clicked: services::notify::Clicked);
    /// The user has seen the notifications: they go.
    fn clear_notes(&mut self);
}

/// The real system (`crate::os`).
#[derive(Default)]
pub struct System {
    notifier: Option<services::notify::Notifier>,
}

impl Host for System {
    fn pick_files(&mut self, title: &str, dir: &Path) -> Vec<PathBuf> {
        crate::os::pick_files(title, dir)
    }

    fn pick_file(&mut self, title: &str, dir: &Path, filter: &str) -> Option<PathBuf> {
        crate::os::pick_file(title, dir, filter)
    }

    fn pick_folder(&mut self, title: &str, dir: &Path) -> Option<PathBuf> {
        crate::os::pick_folder(title, dir)
    }

    fn pick_save(&mut self, title: &str, dir: &Path, name: &str, filter: &str) -> Option<PathBuf> {
        crate::os::pick_save(title, dir, name, filter)
    }

    fn open_url(&mut self, url: &str) -> std::io::Result<()> {
        crate::os::open_url(url)
    }

    fn beep(&mut self) {
        crate::os::beep();
    }

    fn core_connector(
        &mut self,
        choice: &crate::link::CoreChoice,
        settings: &Path,
        wake: paxcore::Waker,
    ) -> super::core_switch::Connector {
        let (choice, settings) = (choice.clone(), settings.to_path_buf());
        #[cfg(not(target_family = "wasm"))]
        return Box::new(move |done| done(super::core_switch::connect(&choice, &settings, wake)));
        #[cfg(target_family = "wasm")]
        {
            let _ = settings;
            Box::new(move |done| super::core_switch::begin(&choice, wake, done))
        }
    }

    fn core_tryer(&mut self, choice: &crate::link::CoreChoice) -> super::core_dlg::Tryer {
        let choice = choice.clone();
        #[cfg(not(target_family = "wasm"))]
        return Box::new(move |done| done(choice.try_core()));
        #[cfg(target_family = "wasm")]
        Box::new(move |done| choice.begin_try(done))
    }

    fn clipboard_text(&mut self) -> Option<String> {
        // (a browser gives it only with a paste)
        if cfg!(target_family = "wasm") {
            return None;
        }
        use widgets::edit::Clipboard;
        Box::<widgets::edit::SystemClipboard>::default().get()
    }

    fn clipboard_image(&mut self) -> Option<(usize, usize, Vec<u8>)> {
        Box::<widgets::edit::SystemClipboard>::default().get_image()
    }

    fn show_note(&mut self, note: services::notify::Note, clicked: services::notify::Clicked) {
        self.notifier.get_or_insert_with(|| services::notify::Notifier::new(clicked)).show(note);
    }

    fn clear_notes(&mut self) {
        if let Some(n) = &mut self.notifier {
            n.clear();
        }
    }
}

// Properties of controls ----------------------------------------------------------------------

/// Word wrap of a memo.
pub fn set_word_wrap(form: &mut Control, name: &str, on: bool) {
    if let Some(Kind::Edit(e)) = form.find_mut(name).map(|c| &mut c.kind) {
        e.word_wrap = on;
    }
}

/// Makes a button the default button (Enter) or not.
pub fn set_default(form: &mut Control, name: &str, on: bool) {
    if let Some(Kind::Button(b)) = form.find_mut(name).map(|c| &mut c.kind) {
        b.default = on;
    }
}

pub use crate::controls::{set_caption, set_checked, set_enabled, set_text};

/// Whether a check box is checked; false for none.
pub fn checked(form: &Control, name: &str) -> bool {
    crate::controls::checked(form, name).unwrap_or(false)
}

pub fn enabled(form: &Control, name: &str) -> bool {
    form.find(name).is_some_and(|c| c.enabled)
}

/// The text of an edit or memo; empty for none.
pub fn text(form: &Control, name: &str) -> String {
    crate::controls::text(form, name).unwrap_or_default()
}

/// The items of a list box, none selected.
pub fn set_list_items(form: &mut Control, name: &str, items: &[String]) {
    if let Some(c) = form.find_mut(name) {
        c.set_items(items, None);
        c.reset_list();
    }
}

pub use crate::controls::items as list_items;

/// Enables or disables an action and the menu and toolbar items that run it.
pub fn set_action_enabled(root: &mut Control, action: &str, on: bool) {
    root.update_action(action, |s| s.enabled = on);
}

/// Checks or unchecks an action and the menu and toolbar items that run it.
pub fn set_action_checked(root: &mut Control, action: &str, on: bool) {
    root.update_action(action, |s| s.checked = on);
}

/// The picture of an action and the menu and toolbar items that run it.
pub fn set_action_image(root: &mut Control, action: &str, image: Option<usize>) {
    root.update_action(action, |s| s.image_index = image);
}

// The message box ----------------------------------------------------------------------------

/// The buttons of a message box.
pub use crate::dialogs::MsgButton as Button;

/// A message box: `caption` and `text` with the buttons centred below, the window wider
/// and taller as the text needs ([`crate::dialogs::message_box`]); OK (else Yes) is the
/// default button, Cancel (else No, else OK) the cancel button.
pub fn message_box(
    forms: &Forms,
    fonts: &Fonts,
    caption: &str,
    text: &str,
    buttons: &[Button],
) -> Option<Control> {
    let form = match forms.load(msg_box::FORM, fonts) {
        Ok(f) => f,
        Err(e) => {
            crate::log::error(format_args!("message_box: {e}"));
            return None;
        }
    };
    Some(crate::dialogs::message_box(form, caption, text, buttons, fonts))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_box_buttons() {
        let forms = Forms::default();
        let fonts = crate::resources::fonts();
        let f = message_box(
            &forms,
            &fonts,
            "Paxon",
            "Ausgabefenster löschen?",
            &[Button::Yes, Button::No],
        )
        .unwrap();
        assert_eq!(f.caption(), "Paxon");
        let yes = f.find(&msg_box::button(0)).unwrap();
        let no = f.find(&msg_box::button(1)).unwrap();
        let (Kind::Button(yb), Kind::Button(nb)) = (&yes.kind, &no.kind) else {
            panic!("buttons");
        };
        assert_eq!(yb.dialog_result, widgets::widget::DialogResult::Yes);
        assert!(yb.default);
        assert!(nb.cancel);
        // centred: 289 wide, two buttons of 79 with 6 between
        assert_eq!(yes.rect.x, (289 - 164) / 2);
        assert_eq!(no.rect.x - yes.rect.x, 85);
        // a long message: wider and taller (up to 480 pixels of text)
        let long = "Fehler beim Öffnen der Datenbank. ".repeat(30);
        let f = message_box(&forms, &fonts, "Paxon", &long, &[Button::Ok]).unwrap();
        let label = f.find(msg_box::MESSAGE).unwrap();
        assert_eq!(label.rect.w, 480);
        let short = message_box(&forms, &fonts, "Paxon", "Kurz", &[Button::Ok]).unwrap();
        let short = short.find(msg_box::MESSAGE).unwrap().rect.h;
        assert!(label.rect.h > short, "{} {short}", label.rect.h);
    }
}
