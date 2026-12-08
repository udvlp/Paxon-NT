//! Small dialogs of the settings: the message box, the own callsign and a colour dialog in
//! place of the one of Windows.

use config::{Color, MyCall};
use widgets::widget::{self, DialogResult, Kind};
use widgets::{Control, Fonts, Rect, Rgb};

use crate::controls::{checked, set_checked, set_enabled, set_text, text, wrap};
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
/// is not DPI-aware): the primary monitor's pixels divided by the drawing scale. 768 where it
/// is not known.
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
        // the forms are drawn at whole scales (as the window layer rounds them)
        let scale = ((dpi as f64 / 96.0).round() as i32).max(1);
        if h > 0 {
            return h / scale;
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
    message_box_on(form, title, message, buttons, fonts, screen_height())
}

/// `message_box` on a screen `screen_h` high.
fn message_box_on(
    mut form: Control,
    title: &str,
    message: &str,
    buttons: &[MsgButton],
    fonts: &Fonts,
    screen_h: i32,
) -> Control {
    form.set_caption(title);
    let Some(label) = form.find_mut(msg_box::MESSAGE) else {
        return form;
    };
    label.set_caption(message);
    let font = label.font.clone();
    let (lw, lh) = (label.rect.w, label.rect.h);
    let line_h = fonts.face(&font.name, font.height, font.bold).height();
    let text_h = |w: i32| wrap(message, w, fonts, &font).len() as i32 * line_h;
    let (mut cw, mut ch) = (form.rect.w, form.rect.h);
    let mut label_w = lw;
    if text_h(lw) > lh && lw < 480 {
        let d = 480 - lw;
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
    if let Some(panel) = form.find_mut(msg_box::BUTTON_PANEL) {
        let n = buttons.len() as i32;
        let x0 = panel.rect.w / 2 - (n * 79 + (n - 1).max(0) * 6) / 2;
        for (i, &b) in buttons.iter().enumerate() {
            let kind = Kind::Button(widget::Button {
                caption: b.caption().to_string(),
                default: Some(b) == default,
                cancel: b == cancel,
                dialog_result: b.result(),
                glyph: None,
            });
            let rect = Rect::new(x0 + i as i32 * (79 + 6), 0, 79, 23);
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

/// The basic colours of the colour dialog (the 16 colours of the VGA palette).
pub const BASE_COLORS: [Rgb; 16] = [
    Rgb::hex(0x000000),
    Rgb::hex(0x800000),
    Rgb::hex(0x008000),
    Rgb::hex(0x808000),
    Rgb::hex(0x000080),
    Rgb::hex(0x800080),
    Rgb::hex(0x008080),
    Rgb::hex(0x808080),
    Rgb::hex(0xC0C0C0),
    Rgb::hex(0xFF0000),
    Rgb::hex(0x00FF00),
    Rgb::hex(0xFFFF00),
    Rgb::hex(0x0000FF),
    Rgb::hex(0xFF00FF),
    Rgb::hex(0x00FFFF),
    Rgb::hex(0xFFFFFF),
];

/// Number of custom colours.
pub const CUSTOM_COLORS: usize = 16;

pub const COLOR_DIALOG: &str = color_id::FORM;

/// Names of the controls of the colour dialog.
pub mod color_id {
    pub const FORM: &str = "color_dialog";
    pub const BASE_LABEL: &str = "base_label";
    pub const CUSTOM_LABEL: &str = "custom_label";
    pub const PREVIEW: &str = "preview";
    pub const RED_LABEL: &str = "red_label";
    pub const RED: &str = "red";
    pub const GREEN_LABEL: &str = "green_label";
    pub const GREEN: &str = "green";
    pub const BLUE_LABEL: &str = "blue_label";
    pub const BLUE: &str = "blue";
    pub const ADD_CUSTOM: &str = "add_custom";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    /// The swatches of the basic and of the custom colours: the prefix and the number in two
    /// digits.
    pub const BASE_PREFIX: &str = "base_";
    pub const CUSTOM_PREFIX: &str = "custom_";

    pub fn base(i: usize) -> String {
        format!("{BASE_PREFIX}{i:02}")
    }

    pub fn custom(i: usize) -> String {
        format!("{CUSTOM_PREFIX}{i:02}")
    }
}

/// The custom colours as the colour dialog starts with them: the stored ones, without any the
/// default colours of the settings; white for the rest.
pub fn custom_colors(stored: &[Color]) -> Vec<Color> {
    let mut v: Vec<Color> =
        if stored.is_empty() { config::DEFAULT_COLORS.to_vec() } else { stored.to_vec() };
    v.resize(CUSTOM_COLORS, Color::WHITE);
    v
}

/// A simple colour dialog in place of the one of Windows: 16 basic colours,
/// the 16 custom colours, red, green and blue as numbers with a preview, and a button that
/// puts the colour into the selected (else the next) custom colour.
pub fn color_dialog(color: Rgb, custom: &[Color], fonts: &Fonts) -> Control {
    let window = widget::Window {
        caption: "Farbe".into(),
        border: widget::Border::Dialog,
        placement: widget::Placement::CenterOnOwner,
        ..widget::Window::default()
    };
    let mut form = Control::new(COLOR_DIALOG, Kind::Window(window), Rect::new(0, 0, 272, 262));
    let add = |form: &mut Control, name: &str, kind: Kind, rect: Rect, tab: Option<i32>| {
        let mut c = form.new_child(name, kind, rect);
        c.tab_order = tab;
        form.children.push(c);
    };
    let label = |caption: &str| {
        Kind::Label(widget::Label { caption: caption.to_string(), ..widget::Label::default() })
    };
    let button = |caption: &str, dialog_result| {
        Kind::Button(widget::Button {
            caption: caption.to_string(),
            dialog_result,
            ..widget::Button::default()
        })
    };
    add(&mut form, color_id::BASE_LABEL, label("Grundfarben:"), Rect::new(8, 8, 150, 13), None);
    let mut order = 0;
    for i in 0..16 {
        let (x, y) = (8 + (i % 8) * 32, 24 + (i / 8) * 26);
        add(
            &mut form,
            &color_id::base(i as usize),
            Kind::ColorButton,
            Rect::new(x, y, 30, 24),
            Some(order),
        );
        order += 1;
    }
    let custom_label = label("Benutzerdefinierte Farben:");
    add(&mut form, color_id::CUSTOM_LABEL, custom_label, Rect::new(8, 82, 150, 13), None);
    for i in 0..CUSTOM_COLORS as i32 {
        let (x, y) = (8 + (i % 8) * 32, 98 + (i / 8) * 26);
        add(
            &mut form,
            &color_id::custom(i as usize),
            Kind::ColorButton,
            Rect::new(x, y, 30, 24),
            Some(order),
        );
        order += 1;
    }
    let preview = widget::Panel {
        outer_edge: widget::Edge::Sunken,
        inherit_background: false,
        ..widget::Panel::default()
    };
    add(&mut form, color_id::PREVIEW, Kind::Panel(preview), Rect::new(8, 160, 64, 67), Some(order));
    for (i, (label_name, name, caption)) in [
        (color_id::RED_LABEL, color_id::RED, "&Rot:"),
        (color_id::GREEN_LABEL, color_id::GREEN, "&Grün:"),
        (color_id::BLUE_LABEL, color_id::BLUE, "B&lau:"),
    ]
    .iter()
    .enumerate()
    {
        let y = 160 + i as i32 * 24;
        add(&mut form, label_name, label(caption), Rect::new(84, y + 3, 150, 13), None);
        let edit = Kind::Edit(widget::Edit { max_length: 3, ..widget::Edit::default() });
        add(&mut form, name, edit, Rect::new(124, y, 40, 21), Some(40 + i as i32));
    }
    let add_custom = button("&Hinzufügen", DialogResult::None);
    add(&mut form, color_id::ADD_CUSTOM, add_custom, Rect::new(174, 160, 90, 23), Some(50));
    let mut ok = button("OK", DialogResult::Ok);
    if let Kind::Button(b) = &mut ok {
        b.default = true;
    }
    add(&mut form, color_id::OK, ok, Rect::new(108, 234, 75, 23), Some(51));
    let mut cancel = button("Abbrechen", DialogResult::Cancel);
    if let Kind::Button(b) = &mut cancel {
        b.cancel = true;
    }
    add(&mut form, color_id::CANCEL, cancel, Rect::new(189, 234, 75, 23), Some(52));
    form.layout(fonts);
    for (i, &c) in BASE_COLORS.iter().enumerate() {
        if let Some(b) = form.find_mut(&color_id::base(i)) {
            b.color = c;
        }
    }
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
            let f = message_box_on(form(), "Paxon", &long, &[MsgButton::Ok], &fonts, screen);
            assert_eq!(f.rect.h - h0, screen / 2, "{screen}");
        }
        let f = message_box_on(form(), "Paxon", "kurz", &[MsgButton::Ok], &fonts, 600);
        assert_eq!(f.rect.h, h0);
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
        let mut f = color_dialog(Rgb::new(1, 2, 3), &custom, &fonts);
        assert_eq!(color_dialog_color(&f), Rgb::new(1, 2, 3));
        set_text(&mut f, color_id::GREEN, "300");
        color_dialog_numbers_changed(&mut f);
        assert_eq!(f.find(color_id::PREVIEW).unwrap().color, Rgb::new(1, 255, 3));
        assert_eq!(color_dialog_custom(&f), custom);
    }
}
