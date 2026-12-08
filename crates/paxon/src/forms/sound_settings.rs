//! The settings page of the sounds.

use i18n::Language;
use i18n::form::sound_settings as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect, Rgb};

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
    pub const DATABASE_PANEL: &str = "database_panel";
    pub const DATABASE_LINK: &str = "database_link";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let mut form = Control::new(
        id::FORM,
        Kind::Window(Window { caption: tr(t::TITLE), ..Default::default() }),
        Rect::new(0, 0, 443, 281),
    );
    form.child(
        id::SOUNDS_PANEL,
        Kind::Panel(Panel { outer_edge: Edge::None, ..Default::default() }),
        Rect::new(6, 6, 431, 227),
        |c| {
            c.anchors = Anchors::ALL;
            c.visible = false;
            c.tab_order = Some(0);
            c.child(
                id::TELEGRAPHY_GROUP,
                Kind::GroupBox(GroupBox { caption: tr(t::TELEGRAPHY_GROUP), ..Default::default() }),
                Rect::new(298, 6, 127, 121),
                |c| {
                    c.anchors = Anchors { left: false, top: true, right: true, bottom: false };
                    c.visible = false;
                    c.enabled = false;
                    c.tab_order = Some(0);
                    c.child(
                        id::TELEGRAPHY_LINE,
                        Kind::Line(Line { shape: LineShape::Top, ..Default::default() }),
                        Rect::new(12, 54, 103, 7),
                        |_| {},
                    );
                    c.child(
                        id::SPEED_LABEL,
                        Kind::Label(Label { caption: tr(t::SPEED_LABEL), ..Default::default() }),
                        Rect::new(12, 66, 36, 13),
                        |c| {
                            c.enabled = false;
                        },
                    );
                    c.child(
                        id::PITCH_LABEL,
                        Kind::Label(Label { caption: tr(t::PITCH_LABEL), ..Default::default() }),
                        Rect::new(12, 93, 46, 13),
                        |c| {
                            c.enabled = false;
                        },
                    );
                    c.child(
                        id::SOUND_CARD,
                        Kind::RadioButton(RadioButton {
                            caption: tr(t::SOUND_CARD),
                            checked: true,
                            ..Default::default()
                        }),
                        Rect::new(12, 18, 109, 15),
                        |c| {
                            c.enabled = false;
                            c.tab_order = Some(0);
                            c.tab_stop = Some(true);
                        },
                    );
                    c.child(
                        id::PC_SPEAKER,
                        Kind::RadioButton(RadioButton {
                            caption: tr(t::PC_SPEAKER),
                            ..Default::default()
                        }),
                        Rect::new(12, 33, 109, 15),
                        |c| {
                            c.enabled = false;
                            c.tab_order = Some(1);
                        },
                    );
                    c.child(
                        id::SPEED,
                        Kind::Edit(Edit {
                            text: "0".into(),
                            word_wrap: false,
                            ..Default::default()
                        }),
                        Rect::new(66, 63, 37, 21),
                        |c| {
                            c.enabled = false;
                            c.tab_order = Some(2);
                        },
                    );
                    c.child(
                        id::SPEED_UPDOWN,
                        Kind::UpDown(UpDown {
                            buddy: Some(id::SPEED.into()),
                            ..Default::default()
                        }),
                        Rect::new(103, 63, 16, 21),
                        |c| {
                            c.enabled = false;
                            c.tab_order = Some(3);
                        },
                    );
                    c.child(
                        id::PITCH,
                        Kind::Edit(Edit {
                            text: "0".into(),
                            word_wrap: false,
                            ..Default::default()
                        }),
                        Rect::new(66, 90, 37, 21),
                        |c| {
                            c.enabled = false;
                            c.tab_order = Some(4);
                        },
                    );
                    c.child(
                        id::PITCH_UPDOWN,
                        Kind::UpDown(UpDown {
                            buddy: Some(id::PITCH.into()),
                            ..Default::default()
                        }),
                        Rect::new(103, 90, 16, 21),
                        |c| {
                            c.enabled = false;
                            c.tab_order = Some(5);
                        },
                    );
                },
            );
        },
    );
    form.child(
        id::DATABASE_PANEL,
        Kind::Panel(Panel {
            outer_edge: Edge::Sunken,
            inner_edge: Edge::Raised,
            ..Default::default()
        }),
        Rect::new(6, 244, 431, 25),
        |c| {
            c.anchors = Anchors { left: true, top: false, right: true, bottom: true };
            c.color = Rgb::new(255, 255, 225);
            c.tab_order = Some(1);
            c.child(
                id::DATABASE_LINK,
                Kind::Label(Label {
                    caption: tr(t::DATABASE_LINK),
                    transparent: true,
                    own_color: true,
                    clickable: true,
                    ..Default::default()
                }),
                Rect::new(12, 6, 371, 13),
                |c| {
                    c.font.color = Rgb::new(0, 0, 128);
                    c.cursor = Some(Cursor::Hand);
                },
            );
        },
    );
    form.layout(fonts);
    form
}
