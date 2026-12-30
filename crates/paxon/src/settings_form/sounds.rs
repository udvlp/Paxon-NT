//! The sounds page: the sound of each event, one event shown at a time; schemes of sounds
//! are loaded and saved. The announcement of an event (voice or Morse code, Paxon 3 offered
//! none of them) has no control: it is kept as stored.

use super::{Page, Reply, checked, selected, set_checked, set_items, set_text, text};
use crate::app::notifies;
use crate::controls::{set_enabled, set_visible};
use crate::forms::sounds::id as sounds;
use crate::sound_scheme::{self, SchemeSound};
use config::{Announcement, Config, Signal, Sound};
use services::sounds::SoundEvent;
use std::collections::BTreeMap;
use widgets::Control;

/// One event as the page has it.
#[derive(Clone, Debug, Default)]
struct Entry {
    loaded: bool,
    signal_checked: bool,
    signal: Signal,
    wav: String,
    /// As stored: no control shows it.
    announcement: Announcement,
}

#[derive(Clone, Debug)]
pub(super) struct SoundsPage {
    entries: Vec<Entry>,
    /// The event shown.
    index: Option<usize>,
    /// The sounds of the settings.
    stored: BTreeMap<SoundEvent, Sound>,
    /// The events with a notification.
    notify: BTreeMap<SoundEvent, bool>,
}

impl SoundsPage {
    pub(super) fn new(c: &Config) -> SoundsPage {
        SoundsPage {
            entries: vec![Entry::default(); SoundEvent::ALL.len()],
            index: None,
            stored: c.sounds.clone(),
            notify: c.notifications.clone(),
        }
    }

    /// The global setting of the event.
    fn stored(&self, i: usize) -> Sound {
        self.stored.get(&SoundEvent::ALL[i]).cloned().unwrap_or_default()
    }

    fn init(&mut self, form: &mut Control) {
        set_visible(form, sounds::OWN_SOUND, false);
        let names: Vec<&str> =
            SoundEvent::ALL.iter().map(|&e| crate::sound_scheme::event_name(e)).collect();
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

    /// The check box of the notification for the current event.
    fn show_notify(&self, form: &mut Control) {
        let event = self.index.map(|i| SoundEvent::ALL[i]).filter(|&e| notifies(e));
        let on = event.is_some_and(|e| self.notify.get(&e).copied().unwrap_or(false));
        set_enabled(form, sounds::NOTIFY, event.is_some());
        set_checked(form, sounds::NOTIFY, on);
    }

    fn notify_click(&mut self, form: &Control) {
        if let Some(i) = self.index {
            let on = checked(form, sounds::NOTIFY).unwrap_or(false);
            self.notify.insert(SoundEvent::ALL[i], on);
            #[cfg(target_family = "wasm")]
            if on {
                services::notify::wanted();
            }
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
        self.index = selected(form, sounds::EVENT).filter(|&i| i < self.entries.len());
        let Some(i) = self.index else {
            return;
        };
        self.load(i);
        set_checked(form, sounds::OWN_SOUND, true);
        self.own_sound_click(form);
        self.show_notify(form);
    }

    pub fn show_signal(form: &mut Control, s: Signal, wav: &str) {
        set_checked(form, sounds::SOUND_PC_SPEAKER, s == Signal::PcSpeaker);
        set_checked(form, sounds::SOUND_WAVE, s == Signal::Wave);
        set_checked(form, sounds::SOUND_NONE, !matches!(s, Signal::PcSpeaker | Signal::Wave));
        set_text(form, sounds::WAVE_FILE, wav);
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
                SoundEvent::ALL[i],
                Sound { signal, wav_file: e.wav.clone(), announcement },
            );
        }
        self.stored = c.sounds.clone();
        c.notifications = self.notify.clone();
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
            sounds::NOTIFY => self.notify_click(form),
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
