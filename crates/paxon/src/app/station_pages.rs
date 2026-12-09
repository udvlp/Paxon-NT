//! The pages Texte, Fernsteuerung and Klänge of the station database dialog: the texts,
//! remote commands and sounds forms put onto them, for the station shown.

use config::{Announcement, Config, Signal, Sound};
use paxon::controls::{selected, set_items};
use paxon::settings_form::{self, SettingsDialog};
use paxon::sound_scheme::{self, SchemeSound};
use services::sounds::SoundEvent;
use stationdb::{Entry, SoundSetting, TextSetting};
use std::collections::BTreeMap;
use widgets::lists::Row;
use widgets::{Control, Fonts};

use super::ui;
use crate::Forms;
use paxon::forms::remote_commands::id as remote_cmds;
use paxon::forms::sounds::id as sounds;
use paxon::forms::stations::id as stations_win;
use paxon::forms::texts::id as texts;

/// The text kind only the settings have (the info text).
const GLOBAL_ONLY_TEXT: u8 = 2;

/// The forms and the pages they go onto.
const FORMS: [(&str, &str); 3] = [
    (texts::FORM, stations_win::TEXTS_PAGE),
    (remote_cmds::FORM, stations_win::REMOTE_PAGE),
    (sounds::FORM, stations_win::SOUNDS_PAGE),
];

/// One text kind.
#[derive(Clone, Debug)]
struct TextEntry {
    id: u8,
    loaded: bool,
    text: String,
    default_before: bool,
}

/// One sound event.
#[derive(Clone, Debug)]
struct SoundEntry {
    event: SoundEvent,
    loaded: bool,
    signal_checked: bool,
    signal: Signal,
    wav: String,
    announcement_checked: bool,
    announcement: Announcement,
}

/// What the three pages keep.
#[derive(Debug)]
pub(super) struct StationPages {
    /// The station shown; None before one is.
    call: Option<String>,
    texts: Vec<TextEntry>,
    text_index: Option<usize>,
    sounds: Vec<SoundEntry>,
    sound_index: Option<usize>,
}

fn signal_of(n: u8) -> Signal {
    match n {
        1 => Signal::Silence,
        2 => Signal::PcSpeaker,
        3 => Signal::Wave,
        _ => Signal::Undefined,
    }
}

fn signal_byte(s: Signal) -> u8 {
    match s {
        Signal::Undefined => 0,
        Signal::Silence => 1,
        Signal::PcSpeaker => 2,
        Signal::Wave => 3,
    }
}

fn announcement_of(n: u8) -> Announcement {
    match n {
        1 => Announcement::Silence,
        2 => Announcement::Voice,
        3 => Announcement::Cw,
        _ => Announcement::Undefined,
    }
}

fn announcement_byte(a: Announcement) -> u8 {
    match a {
        Announcement::Undefined => 0,
        Announcement::Silence => 1,
        Announcement::Voice => 2,
        Announcement::Cw => 3,
    }
}

/// The global setting of a remote command.
fn global_remote(config: &Config, name: &str) -> bool {
    config
        .remote_commands
        .get(&name.to_lowercase())
        .copied()
        .or_else(|| services::remote::find(name).map(|c| c.def().default_enabled))
        .unwrap_or(false)
}

/// The global sound of an event.
fn global_sound(config: &Config, event: SoundEvent) -> Sound {
    config.sounds.get(settings_form::sound_key(event)).cloned().unwrap_or_default()
}

/// The controls of the three forms go onto their pages, 6 pixels in and 3 down, the forms
/// sized to the page less 12 by 10 pixels.
pub(super) fn insert_forms(forms: &Forms, form: &mut Control, fonts: &Fonts) {
    for (unit, tab) in FORMS {
        let mut sub = match forms.load(unit, fonts) {
            Ok(f) => f,
            Err(e) => {
                paxon::log::error(format_args!("{unit}: {e}"));
                continue;
            }
        };
        let Some(page) = form.find_mut(tab) else { continue };
        sub.set_size(page.rect.w - 12, page.rect.h - 10, fonts);
        for mut c in sub.children {
            c.rect.x += 6;
            c.rect.y += 3;
            page.children.push(c);
        }
        page.layout(fonts);
    }
}

impl StationPages {
    /// The pages for a station.
    pub(super) fn init(form: &mut Control, fonts: &Fonts, config: &Config) -> StationPages {
        // the text kinds a station may have
        let names = settings_form::text_kind_names();
        let texts: Vec<TextEntry> = (0..names.len() as u8)
            .filter(|&id| id != GLOBAL_ONLY_TEXT)
            .map(|id| TextEntry { id, loaded: false, text: String::new(), default_before: false })
            .collect();
        let items: Vec<&str> = texts.iter().map(|t| names[t.id as usize].as_str()).collect();
        set_items(form, texts::TEXT_KIND, &items, Some(0));
        // the check boxes over the group boxes, as wide as their caption
        ui::set_caption(form, sounds::SOUND_GROUP, " ");
        ui::set_caption(form, sounds::ANNOUNCEMENT_GROUP, " ");
        for n in [sounds::OWN_SOUND, sounds::OWN_ANNOUNCEMENT] {
            if let Some(c) = form.find_mut(n) {
                c.visible = true;
                let caption = c.caption().to_string();
                let w = fonts.face(&c.font.name, c.font.height, c.font.bold).text_width(&caption);
                c.rect.w = w + 20;
            }
        }
        let sounds: Vec<SoundEntry> = SoundEvent::ALL
            .iter()
            .filter(|e| !e.info().only_global)
            .map(|&event| SoundEntry {
                event,
                loaded: false,
                signal_checked: false,
                signal: Signal::Undefined,
                wav: String::new(),
                announcement_checked: false,
                announcement: Announcement::Undefined,
            })
            .collect();
        let items: Vec<&str> = sounds.iter().map(|s| s.event.info().name).collect();
        set_items(form, sounds::EVENT, &items, Some(0));
        // the remote commands: a fourth state, "as set globally"
        if let Some(widgets::widget::Kind::ListView(v)) =
            form.find_mut(remote_cmds::COMMANDS).map(|c| &mut c.kind)
        {
            v.allow_grayed = true;
        }
        let mut pages =
            StationPages { call: None, texts, text_index: None, sounds, sound_index: None };
        pages.text_kind_change(form, None, config);
        pages.event_change(form, None, config);
        pages.update_remote_list(form, None, config);
        pages
    }

    /// The pages show the station `entry` (none: the global values).
    pub(super) fn set_new_call(
        &mut self,
        form: &mut Control,
        entry: Option<&Entry>,
        config: &Config,
    ) {
        self.call = entry.map(|e| e.call.clone());
        for t in &mut self.texts {
            t.loaded = false;
        }
        self.text_kind_change(form, entry, config);
        for s in &mut self.sounds {
            s.loaded = false;
        }
        self.event_change(form, entry, config);
        self.update_remote_list(form, entry, config);
    }

    /// Saves the pages into the entry of the station shown.
    pub(super) fn save(&mut self, form: &mut Control, entry: &mut Entry, config: &Config) {
        self.event_change(form, Some(entry), config);
        for s in self.sounds.iter().filter(|s| s.loaded) {
            let (signal, wav) = if s.signal_checked {
                (s.signal, s.wav.clone())
            } else {
                (Signal::Undefined, String::new())
            };
            let announcement =
                if s.announcement_checked { s.announcement } else { Announcement::Undefined };
            let id = s.event.id();
            if signal == Signal::Undefined && announcement == Announcement::Undefined {
                entry.delete_sound(id);
            } else {
                entry.set_sound(
                    id,
                    SoundSetting {
                        signal: signal_byte(signal),
                        wav_file: wav,
                        announcement: announcement_byte(announcement),
                    },
                );
            }
        }
        // a blank text after the global one is no text of its own
        self.text_kind_change(form, Some(entry), config);
        for t in self.texts.iter().filter(|t| t.loaded) {
            if t.default_before && t.text.chars().all(|c| matches!(c, ' ' | '\r' | '\n')) {
                entry.delete_text(t.id);
            } else {
                entry.set_text(
                    t.id,
                    TextSetting { default_before: t.default_before, text: t.text.clone() },
                );
            }
        }
        // grey is "as set globally"
        if let Some(lv) = form.find(remote_cmds::COMMANDS) {
            for r in &lv.list.rows {
                let Some(name) = r.cells.first() else { continue };
                if r.state >= 2 {
                    entry.delete_remote_command(name);
                } else {
                    entry.set_remote_command(name, r.state == 1);
                }
            }
        }
    }

    // ---------------------------------------------------------------------------------------
    // Texts

    /// Keeps the text shown.
    fn save_current_text(&mut self, form: &Control) {
        if let Some(t) = self.text_index.and_then(|i| self.texts.get_mut(i)) {
            t.text = ui::text(form, texts::TEXT).replace("\r\n", "\r").replace('\n', "\r");
            t.default_before = ui::checked(form, texts::DEFAULT_TEXT_FIRST);
        }
    }

    /// Another text kind chosen (`entry`: the station shown).
    fn text_kind_change(&mut self, form: &mut Control, entry: Option<&Entry>, config: &Config) {
        self.save_current_text(form);
        self.text_index = selected(form, texts::TEXT_KIND).filter(|&i| i < self.texts.len());
        let Some(t) = self.text_index.and_then(|i| self.texts.get_mut(i)) else { return };
        if !t.loaded {
            // the station's text, the global one without a station; LF dropped
            let (text, before) = match (&self.call, entry) {
                (Some(_), Some(e)) => {
                    let s = e.text(t.id);
                    (s.text, s.default_before)
                }
                (Some(_), None) => (String::new(), false),
                (None, _) => (paxon::ext::global_text(&config.texts, t.id), false),
            };
            t.text = text.replace('\n', "");
            t.default_before = before;
            t.loaded = true;
        }
        let (text, before) = (t.text.replace('\r', "\n"), t.default_before);
        ui::set_text(form, texts::TEXT, &text);
        ui::set_checked(form, texts::DEFAULT_TEXT_FIRST, before);
    }

    // ---------------------------------------------------------------------------------------
    // Remote commands

    /// Each command with its state for the station; one the station does not set shows the
    /// global state in grey.
    fn update_remote_list(&mut self, form: &mut Control, entry: Option<&Entry>, config: &Config) {
        let call = self.call.clone();
        let Some(lv) = form.find_mut(remote_cmds::COMMANDS) else { return };
        lv.list.rows = services::remote::command_list()
            .into_iter()
            .map(|name| {
                let help =
                    services::remote::find(&name).map(|c| c.help()).unwrap_or("").to_string();
                let global = global_remote(config, &name);
                let mut row = Row::new([name.clone(), help]);
                row.state = u8::from(global);
                if call.is_some() {
                    row.data = usize::from(global);
                    row.state = match entry.and_then(|e| e.remote_command(&name)) {
                        Some(on) => u8::from(on),
                        None => 2 + u8::from(global),
                    };
                }
                row
            })
            .collect();
    }

    // ---------------------------------------------------------------------------------------
    // Sounds

    /// Keeps the sound shown.
    fn save_sound(&mut self, form: &Control) {
        if let Some(e) = self.sound_index.and_then(|i| self.sounds.get_mut(i))
            && e.signal_checked
        {
            e.signal = if ui::checked(form, sounds::SOUND_PC_SPEAKER) {
                Signal::PcSpeaker
            } else if ui::checked(form, sounds::SOUND_WAVE) {
                Signal::Wave
            } else {
                Signal::Silence
            };
            e.wav = ui::text(form, sounds::WAVE_FILE);
        }
    }

    /// Keeps the announcement shown.
    fn save_announcement(&mut self, form: &Control) {
        if let Some(e) = self.sound_index.and_then(|i| self.sounds.get_mut(i))
            && e.announcement_checked
        {
            e.announcement = if ui::checked(form, sounds::ANNOUNCEMENT_VOICE) {
                Announcement::Voice
            } else if ui::checked(form, sounds::ANNOUNCEMENT_TELEGRAPHY) {
                Announcement::Cw
            } else {
                Announcement::Silence
            };
        }
    }

    /// An entry not loaded yet: the station's setting (undefined without
    /// one), the global one without a station.
    fn load_sound(&mut self, i: usize, entry: Option<&Entry>, config: &Config) {
        let call = self.call.is_some();
        let e = &mut self.sounds[i];
        if e.loaded {
            return;
        }
        let (signal, wav, announcement) = if call {
            let s = entry.and_then(|x| x.sound(e.event.id())).cloned().unwrap_or_default();
            (signal_of(s.signal), s.wav_file, announcement_of(s.announcement))
        } else {
            let s = global_sound(config, e.event);
            (s.signal, s.wav_file, s.announcement)
        };
        e.signal = signal;
        e.wav = wav;
        e.announcement = announcement;
        e.signal_checked = e.signal != Signal::Undefined;
        e.announcement_checked = e.announcement != Announcement::Undefined;
        e.loaded = true;
    }

    /// A scheme loaded: an event the scheme has gets it as the station's own sound, the others
    /// become unchecked. The announcements stay (a scheme has none).
    pub(super) fn scheme_loaded(
        &mut self,
        form: &mut Control,
        scheme: &BTreeMap<u8, SchemeSound>,
        entry: Option<&Entry>,
        config: &Config,
    ) {
        self.sound_index = None;
        self.event_change(form, entry, config);
        for i in 0..self.sounds.len() {
            self.load_sound(i, entry, config);
            let e = &mut self.sounds[i];
            sound_scheme::apply(
                &mut e.signal_checked,
                &mut e.signal,
                &mut e.wav,
                scheme.get(&e.event.id()),
            );
        }
        self.sound_index = None;
        self.event_change(form, entry, config);
    }

    /// A scheme to save: the sounds, the events the station sets.
    pub(super) fn scheme_sounds(
        &mut self,
        form: &mut Control,
        entry: Option<&Entry>,
        config: &Config,
    ) -> Vec<(u8, SchemeSound)> {
        self.event_change(form, entry, config);
        let mut out = Vec::new();
        for i in 0..self.sounds.len() {
            self.load_sound(i, entry, config);
            let e = &self.sounds[i];
            if e.signal_checked {
                out.push((e.event.id(), SchemeSound { signal: e.signal, wav_file: e.wav.clone() }));
            }
        }
        out
    }

    /// Another sound event chosen.
    fn event_change(&mut self, form: &mut Control, entry: Option<&Entry>, config: &Config) {
        self.save_sound(form);
        self.save_announcement(form);
        self.sound_index = selected(form, sounds::EVENT).filter(|&i| i < self.sounds.len());
        let Some(i) = self.sound_index else { return };
        self.load_sound(i, entry, config);
        let e = &self.sounds[i];
        let (signal_checked, announcement_checked) = (e.signal_checked, e.announcement_checked);
        let possible = e.event.info().announcement_possible;
        ui::set_checked(form, sounds::OWN_SOUND, signal_checked);
        self.sound_check_click(form, config);
        ui::set_enabled(form, sounds::OWN_ANNOUNCEMENT, possible);
        ui::set_checked(form, sounds::OWN_ANNOUNCEMENT, possible && announcement_checked);
        self.announcement_check_click(form, config);
    }

    /// The station's own sound switched.
    fn sound_check_click(&mut self, form: &mut Control, config: &Config) {
        let b = ui::checked(form, sounds::OWN_SOUND);
        for r in [sounds::SOUND_NONE, sounds::SOUND_PC_SPEAKER, sounds::SOUND_WAVE] {
            ui::set_enabled(form, r, b);
        }
        if let Some(i) = self.sound_index {
            if b {
                let e = &mut self.sounds[i];
                if e.signal == Signal::Undefined {
                    let s = global_sound(config, e.event);
                    e.signal = s.signal;
                    e.wav = s.wav_file;
                }
                let (s, w) = (e.signal, e.wav.clone());
                SettingsDialog::show_signal(form, s, &w);
            } else {
                self.save_sound(form);
                let s = global_sound(config, self.sounds[i].event);
                SettingsDialog::show_signal(form, s.signal, &s.wav_file);
            }
            self.sounds[i].signal_checked = b;
        }
        SettingsDialog::sound_radio_click(form);
    }

    /// The station's own announcement switched: of the announcements only "none" is offered.
    fn announcement_check_click(&mut self, form: &mut Control, config: &Config) {
        let b = ui::checked(form, sounds::OWN_ANNOUNCEMENT)
            && ui::enabled(form, sounds::OWN_ANNOUNCEMENT);
        ui::set_enabled(form, sounds::ANNOUNCEMENT_NONE, b);
        ui::set_enabled(form, sounds::ANNOUNCEMENT_VOICE, false);
        ui::set_enabled(form, sounds::ANNOUNCEMENT_TELEGRAPHY, false);
        if let Some(i) = self.sound_index {
            if b {
                let e = &mut self.sounds[i];
                if e.announcement == Announcement::Undefined {
                    e.announcement = global_sound(config, e.event).announcement;
                }
                SettingsDialog::show_announcement(form, e.announcement);
            } else {
                self.save_announcement(form);
                SettingsDialog::show_announcement(
                    form,
                    global_sound(config, self.sounds[i].event).announcement,
                );
            }
            self.sounds[i].announcement_checked = b;
        }
    }

    // ---------------------------------------------------------------------------------------
    // Events

    /// A control of the pages changed; true if it was one.
    pub(super) fn change(
        &mut self,
        form: &mut Control,
        name: &str,
        entry: Option<&Entry>,
        config: &Config,
    ) -> bool {
        match name {
            texts::TEXT_KIND => self.text_kind_change(form, entry, config),
            sounds::EVENT => self.event_change(form, entry, config),
            _ => return false,
        }
        true
    }

    /// A control of the pages clicked; true if it was one.
    pub(super) fn click(&mut self, form: &mut Control, name: &str, config: &Config) -> bool {
        match name {
            sounds::SOUND_NONE | sounds::SOUND_PC_SPEAKER | sounds::SOUND_WAVE => {
                SettingsDialog::sound_radio_click(form)
            }
            sounds::OWN_SOUND => self.sound_check_click(form, config),
            sounds::OWN_ANNOUNCEMENT => self.announcement_check_click(form, config),
            _ => return false,
        }
        true
    }
}
