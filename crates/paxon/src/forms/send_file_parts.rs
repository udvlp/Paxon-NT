//! The dialog that picks the parts of a split file.

use i18n::Language;
use i18n::form::send_file_parts as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "send_file_parts";
    pub const FILE_NAME: &str = "file_name";
    pub const CANCEL: &str = "cancel";
    pub const OK: &str = "ok";
    pub const PARTS: &str = "parts";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let mut form = Control::new(
        id::FORM,
        Kind::Window(Window {
            caption: tr(t::TITLE),
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            placement: Placement::CenterOnOwner,
            min_width: 183,
            min_height: 140,
            ..Default::default()
        }),
        Rect::new(0, 0, 175, 219),
    );
    form.child(
        id::FILE_NAME,
        Kind::Label(Label { caption: tr(t::FILE_NAME), ..Default::default() }),
        Rect::new(6, 6, 163, 13),
        |_| {},
    );
    form.child(
        id::CANCEL,
        Kind::Button(Button {
            caption: tr(t::CANCEL),
            cancel: true,
            dialog_result: DialogResult::Cancel,
            ..Default::default()
        }),
        Rect::new(90, 190, 79, 23),
        |c| {
            c.anchors = Anchors { left: false, top: false, right: true, bottom: true };
            c.tab_order = Some(2);
        },
    );
    form.child(
        id::OK,
        Kind::Button(Button {
            caption: tr(t::OK),
            default: true,
            dialog_result: DialogResult::Ok,
            ..Default::default()
        }),
        Rect::new(6, 190, 79, 23),
        |c| {
            c.anchors = Anchors { left: false, top: false, right: true, bottom: true };
            c.tab_order = Some(1);
        },
    );
    form.child(
        id::PARTS,
        Kind::ListView(ListView {
            columns: vec![Column {
                width: 147,
                min_width: 147,
                max_width: 147,
                ..Default::default()
            }],
            checkboxes: true,
            multi_select: true,
            show_headers: false,
            read_only: true,
            hide_selection: false,
            ..Default::default()
        }),
        Rect::new(6, 24, 163, 161),
        |c| {
            c.anchors = Anchors::ALL;
            c.tab_order = Some(0);
            c.mouse_events = true;
        },
    );
    form.layout(fonts);
    form
}
