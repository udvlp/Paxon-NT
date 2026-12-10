//! The sounds page: the sound and the announcement of each event, one event shown at a
//! time; schemes of sounds are loaded and saved.

use super::{Page, Reply, checked, selected, set_checked, set_items, set_text, text};
use crate::controls::{set_enabled, set_visible};
use crate::forms::sounds::id as sounds;
use crate::sound_scheme::{self, SchemeSound};
use config::{Announcement, Config, Signal, Sound};
use services::sounds::SoundEvent;
use std::collections::BTreeMap;
use widgets::Control;

/// The settings key of a sound event.
pub fn sound_key(e: SoundEvent) -> &'static str {
    config::SOUND_EVENTS.iter().find(|(id, _)| *id == e.id()).map(|(_, n)| *n).unwrap_or("")
}

/// One event as the page has it.
#[derive(Clone, Debug, Default)]
struct Entry {
    loaded: bool,
    signal_checked: bool,
    signal: Signal,
    wav: String,
    announcement_checked: bool,
    announcement: Announcement,
}

#[derive(Clone, Debug)]
pub(super) struct SoundsPage {
    entries: Vec<Entry>,
    /// The event shown.
    index: Option<usize>,
    /// The sounds of the settings.
    stored: BTreeMap<String, Sound>,
}

impl SoundsPage {
    pub(super) fn new(c: &Config) -> SoundsPage {
        SoundsPage {
            entries: vec![Entry::default(); SoundEvent::ALL.len()],
            index: None,
            stored: c.sounds.clone(),
        }
    }

    /// The global setting of the event.
    fn stored(&self, i: usize) -> Sound {
        self.stored.get(sound_key(SoundEvent::ALL[i])).cloned().unwrap_or_default()
    }

    fn init(&mut self, form: &mut Control) {
        set_visible(form, sounds::OWN_SOUND, false);
        set_visible(form, sounds::OWN_ANNOUNCEMENT, false);
        let names: Vec<&str> = SoundEvent::ALL.iter().map(|e| e.info().name).collect();
        set_items(form, sounds::EVENT, &names, Some(0));
        self.index = None;
        self.event_change(form);
    }

    /// Keeps the sound shown for the current event.
    fn save_signal(&mut self, form: &Control) {
        if let Some(e) = self.index.and_then(|i| self.entries.get_mut(i))
            && e.signal_checked
        {
            e.signal = if checked(form, sounds::SOUND_PC_SPEAKER).unwrap_or(false) {
                Signal::PcSpeaker
            } else if checked(form, sounds::SOUND_WAVE).unwrap_or(false) {
                Signal::Wave
            } else {
                Signal::Silence
            };
            e.wav = text(form, sounds::WAVE_FILE).unwrap_or_default();
        }
    }

    /// Keeps the announcement shown for the current event.
    fn save_announcement(&mut self, form: &Control) {
        if let Some(e) = self.index.and_then(|i| self.entries.get_mut(i))
            && e.announcement_checked
        {
            e.announcement = if checked(form, sounds::ANNOUNCEMENT_VOICE).unwrap_or(false) {
                Announcement::Voice
            } else if checked(form, sounds::ANNOUNCEMENT_TELEGRAPHY).unwrap_or(false) {
                Announcement::Cw
            } else {
                Announcement::Silence
            };
        }
    }

    /// Loads an entry from the settings if not loaded yet.
    fn load(&mut self, i: usize) {
        if !self.entries[i].loaded {
            let s = self.stored(i);
            let e = &mut self.entries[i];
            e.signal = s.signal;
            e.wav = s.wav_file;
            e.announcement = s.announcement;
            e.signal_checked = e.signal != Signal::Undefined;
            e.announcement_checked = e.announcement != Announcement::Undefined;
            e.loaded = true;
        }
    }

    /// A sound scheme was read: an event the scheme has
    /// takes its sound, the others become silent. The announcements stay (a scheme has none).
    pub(super) fn scheme_loaded(&mut self, form: &mut Control, scheme: &BTreeMap<u8, SchemeSound>) {
        // what the page shows for the current event is kept first
        self.event_change(form);
        for i in 0..self.entries.len() {
            self.load(i);
            let e = &mut self.entries[i];
            sound_scheme::apply(
                &mut e.signal_checked,
                &mut e.signal,
                &mut e.wav,
                scheme.get(&SoundEvent::ALL[i].id()),
            );
        }
        self.index = None;
        self.event_change(form);
    }

    /// The sounds to save as a scheme, every event in the settings.
    pub(super) fn scheme_sounds(&mut self, form: &mut Control) -> Vec<(u8, SchemeSound)> {
        self.event_change(form);
        (0..self.entries.len())
            .map(|i| {
                self.load(i);
                let e = &self.entries[i];
                (SoundEvent::ALL[i].id(), SchemeSound { signal: e.signal, wav_file: e.wav.clone() })
            })
            .collect()
    }

    /// Another event: keeps the old one's sound, shows the new one's.
    fn event_change(&mut self, form: &mut Control) {
        self.save_signal(form);
        self.save_announcement(form);
        self.index = selected(form, sounds::EVENT).filter(|&i| i < self.entries.len());
        let Some(i) = self.index else {
            return;
        };
        self.load(i);
        set_checked(form, sounds::OWN_SOUND, true);
        self.own_sound_click(form);
        let possible = SoundEvent::ALL[i].info().announcement_possible;
        set_enabled(form, sounds::OWN_ANNOUNCEMENT, possible);
        set_checked(form, sounds::OWN_ANNOUNCEMENT, possible);
        self.own_announcement_click(form);
    }

    pub fn show_signal(form: &mut Control, s: Signal, wav: &str) {
        set_checked(form, sounds::SOUND_PC_SPEAKER, s == Signal::PcSpeaker);
        set_checked(form, sounds::SOUND_WAVE, s == Signal::Wave);
        set_checked(form, sounds::SOUND_NONE, !matches!(s, Signal::PcSpeaker | Signal::Wave));
        set_text(form, sounds::WAVE_FILE, wav);
    }

    pub fn show_announcement(form: &mut Control, a: Announcement) {
        set_checked(form, sounds::ANNOUNCEMENT_VOICE, a == Announcement::Voice);
        set_checked(form, sounds::ANNOUNCEMENT_TELEGRAPHY, a == Announcement::Cw);
        set_checked(
            form,
            sounds::ANNOUNCEMENT_NONE,
            !matches!(a, Announcement::Voice | Announcement::Cw),
        );
    }

    /// The event's own sound switched: its sound or the global one.
    fn own_sound_click(&mut self, form: &mut Control) {
        let b = checked(form, sounds::OWN_SOUND).unwrap_or(false);
        for r in [sounds::SOUND_NONE, sounds::SOUND_PC_SPEAKER, sounds::SOUND_WAVE] {
            set_enabled(form, r, b);
        }
        if let Some(i) = self.index {
            if b {
                if self.entries[i].signal == Signal::Undefined {
                    let s = self.stored(i);
                    self.entries[i].signal = s.signal;
                    self.entries[i].wav = s.wav_file;
                }
                let e = &self.entries[i];
                Self::show_signal(form, e.signal, &e.wav.clone());
            } else {
                self.save_signal(form);
                let s = self.stored(i);
                Self::show_signal(form, s.signal, &s.wav_file);
            }
            self.entries[i].signal_checked = b;
        }
        Self::radio_click(form);
    }

    /// The wave file controls are enabled for a wave sound only.
    pub fn radio_click(form: &mut Control) {
        let wave = form.find(sounds::SOUND_WAVE).is_some_and(|c| c.enabled && c.checked());
        for c in [sounds::WAVE_FILE, sounds::WAVE_PLAY, sounds::WAVE_BROWSE] {
            set_enabled(form, c, wave);
        }
        if let Some(e) = form.find_mut(sounds::WAVE_FILE) {
            e.color = if wave { widgets::color::WINDOW } else { widgets::color::BTN_FACE };
        }
    }

    /// The event's own announcement switched; of the announcements only "none" is offered.
    fn own_announcement_click(&mut self, form: &mut Control) {
        let b = form.find(sounds::OWN_ANNOUNCEMENT).is_some_and(|c| c.enabled && c.checked());
        set_enabled(form, sounds::ANNOUNCEMENT_NONE, b);
        set_enabled(form, sounds::ANNOUNCEMENT_VOICE, false);
        set_enabled(form, sounds::ANNOUNCEMENT_TELEGRAPHY, false);
        if let Some(i) = self.index {
            if b {
                if self.entries[i].announcement == Announcement::Undefined {
                    self.entries[i].announcement = self.stored(i).announcement;
                }
                Self::show_announcement(form, self.entries[i].announcement);
            } else {
                self.save_announcement(form);
                Self::show_announcement(form, self.stored(i).announcement);
            }
            self.entries[i].announcement_checked = b;
        }
    }

    /// Every event looked at is stored, undefined as silence.
    fn save_all(&mut self, form: &mut Control, c: &mut Config) {
        // keeps what the page shows for the current event (`EventComboBoxChange (nil)`)
        self.event_change(form);
        for (i, e) in self.entries.iter().enumerate() {
            if !e.loaded {
                continue;
            }
            let signal = if e.signal == Signal::Undefined { Signal::Silence } else { e.signal };
            let announcement = if e.announcement == Announcement::Undefined {
                Announcement::Silence
            } else {
                e.announcement
            };
            c.sounds.insert(
                sound_key(SoundEvent::ALL[i]).to_string(),
                Sound { signal, wav_file: e.wav.clone(), announcement },
            );
        }
        self.stored = c.sounds.clone();
    }
}

impl Page for SoundsPage {
    fn key(&self) -> &'static str {
        sounds::EVENT
    }

    fn fill(&mut self, form: &mut Control, _c: &Config) {
        self.init(form);
    }

    fn apply(&mut self, form: &mut Control, c: &mut Config) {
        self.save_all(form, c);
    }

    fn change(&mut self, form: &mut Control, id: &str) -> bool {
        if id != sounds::EVENT {
            return false;
        }
        self.event_change(form);
        true
    }

    fn click(&mut self, form: &mut Control, id: &str) -> Option<Reply> {
        match id {
            sounds::SOUND_NONE | sounds::SOUND_PC_SPEAKER | sounds::SOUND_WAVE => {
                Self::radio_click(form)
            }
            sounds::OWN_SOUND => self.own_sound_click(form),
            sounds::OWN_ANNOUNCEMENT => self.own_announcement_click(form),
            sounds::WAVE_PLAY => {
                let t = text(form, sounds::WAVE_FILE).unwrap_or_default();
                return Some(if t.is_empty() { Reply::Done } else { Reply::PlayWav(t) });
            }
            sounds::WAVE_BROWSE => return Some(Reply::PickWav),
            sounds::SCHEME_LOAD => return Some(Reply::LoadScheme),
            sounds::SCHEME_SAVE => return Some(Reply::SaveScheme),
            _ => return None,
        }
        Some(Reply::Done)
    }
}
