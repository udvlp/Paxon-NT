//! The texts sent on connect and as text blocks.

use i18n::Language;
use i18n::form::texts as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "texts";
    pub const TEXTS_GROUP: &str = "texts_group";
    pub const TEXT_KIND: &str = "text_kind";
    pub const DEFAULT_TEXT_FIRST: &str = "default_text_first";
    pub const TEXT: &str = "text";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let mut form = Control::new(
        id::FORM,
        Kind::Window(Window {
            border: Border::None,
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            ..Default::default()
        }),
        Rect::new(0, 0, 193, 115),
    );
    form.child(
        id::TEXTS_GROUP,
        Kind::GroupBox(GroupBox { caption: tr(t::TEXTS_GROUP), ..Default::default() }),
        Rect::new(0, 0, 193, 115),
        |c| {
            c.anchors = Anchors::ALL;
            c.tab_order = Some(0);
            c.tab_stop = Some(true);
            c.child(
                id::TEXT_KIND,
                Kind::ComboBox(ComboBox {
                    style: ComboStyle::DropDownList,
                    drop_count: 10,
                    ..Default::default()
                }),
                Rect::new(6, 18, 182, 21),
                |c| {
                    c.anchors = Anchors { left: true, top: true, right: true, bottom: false };
                    c.tab_order = Some(0);
                },
            );
            c.child(
                id::DEFAULT_TEXT_FIRST,
                Kind::CheckBox(CheckBox {
                    caption: tr(t::DEFAULT_TEXT_FIRST),
                    ..Default::default()
                }),
                Rect::new(6, 95, 265, 14),
                |c| {
                    c.anchors = Anchors { left: true, top: false, right: false, bottom: true };
                    c.tab_order = Some(1);
                },
            );
            c.child(
                id::TEXT,
                Kind::Edit(Edit {
                    multiline: true,
                    scroll_bars: ScrollBars::Vertical,
                    word_wrap: false,
                    auto_select: false,
                    ..Default::default()
                }),
                Rect::new(6, 48, 182, 42),
                |c| {
                    c.anchors = Anchors::ALL;
                    c.font.name = "Paxon".into();
                    c.font.height = -12;
                    c.tab_order = Some(2);
                },
            );
        },
    );
    form.layout(fonts);
    form
}
