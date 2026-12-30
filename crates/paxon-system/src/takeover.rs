//! The data of the user's core taken over by the system service when it is set up
//! (`--install-service --system --take-data FILE`, K-9): the core's settings and run state,
//! the keys of the clients, the key it is known by at the relay (without it the clients there
//! would not find it again), the devices it notifies, what visitors have set in the convers, the
//! stations it remembers, the station database, the
//! messages of PaxNet's mailbox, the journals of the channels and the files half received go into the service's data folder; the
//! window's own files (`client.toml`, `client.state.toml`) stay with the user. Folders for
//! received files and remote commands outside the service's folder become folders in it
//! (`received`, `Remote`), which its account may write and its group read.
//!
//! A service that was set up before has data already, which stay when it is removed: nothing is
//! taken over then ([`THERE`]), unless they are to be replaced (`--replace-data`). They go into a
//! folder beside, `before DATE TIME`, and none of them is lost.

use std::path::{Path, PathBuf};

use paxon_base::log;
use paxon_base::paths::{
    RECEIVED, axudp_users_path, clients_path, convers_path, mailbox_path, old_stations_path,
    sibling,
};

/// The folders of the data folder that go along.
pub const FOLDERS: &[&str] = &["Database", "Text Buffers", "Incomplete Files", "Station Keys"];

/// The folder of the remote commands.
const REMOTE: &str = "Remote";

/// What the folder with the data a service had before begins with.
const BEFORE: &str = "before ";

/// The refusal when the service has settings already: the window that set it up looks for this
/// and asks what is to become of them.
pub const THERE: &str = "the service has settings already";

/// The settings `from` to be taken over to `to`. Err: they cannot be, for the service has
/// settings already and they are not to be replaced (`replace`), or they cannot be read.
/// Nothing is changed: asked before anything of the service is set up.
pub fn check(from: &Path, to: &Path, replace: bool) -> Result<config::Config, String> {
    if to.exists() && !replace {
        return Err(format!(
            "{THERE}, nothing taken over: {}\nwith --replace-data they are kept in a folder \
             beside and replaced, without --take-data the service goes on with them",
            to.display()
        ));
    }
    config::Config::load(from).map_err(|e| format!("{}: {e}", from.display()))
}

/// Takes the data of the settings file `from` over to the settings file `to` (in the
/// service's data folder, made before); what was done, for the user. What the service has
/// already is replaced only with `replace`, and kept beside; the service must not run then.
/// After an error it is as it was.
pub fn take_data(from: &Path, to: &Path, replace: bool) -> Result<String, String> {
    let config = check(from, to, replace)?;
    let source = from.parent().ok_or("the settings have no folder")?;
    let target = to.parent().ok_or("the service's settings have no folder")?;
    if !to.exists() {
        return copy_data(config, (from, source), (to, target));
    }
    let aside = Aside::new(target)?;
    match copy_data(config, (from, source), (to, target)) {
        Ok(said) => {
            Ok(format!("{said}\nwhat the service had before is in {}", aside.folder.display()))
        }
        Err(e) => {
            aside.back();
            Err(e)
        }
    }
}

/// The data a service had, moved into a folder of their own.
struct Aside {
    data: PathBuf,
    folder: PathBuf,
}

impl Aside {
    /// Moves what is in the folder `data` aside, but the received files, the remote commands and
    /// the logs, and what was moved before.
    fn new(data: &Path) -> Result<Aside, String> {
        let failed = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
        let now = jiff::ZonedDateTime::now().strftime("%Y-%m-%d %H.%M.%S").to_string();
        let aside = Aside { data: data.into(), folder: data.join(format!("{BEFORE}{now}")) };
        let entries: Vec<_> =
            std::fs::read_dir(data).and_then(Iterator::collect).map_err(|e| failed(data, e))?;
        // (a new one: not a link or a folder another has put there)
        std::fs::create_dir(&aside.folder).map_err(|e| failed(&aside.folder, e))?;
        for name in entries.into_iter().map(|e| e.file_name()) {
            let n = name.to_string_lossy();
            let stays = n == RECEIVED
                || n == REMOTE
                || n.starts_with(BEFORE)
                || [log::CORE_FILE, log::CORE_OLD_FILE].contains(&&*n);
            if stays {
                continue;
            }
            if let Err(e) = std::fs::rename(data.join(&name), aside.folder.join(&name)) {
                aside.back();
                return Err(failed(&data.join(&name), e));
            }
        }
        Ok(aside)
    }

    /// Puts what was moved back, in place of what has been written meanwhile.
    fn back(&self) {
        let Ok(entries) = std::fs::read_dir(&self.folder) else { return };
        for name in entries.flatten().map(|e| e.file_name()) {
            let to = self.data.join(&name);
            // (a folder copied halfway; a link is removed, not followed)
            let _ = std::fs::remove_dir_all(&to);
            if let Err(e) = std::fs::rename(self.folder.join(&name), &to) {
                log::error(format_args!(
                    "{}: {e}; it stays in {}",
                    to.display(),
                    self.folder.display()
                ));
            }
        }
        // (only when all are back)
        let _ = std::fs::remove_dir(&self.folder);
    }
}

/// Copies the data of the settings `config` of the file and folder `from` to those of `to`.
fn copy_data(
    mut config: config::Config,
    (from, source): (&Path, &Path),
    (to, target): (&Path, &Path),
) -> Result<String, String> {
    let mut said = format!("taken over from {}:", source.display());
    // folders outside the service's (or the account's own by default): in its folder instead,
    // as its account may not reach the user's
    for (what, name, folder) in [
        ("received files", RECEIVED, &mut config.files.receive),
        ("remote commands", REMOTE, &mut config.files.remote),
    ] {
        if !Path::new(folder.trim()).starts_with(target) {
            let own = target.join(name);
            std::fs::create_dir_all(&own).map_err(|e| format!("{}: {e}", own.display()))?;
            *folder = own.to_string_lossy().into_owned();
            said += &format!("\nthe folder for {what}: {folder}");
        }
    }
    let mut files = vec![
        (clients_path(from), clients_path(to)),
        (sibling(from, "relay.key"), sibling(to, "relay.key")),
        (sibling(from, "push.toml"), sibling(to, "push.toml")),
        (convers_path(from), convers_path(to)),
        (old_stations_path(from), old_stations_path(to)),
    ];
    for d in &config.devices {
        if let config::DeviceKind::Axudp(a) = &d.kind
            && let Ok(port) = u16::try_from(a.local_port)
        {
            files.push((axudp_users_path(from, port), axudp_users_path(to, port)));
        }
    }
    for (file, theirs) in files {
        if file.is_file() {
            std::fs::copy(&file, &theirs).map_err(|e| format!("{}: {e}", file.display()))?;
            said += &format!("\n{}", theirs.display());
        }
    }
    for name in FOLDERS {
        let folder = source.join(name);
        if folder.is_dir() {
            copy_folder(&folder, &target.join(name))?;
            said += &format!("\n{name}");
        }
    }
    let mails = mailbox_path(from);
    if mails.is_dir() {
        let theirs = mailbox_path(to);
        copy_folder(&mails, &theirs)?;
        said += &format!("\n{}", theirs.display());
    }
    // last: what failed before can be tried again
    config.save_core(to).map_err(|e| format!("{}: {e}", to.display()))?;
    said += &format!("\n{}", to.display());
    Ok(said)
}

/// `from` with all it holds copied to `to` (links are not followed).
fn copy_folder(from: &Path, to: &Path) -> Result<(), String> {
    let failed = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    std::fs::create_dir_all(to).map_err(|e| failed(to, e))?;
    for entry in std::fs::read_dir(from).map_err(|e| failed(from, e))? {
        let entry = entry.map_err(|e| failed(from, e))?;
        let kind = entry.file_type().map_err(|e| failed(&entry.path(), e))?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), &target).map_err(|e| failed(&entry.path(), e))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_goes_to_the_service() {
        let dir = tempfile::tempdir().unwrap();
        let (user, service) = (dir.path().join("user"), dir.path().join("service"));
        std::fs::create_dir_all(user.join("Text Buffers/old")).unwrap();
        std::fs::create_dir_all(user.join("Database")).unwrap();
        std::fs::create_dir_all(&service).unwrap();
        std::fs::write(user.join("Database/stations.json"), "[]").unwrap();
        std::fs::write(user.join("Text Buffers/old/Journal01.pxj"), "j").unwrap();
        let from = user.join("paxon.toml");
        let mut config = config::Config::default();
        config.general.channels = 12;
        config.files.receive = user.join("Empfang").to_string_lossy().into();
        config.files.remote = service.join("Fern").to_string_lossy().into();
        config.save(&from).unwrap();
        std::fs::write(clients_path(&from), "[clients]\n").unwrap();
        std::fs::write(convers_path(&from), "station = []\n").unwrap();
        std::fs::create_dir_all(mailbox_path(&from).join("mail/ALL")).unwrap();
        std::fs::write(mailbox_path(&from).join("mail/ALL/000001.msg"), "x").unwrap();
        std::fs::write(sibling(&from, "relay.key"), "key").unwrap();
        let to = service.join("paxon.toml");
        let said = take_data(&from, &to, false).unwrap();
        assert!(said.contains("received files"), "{said}");
        let taken = config::Config::load(&to).unwrap();
        assert_eq!(taken.general.channels, 12);
        let received = service.join("received");
        assert_eq!(
            taken.files.receive,
            received.to_string_lossy(),
            "the user's is not the service's"
        );
        assert!(received.is_dir());
        assert_eq!(taken.files.remote, config.files.remote, "one in the service's folder stays");
        assert!(clients_path(&to).is_file() && convers_path(&to).is_file());
        assert!(mailbox_path(&to).join("mail/ALL/000001.msg").is_file());
        assert_eq!(std::fs::read(sibling(&to, "relay.key")).unwrap(), b"key", "known at the relay");
        assert_eq!(std::fs::read(service.join("Database/stations.json")).unwrap(), b"[]");
        assert!(service.join("Text Buffers/old/Journal01.pxj").is_file());
        // never over settings that are there
        assert!(take_data(&from, &to, false).is_err());
    }

    /// What cannot be taken over is known before anything is set up.
    #[test]
    fn a_take_over_is_checked_without_a_change() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("user.toml"), dir.path().join("service/paxon.toml"));
        std::fs::write(&from, "version = [").unwrap();
        assert!(check(&from, &to, false).is_err(), "settings that cannot be read");
        config::Config::default().save(&from).unwrap();
        check(&from, &to, false).unwrap();
        assert!(!to.parent().unwrap().exists());
        std::fs::create_dir(to.parent().unwrap()).unwrap();
        std::fs::write(&to, "").unwrap();
        assert!(check(&from, &to, false).unwrap_err().contains(THERE));
    }

    /// What failed halfway can be tried again: the settings, which would refuse it, come last.
    #[test]
    fn a_failure_leaves_no_settings_behind() {
        let dir = tempfile::tempdir().unwrap();
        let (user, service) = (dir.path().join("user"), dir.path().join("service"));
        std::fs::create_dir_all(user.join("Database")).unwrap();
        std::fs::create_dir_all(&service).unwrap();
        std::fs::write(user.join("Database/stations.json"), "[]").unwrap();
        let from = user.join("paxon.toml");
        config::Config::default().save(&from).unwrap();
        let to = service.join("paxon.toml");
        // a file where the folder should go
        std::fs::write(service.join("Database"), "").unwrap();
        assert!(take_data(&from, &to, false).is_err());
        assert!(!to.exists());
        std::fs::remove_file(service.join("Database")).unwrap();
        take_data(&from, &to, false).unwrap();
        assert!(to.is_file() && service.join("Database/stations.json").is_file());
    }

    /// Set up again: what the service had goes into a folder beside, all of it but the files
    /// received and the log, and the user's data take its place.
    #[test]
    fn what_the_service_had_is_kept_when_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let (user, service) = (dir.path().join("user"), dir.path().join("service"));
        for d in [user.join("Database"), service.join("Database"), service.join(RECEIVED)] {
            std::fs::create_dir_all(d).unwrap();
        }
        let (from, to) = (user.join("paxon.toml"), service.join("paxon.toml"));
        let mut config = config::Config::default();
        config.general.channels = 12;
        config.save(&from).unwrap();
        std::fs::write(user.join("Database/stations.json"), "[1]").unwrap();
        config.general.channels = 7;
        config.save_core(&to).unwrap();
        std::fs::write(service.join("Database/stations.json"), "[2]").unwrap();
        std::fs::write(clients_path(&to), "[clients]\n").unwrap();
        std::fs::write(service.join(RECEIVED).join("a.txt"), "a").unwrap();
        std::fs::write(service.join(log::CORE_FILE), "log").unwrap();

        let said = take_data(&from, &to, true).unwrap();
        assert_eq!(config::Config::load(&to).unwrap().general.channels, 12);
        assert_eq!(std::fs::read(service.join("Database/stations.json")).unwrap(), b"[1]");
        assert!(!clients_path(&to).exists(), "the user has no clients");
        assert!(service.join(RECEIVED).join("a.txt").is_file());
        assert!(service.join(log::CORE_FILE).is_file());
        let kept = folders_before(&service);
        assert_eq!(kept.len(), 1);
        assert!(said.contains(&*kept[0].to_string_lossy()), "{said}");
        assert_eq!(config::Config::load(&kept[0].join("paxon.toml")).unwrap().general.channels, 7);
        assert_eq!(std::fs::read(kept[0].join("Database/stations.json")).unwrap(), b"[2]");
        assert!(kept[0].join("paxon-clients.toml").is_file());
    }

    /// Replacing fails halfway: the service has what it had.
    #[test]
    fn a_failed_replacing_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (user, service) = (dir.path().join("user"), dir.path().join("service"));
        std::fs::create_dir_all(user.join("Database")).unwrap();
        std::fs::create_dir_all(service.join("Database")).unwrap();
        let (from, to) = (user.join("paxon.toml"), service.join("paxon.toml"));
        let mut config = config::Config::default();
        config.files.receive = user.join("in").to_string_lossy().into();
        config.save(&from).unwrap();
        config.general.channels = 7;
        config.save_core(&to).unwrap();
        std::fs::write(service.join("Database/stations.json"), "[2]").unwrap();
        // a file where the folder should go
        std::fs::write(service.join(RECEIVED), "").unwrap();
        assert!(take_data(&from, &to, true).is_err());
        assert_eq!(config::Config::load(&to).unwrap().general.channels, 7);
        assert_eq!(std::fs::read(service.join("Database/stations.json")).unwrap(), b"[2]");
        assert!(folders_before(&service).is_empty());
    }

    fn folders_before(service: &Path) -> Vec<PathBuf> {
        let all = std::fs::read_dir(service).unwrap().map(|e| e.unwrap().path());
        all.filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(BEFORE)).collect()
    }
}
