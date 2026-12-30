//! The sound settings the hooks ask for: the station database's, then the global ones.

use super::*;

/// The sound settings: those of the station database, the global ones of the settings.
pub struct SoundSource<'a> {
    pub db: &'a Repository,
    pub sounds: &'a BTreeMap<SoundEvent, config::Sound>,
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
        if name == file
            || (!portable::fs::is_there(&p) && services::sounds::default_wav(name).is_some())
        {
            return self.folder.join(name);
        }
        p
    }
}

impl SoundSettingsSource for SoundSource<'_> {
    fn station(&self, call: &str, event: SoundEvent) -> Option<SoundSetting> {
        // an entry without a setting for the event: undefined, so the global setting applies
        let Some(s) = self.db.get(call)?.sound(event) else {
            return Some(SoundSetting::default());
        };
        Some(SoundSetting {
            signal: s.signal,
            wav_file: self.wav(&s.wav_file),
            announcement: s.announcement,
        })
    }

    fn global(&self, event: SoundEvent) -> SoundSetting {
        let Some(s) = self.sounds.get(&event) else {
            return SoundSetting::default();
        };
        SoundSetting {
            signal: s.signal,
            wav_file: self.wav(&s.wav_file),
            announcement: s.announcement,
        }
    }
}
