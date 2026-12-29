//! The pages Texte, Fernsteuerung and Klänge of the station database dialog: the texts,
//! remote commands and sounds forms put onto them, for the station shown.

use crate::controls::{selected, set_items};
use crate::settings_form::{self, SettingsDialog};
use crate::sound_scheme::{self, SchemeSound};
use config::{Config, Signal, Sound};
use services::sounds::SoundEvent;
use stationdb::{Entry, SoundSetting, TextKind, TextSetting};
use std::collections::BTreeMap;
use widgets::lists::{Row, RowCheck};
use widgets::{Control, Fonts};

use super::ui;
use crate::Forms;
use crate::forms::remote_commands::id as remote_cmds;
use crate::forms::sounds::id as sounds;
use crate::forms::texts::id as texts;

/// The text kind only the settings have (the info text).
const GLOBAL_ONLY_TEXT: TextKind = TextKind::Info;

/// One text kind.
#[derive(Clone, Debug)]
struct TextEntry {
    kind: TextKind,
    loaded: bool,
    text: String,
    default_before: bool,
    /// Text and place as loaded.
    was: (String, bool),
}

impl TextEntry {
    fn is_changed(&self) -> bool {
        self.loaded && (self.text != self.was.0 || self.default_before != self.was.1)
    }
}

/// One sound event.
#[derive(Clone, Debug)]
struct SoundEntry {
    event: SoundEvent,
    loaded: bool,
    signal_checked: bool,
    signal: Signal,
    wav: String,
    /// The station's own sound ([`SoundEntry::own`]) as loaded.
    was: (Signal, String),
}

impl SoundEntry {
    /// The station's own sound; undefined: the global one.
    fn own(&self) -> (Signal, String) {
        if self.signal_checked {
            (self.signal, self.wav.clone())
        } else {
            (Signal::Undefined, String::new())
        }
    }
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
    /// What the station sets for each remote command of the list, as shown first.
    commands: Vec<Option<bool>>,
}

/// What the station sets for the remote command of `row`; None (grey): "as set globally".
fn command_set(row: &Row) -> Option<bool> {
    (!row.check.is_inherited()).then(|| row.check.is_checked())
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
    config.sounds.get(&event).cloned().unwrap_or_default()
}

/// The controls of the three forms go onto their pages ([`crate::forms::stations::insert`]).
pub(super) fn insert_forms(forms: &Forms, form: &mut Control, fonts: &Fonts) {
    for (unit, tab) in crate::forms::stations::FRAMES {
        match forms.load(unit, fonts) {
            Ok(sub) => crate::forms::stations::insert(form, tab, sub, fonts),
            Err(e) => crate::log::error(format_args!("{unit}: {e}")),
        }
    }
}

impl StationPages {
    /// The pages for a station.
    pub(super) fn init(form: &mut Control, config: &Config) -> StationPages {
        // the text kinds a station may have
        let texts: Vec<TextEntry> = TextKind::ALL
            .into_iter()
            .filter(|&kind| kind != GLOBAL_ONLY_TEXT)
            .map(|kind| TextEntry {
                kind,
                loaded: false,
                text: String::new(),
                default_before: false,
                was: Default::default(),
            })
            .collect();
        let items: Vec<String> =
            texts.iter().map(|t| settings_form::text_kind_name(t.kind)).collect();
        set_items(form, texts::TEXT_KIND, &items, Some(0));
        let sounds: Vec<SoundEntry> = SoundEvent::ALL
            .iter()
            .filter(|e| !e.info().only_global)
            .map(|&event| SoundEntry {
                event,
                loaded: false,
                signal_checked: false,
                signal: Signal::Undefined,
                wav: String::new(),
                was: Default::default(),
            })
            .collect();
        let items: Vec<&str> =
            sounds.iter().map(|s| crate::sound_scheme::event_name(s.event)).collect();
        set_items(form, sounds::EVENT, &items, Some(0));
        // the remote commands: a fourth state, "as set globally"
        if let Some(widgets::widget::Kind::ListView(v)) =
            form.find_mut(remote_cmds::COMMANDS).map(|c| &mut c.kind)
        {
            v.allow_grayed = true;
        }
        let mut pages = StationPages {
            call: None,
            texts,
            text_index: None,
            sounds,
            sound_index: None,
            commands: Vec::new(),
        };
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

    /// Saves what was changed in the pages into the entry of the station shown; the rest of it
    /// may have been changed elsewhere since it was loaded.
    pub(super) fn save(&mut self, form: &mut Control, entry: &mut Entry, config: &Config) {
        self.event_change(form, Some(entry), config);
        for s in self.sounds.iter().filter(|s| s.loaded && s.own() != s.was) {
            let (signal, wav_file) = s.own();
            // (no control shows the announcement)
            let now = entry.sound(s.event).cloned().unwrap_or_default();
            let sound = SoundSetting { signal, wav_file, ..now };
            if sound == SoundSetting::default() {
                entry.delete_sound(s.event);
            } else {
                entry.set_sound(s.event, sound);
            }
        }
        // a blank text after the global one is no text of its own
        self.text_kind_change(form, Some(entry), config);
        for t in self.texts.iter().filter(|t| t.is_changed()) {
            if t.default_before && t.text.chars().all(|c| matches!(c, ' ' | '\r' | '\n')) {
                entry.delete_text(t.kind);
            } else {
                entry.set_text(
                    t.kind,
                    TextSetting { default_before: t.default_before, text: t.text.clone() },
                );
            }
        }
        // grey is "as set globally"
        if let Some(lv) = form.find_list(remote_cmds::COMMANDS) {
            for (r, was) in lv.rows.iter().zip(&self.commands) {
                let Some(name) = r.cells.first() else { continue };
                match command_set(r) {
                    now if now == *was => {}
                    Some(on) => entry.set_remote_command(name, on),
                    None => entry.delete_remote_command(name),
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
                    let s = e.text(t.kind);
                    (s.text, s.default_before)
                }
                (Some(_), None) => (String::new(), false),
                (None, _) => (crate::state::global_text(&config.texts, t.kind), false),
            };
            t.text = text.replace('\n', "");
            t.default_before = before;
            t.was = (t.text.clone(), before);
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
        let Some(lv) = form.find_list_mut(remote_cmds::COMMANDS) else { return };
        lv.rows = services::remote::command_list()
            .into_iter()
            .map(|name| {
                let help = services::remote::find(&name)
                    .map(crate::remote::help)
                    .unwrap_or("")
                    .to_string();
                let global = global_remote(config, &name);
                let mut row = Row::new([name.clone(), help]);
                row.check = RowCheck::checked(global);
                if call.is_some() {
                    row.inherited = global;
                    row.check = match entry.and_then(|e| e.remote_command(&name)) {
                        Some(on) => RowCheck::checked(on),
                        None => RowCheck::inherited(global),
                    };
                }
                row
            })
            .collect();
        self.commands = lv.rows.iter().map(command_set).collect();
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

    /// An entry not loaded yet: the station's setting (undefined without
    /// one), the global one without a station.
    fn load_sound(&mut self, i: usize, entry: Option<&Entry>, config: &Config) {
        let call = self.call.is_some();
        let e = &mut self.sounds[i];
        if e.loaded {
            return;
        }
        let (signal, wav) = if call {
            let s = entry.and_then(|x| x.sound(e.event)).cloned().unwrap_or_default();
            (s.signal, s.wav_file)
        } else {
            let s = global_sound(config, e.event);
            (s.signal, s.wav_file)
        };
        e.signal = signal;
        e.wav = wav;
        e.signal_checked = e.signal != Signal::Undefined;
        e.was = e.own();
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
        self.sound_index = selected(form, sounds::EVENT).filter(|&i| i < self.sounds.len());
        let Some(i) = self.sound_index else { return };
        self.load_sound(i, entry, config);
        let e = &self.sounds[i];
        ui::set_checked(form, sounds::OWN_SOUND, e.signal_checked);
        self.sound_check_click(form, config);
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
            _ => return false,
        }
        true
    }
}
