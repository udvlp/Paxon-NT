//! The connect dialog.

use super::dsl::{cancel, ctl, label, panel, window};
use i18n::Language;
use i18n::form::connect as t;
use widgets::form::Align;
use widgets::widget::*;
use widgets::{Control, Fonts, Rgb};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "connect";
    pub const FIELDS_PANEL: &str = "fields_panel";
    pub const CALL_LABEL: &str = "call_label";
    pub const PORTS_LABEL: &str = "ports_label";
    pub const MY_CALL_LABEL: &str = "my_call_label";
    pub const PORTS: &str = "ports";
    pub const CALL: &str = "call";
    pub const MY_CALL: &str = "my_call";
    pub const BUTTON_PANEL: &str = "button_panel";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub const IMAGE_PANEL: &str = "image_panel";
    pub const IMAGE: &str = "image";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        348,
        201,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            key_preview: true,
            ..Default::default()
        },
    )
    .children([
        panel(id::FIELDS_PANEL, Edge::Sunken)
            .inner(Edge::Raised)
            .at(54, 6, 289, 157)
            .tab(0)
            .children([
                label(id::CALL_LABEL, tr(t::CALL_LABEL)).at(6, 12, 130, 13),
                label(id::PORTS_LABEL, tr(t::PORTS_LABEL)).at(120, 60, 130, 13),
                label(id::MY_CALL_LABEL, tr(t::MY_CALL_LABEL)).at(6, 60, 103, 13),
                ctl(
                    id::PORTS,
                    Kind::ListView(ListView {
                        columns: vec![Column { width: 50, auto_size: true, ..Default::default() }],
                        show_headers: false,
                        read_only: true,
                        hide_selection: false,
                        column_click: false,
                        ..Default::default()
                    }),
                )
                .at(120, 75, 162, 75)
                .tab(2),
                ctl(
                    id::CALL,
                    Kind::ComboBox(ComboBox {
                        drop_count: 10,
                        char_case: CharCase::Upper,
                        ..Default::default()
                    }),
                )
                .at(6, 27, 277, 23)
                .font("Fixedsys", -12)
                .tab(0),
                ctl(
                    id::MY_CALL,
                    Kind::ComboBox(ComboBox {
                        drop_count: 10,
                        char_case: CharCase::Upper,
                        ..Default::default()
                    }),
                )
                .at(6, 75, 103, 23)
                .font("Fixedsys", -12)
                .tab(1),
            ]),
        panel(id::BUTTON_PANEL, Edge::None).at(48, 165, 298, 35).tab(1).children([
            ctl(
                id::OK,
                Kind::Button(Button { caption: tr(t::OK), default: true, ..Default::default() }),
            )
            .at(68, 6, 79, 23)
            .tab(0),
            cancel(id::CANCEL, tr(t::CANCEL)).at(152, 6, 79, 23).tab(1),
        ]),
        panel(id::IMAGE_PANEL, Edge::None)
            .at(0, 0, 48, 201)
            .align(Align::Left)
            .color(Rgb::new(171, 171, 171))
            .tab(2)
            .children([ctl(id::IMAGE, Kind::Image(Image { stretch: true, ..Default::default() }))
                .at(0, 0, 48, 201)
                .align(Align::Left)]),
    ])
    .finish(fonts)
}
