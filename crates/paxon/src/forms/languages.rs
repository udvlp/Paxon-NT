//! The dialog that picks the language.

use super::dsl::{check, ctl, label, ok, window};
use i18n::Language;
use i18n::form::languages as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "languages";
    pub const PROMPT_DE: &str = "prompt_de";
    pub const PROMPT_EN: &str = "prompt_en";
    pub const PROMPT_FR: &str = "prompt_fr";
    pub const PROMPT_ES: &str = "prompt_es";
    pub const PROMPT_IT: &str = "prompt_it";
    pub const PROMPT_PT: &str = "prompt_pt";
    pub const PROMPT_NL: &str = "prompt_nl";
    pub const LANGUAGE_LIST: &str = "language_list";
    pub const ALSO_CORE: &str = "also_core";
    pub const OK: &str = "ok";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        223,
        313,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            placement: Placement::CenterOnOwner,
            ..Default::default()
        },
    )
    .children([
        label(id::PROMPT_DE, tr(t::PROMPT_DE)).at(6, 6, 211, 13),
        label(id::PROMPT_EN, tr(t::PROMPT_EN)).at(6, 22, 211, 13),
        label(id::PROMPT_FR, tr(t::PROMPT_FR)).at(6, 38, 211, 13),
        // not in Paxon 3.11: Spanish, Italian, Portuguese and Dutch, the list four rows longer
        label(id::PROMPT_ES, tr(t::PROMPT_ES)).at(6, 54, 211, 13),
        label(id::PROMPT_IT, tr(t::PROMPT_IT)).at(6, 70, 211, 13),
        label(id::PROMPT_PT, tr(t::PROMPT_PT)).at(6, 86, 211, 13),
        label(id::PROMPT_NL, tr(t::PROMPT_NL)).at(6, 102, 211, 13),
        ctl(
            id::LANGUAGE_LIST,
            Kind::ListView(ListView {
                columns: vec![Column {
                    caption: tr(t::LANGUAGE_LIST_COLUMN_1),
                    width: 190,
                    ..Default::default()
                }],
                show_headers: false,
                read_only: true,
                double_click_events: true,
                ..Default::default()
            }),
        )
        .at(6, 121, 211, 137)
        .tab(0),
        // the core's language too (that of the texts sent to stations); a window with the core
        // in its own process has but one
        check(id::ALSO_CORE, tr(t::ALSO_CORE))
            .at(6, 263, 211, 17)
            .state(CheckState::Checked)
            .tab(1),
        ok(id::OK, tr(t::OK)).at(72, 284, 79, 23).disabled().tab(2),
    ])
    .finish(fonts)
}
