use super::*;
use paxcore::testing::ch;
use services::sounds::{Announcement, Signal};
use stationdb::Entry;

/// Received files never go beside the settings, whose folder holds the keys of the clients: not
/// for an account without folders of its own (the service), nor when the settings say so.
#[test]
fn received_files_do_not_go_beside_the_settings() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    let of = |receive: &Path, remote: &Path, user: Option<&Path>| {
        let files = config::Files {
            receive: receive.to_string_lossy().into(),
            remote: remote.to_string_lossy().into(),
            ..Default::default()
        };
        let own = |name| user.map(|u| u.join(name));
        let f = Folders::of_user(&files, Some(data), own("Downloads"), own("Documents"));
        (f.reception, f.remote)
    };
    let none = Path::new("");
    let ours = (data.join("received"), data.join("Paxon"));
    assert_eq!(of(none, none, None), ours, "the service");
    let user = Path::new("/home/ulf");
    assert_eq!(of(none, none, Some(user)), (user.join("Downloads"), user.join("Documents/Paxon")));
    // the folder of the settings named in them, also in another way
    assert_eq!(of(data, data, Some(user)), ours);
    portable::fs::create_dir(data.join("x")).unwrap();
    let round = data.join("x").join("..");
    assert_eq!(of(&round, &round, None), ours);
    // any other stays, also one in it
    let (a, b) = (data.join("Empfang"), data.join("Fern"));
    assert_eq!(of(&a, &b, None), (a.clone(), b.clone()));
}

#[test]
fn sounds_of_the_settings() {
    let db = StationDatabase::new();
    let mut sounds = config::default_sounds();
    sounds.insert(
        SoundEvent::Ring,
        config::Sound {
            signal: config::Signal::Wave,
            wav_file: r"C:\Program Files\Paxon\Sound\Default\Paxon Ring.wav".into(),
            announcement: config::Announcement::Undefined,
        },
    );
    let folder = PathBuf::from("snd");
    let src = SoundSource { db: &db, sounds: &sounds, folder: &folder };
    let g = src.global(SoundEvent::ConnectedOut);
    assert_eq!(g.signal, Signal::Wave);
    assert_eq!(g.wav_file, folder.join("Paxon Connected (outgoing).wav"));
    // a default sound of an old program folder: the one of our folder
    assert_eq!(src.global(SoundEvent::Ring).wav_file, folder.join("Paxon Ring.wav"));
    assert_eq!(src.global(SoundEvent::Tx).signal, Signal::Undefined);
}

#[test]
fn the_entry_of_the_exact_call_is_final_for_sounds() {
    let wave = |f: &str| stationdb::SoundSetting {
        signal: Signal::Wave,
        wav_file: f.into(),
        announcement: Announcement::Silence,
    };
    let mut base = Entry::new("DL1ABC");
    base.set_sound(SoundEvent::Ring, wave("base-ring.wav"));
    base.set_sound(SoundEvent::ConnectedIn, wave("base-in.wav"));
    let mut ssid = Entry::new("DL1ABC-3");
    ssid.set_sound(SoundEvent::ConnectedIn, wave("ssid-in.wav"));
    let db = StationDatabase::from_entries([base, ssid]);
    let sounds = config::default_sounds();
    let folder = PathBuf::from("snd");
    let src = SoundSource { db: &db, sounds: &sounds, folder: &folder };
    let resolve = |e, call| services::sounds::resolve(e, Some(call), &src);
    // the entry with SSID has its own setting
    assert_eq!(resolve(SoundEvent::ConnectedIn, "DL1ABC-3").wav_file, folder.join("ssid-in.wav"));
    // it has none for the event: the global setting, not the one of the entry without SSID
    let ring = resolve(SoundEvent::Ring, "DL1ABC-3");
    assert_eq!(ring.wav_file, folder.join("Paxon Ring.wav"));
    // without an entry of its own the one without SSID applies
    assert_eq!(resolve(SoundEvent::Ring, "DL1ABC-5").wav_file, folder.join("base-ring.wav"));
    assert_eq!(resolve(SoundEvent::Ring, "DL1ABC").wav_file, folder.join("base-ring.wav"));
}

#[test]
fn connection_list_holds_established_connections_in_order() {
    let line =
        |call: &str| ConnectionLine { my_call: "DG1FAZ".into(), call: call.into(), outgoing: true };
    let calls = |l: &ConnectionList| l.lines().into_iter().map(|c| c.call).collect::<Vec<_>>();
    let mut l = ConnectionList::default();
    // a connect attempt is no connection yet
    l.update(ch(5), ConnStatus::Connecting, line("DB0ABC"));
    assert!(l.lines().is_empty());
    l.update(ch(5), ConnStatus::Connected, line("DB0ABC"));
    l.update(ch(2), ConnStatus::Connected, line("DL1XYZ"));
    l.update(ch(3), ConnStatus::Connecting, line("DB0FOO"));
    // order of establishment, not of the channels
    assert_eq!(calls(&l), ["DB0ABC", "DL1XYZ"]);
    // being disconnected: still listed
    l.update(ch(5), ConnStatus::Disconnecting, line("DB0ABC"));
    assert_eq!(calls(&l), ["DB0ABC", "DL1XYZ"]);
    l.update(ch(5), ConnStatus::Disconnected, line("DB0ABC"));
    l.update(ch(3), ConnStatus::Disconnected, line("DB0FOO"));
    assert_eq!(calls(&l), ["DL1XYZ"]);
    // the channel is used again: at the end
    l.update(ch(5), ConnStatus::Connected, line("DB0NEW"));
    assert_eq!(calls(&l), ["DL1XYZ", "DB0NEW"]);
}
