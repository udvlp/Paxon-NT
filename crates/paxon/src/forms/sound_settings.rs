//! The settings page of the sounds.

use super::dsl::{anchor, ctl, group, label, line, panel, radio, window};
use i18n::Language;
use i18n::form::sound_settings as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "sound_settings";
    pub const SOUNDS_PANEL: &str = "sounds_panel";
    pub const TELEGRAPHY_GROUP: &str = "telegraphy_group";
    pub const TELEGRAPHY_LINE: &str = "telegraphy_line";
    pub const SPEED_LABEL: &str = "speed_label";
    pub const PITCH_LABEL: &str = "pitch_label";
    pub const SOUND_CARD: &str = "sound_card";
    pub const PC_SPEAKER: &str = "pc_speaker";
    pub const SPEED: &str = "speed";
    pub const SPEED_UPDOWN: &str = "speed_updown";
    pub const PITCH: &str = "pitch";
    pub const PITCH_UPDOWN: &str = "pitch_updown";
    pub const DATABASE_PANEL: &str = "sound_database_panel";
    pub const DATABASE_LINK: &str = "sound_database_link";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(id::FORM, 443, 281, Window { caption: tr(t::TITLE), ..Default::default() })
        .children([
            panel(id::SOUNDS_PANEL, Edge::None)
                .at(6, 6, 431, 227)
                .anchors(Anchors::ALL)
                .hidden()
                .tab(0)
                .children([group(id::TELEGRAPHY_GROUP, tr(t::TELEGRAPHY_GROUP))
                    .at(298, 6, 127, 121)
                    .anchors(anchor::TOP_RIGHT)
                    .hidden()
                    .disabled()
                    .tab(0)
                    .children([
                        line(id::TELEGRAPHY_LINE, LineShape::Top).at(12, 54, 103, 7),
                        label(id::SPEED_LABEL, tr(t::SPEED_LABEL)).at(12, 66, 36, 13).disabled(),
                        label(id::PITCH_LABEL, tr(t::PITCH_LABEL)).at(12, 93, 46, 13).disabled(),
                        radio(id::SOUND_CARD, tr(t::SOUND_CARD))
                            .checked()
                            .at(12, 18, 109, 15)
                            .disabled()
                            .tab(0)
                            .tab_stop(true),
                        radio(id::PC_SPEAKER, tr(t::PC_SPEAKER))
                            .at(12, 33, 109, 15)
                            .disabled()
                            .tab(1),
                        ctl(
                            id::SPEED,
                            Kind::Edit(Edit {
                                text: "0".into(),
                                word_wrap: false,
                                ..Default::default()
                            }),
                        )
                        .at(66, 63, 37, 21)
                        .disabled()
                        .tab(2),
                        ctl(
                            id::SPEED_UPDOWN,
                            Kind::UpDown(UpDown {
                                buddy: Some(id::SPEED.into()),
                                ..Default::default()
                            }),
                        )
                        .at(103, 63, 16, 21)
                        .disabled()
                        .tab(3),
                        ctl(
                            id::PITCH,
                            Kind::Edit(Edit {
                                text: "0".into(),
                                word_wrap: false,
                                ..Default::default()
                            }),
                        )
                        .at(66, 90, 37, 21)
                        .disabled()
                        .tab(4),
                        ctl(
                            id::PITCH_UPDOWN,
                            Kind::UpDown(UpDown {
                                buddy: Some(id::PITCH.into()),
                                ..Default::default()
                            }),
                        )
                        .at(103, 90, 16, 21)
                        .disabled()
                        .tab(5),
                    ])]),
            super::shared::database_panel(
                id::DATABASE_PANEL,
                id::DATABASE_LINK,
                tr(t::DATABASE_LINK),
                371,
                Some(Cursor::Hand),
            )
            .tab(1),
        ])
        .finish(fonts)
}
