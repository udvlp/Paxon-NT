//! The connect dialog.

use i18n::Language;
use i18n::form::connect as t;
use widgets::form::Align;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect, Rgb};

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
    let mut form = Control::new(
        id::FORM,
        Kind::Window(Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            key_preview: true,
            ..Default::default()
        }),
        Rect::new(0, 0, 348, 201),
    );
    form.child(
        id::FIELDS_PANEL,
        Kind::Panel(Panel {
            outer_edge: Edge::Sunken,
            inner_edge: Edge::Raised,
            ..Default::default()
        }),
        Rect::new(54, 6, 289, 157),
        |c| {
            c.tab_order = Some(0);
            c.child(
                id::CALL_LABEL,
                Kind::Label(Label { caption: tr(t::CALL_LABEL), ..Default::default() }),
                Rect::new(6, 12, 130, 13),
                |_| {},
            );
            c.child(
                id::PORTS_LABEL,
                Kind::Label(Label { caption: tr(t::PORTS_LABEL), ..Default::default() }),
                Rect::new(120, 60, 130, 13),
                |_| {},
            );
            c.child(
                id::MY_CALL_LABEL,
                Kind::Label(Label { caption: tr(t::MY_CALL_LABEL), ..Default::default() }),
                Rect::new(6, 60, 103, 13),
                |_| {},
            );
            c.child(
                id::PORTS,
                Kind::ListView(ListView {
                    columns: vec![Column { width: 50, auto_size: true, ..Default::default() }],
                    show_headers: false,
                    read_only: true,
                    hide_selection: false,
                    column_click: false,
                    ..Default::default()
                }),
                Rect::new(120, 75, 162, 75),
                |c| {
                    c.tab_order = Some(2);
                },
            );
            c.child(
                id::CALL,
                Kind::ComboBox(ComboBox {
                    drop_count: 10,
                    char_case: CharCase::Upper,
                    ..Default::default()
                }),
                Rect::new(6, 27, 277, 23),
                |c| {
                    c.font.name = "Fixedsys".into();
                    c.font.height = -12;
                    c.tab_order = Some(0);
                },
            );
            c.child(
                id::MY_CALL,
                Kind::ComboBox(ComboBox {
                    drop_count: 10,
                    char_case: CharCase::Upper,
                    ..Default::default()
                }),
                Rect::new(6, 75, 103, 23),
                |c| {
                    c.font.name = "Fixedsys".into();
                    c.font.height = -12;
                    c.tab_order = Some(1);
                },
            );
        },
    );
    form.child(
        id::BUTTON_PANEL,
        Kind::Panel(Panel { outer_edge: Edge::None, ..Default::default() }),
        Rect::new(48, 165, 298, 35),
        |c| {
            c.tab_order = Some(1);
            c.child(
                id::OK,
                Kind::Button(Button { caption: tr(t::OK), default: true, ..Default::default() }),
                Rect::new(68, 6, 79, 23),
                |c| {
                    c.tab_order = Some(0);
                },
            );
            c.child(
                id::CANCEL,
                Kind::Button(Button {
                    caption: tr(t::CANCEL),
                    cancel: true,
                    dialog_result: DialogResult::Cancel,
                    ..Default::default()
                }),
                Rect::new(152, 6, 79, 23),
                |c| {
                    c.tab_order = Some(1);
                },
            );
        },
    );
    form.child(
        id::IMAGE_PANEL,
        Kind::Panel(Panel { outer_edge: Edge::None, ..Default::default() }),
        Rect::new(0, 0, 48, 201),
        |c| {
            c.align = Align::Left;
            c.color = Rgb::new(171, 171, 171);
            c.tab_order = Some(2);
            c.child(
                id::IMAGE,
                Kind::Image(Image { stretch: true, ..Default::default() }),
                Rect::new(0, 0, 48, 201),
                |c| {
                    c.align = Align::Left;
                },
            );
        },
    );
    form.layout(fonts);
    form
}
