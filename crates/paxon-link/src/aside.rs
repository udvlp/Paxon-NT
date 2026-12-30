//! The core of this computer out of the way of an update: the setup on Windows replaces
//! `paxon-core.exe` and can do so only once no core runs from it; after an update of the Linux
//! packages ([`crate::packages`]) the core is to run in the new version. A core that a window
//! has left running (the window works with a core on another computer, or the core is to go on
//! without one) ends for it ([`step_aside`]), its links kept, and leaves a note
//! (`<stem>-core.again`) beside the settings; the window started again takes the note
//! ([`come_back`]) and starts the core as it ran before.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use paxcore::{Command, CoreLink};

use crate::{link, lock};

/// The note for the settings file `settings`.
fn note(settings: &Path) -> PathBuf {
    paxon_base::paths::sibling(settings, "core.again")
}

/// Ends the core of `settings`, if it runs, for an update, and notes that it ran. Err: it does
/// not end.
pub fn step_aside(settings: &Path) -> Result<(), String> {
    if lock::running(settings).is_none() {
        return Ok(());
    }
    let note = note(settings);
    if let Err(e) = portable::fs::write(&note, "") {
        paxon_base::log::error(format_args!("{}: {e}", note.display()));
    }
    link::end_core(settings)
}

/// Takes the note of [`step_aside`]: whether the core of `settings` ran before the update.
pub fn take_note(settings: &Path) -> bool {
    portable::fs::remove_file(note(settings)).is_ok()
}

/// Starts the core of `settings` again (from `program`), which goes on without a window.
pub fn come_back(program: &Path, settings: &Path) -> Result<(), String> {
    let link =
        link::connect_local(program, settings, None, Arc::new(|| {})).map_err(|e| e.to_string())?;
    link.send(Command::KeepRunning {});
    Box::new(link).shutdown(true);
    Ok(())
}
