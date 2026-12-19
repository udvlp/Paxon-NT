//! The texts sent on connect and as text blocks.

use super::dsl::{anchor, check, ctl, group, window};
use i18n::Language;
use i18n::form::texts as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts};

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
    window(
        id::FORM,
        193,
        115,
        Window {
            border: Border::None,
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .children([group(id::TEXTS_GROUP, tr(t::TEXTS_GROUP))
        .at(0, 0, 193, 115)
        .anchors(Anchors::ALL)
        .tab(0)
        .tab_stop(true)
        .children([
            ctl(
                id::TEXT_KIND,
                Kind::ComboBox(Box::new(ComboBox {
                    style: ComboStyle::DropDownList,
                    drop_count: 10,
                    ..Default::default()
                })),
            )
            .at(6, 18, 182, 21)
            .anchors(anchor::LEFT_TOP_RIGHT)
            .tab(0),
            check(id::DEFAULT_TEXT_FIRST, tr(t::DEFAULT_TEXT_FIRST))
                .at(6, 95, 265, 14)
                .anchors(anchor::LEFT_BOTTOM)
                .tab(1),
            ctl(
                id::TEXT,
                Kind::Edit(Edit {
                    multiline: true,
                    scroll_bars: ScrollBars::Vertical,
                    word_wrap: false,
                    auto_select: false,
                    ..Default::default()
                }),
            )
            .at(6, 48, 182, 42)
            .anchors(Anchors::ALL)
            .font("Paxon", -12)
            .tab(2),
        ])])
    .finish(fonts)
}
