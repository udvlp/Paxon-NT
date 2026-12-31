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
    pub const NOTIFY_GROUP: &str = "notify_group";
    pub const NOTIFY: &str = "notify";
    pub const SCHEME_GROUP: &str = "scheme_group";
    pub const SCHEME_LOAD: &str = "scheme_load";
    pub const SCHEME_SAVE: &str = "scheme_save";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        291,
        230,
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
        .at(0, 0, 291, 230)
        .anchors(Anchors::ALL)
        .tab(0)
        .tab_stop(true)
        .children([
            label(id::EVENT_LABEL, tr(t::EVENT_LABEL)).transparent().focus(id::EVENT).at(
                6,
                23,
                lang.pick(47, 47, 60, 60, 60, 60, 70),
                13,
            ),
            ctl(
                id::EVENT,
                Kind::ComboBox(Box::new(ComboBox {
                    style: ComboStyle::DropDownList,
                    drop_count: 40,
                    ..Default::default()
                })),
            )
            .at(
                lang.pick(52, 52, 69, 68, 68, 68, 78),
                20,
                lang.pick(233, 233, 216, 217, 217, 217, 207),
                21,
            )
            .anchors(anchor::LEFT_TOP_RIGHT)
            .tab(0),
            group(id::SOUND_GROUP, tr(t::SOUND_GROUP))
                .at(6, 47, 279, 103)
                .anchors(anchor::LEFT_TOP_RIGHT)
                .tab(1)
                .children([
                    radio(id::SOUND_NONE, tr(t::SOUND_NONE))
                        .checked()
                        .at(12, 18, 113, 17)
                        .tab(0)
                        .tab_stop(true),
                    radio(id::SOUND_PC_SPEAKER, tr(t::SOUND_PC_SPEAKER))
                        .at(12, 36, 113, 17)
                        .tab(1)
                        .tab_stop(true),
                    radio(id::SOUND_WAVE, tr(t::SOUND_WAVE)).at(12, 54, 113, 17).tab(2),
                    edit(id::WAVE_FILE).at(30, 75, 191, 21).anchors(anchor::LEFT_TOP_RIGHT).tab(3),
                    button(id::WAVE_BROWSE, "...".into())
                        .at(251, 74, 22, 23)
                        .anchors(anchor::TOP_RIGHT)
                        .tab(5)
                        .hint(tr(t::BROWSE_HINT)),
                    ctl(
                        id::WAVE_PLAY,
                        Kind::Button(Button { glyph: Some("play".into()), ..Default::default() }),
                    )
                    .at(225, 74, 22, 23)
                    .anchors(anchor::TOP_RIGHT)
                    .tab(4)
                    .hint(tr(t::PLAY_HINT)),
                    check(id::OWN_SOUND, tr(t::OWN_SOUND)).at(8, 0, 127, 16).tab(6),
                ]),
            group(id::NOTIFY_GROUP, tr(t::NOTIFY_GROUP))
                .at(6, 154, 181, 74)
                .anchors(anchor::LEFT_TOP_RIGHT)
                .tab(2)
                .children([check(id::NOTIFY, tr(t::NOTIFY))
                    .at(12, 18, 164, 17)
                    .anchors(anchor::LEFT_TOP_RIGHT)
                    .tab(0)]),
            group(id::SCHEME_GROUP, tr(t::SCHEME_GROUP))
                .at(193, 154, 92, 74)
                .anchors(anchor::TOP_RIGHT)
                .tab(3)
                .children([
                    button(id::SCHEME_LOAD, tr(t::SCHEME_LOAD)).at(6, 18, 80, 23).tab(0),
                    button(id::SCHEME_SAVE, tr(t::SCHEME_SAVE)).at(6, 45, 80, 23).tab(1),
                ]),
        ])])
    .finish(fonts)
}
