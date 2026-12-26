//! The editor of the send templates.

use super::dsl::{anchor, button, cancel, ctl, group, ok, panel, window};
use i18n::Language;
use i18n::form::send_file_templates as t;
use widgets::form::{Align, Anchors};
use widgets::widget::*;
use widgets::{Control, Fonts, Rgb};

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
    window(
        id::FORM,
        470,
        380,
        Window {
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
        },
    )
    .children([
        ok(id::OK, tr(t::OK))
            .at(298, 349, 79, 23)
            .anchors(anchor::RIGHT_BOTTOM)
            .tab(3)
            .no_tab_stop(),
        cancel(id::CANCEL, tr(t::CANCEL))
            .at(382, 349, 79, 23)
            .anchors(anchor::RIGHT_BOTTOM)
            .tab(4)
            .no_tab_stop(),
        panel(id::HELP_PANEL, Edge::Sunken)
            .inner(Edge::Raised)
            .at(295, 11, 169, 134)
            .anchors(anchor::TOP_RIGHT)
            .color(Rgb::new(255, 255, 225))
            // filled in the colour of the text in it, up to its frame
            .with(|c| {
                if let Kind::Panel(p) = &mut c.kind {
                    p.inherit_background = false;
                }
            })
            .tab(2)
            .children([ctl(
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
            )
            .at(2, 2, 165, 130)
            .align(Align::Fill)
            .color(Rgb::new(255, 255, 225))
            .tab(0)
            .no_tab_stop()]),
        group(id::TEXT_GROUP, tr(t::TEXT_GROUP))
            .at(6, 153, 458, 188)
            .anchors(Anchors::ALL)
            .tab(1)
            .children([ctl(
                id::TEXT,
                Kind::Edit(Edit {
                    multiline: true,
                    word_wrap: false,
                    auto_select: false,
                    ..Default::default()
                }),
            )
            .at(6, 18, 446, 164)
            .anchors(Anchors::ALL)
            .font("Paxon", -12)
            .tab(0)]),
        group(id::TEMPLATES_GROUP, tr(t::TEMPLATES_GROUP))
            .at(6, 6, 284, 142)
            .anchors(anchor::LEFT_TOP_RIGHT)
            .tab(0)
            .children([
                ctl(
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
                )
                .at(6, 18, 272, 91)
                .anchors(anchor::LEFT_TOP_RIGHT)
                .tab(0),
                button(id::ADD, tr(t::ADD)).at(6, 113, 79, 23).tab(1),
                button(id::REMOVE, tr(t::REMOVE)).at(90, 113, 79, 23).tab(2),
            ]),
    ])
    .finish(fonts)
}
