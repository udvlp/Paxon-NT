//! Two small dialogs of the main window: Help › Info and the command dialog (Escape).

use widgets::input::{Event, Key, Mods, MouseButton};
use widgets::widget::DialogResult;
use widgets::window::{AppEvent, Context, Flow};

use super::dialogs::Dialog;
use super::{App, images, ui};
use crate::Forms;
use crate::forms::command::id as command;
use crate::forms::info::id as info;

/// Height of the strip at the top of the info window that moves it (the caption height less
/// 2 pixels).
const INFO_MOVE_STRIP: i32 = 21;

/// Help › Info: closes on a click inside it or on Escape, Enter or Space; pressed in its top
/// strip it moves with the mouse.
#[derive(Default)]
struct InfoDialog {
    /// The window is being moved (pressed in its top strip).
    moving: bool,
}

impl Dialog for InfoDialog {
    fn key(
        &mut self,
        _: &mut App,
        _: &Forms,
        _: &mut Context,
        key: Key,
        mods: Mods,
    ) -> Option<Flow> {
        let plain = mods == Mods::default();
        (plain && matches!(key, Key::Escape | Key::Enter | Key::Space))
            .then_some(Flow::Close(DialogResult::Cancel))
    }

    /// Pressed in the top strip the window moves with the mouse; released elsewhere inside it,
    /// it closes.
    fn mouse(&mut self, _: &mut App, cx: &mut Context, event: &AppEvent) -> Flow {
        match *event {
            AppEvent::MouseDown(MouseButton::Left, _, y) => {
                self.moving = y < INFO_MOVE_STRIP;
                if self.moving {
                    cx.drag_window();
                }
                Flow::Continue
            }
            AppEvent::MouseUp(MouseButton::Left, x, y) => {
                let (w, h) = (cx.root().rect.w, cx.root().rect.h);
                let close = !std::mem::take(&mut self.moving) && x >= 0 && y >= 0 && x < w && y < h;
                if close { Flow::Close(DialogResult::Cancel) } else { Flow::Continue }
            }
            _ => Flow::Continue,
        }
    }
}

/// The command dialog: connect (then the connect dialog opens) or disconnect.
struct CommandDialog;

impl Dialog for CommandDialog {
    fn event(&mut self, app: &mut App, _: &Forms, _: &mut Context, event: &Event) -> Flow {
        match event {
            Event::Click(n) if n == command::DISCONNECT => {
                app.disconnect();
                Flow::Close(DialogResult::Cancel)
            }
            _ => Flow::Continue,
        }
    }

    fn key(
        &mut self,
        app: &mut App,
        _: &Forms,
        _: &mut Context,
        key: Key,
        mods: Mods,
    ) -> Option<Flow> {
        Some(if command_key(key, mods)? {
            Flow::Close(DialogResult::Ok)
        } else {
            app.disconnect();
            Flow::Close(DialogResult::Cancel)
        })
    }

    /// OK: the connect dialog takes over.
    fn closed(
        self: Box<Self>,
        app: &mut App,
        forms: &Forms,
        cx: &mut Context,
        result: DialogResult,
        _: &mut widgets::Control,
    ) {
        if result == DialogResult::Ok {
            app.open_connect(forms, cx);
        }
    }
}

/// A key of the command dialog (Esc), in either case (`Upcase(Key)`): C or V connects
/// (`true`), T or D disconnects (`false`).
fn command_key(key: Key, mods: Mods) -> Option<bool> {
    let Key::Char(c) = key else { return None };
    if mods.ctrl || mods.alt {
        return None;
    }
    match c.to_ascii_uppercase() {
        'C' | 'V' => Some(true),
        'T' | 'D' => Some(false),
        _ => None,
    }
}

impl App {
    /// Help › Info: the version with the architecture in bold and the logo.
    pub(super) fn open_info(&mut self, forms: &Forms, cx: &mut Context) {
        let mut d = match forms.live_form(info::FORM, Some(0), cx.fonts()) {
            Ok(d) => d,
            Err(e) => return crate::log::error(format_args!("{}: {e}", info::FORM)),
        };
        use crate::version::{ARCH, RELEASE};
        ui::set_caption(&mut d, info::VERSION, &format!("Version {RELEASE} ({ARCH})"));
        if let Some(c) = d.find_mut(info::VERSION) {
            c.font.bold = true;
        }
        images::load_picture(cx.fonts(), &mut d, info::LOGO, "Logo.jpg");
        self.dialogs.show_modal(cx, d, InfoDialog::default());
    }

    /// The command dialog (Escape in the main window).
    pub(super) fn open_command(&mut self, forms: &Forms, cx: &mut Context) {
        match forms.live_form(command::FORM, Some(0), cx.fonts()) {
            Ok(d) => {
                self.dialogs.show_modal(cx, d, CommandDialog);
            }
            Err(e) => crate::log::error(format_args!("{}: {e}", command::FORM)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_dialog_keys_in_either_case() {
        let none = Mods::default();
        let shift = Mods { shift: true, ..Mods::default() };
        for c in ['c', 'C', 'v', 'V'] {
            assert_eq!(command_key(Key::Char(c), none), Some(true), "{c}");
            assert_eq!(command_key(Key::Char(c), shift), Some(true), "{c}");
        }
        for c in ['t', 'T', 'd', 'D'] {
            assert_eq!(command_key(Key::Char(c), none), Some(false), "{c}");
        }
        let ctrl = Mods { ctrl: true, ..Mods::default() };
        assert_eq!(command_key(Key::Char('c'), ctrl), None);
        assert_eq!(command_key(Key::Char('x'), none), None);
        assert_eq!(command_key(Key::Enter, none), None);
    }
}
