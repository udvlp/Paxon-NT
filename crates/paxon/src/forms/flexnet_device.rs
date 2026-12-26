//! The properties of a PC/FlexNet device.

use super::dsl::{cancel, ctl, label, ok, tab_page, tabs, window};
use i18n::Language;
use i18n::form::flexnet_device as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "flexnet_device";
    pub const PAGES: &str = "pages";
    pub const DEVICE_PAGE: &str = "device_page";
    pub const CHANNELS_LABEL: &str = "channels_label";
    pub const HEADING: &str = "heading";
    pub const CHANNELS: &str = "channels";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub use crate::forms::device_name::*;
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        404,
        339,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            placement: Placement::CenterOnOwner,
            active_control: Some(id::CHANNELS.into()),
            ..Default::default()
        },
    )
    .children([
        tabs(id::PAGES, id::DEVICE_PAGE).at(6, 6, 391, 299).tab(0).children([tab_page(
            id::DEVICE_PAGE,
            tr(t::DEVICE_PAGE),
        )
        .children([
            label(id::CHANNELS_LABEL, tr(t::CHANNELS_LABEL)).at(24, 56, 60, 13),
            label(id::HEADING, tr(t::HEADING)).wrap().at(24, 24, 345, 31),
            ctl(
                id::CHANNELS,
                Kind::ListBox(ListBox {
                    extended_select: false,
                    item_height: 13,
                    ..Default::default()
                }),
            )
            .at(24, 75, 337, 116)
            .tab(0),
        ])
        .children(super::shared::device_name(tr(t::NAME_LABEL), (24, 200), 337, 1))]),
        ok(id::OK, tr(t::OK)).at(234, 310, 79, 23).tab(1),
        cancel(id::CANCEL, tr(t::CANCEL)).at(318, 310, 79, 23).tab(2).no_tab_stop(),
    ])
    .finish(fonts)
}
