//! The settings page of the remote commands.

use super::dsl::window;
use i18n::Language;
use i18n::form::remote_settings as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "remote_settings";
    pub const DATABASE_PANEL: &str = "remote_database_panel";
    pub const DATABASE_LINK: &str = "remote_database_link";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(id::FORM, 443, 281, Window { caption: tr(t::TITLE), ..Default::default() })
        .children([super::shared::database_panel(
            id::DATABASE_PANEL,
            id::DATABASE_LINK,
            tr(t::DATABASE_LINK),
            351,
            None,
        )
        .tab(0)])
        .finish(fonts)
}
