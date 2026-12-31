//! Small dialogs of the settings: the message box, the own callsign and a colour dialog in
//! place of the one of Windows.

use config::{Color, MyCall};
use widgets::widget::{self, DialogResult, Kind};
use widgets::{Control, Fonts, Rect, Rgb};

use crate::controls::{checked, set_checked, set_enabled, set_text, text};
use crate::forms::callsign::id as callsign;
use crate::forms::message_box::id as msg_box;

/// The buttons of a message box, in the order they appear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsgButton {
    Yes,
    No,
    Ok,
    Cancel,
}

impl MsgButton {
    fn caption(self) -> &'static str {
        use i18n::message_box as M;
        match self {
            MsgButton::Yes => M::YES.text(),
            MsgButton::No => M::NO.text(),
            MsgButton::Ok => M::OK.text(),
            MsgButton::Cancel => M::CANCEL.text(),
        }
    }

    fn result(self) -> DialogResult {
        match self {
            MsgButton::Yes => DialogResult::Yes,
            MsgButton::No => DialogResult::No,
            MsgButton::Ok => DialogResult::Ok,
            MsgButton::Cancel => DialogResult::Cancel,
        }
    }
}

/// The height of the screen in the units of the forms (`Screen.Height` of a program that
/// is not DPI-aware): the primary monitor's pixels in logical pixels at the system's scale
/// (as the window layer draws, 125 % included). 768 where it is not known.
fn screen_height() -> i32 {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetSystemMetrics(index: i32) -> i32;
            fn GetDpiForSystem() -> u32;
        }
        const SM_CYSCREEN: i32 = 1;
        // SAFETY: both take a plain number or nothing and have no other preconditions.
        let (h, dpi) = unsafe { (GetSystemMetrics(SM_CYSCREEN), GetDpiForSystem()) };
        if h > 0 {
            return widgets::Scale::from_dpi(dpi).logical(h);
        }
    }
    768
}

/// The message box form (`form`) with this caption, text and buttons;
/// wider (up to 480 pixels of text) and taller as the text needs, by at most half the
/// screen's height. Shown modally by the caller; the button's `DialogResult` closes it.
pub fn message_box(
    form: Control,
    title: &str,
    message: &str,
    buttons: &[MsgButton],
    fonts: &Fonts,
) -> Control {
    message_box_on(form, title, message, &specs(buttons), fonts, screen_height())
}

/// A button of [`choice_box`]: its caption (with its access key) and the result it closes the
/// box with.
#[derive(Clone, Copy, Debug)]
pub struct Choice<'a> {
    pub caption: &'a str,
    pub result: DialogResult,
}

/// The message box form (`form`) with this caption and text and buttons of their own texts,
/// each as wide as its text needs: the first is the default button, the last the one Esc and
/// the window's close button choose. Otherwise as [`message_box`].
pub fn choice_box(
    form: Control,
    title: &str,
    message: &str,
    choices: &[Choice],
    fonts: &Fonts,
) -> Control {
    choice_box_checked(form, title, message, choices, None, fonts)
}

/// [`choice_box`] with a check box `check` (its caption; unchecked) above the buttons, named
/// [`msg_box::CHECK`], for "do not ask again".
pub fn choice_box_checked(
    form: Control,
    title: &str,
    message: &str,
    choices: &[Choice],
    check: Option<&str>,
    fonts: &Fonts,
) -> Control {
    let n = choices.len();
    let specs: Vec<ButtonSpec> = choices
        .iter()
        .enumerate()
        .map(|(i, c)| ButtonSpec {
            caption: c.caption.to_string(),
            result: c.result,
            default: i == 0,
            cancel: i + 1 == n,
        })
        .collect();
    let mut form = message_box_on(form, title, message, &specs, fonts, screen_height());
    if let Some(caption) = check {
        add_check(&mut form, caption, fonts);
    }
    form
}

/// The height a check box of [`choice_box_checked`] adds to the box, and its own.
const CHECK_ROW: i32 = 25;
const CHECK_H: i32 = 17;

/// Puts the check box `caption` above the buttons: the box grows by a row, the label keeps its
/// place.
fn add_check(form: &mut Control, caption: &str, fonts: &Fonts) {
    let face = fonts.dialog(false);
    // the box, the room before the text, the text
    let w = 13 + 6 + widgets::theme::caption_width(caption, &face) + 4;
    let (cw, ch) = (form.rect.w, form.rect.h);
    if w + 2 * BUTTON_PAD > cw {
        form.set_size(w + 2 * BUTTON_PAD, ch, fonts);
        if let Some(l) = form.find_mut(msg_box::MESSAGE) {
            l.rect.w += w + 2 * BUTTON_PAD - cw;
        }
    }
    let (cw, ch) = (form.rect.w, form.rect.h);
    form.set_size(cw, ch + CHECK_ROW, fonts);
    if let Some(panel) = form.find_mut(msg_box::BUTTON_PANEL) {
        let shift = |c: &mut Control| c.rect.y += CHECK_ROW;
        panel.children.iter_mut().for_each(shift);
        // (placed at the bottom again by the layout)
        panel.rect.h += CHECK_ROW;
        // the buttons centred again in the box as wide as it is now
        let row: i32 = panel.children.iter().map(|c| c.rect.w).sum::<i32>()
            + (panel.children.len() as i32 - 1).max(0) * BUTTON_GAP;
        let mut x = cw / 2 - row / 2;
        for c in &mut panel.children {
            c.rect.x = x;
            x += c.rect.w + BUTTON_GAP;
        }
        let kind =
            Kind::CheckBox(widget::CheckBox { caption: caption.into(), ..Default::default() });
        let rect = Rect::new(cw / 2 - w / 2, 0, w, CHECK_H);
        let mut check = panel.new_child(msg_box::CHECK, kind, rect);
        check.tab_order = Some(panel.children.len() as i32);
        panel.children.push(check);
    }
    form.layout(fonts);
}

/// A button of a message box as it is laid out.
struct ButtonSpec {
    caption: String,
    result: DialogResult,
    default: bool,
    cancel: bool,
}

/// The buttons of [`message_box`]: OK, else Yes, is the default button; Cancel, else No, else
/// OK is the one Esc chooses.
fn specs(buttons: &[MsgButton]) -> Vec<ButtonSpec> {
    let default = if buttons.contains(&MsgButton::Ok) {
        Some(MsgButton::Ok)
    } else if buttons.contains(&MsgButton::Yes) {
        Some(MsgButton::Yes)
    } else {
        None
    };
    let cancel = if buttons.contains(&MsgButton::Cancel) {
        MsgButton::Cancel
    } else if buttons.contains(&MsgButton::No) {
        MsgButton::No
    } else {
        MsgButton::Ok
    };
    buttons
        .iter()
        .map(|&b| ButtonSpec {
            caption: b.caption().to_string(),
            result: b.result(),
            default: Some(b) == default,
            cancel: b == cancel,
        })
        .collect()
}

/// The narrowest a button of a message box is, and the room between two.
const BUTTON_W: i32 = 79;
const BUTTON_GAP: i32 = 6;
/// The room left and right of a button's text inside it, and of the row of buttons in the box.
const BUTTON_PAD: i32 = 12;

/// `text` with its line breaks as `\n`: the texts break lines with `\r` as the Delphi version's
/// did (`MessageBox` took CR, LF and CR LF), the label only with `\n`.
fn line_breaks(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// `message_box` on a screen `screen_h` high.
fn message_box_on(
    mut form: Control,
    title: &str,
    message: &str,
    buttons: &[ButtonSpec],
    fonts: &Fonts,
    screen_h: i32,
) -> Control {
    form.set_caption(title);
    let message = &line_breaks(message);
    // each button as wide as its text needs, at least as the Delphi version's
    let face = fonts.dialog(false);
    let widths: Vec<i32> = buttons
        .iter()
        .map(|b| (widgets::theme::caption_width(&b.caption, &face) + 2 * BUTTON_PAD).max(BUTTON_W))
        .collect();
    let row = widths.iter().sum::<i32>() + (widths.len() as i32 - 1).max(0) * BUTTON_GAP;
    let Some(label) = form.find_mut(msg_box::MESSAGE) else {
        return form;
    };
    label.set_caption(message);
    let font = label.font.clone();
    let (lw, lh) = (label.rect.w, label.rect.h);
    // a line as high as at the highest of the system's scales (100 % to 500 % in quarters): the
    // label draws its lines as high as the scaled font is in logical pixels, rounded up (14
    // instead of 13 for Tahoma 8 at 175 %), and the box does not know where it will be shown
    let line_h = (96..=480)
        .step_by(24)
        .map(|dpi| {
            let s = widgets::Scale::from_dpi(dpi);
            fonts.at(s).face(&font.name, font.height, font.bold).scaled_height(s)
        })
        .max()
        .unwrap_or(13);
    // as many lines as at the scale that breaks the text into the most (the label wraps by
    // the width the text is drawn with there)
    let text_h = |w: i32| {
        let lines = (96..=480)
            .step_by(24)
            .map(|dpi| {
                let s = widgets::Scale::from_dpi(dpi);
                let face = fonts.at(s).face(&font.name, font.height, font.bold);
                widgets::theme::scaled_wrap_words(message, w, &face, s).len()
            })
            .max()
            .unwrap_or(1);
        lines as i32 * line_h
    };
    let (mut cw, mut ch) = (form.rect.w, form.rect.h);
    let mut label_w = lw;
    if text_h(lw) > lh && lw < 480 {
        let d = 480 - lw;
        cw += d;
        label_w += d;
    }
    // the row of buttons fits
    let d = row + 2 * BUTTON_PAD - cw;
    if d > 0 {
        cw += d;
        label_w += d;
    }
    let d = (text_h(label_w) - lh).min(screen_h / 2);
    let label_h = if d > 0 {
        ch += d;
        lh + d
    } else {
        lh
    };
    form.set_size(cw, ch, fonts);
    if let Some(l) = form.find_mut(msg_box::MESSAGE) {
        l.rect.w = label_w;
        l.rect.h = label_h;
    }
    if let Some(panel) = form.find_mut(msg_box::BUTTON_PANEL) {
        let mut x = panel.rect.w / 2 - row / 2;
        for (i, (b, &w)) in buttons.iter().zip(&widths).enumerate() {
            let kind = Kind::Button(widget::Button {
                caption: b.caption.clone(),
                default: b.default,
                cancel: b.cancel,
                dialog_result: b.result,
                ..Default::default()
            });
            let rect = Rect::new(x, 0, w, 23);
            x += w + BUTTON_GAP;
            let mut button = panel.new_child(&msg_box::button(i), kind, rect);
            button.tab_order = Some(i as i32);
            panel.children.push(button);
        }
    }
    form.layout(fonts);
    form
}

// ---------------------------------------------------------------------------------------------
// Own callsign

fn check_name(ssid: u8) -> &'static str {
    callsign::SSID_BOXES[usize::from(ssid)]
}

/// The call and its SSIDs shown.
pub fn callsign_fill(form: &mut Control, call: &MyCall) {
    set_text(form, callsign::CALL, &call.call);
    for s in 0..16u8 {
        set_checked(form, check_name(s), call.ssids.contains(&s));
    }
    callsign_edit_change(form);
}

/// The call changed: with "-SSID" in it the SSID boxes do not count.
pub fn callsign_edit_change(form: &mut Control) {
    let b = !text(form, callsign::CALL).unwrap_or_default().contains('-');
    for name in [callsign::SSIDS, callsign::ALL, callsign::NONE] {
        set_enabled(form, name, b);
    }
    for s in 0..16u8 {
        set_enabled(form, check_name(s), b);
    }
    callsign_check_ok(form);
}

/// All SSIDs on or off.
pub fn callsign_all(form: &mut Control, on: bool) {
    for s in 0..16u8 {
        set_checked(form, check_name(s), on);
    }
    callsign_check_ok(form);
}

/// OK only for a call of 3 to 6 letters and digits with an SSID 0..15 or at
/// least one SSID box checked.
pub fn callsign_check_ok(form: &mut Control) {
    let s = text(form, callsign::CALL).unwrap_or_default().trim().to_uppercase();
    let any_checked = (0..16u8).any(|i| checked(form, check_name(i)).unwrap_or(false));
    let ok = callsign_valid(&s, any_checked);
    set_enabled(form, callsign::OK, ok);
}

fn callsign_valid(s: &str, any_checked: bool) -> bool {
    if s.chars().count() < 3 {
        return false;
    }
    let (call, ssid) = match s.split_once('-') {
        Some((c, n)) => (c, Some(n)),
        None => (s, None),
    };
    match ssid {
        Some(n) => {
            if !n.parse::<i64>().is_ok_and(|n| (0..=15).contains(&n)) {
                return false;
            }
        }
        None if !any_checked => return false,
        None => {}
    }
    (3..=6).contains(&call.chars().count())
        && call.chars().all(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
}

/// What `Run` takes over after OK: the call in capitals; "CALL-n" with this one SSID, else the
/// checked ones.
pub fn callsign_read(form: &Control) -> MyCall {
    let s = text(form, callsign::CALL).unwrap_or_default().trim().to_uppercase();
    match s.split_once('-') {
        Some((c, n)) => MyCall { call: c.to_string(), ssids: vec![n.parse().unwrap_or(0)] },
        None => MyCall {
            call: s.clone(),
            ssids: (0..16u8).filter(|&i| checked(form, check_name(i)).unwrap_or(false)).collect(),
        },
    }
}

// ---------------------------------------------------------------------------------------------
// Colour dialog

pub use crate::forms::color_dialog::id as color_id;
pub use crate::forms::color_dialog::{BASE_COLORS, CUSTOM_COLORS};

pub const COLOR_DIALOG: &str = color_id::FORM;

/// The custom colours as the colour dialog starts with them: the stored ones, without any the
/// default colours of the settings; white for the rest.
pub fn custom_colors(stored: &[Color]) -> Vec<Color> {
    let mut v: Vec<Color> =
        if stored.is_empty() { config::DEFAULT_COLORS.to_vec() } else { stored.to_vec() };
    v.resize(CUSTOM_COLORS, Color::WHITE);
    v
}

/// The colour dialog (the form `color_dialog`, as loaded) with the custom colours `custom` and
/// the colour `color` in the numbers.
pub fn color_dialog(mut form: Control, color: Rgb, custom: &[Color]) -> Control {
    for (i, &c) in custom.iter().enumerate().take(CUSTOM_COLORS) {
        if let Some(b) = form.find_mut(&color_id::custom(i)) {
            b.color = crate::settings_form::rgb(c);
        }
    }
    color_dialog_show(&mut form, color);
    form
}

/// The colour in the numbers and the preview.
pub fn color_dialog_show(form: &mut Control, c: Rgb) {
    set_text(form, color_id::RED, &c.r().to_string());
    set_text(form, color_id::GREEN, &c.g().to_string());
    set_text(form, color_id::BLUE, &c.b().to_string());
    if let Some(p) = form.find_mut(color_id::PREVIEW) {
        p.color = c;
    }
}

/// The colour of the numbers (a number that is none counts as 0, larger ones as 255).
pub fn color_dialog_color(form: &Control) -> Rgb {
    let n = |name: &str| crate::controls::read_number(form, name, 0, 0, 255) as u8;
    Rgb::new(n(color_id::RED), n(color_id::GREEN), n(color_id::BLUE))
}

/// The numbers changed: the preview follows.
pub fn color_dialog_numbers_changed(form: &mut Control) {
    let c = color_dialog_color(form);
    if let Some(p) = form.find_mut(color_id::PREVIEW) {
        p.color = c;
    }
}

/// The colours of the custom swatches.
pub fn color_dialog_custom(form: &Control) -> Vec<Color> {
    (0..CUSTOM_COLORS)
        .map(|i| {
            form.find(&color_id::custom(i))
                .map(|b| crate::settings_form::setting_color(b.color))
                .unwrap_or(Color::WHITE)
        })
        .collect()
}

/// The first control inside `within` (a page) the Tab key stops at, shown and enabled; as
/// `FindNextControl (Page, true, true, false)` finds the control a page change focuses.
pub fn first_tab_stop(root: &Control, within: &str) -> Option<String> {
    use widgets::interact::{find_path, tab_stops};
    let page = find_path(root, within)?;
    let stop =
        tab_stops(root).into_iter().find(|s| s.len() > page.len() && s.starts_with(&page))?;
    let mut c = root;
    for &i in &stop {
        c = c.children.get(i)?;
    }
    Some(c.name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A long message makes the box taller, by at most half the screen's height.
    #[test]
    fn message_box_grows_up_to_half_the_screen() {
        let fonts = Fonts::new(None, &[]);
        let form = || crate::forms::message_box::build(i18n::Language::German, &fonts);
        let h0 = form().rect.h;
        let long = "Zeile\n".repeat(200);
        for screen in [600, 1000] {
            let f =
                message_box_on(form(), "Paxon", &long, &specs(&[MsgButton::Ok]), &fonts, screen);
            assert_eq!(f.rect.h - h0, screen / 2, "{screen}");
        }
        let f = message_box_on(form(), "Paxon", "kurz", &specs(&[MsgButton::Ok]), &fonts, 600);
        assert_eq!(f.rect.h, h0);
    }

    /// Lines broken with CR as in the texts: no CR left in the label, and every line within it.
    #[test]
    fn message_box_breaks_lines_at_cr() {
        let fonts = Fonts::new(None, &[]);
        let form = crate::forms::message_box::build(i18n::Language::German, &fonts);
        let text = "Soll Paxon nach neuen Versionen suchen, bei jedem Start und dann stündlich?\r\r\
                    Dazu fragt Paxon bei GitHub (api.github.com) nach der neuesten Version. GitHub \
                    erfährt dabei deine IP-Adresse und die Version von Paxon, sonst nichts.\r\n\
                    Ende";
        let f = message_box_on(
            form,
            "Paxon",
            text,
            &specs(&[MsgButton::Yes, MsgButton::No]),
            &fonts,
            1000,
        );
        let label = f.find(msg_box::MESSAGE).unwrap();
        assert!(!label.caption().contains('\r'));
        assert_eq!(label.caption().matches('\n').count(), 3);
        let face = label.face(&fonts);
        let lines = widgets::theme::wrap_words(label.caption(), label.rect.w, &face);
        assert!(lines.len() >= 5, "{lines:?}");
        for l in &lines {
            assert!(widgets::theme::caption_width(l, &face) <= label.rect.w, "{l}");
        }
        assert!(lines.len() as i32 * face.height() <= label.rect.h);
        // also as drawn at the fractional scales, whose lines are higher (no line cut off at
        // 175 %)
        for dpi in [120, 144, 168, 192, 216] {
            let s = widgets::Scale::from_dpi(dpi);
            let font = &label.font;
            let lh = fonts.at(s).face(&font.name, font.height, font.bold).scaled_height(s);
            assert!(lines.len() as i32 * lh <= label.rect.h, "{dpi} dpi");
        }
    }

    /// At every scale the label breaks the text by the width it is drawn with there: each
    /// line within the label (no "und" cut off at 200 %), all lines within its height.
    #[test]
    fn message_box_lines_fit_as_drawn_at_every_scale() {
        let fonts = Fonts::new(None, &[]);
        let form = crate::forms::message_box::build(i18n::Language::German, &fonts);
        let text = "Paxon NT 4.0.4024 ist heruntergeladen. Paxon wird jetzt beendet, installiert \
                    die neue Version und startet sie wieder.";
        let f = message_box_on(
            form,
            "Paxon",
            text,
            &specs(&[MsgButton::Ok, MsgButton::Cancel]),
            &fonts,
            1000,
        );
        let label = f.find(msg_box::MESSAGE).unwrap();
        let font = &label.font;
        for dpi in (96..=480).step_by(24) {
            let s = widgets::Scale::from_dpi(dpi);
            let face = fonts.at(s).face(&font.name, font.height, font.bold);
            let lines = widgets::theme::scaled_wrap_words(label.caption(), label.rect.w, &face, s);
            for l in &lines {
                let w = widgets::theme::scaled_caption_width(l, &face, s);
                assert!(w <= label.rect.w, "{dpi} dpi: {l} ({w} in {})", label.rect.w);
            }
            assert!(lines.len() as i32 * face.scaled_height(s) <= label.rect.h, "{dpi} dpi");
        }
    }

    /// Buttons of their own texts: each as wide as its text needs (at least as an OK button),
    /// side by side within the box, the first the default, the last the one Esc chooses.
    #[test]
    fn choice_box_buttons_fit_their_texts() {
        let fonts = Fonts::new(None, &[]).with_selawik();
        let form = crate::forms::message_box::build(i18n::Language::German, &fonts);
        let choices = [
            Choice { caption: "Auf &diesem Rechner weiterarbeiten", result: DialogResult::Ignore },
            Choice { caption: "&Ja", result: DialogResult::Yes },
            Choice { caption: "&Beenden", result: DialogResult::Abort },
        ];
        let f = choice_box(form, "Paxon", "kurz", &choices, &fonts);
        let panel = f.find(msg_box::BUTTON_PANEL).unwrap();
        let face = fonts.dialog(false);
        let mut right = 0;
        for (i, c) in choices.iter().enumerate() {
            let b = panel.find(&msg_box::button(i)).unwrap();
            assert!(b.rect.w >= BUTTON_W, "{}", c.caption);
            assert!(b.rect.w >= widgets::theme::caption_width(c.caption, &face) + 2 * BUTTON_PAD);
            assert!(b.rect.x >= right + if i > 0 { BUTTON_GAP } else { BUTTON_PAD });
            right = b.rect.x + b.rect.w;
            let Kind::Button(btn) = &b.kind else { panic!("{}", c.caption) };
            assert_eq!(btn.dialog_result, c.result);
            assert_eq!((btn.default, btn.cancel), (i == 0, i == 2), "{}", c.caption);
        }
        assert!(right + BUTTON_PAD <= panel.rect.w, "{right} in {}", panel.rect.w);
    }

    #[test]
    fn callsigns_as_the_dialog_takes_them() {
        assert!(callsign_valid("DG1FAZ", true));
        assert!(!callsign_valid("DG1FAZ", false));
        assert!(callsign_valid("DG1FAZ-7", false));
        assert!(!callsign_valid("DG1FAZ-16", true));
        assert!(!callsign_valid("DG1FAZ-", true));
        assert!(!callsign_valid("DG1FAZX", true));
        assert!(!callsign_valid("DG", true));
        assert!(!callsign_valid("DG/FAZ", true));
    }

    #[test]
    fn the_colour_dialog_shows_and_reads_the_colour() {
        let fonts = Fonts::new(None, &[]);
        let custom = custom_colors(&[]);
        assert_eq!(custom.len(), CUSTOM_COLORS);
        assert_eq!(custom[0], config::DEFAULT_COLORS[0]);
        let form = crate::forms::color_dialog::build(i18n::Language::German, &fonts);
        let mut f = color_dialog(form, Rgb::new(1, 2, 3), &custom);
        assert_eq!(color_dialog_color(&f), Rgb::new(1, 2, 3));
        set_text(&mut f, color_id::GREEN, "300");
        color_dialog_numbers_changed(&mut f);
        assert_eq!(f.find(color_id::PREVIEW).unwrap().color, Rgb::new(1, 255, 3));
        assert_eq!(color_dialog_custom(&f), custom);
    }
}
