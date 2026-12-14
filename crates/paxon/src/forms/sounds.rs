//! The sounds of the events.

use super::dsl::{anchor, button, check, ctl, edit, group, label, radio, window};
use i18n::Language;
use i18n::form::sounds as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "sounds";
    pub const EVENTS_GROUP: &str = "events_group";
    pub const EVENT_LABEL: &str = "event_label";
    pub const EVENT: &str = "event";
    pub const SOUND_GROUP: &str = "sound_group";
    pub const SOUND_NONE: &str = "sound_none";
    pub const SOUND_PC_SPEAKER: &str = "sound_pc_speaker";
    pub const SOUND_WAVE: &str = "sound_wave";
    pub const WAVE_FILE: &str = "wave_file";
    pub const WAVE_BROWSE: &str = "wave_browse";
    pub const WAVE_PLAY: &str = "wave_play";
    pub const OWN_SOUND: &str = "own_sound";
    pub const ANNOUNCEMENT_GROUP: &str = "announcement_group";
    pub const ANNOUNCEMENT_NONE: &str = "announcement_none";
    pub const ANNOUNCEMENT_VOICE: &str = "announcement_voice";
    pub const ANNOUNCEMENT_TELEGRAPHY: &str = "announcement_telegraphy";
    pub const OWN_ANNOUNCEMENT: &str = "own_announcement";
    pub const SCHEME_GROUP: &str = "scheme_group";
    pub const SCHEME_LOAD: &str = "scheme_load";
    pub const SCHEME_SAVE: &str = "scheme_save";
    pub const ANNOUNCEMENT_FRAME: &str = "announcement_frame";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        291,
        226,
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
    .children([group(id::EVENTS_GROUP, tr(t::EVENTS_GROUP))
        .at(0, 0, 291, 226)
        .anchors(Anchors::ALL)
        .tab(0)
        .tab_stop(true)
        .children([
            label(id::EVENT_LABEL, tr(t::EVENT_LABEL)).transparent().focus(id::EVENT).at(
                14,
                24,
                lang.pick(47, 47, 60, 60, 60, 60),
                13,
            ),
            ctl(
                id::EVENT,
                Kind::ComboBox(ComboBox {
                    style: ComboStyle::DropDownList,
                    drop_count: 40,
                    ..Default::default()
                }),
            )
            .at(lang.pick(60, 60, 76, 76, 76, 76), 20, lang.pick(225, 225, 209, 209, 209, 209), 21)
            .anchors(anchor::LEFT_TOP_RIGHT)
            .tab(0),
            group(id::SOUND_GROUP, tr(t::SOUND_GROUP))
                .at(6, 48, 279, 94)
                .anchors(anchor::LEFT_TOP_RIGHT)
                .tab(1)
                .children([
                    radio(id::SOUND_NONE, tr(t::SOUND_NONE))
                        .checked()
                        .at(12, 18, 113, 15)
                        .tab(0)
                        .tab_stop(true),
                    radio(id::SOUND_PC_SPEAKER, tr(t::SOUND_PC_SPEAKER))
                        .at(12, 33, 113, 15)
                        .tab(1)
                        .tab_stop(true),
                    radio(id::SOUND_WAVE, tr(t::SOUND_WAVE)).at(12, 48, 113, 15).tab(2),
                    edit(id::WAVE_FILE).at(30, 66, 195, 21).anchors(anchor::LEFT_TOP_RIGHT).tab(3),
                    button(id::WAVE_BROWSE, "...".into())
                        .at(250, 67, 19, 19)
                        .anchors(anchor::TOP_RIGHT)
                        .tab(5),
                    ctl(
                        id::WAVE_PLAY,
                        Kind::Button(Button { glyph: Some("play".into()), ..Default::default() }),
                    )
                    .at(228, 67, 19, 19)
                    .anchors(anchor::TOP_RIGHT)
                    .tab(4),
                    check(id::OWN_SOUND, tr(t::OWN_SOUND)).at(8, 0, 127, 14).tab(6),
                ]),
            group(id::ANNOUNCEMENT_GROUP, tr(t::ANNOUNCEMENT_GROUP))
                .at(6, 147, 183, 73)
                .anchors(anchor::LEFT_TOP_RIGHT)
                .hidden()
                .tab(2)
                .children([
                    radio(id::ANNOUNCEMENT_NONE, tr(t::ANNOUNCEMENT_NONE))
                        .checked()
                        .at(12, 18, 113, 15)
                        .tab(1)
                        .tab_stop(true),
                    radio(id::ANNOUNCEMENT_VOICE, tr(t::ANNOUNCEMENT_VOICE))
                        .at(12, 33, 113, 15)
                        .disabled()
                        .tab(2),
                    radio(id::ANNOUNCEMENT_TELEGRAPHY, tr(t::ANNOUNCEMENT_TELEGRAPHY))
                        .at(12, 48, 113, 15)
                        .disabled()
                        .tab(3),
                    check(id::OWN_ANNOUNCEMENT, tr(t::OWN_ANNOUNCEMENT))
                        .at(8, 0, lang.pick(127, 147, 127, 127, 127, 127), 14)
                        .tab(0),
                ]),
            group(id::SCHEME_GROUP, tr(t::SCHEME_GROUP))
                .at(194, 147, 91, 73)
                .anchors(anchor::TOP_RIGHT)
                .tab(3)
                .children([
                    button(id::SCHEME_LOAD, tr(t::SCHEME_LOAD)).at(6, 18, 79, 23).tab(0),
                    button(id::SCHEME_SAVE, tr(t::SCHEME_SAVE)).at(6, 45, 79, 23).tab(1),
                ]),
            ctl(id::ANNOUNCEMENT_FRAME, Kind::GroupBox(GroupBox::default()))
                .at(6, 147, 183, 73)
                .anchors(anchor::LEFT_TOP_RIGHT)
                .tab(4),
        ])])
    .finish(fonts)
}
