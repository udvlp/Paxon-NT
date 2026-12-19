//! The sound settings the hooks ask for: the station database's, then the global ones.

use super::*;

/// The sound settings: those of the station database, the global ones of the settings.
pub struct SoundSource<'a> {
    pub db: &'a Repository,
    pub sounds: &'a BTreeMap<String, config::Sound>,
    /// Where the default sounds are; a bare file name is taken from there.
    pub folder: &'a Path,
}

impl SoundSource<'_> {
    /// A stored WAV file: a bare name is in the folder of the default sounds; a missing file
    /// with the name of a default sound (e.g. in an old program folder) is the one of that
    /// folder.
    fn wav(&self, file: &str) -> PathBuf {
        if file.is_empty() {
            return PathBuf::new();
        }
        let p = PathBuf::from(file);
        let name = file.rsplit(['\\', '/']).next().unwrap_or(file);
        if name == file || (!p.exists() && services::sounds::default_wav(name).is_some()) {
            return self.folder.join(name);
        }
        p
    }
}

impl SoundSettingsSource for SoundSource<'_> {
    fn station(&self, call: &str, event: SoundEvent) -> Option<SoundSetting> {
        // an entry without a setting for the event: undefined, so the global setting applies
        let Some(s) = self.db.get(call)?.sound(event.id()) else {
            return Some(SoundSetting::default());
        };
        Some(SoundSetting {
            signal: SignalType::from_i32(s.signal as i32),
            wav_file: self.wav(&s.wav_file),
            announcement: AnnouncementType::from_i32(s.announcement as i32),
        })
    }

    fn global(&self, event: SoundEvent) -> SoundSetting {
        let name = config::SOUND_EVENTS
            .iter()
            .find(|(id, _)| *id == event.id())
            .map(|(_, n)| *n)
            .unwrap_or("");
        let Some(s) = self.sounds.get(name) else {
            return SoundSetting::default();
        };
        SoundSetting {
            signal: match s.signal {
                config::Signal::Undefined => SignalType::Undefined,
                config::Signal::Silence => SignalType::Silence,
                config::Signal::PcSpeaker => SignalType::PcSpeaker,
                config::Signal::Wave => SignalType::Wave,
            },
            wav_file: self.wav(&s.wav_file),
            announcement: match s.announcement {
                config::Announcement::Undefined => AnnouncementType::Undefined,
                config::Announcement::Silence => AnnouncementType::Silence,
                config::Announcement::Voice => AnnouncementType::Voice,
                config::Announcement::Cw => AnnouncementType::Cw,
            },
        }
    }
}
