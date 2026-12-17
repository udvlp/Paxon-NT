//! Input translation: modifier keys, named keys and shortcut characters from winit's key
//! events, the control under the mouse and the mouse pointer over it.

use crate::bitmap::Rect;
use crate::edit::Areas;
use crate::font::Fonts;
use crate::form::Control;
use crate::input::{Key, Mods};
use crate::interact::Path;
use crate::widget::{Cursor, Kind};
use winit::cursor::CursorIcon;
use winit::event::KeyEvent;
use winit::keyboard::{Key as WKey, ModifiersState, NamedKey};

use super::COMBO_BUTTON;

pub(super) fn mods_of(m: ModifiersState) -> Mods {
    // On macOS, Cmd plays the part of Ctrl in shortcuts.
    let cmd = cfg!(target_os = "macos") && m.meta_key();
    Mods { shift: m.shift_key(), ctrl: m.control_key() || cmd, alt: m.alt_key() }
}

/// Whether typed text counts with these modifiers: not with Ctrl or Alt alone (shortcuts), but
/// with Ctrl+Alt (AltGr on Windows) and, on macOS, with Option (it composes characters).
pub(super) fn text_allowed(m: Mods) -> bool {
    if cfg!(target_os = "macos") { !m.ctrl } else { m.ctrl == m.alt }
}

/// `text` without control characters (Tab, Enter, Backspace and Escape arrive as keys).
pub(super) fn printable(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}

const F_KEYS: [NamedKey; 24] = [
    NamedKey::F1,
    NamedKey::F2,
    NamedKey::F3,
    NamedKey::F4,
    NamedKey::F5,
    NamedKey::F6,
    NamedKey::F7,
    NamedKey::F8,
    NamedKey::F9,
    NamedKey::F10,
    NamedKey::F11,
    NamedKey::F12,
    NamedKey::F13,
    NamedKey::F14,
    NamedKey::F15,
    NamedKey::F16,
    NamedKey::F17,
    NamedKey::F18,
    NamedKey::F19,
    NamedKey::F20,
    NamedKey::F21,
    NamedKey::F22,
    NamedKey::F23,
    NamedKey::F24,
];

/// The keys controls react to that are not characters, and Space (a character in winit, a
/// key in Delphi).
pub(super) fn named_key(key: &WKey) -> Option<Key> {
    let n = match key {
        WKey::Named(n) => n,
        WKey::Character(s) if s == " " => return Some(Key::Space),
        _ => return None,
    };
    Some(match n {
        NamedKey::Tab => Key::Tab,
        NamedKey::Enter => Key::Enter,
        NamedKey::Escape => Key::Escape,
        NamedKey::Backspace => Key::Backspace,
        NamedKey::Delete => Key::Delete,
        NamedKey::Insert => Key::Insert,
        NamedKey::ArrowLeft => Key::Left,
        NamedKey::ArrowRight => Key::Right,
        NamedKey::ArrowUp => Key::Up,
        NamedKey::ArrowDown => Key::Down,
        NamedKey::Home => Key::Home,
        NamedKey::End => Key::End,
        NamedKey::PageUp => Key::PageUp,
        NamedKey::PageDown => Key::PageDown,
        NamedKey::ContextMenu => Key::Apps,
        f => Key::F(F_KEYS.iter().position(|k| k == f)? as u8 + 1),
    })
}

/// The character of a key pressed with Ctrl or Alt, in lower case and independent of Shift.
pub(super) fn shortcut_char(event: &KeyEvent) -> Option<char> {
    char_of(&event.key_without_modifiers)
}

pub(super) fn char_of(key: &WKey) -> Option<char> {
    let WKey::Character(s) = key else { return None };
    s.chars().next()?.to_lowercase().next()
}

/// The control at `path` (child indices from the form).
pub(super) fn at_path<'a>(root: &'a Control, path: &Path) -> Option<&'a Control> {
    path.iter().try_fold(root, |c, &i| c.children.get(i))
}

/// Combo boxes with an edit field; the others are lists.
fn combo_has_edit(c: &Control) -> bool {
    matches!(&c.kind, Kind::ComboBox(cb) if crate::lists::is_editable(cb))
}

/// Controls with a text caret.
pub(super) fn has_caret(c: &Control) -> bool {
    match &c.kind {
        Kind::Edit(_) | Kind::InputLine => true,
        Kind::ComboBox(_) => combo_has_edit(c),
        _ => false,
    }
}

/// The children that can be under the mouse, topmost first: the active page of a tab control
/// or stack; otherwise windowed controls above graphic ones, later above earlier.
fn hit_order(c: &Control) -> Vec<&Control> {
    if matches!(c.kind, Kind::Tabs(_)) {
        return c.active_page().map(|i| &c.children[i]).into_iter().collect();
    }
    if let Kind::Stack(st) = &c.kind {
        return c.children.get(st.page_index).into_iter().collect();
    }
    let visible = c.children.iter().filter(|c| c.visible);
    let windowed = visible.clone().filter(|c| !c.kind.is_graphic()).rev();
    windowed.chain(visible.filter(|c| c.kind.is_graphic()).rev()).collect()
}

/// The control at (`x`, `y`) in `c`'s own coordinates, the point in the found control's
/// coordinates, and whether it and all its parents are enabled.
pub(super) fn hit_test(c: &Control, x: i32, y: i32) -> Option<(&Control, i32, i32, bool)> {
    if x < 0 || y < 0 || x >= c.rect.w || y >= c.rect.h {
        return None;
    }
    for child in hit_order(c) {
        if let Some((hit, hx, hy, enabled)) = hit_test(child, x - child.rect.x, y - child.rect.y) {
            return Some((hit, hx, hy, enabled && c.enabled));
        }
    }
    Some((c, x, y, c.enabled))
}

/// The system's mouse pointer for a control's pointer.
pub(super) fn cursor_icon(c: Cursor) -> CursorIcon {
    match c {
        Cursor::SizeNS => CursorIcon::NsResize,
        Cursor::SizeWE => CursorIcon::EwResize,
        Cursor::SizeNESW => CursorIcon::NeswResize,
        Cursor::SizeNWSE => CursorIcon::NwseResize,
        Cursor::SizeAll => CursorIcon::Move,
        Cursor::VSplit => CursorIcon::RowResize,
        Cursor::HSplit => CursorIcon::ColResize,
        Cursor::Hand => CursorIcon::Pointer,
        Cursor::IBeam => CursorIcon::Text,
        Cursor::Arrow => CursorIcon::Default,
        Cursor::Wait => CursorIcon::Wait,
        Cursor::No => CursorIcon::NotAllowed,
        Cursor::Help => CursorIcon::Help,
        Cursor::Cross => CursorIcon::Crosshair,
    }
}

/// Whether the mouse shows the I-beam at (`x`, `y`) of the form: over enabled edits, memos,
/// consoles and the edit field of combo boxes.
pub(super) fn text_cursor_at(root: &Control, fonts: &Fonts, x: i32, y: i32) -> bool {
    let Some((c, cx, cy, true)) = hit_test(root, x, y) else { return false };
    let r = Rect::new(0, 0, c.rect.w, c.rect.h);
    match &c.kind {
        Kind::Console(_) => true,
        Kind::ComboBox(_) => combo_has_edit(c) && cx < c.rect.w - COMBO_BUTTON,
        // the arrow over a memo's or the input line's scroll bars
        Kind::Edit(e) => !Areas::of(r, e, &c.face(fonts)).on_bars(cx, cy),
        Kind::InputLine => !c
            .input
            .as_ref()
            .and_then(|il| il.scroll_bar(&c.face(fonts), r))
            .is_some_and(|(b, _)| b.contains(cx, cy)),
        _ => has_caret(c),
    }
}
