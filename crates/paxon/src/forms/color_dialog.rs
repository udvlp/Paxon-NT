//! The colour dialog in place of the one of Windows: 16 basic colours, 16 custom colours,
//! red, green and blue as numbers with a preview, and a button that puts the colour into the
//! selected (else the next) custom colour. Paxon has no form of its own for it (Delphi shows
//! the dialog of Windows), so there is no reference image; the texts follow the dialog of
//! Windows.

use super::dsl::{B, cancel, ctl, label, ok, window};
use i18n::Language;
use i18n::form::color_dialog as t;
use widgets::widget::*;
use widgets::{Control, Fonts, Rgb, color};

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

/// Names of the controls of this form.
pub mod id {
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

/// Two rows of 8 swatches from `y` with the colours `colors`, named by `name`, in the Tab
/// order from `order`.
fn swatches(
    y: i32,
    colors: [Rgb; 16],
    name: fn(usize) -> String,
    order: i32,
) -> impl Iterator<Item = B> {
    (0..16).map(move |i| {
        let (x, y) = (8 + (i % 8) * 32, y + (i / 8) * 26);
        let c = colors[i as usize];
        ctl(name(i as usize), Kind::ColorButton).at(x, y, 30, 24).tab(order + i).color(c)
    })
}

/// The form with the texts of `lang`, laid out: the basic colours, white custom colours.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let mut kids = vec![label(id::BASE_LABEL, tr(t::BASE_COLORS)).at(8, 8, 150, 13)];
    kids.extend(swatches(27, BASE_COLORS, id::base, 0));
    kids.push(label(id::CUSTOM_LABEL, tr(t::CUSTOM_COLORS)).at(8, 85, 150, 13));
    kids.extend(swatches(104, [color::WINDOW; CUSTOM_COLORS], id::custom, 16));
    let preview =
        Panel { outer_edge: Edge::Sunken, inherit_background: false, ..Default::default() };
    kids.push(ctl(id::PREVIEW, Kind::Panel(preview)).at(8, 166, 64, 71).tab(32));
    let rows = [
        (id::RED_LABEL, id::RED, t::RED),
        (id::GREEN_LABEL, id::GREEN, t::GREEN),
        (id::BLUE_LABEL, id::BLUE, t::BLUE),
    ];
    for (i, (label_name, name, caption)) in rows.into_iter().enumerate() {
        let y = 166 + i as i32 * 25;
        kids.push(label(label_name, tr(caption)).focus(name).at(84, y + 3, 56, 13));
        let edit = Edit { max_length: 3, ..Default::default() };
        kids.push(ctl(name, Kind::Edit(edit)).at(142, y, 40, 21).tab(40 + i as i32));
    }
    let add = Button { caption: tr(t::ADD_CUSTOM), ..Default::default() };
    kids.push(ctl(id::ADD_CUSTOM, Kind::Button(add)).at(186, 166, 80, 23).tab(50));
    kids.push(ok(id::OK, tr(t::OK)).at(108, 243, 75, 23).tab(51));
    kids.push(cancel(id::CANCEL, tr(t::CANCEL)).at(189, 243, 75, 23).tab(52));
    window(
        id::FORM,
        272,
        272,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            placement: Placement::CenterOnOwner,
            ..Default::default()
        },
    )
    .children(kids)
    .finish(fonts)
}
