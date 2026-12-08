//! The sounds of the events.

use i18n::Language;
use i18n::form::sounds as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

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
        Rect::new(0, 0, 291, 226),
    );
    form.child(
        id::EVENTS_GROUP,
        Kind::GroupBox(GroupBox { caption: tr(t::EVENTS_GROUP), ..Default::default() }),
        Rect::new(0, 0, 291, 226),
        |c| {
            c.anchors = Anchors::ALL;
            c.tab_order = Some(0);
            c.tab_stop = Some(true);
            c.child(
                id::EVENT_LABEL,
                Kind::Label(Label {
                    caption: tr(t::EVENT_LABEL),
                    transparent: true,
                    focus_control: Some(id::EVENT.into()),
                    ..Default::default()
                }),
                Rect::new(14, 24, lang.pick(47, 47, 56), 13),
                |_| {},
            );
            c.child(
                id::EVENT,
                Kind::ComboBox(ComboBox {
                    style: ComboStyle::DropDownList,
                    drop_count: 40,
                    ..Default::default()
                }),
                Rect::new(lang.pick(60, 60, 72), 20, lang.pick(225, 225, 213), 21),
                |c| {
                    c.anchors = Anchors { left: true, top: true, right: true, bottom: false };
                    c.tab_order = Some(0);
                },
            );
            c.child(
                id::SOUND_GROUP,
                Kind::GroupBox(GroupBox { caption: tr(t::SOUND_GROUP), ..Default::default() }),
                Rect::new(6, 48, 279, 94),
                |c| {
                    c.anchors = Anchors { left: true, top: true, right: true, bottom: false };
                    c.tab_order = Some(1);
                    c.child(
                        id::SOUND_NONE,
                        Kind::RadioButton(RadioButton {
                            caption: tr(t::SOUND_NONE),
                            checked: true,
                            ..Default::default()
                        }),
                        Rect::new(12, 18, 113, 15),
                        |c| {
                            c.tab_order = Some(0);
                            c.tab_stop = Some(true);
                        },
                    );
                    c.child(
                        id::SOUND_PC_SPEAKER,
                        Kind::RadioButton(RadioButton {
                            caption: tr(t::SOUND_PC_SPEAKER),
                            ..Default::default()
                        }),
                        Rect::new(12, 33, 113, 15),
                        |c| {
                            c.tab_order = Some(1);
                            c.tab_stop = Some(true);
                        },
                    );
                    c.child(
                        id::SOUND_WAVE,
                        Kind::RadioButton(RadioButton {
                            caption: tr(t::SOUND_WAVE),
                            ..Default::default()
                        }),
                        Rect::new(12, 48, 113, 15),
                        |c| {
                            c.tab_order = Some(2);
                        },
                    );
                    c.child(
                        id::WAVE_FILE,
                        Kind::Edit(Edit { word_wrap: false, ..Default::default() }),
                        Rect::new(30, 66, 195, 21),
                        |c| {
                            c.anchors =
                                Anchors { left: true, top: true, right: true, bottom: false };
                            c.tab_order = Some(3);
                        },
                    );
                    c.child(
                        id::WAVE_BROWSE,
                        Kind::Button(Button { caption: "...".into(), ..Default::default() }),
                        Rect::new(250, 67, 19, 19),
                        |c| {
                            c.anchors =
                                Anchors { left: false, top: true, right: true, bottom: false };
                            c.tab_order = Some(5);
                        },
                    );
                    c.child(
                        id::WAVE_PLAY,
                        Kind::Button(Button { glyph: Some("play".into()), ..Default::default() }),
                        Rect::new(228, 67, 19, 19),
                        |c| {
                            c.anchors =
                                Anchors { left: false, top: true, right: true, bottom: false };
                            c.tab_order = Some(4);
                        },
                    );
                    c.child(
                        id::OWN_SOUND,
                        Kind::CheckBox(CheckBox {
                            caption: tr(t::OWN_SOUND),
                            ..Default::default()
                        }),
                        Rect::new(8, 0, 127, 14),
                        |c| {
                            c.tab_order = Some(6);
                        },
                    );
                },
            );
            c.child(
                id::ANNOUNCEMENT_GROUP,
                Kind::GroupBox(GroupBox {
                    caption: tr(t::ANNOUNCEMENT_GROUP),
                    ..Default::default()
                }),
                Rect::new(6, 147, 183, 73),
                |c| {
                    c.anchors = Anchors { left: true, top: true, right: true, bottom: false };
                    c.visible = false;
                    c.tab_order = Some(2);
                    c.child(
                        id::ANNOUNCEMENT_NONE,
                        Kind::RadioButton(RadioButton {
                            caption: tr(t::ANNOUNCEMENT_NONE),
                            checked: true,
                            ..Default::default()
                        }),
                        Rect::new(12, 18, 113, 15),
                        |c| {
                            c.tab_order = Some(1);
                            c.tab_stop = Some(true);
                        },
                    );
                    c.child(
                        id::ANNOUNCEMENT_VOICE,
                        Kind::RadioButton(RadioButton {
                            caption: tr(t::ANNOUNCEMENT_VOICE),
                            ..Default::default()
                        }),
                        Rect::new(12, 33, 113, 15),
                        |c| {
                            c.enabled = false;
                            c.tab_order = Some(2);
                        },
                    );
                    c.child(
                        id::ANNOUNCEMENT_TELEGRAPHY,
                        Kind::RadioButton(RadioButton {
                            caption: tr(t::ANNOUNCEMENT_TELEGRAPHY),
                            ..Default::default()
                        }),
                        Rect::new(12, 48, 113, 15),
                        |c| {
                            c.enabled = false;
                            c.tab_order = Some(3);
                        },
                    );
                    c.child(
                        id::OWN_ANNOUNCEMENT,
                        Kind::CheckBox(CheckBox {
                            caption: tr(t::OWN_ANNOUNCEMENT),
                            ..Default::default()
                        }),
                        Rect::new(8, 0, lang.pick(127, 135, 127), 14),
                        |c| {
                            c.tab_order = Some(0);
                        },
                    );
                },
            );
            c.child(
                id::SCHEME_GROUP,
                Kind::GroupBox(GroupBox { caption: tr(t::SCHEME_GROUP), ..Default::default() }),
                Rect::new(194, 147, 91, 73),
                |c| {
                    c.anchors = Anchors { left: false, top: true, right: true, bottom: false };
                    c.tab_order = Some(3);
                    c.child(
                        id::SCHEME_LOAD,
                        Kind::Button(Button { caption: tr(t::SCHEME_LOAD), ..Default::default() }),
                        Rect::new(6, 18, 79, 23),
                        |c| {
                            c.tab_order = Some(0);
                        },
                    );
                    c.child(
                        id::SCHEME_SAVE,
                        Kind::Button(Button { caption: tr(t::SCHEME_SAVE), ..Default::default() }),
                        Rect::new(6, 45, 79, 23),
                        |c| {
                            c.tab_order = Some(1);
                        },
                    );
                },
            );
            c.child(
                id::ANNOUNCEMENT_FRAME,
                Kind::GroupBox(GroupBox::default()),
                Rect::new(6, 147, 183, 73),
                |c| {
                    c.anchors = Anchors { left: true, top: true, right: true, bottom: false };
                    c.tab_order = Some(4);
                },
            );
        },
    );
    form.layout(fonts);
    form
}
