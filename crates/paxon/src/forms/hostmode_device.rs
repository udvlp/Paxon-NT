//! The properties of a hostmode TNC.

use super::dsl::{cancel, combo, ctl, label, ok, tab_page, tabs, window};
use i18n::Language;
use i18n::form::hostmode_device as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "hostmode_device";
    pub const PAGES: &str = "pages";
    pub const DEVICE_PAGE: &str = "device_page";
    pub const DEINIT_LABEL: &str = "deinit_label";
    pub const INIT_LABEL: &str = "init_label";
    pub const BAUD_RATE_LABEL: &str = "baud_rate_label";
    pub const PORT_LABEL: &str = "port_label";
    pub const DEINIT: &str = "deinit";
    pub const INIT: &str = "init";
    pub const BAUD_RATE: &str = "baud_rate";
    pub const PORT: &str = "port";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub use crate::forms::device_name::*;
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        403,
        344,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons {
                minimize: false,
                maximize: false,
                help: true,
                ..Default::default()
            },
            placement: Placement::CenterOnOwner,
            key_preview: true,
            active_control: Some(id::PORT.into()),
            ..Default::default()
        },
    )
    .children([
        tabs(id::PAGES, id::DEVICE_PAGE).at(6, 6, 391, 304).tab(0).children([tab_page(
            id::DEVICE_PAGE,
            tr(t::DEVICE_PAGE),
        )
        .children([
            label(id::DEINIT_LABEL, tr(t::DEINIT_LABEL)).focus(id::DEINIT).at(198, 73, 169, 13),
            label(id::INIT_LABEL, tr(t::INIT_LABEL)).focus(id::INIT).at(12, 73, 169, 13),
            label(id::BAUD_RATE_LABEL, tr(t::BAUD_RATE_LABEL))
                .focus(id::BAUD_RATE)
                .at(102, 15, 110, 13),
            label(id::PORT_LABEL, tr(t::PORT_LABEL)).focus(id::PORT).at(12, 15, 69, 13),
            ctl(
                id::DEINIT,
                Kind::Edit(Edit {
                    multiline: true,
                    scroll_bars: ScrollBars::Both,
                    word_wrap: false,
                    auto_select: false,
                    ..Default::default()
                }),
            )
            .at(198, 92, 169, 121)
            .tab(3),
            ctl(
                id::INIT,
                Kind::Edit(Edit {
                    multiline: true,
                    scroll_bars: ScrollBars::Both,
                    word_wrap: false,
                    auto_select: false,
                    ..Default::default()
                }),
            )
            .at(12, 92, 169, 121)
            .tab(2),
            combo(id::BAUD_RATE, ComboStyle::DropDownList).at(102, 34, 73, 21).tab(1),
            combo(id::PORT, ComboStyle::DropDownList).at(12, 34, 73, 21).tab(0),
        ])
        .children(super::shared::device_name(tr(t::NAME_LABEL), (12, 222), 355, 4))]),
        ok(id::OK, tr(t::OK)).at(234, 315, 79, 23).tab(1),
        cancel(id::CANCEL, tr(t::CANCEL)).at(318, 315, 79, 23).tab(2).no_tab_stop(),
    ])
    .finish(fonts)
}
