//! Tables that the settings (`config`, the file format) and the services (the logic) both
//! hold: neither crate knows the other, so this checks that they agree. (The sound enums
//! agree by the exhaustive `match` in `ext.rs`.)

use services::remote::COMMANDS;
use services::sounds::{self, SoundEvent};

/// The SoundEvent of an event name in the settings file.
fn event_of(name: &str) -> SoundEvent {
    let (id, _) = config::SOUND_EVENTS
        .iter()
        .find(|(_, n)| *n == name)
        .unwrap_or_else(|| panic!("no sound event {name}"));
    SoundEvent::from_id(*id).unwrap_or_else(|| panic!("no SoundEvent with id {id}"))
}

#[test]
fn remote_commands_agree() {
    let settings: Vec<(&str, bool)> = config::REMOTE_COMMANDS.to_vec();
    let services: Vec<(&str, bool)> =
        COMMANDS.iter().map(|d| (d.name, d.default_enabled)).collect();
    assert_eq!(settings, services);
}

#[test]
fn sound_events_agree() {
    let ids: Vec<u8> = config::SOUND_EVENTS.iter().map(|(id, _)| *id).collect();
    let all: Vec<u8> = SoundEvent::ALL.iter().map(|e| e.id()).collect();
    assert_eq!(ids, all);
}

#[test]
fn default_sounds_agree() {
    let settings: Vec<(SoundEvent, &str)> =
        config::DEFAULT_SOUNDS.iter().map(|&(name, file)| (event_of(name), file)).collect();
    assert_eq!(settings, sounds::DEFAULT_SOUNDS);
}
