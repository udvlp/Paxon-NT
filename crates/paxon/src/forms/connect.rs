//! The connect dialog.

use super::dsl::{anchor, cancel, ctl, label, panel, window};
use i18n::Language;
use i18n::form::connect as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts};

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
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    // the buttons stay in the middle
    let middle = Anchors { left: false, top: true, right: false, bottom: false };
    window(
        id::FORM,
        300,
        210,
        Window {
            caption: tr(t::TITLE),
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            // (with the frame: no smaller than it opens first)
            min_width: 316,
            min_height: 249,
            key_preview: true,
            ..Default::default()
        },
    )
    .children([
        panel(id::FIELDS_PANEL, Edge::Sunken)
            .inner(Edge::Raised)
            .at(6, 6, 288, 165)
            .anchors(Anchors::ALL)
            .tab(0)
            .children([
                label(id::CALL_LABEL, tr(t::CALL_LABEL)).at(6, 12, 130, 13),
                label(id::PORTS_LABEL, tr(t::PORTS_LABEL)).at(120, 64, 130, 13),
                label(id::MY_CALL_LABEL, tr(t::MY_CALL_LABEL)).at(6, 64, 110, 13),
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
                .at(120, 83, 162, 75)
                .anchors(Anchors::ALL)
                .tab(2),
                ctl(
                    id::CALL,
                    Kind::ComboBox(Box::new(ComboBox {
                        drop_count: 10,
                        char_case: CharCase::Upper,
                        ..Default::default()
                    })),
                )
                .at(6, 31, 276, 23)
                .anchors(anchor::LEFT_TOP_RIGHT)
                .font("Fixedsys", -12)
                .tab(0),
                ctl(
                    id::MY_CALL,
                    Kind::ComboBox(Box::new(ComboBox {
                        drop_count: 10,
                        char_case: CharCase::Upper,
                        ..Default::default()
                    })),
                )
                .at(6, 83, 103, 23)
                .font("Fixedsys", -12)
                .tab(1),
            ]),
        panel(id::BUTTON_PANEL, Edge::None)
            .at(0, 173, 300, 36)
            .anchors(anchor::LEFT_RIGHT_BOTTOM)
            .tab(1)
            .children([
                ctl(
                    id::OK,
                    Kind::Button(Button {
                        caption: tr(t::OK),
                        default: true,
                        ..Default::default()
                    }),
                )
                .at(68, 6, 79, 23)
                .anchors(middle)
                .tab(0),
                cancel(id::CANCEL, tr(t::CANCEL)).at(152, 6, 79, 23).anchors(middle).tab(1),
            ]),
    ])
    .finish(fonts)
}
