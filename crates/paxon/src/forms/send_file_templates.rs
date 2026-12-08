//! The editor of the send templates.

use i18n::Language;
use i18n::form::send_file_templates as t;
use widgets::form::{Align, Anchors};
use widgets::widget::*;
use widgets::{Control, Fonts, Rect, Rgb};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "send_file_templates";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub const HELP_PANEL: &str = "help_panel";
    pub const HELP: &str = "help";
    pub const TEXT_GROUP: &str = "text_group";
    pub const TEXT: &str = "text";
    pub const TEMPLATES_GROUP: &str = "templates_group";
    pub const TEMPLATES: &str = "templates";
    pub const ADD: &str = "add";
    pub const REMOVE: &str = "remove";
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
            min_width: 368,
            min_height: 280,
            ..Default::default()
        }),
        Rect::new(0, 0, 468, 371),
    );
    form.child(
        id::OK,
        Kind::Button(Button {
            caption: tr(t::OK),
            default: true,
            dialog_result: DialogResult::Ok,
            ..Default::default()
        }),
        Rect::new(298, 343, 79, 23),
        |c| {
            c.anchors = Anchors { left: false, top: false, right: true, bottom: true };
            c.tab_order = Some(3);
            c.tab_stop = Some(false);
        },
    );
    form.child(
        id::CANCEL,
        Kind::Button(Button {
            caption: tr(t::CANCEL),
            cancel: true,
            dialog_result: DialogResult::Cancel,
            ..Default::default()
        }),
        Rect::new(382, 343, 79, 23),
        |c| {
            c.anchors = Anchors { left: false, top: false, right: true, bottom: true };
            c.tab_order = Some(4);
            c.tab_stop = Some(false);
        },
    );
    form.child(
        id::HELP_PANEL,
        Kind::Panel(Panel {
            outer_edge: Edge::Sunken,
            inner_edge: Edge::Raised,
            ..Default::default()
        }),
        Rect::new(292, 11, 172, 134),
        |c| {
            c.anchors = Anchors { left: false, top: true, right: true, bottom: false };
            c.color = Rgb::new(255, 255, 225);
            c.tab_order = Some(2);
            c.child(
                id::HELP,
                Kind::Edit(Edit {
                    multiline: true,
                    scroll_bars: ScrollBars::Vertical,
                    want_returns: false,
                    read_only: true,
                    auto_select: false,
                    borderless: true,
                    hide_scroll_bars: true,
                    ..Default::default()
                }),
                Rect::new(2, 2, 168, 130),
                |c| {
                    c.align = Align::Fill;
                    c.color = Rgb::new(255, 255, 225);
                    c.tab_order = Some(0);
                    c.tab_stop = Some(false);
                },
            );
        },
    );
    form.child(
        id::TEXT_GROUP,
        Kind::GroupBox(GroupBox { caption: tr(t::TEXT_GROUP), ..Default::default() }),
        Rect::new(3, 150, 461, 185),
        |c| {
            c.anchors = Anchors::ALL;
            c.tab_order = Some(1);
            c.child(
                id::TEXT,
                Kind::Edit(Edit {
                    multiline: true,
                    word_wrap: false,
                    auto_select: false,
                    ..Default::default()
                }),
                Rect::new(6, 15, 450, 164),
                |c| {
                    c.anchors = Anchors::ALL;
                    c.font.name = "Paxon".into();
                    c.font.height = -12;
                    c.tab_order = Some(0);
                },
            );
        },
    );
    form.child(
        id::TEMPLATES_GROUP,
        Kind::GroupBox(GroupBox { caption: tr(t::TEMPLATES_GROUP), ..Default::default() }),
        Rect::new(3, 6, 284, 139),
        |c| {
            c.anchors = Anchors { left: true, top: true, right: true, bottom: false };
            c.tab_order = Some(0);
            c.child(
                id::TEMPLATES,
                Kind::ListView(ListView {
                    columns: vec![Column {
                        caption: tr(t::TEMPLATES_COLUMN_1),
                        width: 50,
                        ..Default::default()
                    }],
                    row_select: true,
                    show_headers: false,
                    read_only: true,
                    hide_selection: false,
                    ..Default::default()
                }),
                Rect::new(6, 15, 272, 91),
                |c| {
                    c.anchors = Anchors { left: true, top: true, right: true, bottom: false };
                    c.tab_order = Some(0);
                },
            );
            c.child(
                id::ADD,
                Kind::Button(Button { caption: tr(t::ADD), ..Default::default() }),
                Rect::new(6, 110, 79, 23),
                |c| {
                    c.tab_order = Some(1);
                },
            );
            c.child(
                id::REMOVE,
                Kind::Button(Button { caption: tr(t::REMOVE), ..Default::default() }),
                Rect::new(90, 110, 79, 23),
                |c| {
                    c.tab_order = Some(2);
                },
            );
        },
    );
    form.layout(fonts);
    form
}
