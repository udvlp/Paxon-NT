//! The data of the user's core taken over by the system service when it is set up
//! (`--install-service --system --take-data FILE`, K-9): the core's settings and run state,
//! the keys of the clients, what visitors have set in the convers, the station database, the
//! journals of the channels and the files half received go into the service's data folder; the
//! window's own files (`client.toml`, `client.state.toml`) stay with the user. Folders for
//! received files and remote commands outside the service's folder become folders in it
//! (`received`, `Remote`), which its account may write and its group read.

use std::path::Path;

use paxon_base::paths::{RECEIVED, clients_path, convers_path};

/// The folders of the data folder that go along.
pub const FOLDERS: &[&str] = &["Database", "Text Buffers", "Incomplete Files", "Station Keys"];

/// The settings `from` to be taken over to `to`. Err: they cannot be, for the service has
/// settings already, or they cannot be read. Nothing is changed: asked before anything of the
/// service is set up.
pub fn check(from: &Path, to: &Path) -> Result<config::Config, String> {
    if to.exists() {
        return Err(format!("{} is there already: nothing taken over", to.display()));
    }
    config::Config::load(from).map_err(|e| format!("{}: {e}", from.display()))
}

/// Takes the data of the settings file `from` over to the settings file `to` (in the
/// service's data folder, made before); what was done, for the user. Settings there already
/// are not replaced.
pub fn take_data(from: &Path, to: &Path) -> Result<String, String> {
    let mut config = check(from, to)?;
    let source = from.parent().ok_or("the settings have no folder")?;
    let target = to.parent().ok_or("the service's settings have no folder")?;
    let mut said = format!("taken over from {}:", source.display());
    // folders outside the service's (or the account's own by default): in its folder instead,
    // as its account may not reach the user's
    for (what, name, folder) in [
        ("received files", RECEIVED, &mut config.files.receive),
        ("remote commands", "Remote", &mut config.files.remote),
    ] {
        if !Path::new(folder.trim()).starts_with(target) {
            let own = target.join(name);
            std::fs::create_dir_all(&own).map_err(|e| format!("{}: {e}", own.display()))?;
            *folder = own.to_string_lossy().into_owned();
            said += &format!("\nthe folder for {what}: {folder}");
        }
    }
    for (file, theirs) in
        [(clients_path(from), clients_path(to)), (convers_path(from), convers_path(to))]
    {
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
        let to = service.join("paxon.toml");
        let said = take_data(&from, &to).unwrap();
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
        assert_eq!(std::fs::read(service.join("Database/stations.json")).unwrap(), b"[]");
        assert!(service.join("Text Buffers/old/Journal01.pxj").is_file());
        // never over settings that are there
        assert!(take_data(&from, &to).is_err());
    }

    /// What cannot be taken over is known before anything is set up.
    #[test]
    fn a_take_over_is_checked_without_a_change() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("user.toml"), dir.path().join("service/paxon.toml"));
        std::fs::write(&from, "version = [").unwrap();
        assert!(check(&from, &to).is_err(), "settings that cannot be read");
        config::Config::default().save(&from).unwrap();
        check(&from, &to).unwrap();
        assert!(!to.parent().unwrap().exists());
        std::fs::create_dir(to.parent().unwrap()).unwrap();
        std::fs::write(&to, "").unwrap();
        assert!(check(&from, &to).unwrap_err().contains("there already"));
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
        assert!(take_data(&from, &to).is_err());
        assert!(!to.exists());
        std::fs::remove_file(service.join("Database")).unwrap();
        take_data(&from, &to).unwrap();
        assert!(to.is_file() && service.join("Database/stations.json").is_file());
    }
}
