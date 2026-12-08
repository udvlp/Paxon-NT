//! The settings page of the extended settings.

use i18n::Language;
use i18n::form::extended as t;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "extended";
    pub const STATION_ID_GROUP: &str = "station_id_group";
    pub const SEND_SID: &str = "send_sid";
    pub const HIDE_SENT_SID: &str = "hide_sent_sid";
    pub const HIDE_RECEIVED_SID: &str = "hide_received_sid";
    pub const TOOLBAR_GROUP: &str = "toolbar_group";
    pub const HIGH_COLOR: &str = "high_color";
    pub const PGP_GROUP: &str = "pgp_group";
    pub const PGP_COLLECT_KEYS: &str = "pgp_collect_keys";
    pub const PGP_SIMPLE_OUTPUT: &str = "pgp_simple_output";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let mut form = Control::new(
        id::FORM,
        Kind::Window(Window {
            caption: tr(t::TITLE),
            border: Border::ToolWindow,
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            ..Default::default()
        }),
        Rect::new(0, 0, 443, 277),
    );
    form.child(
        id::STATION_ID_GROUP,
        Kind::GroupBox(GroupBox { caption: tr(t::STATION_ID_GROUP), ..Default::default() }),
        Rect::new(6, 102, 235, 79),
        |c| {
            c.tab_order = Some(1);
            c.child(
                id::SEND_SID,
                Kind::CheckBox(CheckBox {
                    caption: tr(t::SEND_SID),
                    multiline: true,
                    ..Default::default()
                }),
                Rect::new(12, 18, 193, 15),
                |c| {
                    c.tab_order = Some(0);
                },
            );
            c.child(
                id::HIDE_SENT_SID,
                Kind::CheckBox(CheckBox {
                    caption: tr(t::HIDE_SENT_SID),
                    multiline: true,
                    ..Default::default()
                }),
                Rect::new(12, 36, 193, 15),
                |c| {
                    c.tab_order = Some(1);
                },
            );
            c.child(
                id::HIDE_RECEIVED_SID,
                Kind::CheckBox(CheckBox {
                    caption: tr(t::HIDE_RECEIVED_SID),
                    multiline: true,
                    ..Default::default()
                }),
                Rect::new(12, 54, 193, 15),
                |c| {
                    c.tab_order = Some(2);
                },
            );
        },
    );
    form.child(
        id::TOOLBAR_GROUP,
        Kind::GroupBox(GroupBox { caption: tr(t::TOOLBAR_GROUP), ..Default::default() }),
        Rect::new(6, 192, 235, 67),
        |c| {
            c.tab_order = Some(2);
            c.child(
                id::HIGH_COLOR,
                Kind::CheckBox(CheckBox {
                    caption: tr(t::HIGH_COLOR),
                    multiline: true,
                    ..Default::default()
                }),
                Rect::new(12, 18, 214, 43),
                |c| {
                    c.tab_order = Some(0);
                },
            );
        },
    );
    form.child(
        id::PGP_GROUP,
        Kind::GroupBox(GroupBox { caption: tr(t::PGP_GROUP), ..Default::default() }),
        Rect::new(6, 6, 235, 85),
        |c| {
            c.tab_order = Some(0);
            c.child(
                id::PGP_COLLECT_KEYS,
                Kind::CheckBox(CheckBox {
                    caption: tr(t::PGP_COLLECT_KEYS),
                    multiline: true,
                    ..Default::default()
                }),
                Rect::new(12, 18, 217, 30),
                |c| {
                    c.tab_order = Some(0);
                },
            );
            c.child(
                id::PGP_SIMPLE_OUTPUT,
                Kind::CheckBox(CheckBox {
                    caption: tr(t::PGP_SIMPLE_OUTPUT),
                    multiline: true,
                    ..Default::default()
                }),
                Rect::new(12, 48, 217, 31),
                |c| {
                    c.tab_order = Some(1);
                },
            );
        },
    );
    form.layout(fonts);
    form
}
