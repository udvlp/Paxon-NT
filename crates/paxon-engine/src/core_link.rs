//! The core the window runs on. The window talks to it only through a
//! [`paxcore::CoreLink`]: commands in, events out. Here the core in a thread of this
//! process with the program's extensions and devices; tests put a fake in its place.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use paxcore::journal::JournalFolder;
use paxcore::{CoreHandle, CoreLink, Settings, Waker};
use stationdb::StationDatabase;

use crate::ext::AppExtensions;
use crate::ports::{Borrow, Devices};
use crate::state::{Changes, ExtSettings, Shared};

/// What a core starts with besides the waker of the window thread.
pub struct CoreParts {
    /// The settings of the core.
    pub settings: Settings,
    /// The station database, opened (and checked) before the core starts.
    pub db: StationDatabase,
    /// The settings of the extensions with the folders of the program.
    pub ext: ExtSettings,
    /// Where the core keeps the journals of the consoles; None: in memory only.
    pub journals: Option<JournalFolder>,
    /// The beacons of the settings.
    pub beacons: Vec<config::BeaconSettings>,
    /// The file with the state of the node (PaxNet) between two runs; None: it is not kept.
    pub node_state: Option<PathBuf>,
    /// The settings file; None: the devices keep nothing between two runs.
    pub settings_file: Option<PathBuf>,
    /// Makes the ports of other Paxons.
    pub borrow: Option<Borrow>,
}

/// Starts the core in a thread of this process: the program's extensions on the station
/// database, the devices of this computer. `attended`: whether a window is connected
/// (`server::Server::attended`); `changes`: takes what changes of the settings.
pub fn in_process(
    parts: CoreParts,
    attended: Arc<AtomicBool>,
    changes: Changes,
    wake: Waker,
) -> Box<dyn CoreLink> {
    let shared = Shared::new(parts.db, parts.ext).with_attended(attended).with_changes(changes);
    let convers = parts.settings_file.as_deref().map(paxon_base::paths::convers_path);
    let old_stations = parts.settings_file.as_deref().map(paxon_base::paths::old_stations_path);
    let shared = shared.with_node_state(parts.node_state).with_convers(convers);
    let mailbox = parts.settings_file.as_deref().map(paxon_base::paths::mailbox_path);
    let shared = shared.with_old_stations(old_stations).with_mailbox(mailbox);
    let shared = Arc::new(shared.with_beacons(parts.beacons));
    let ext = Arc::new(AppExtensions::new(shared));
    let devices = Arc::new(Devices::new(parts.settings_file, parts.borrow));
    Box::new(CoreHandle::spawn(parts.settings, ext, devices, Some(wake), parts.journals))
}
