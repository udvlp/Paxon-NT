//! Paxon without UI: ports bound to the AX.25 engine, connections, channels.
//!
//! The core runs in its own thread ([`CoreHandle::spawn`]). The UI sends [`Command`]s and
//! receives [`Event`]s; a waker callback tells it when events wait (winit's EventLoopProxy).
//! The core itself has no thread and no clock (time and inputs are handed in, events come
//! out); [`testing`] drives it that way on a virtual clock.
//! A port is either a frame port ([`Port`]: AXUDP, KISS, 6PACK; layer 2 is the `ax25` engine
//! of the core) or a link port ([`LinkDevice`]: hostmode TNCs, FlexNet; layer 2 runs in the
//! device). [`Command::AddPort`] names the device as the settings describe it; a
//! [`DeviceFactory`] builds it in the core. Connections, channels, texts and hooks are the
//! same for both. [`LoopbackPort`] connects two cores in tests ([`TestDevices`]). File
//! transfers, remote commands, passwords and the station database plug in through
//! [`Extensions`].

mod api;
pub mod aprs;
mod beacon_text;
pub mod boxlist;
mod channel;
mod clock;
mod connection;
mod core;
mod device;
mod ext;
mod heard;
mod ids;
pub mod journal;
pub mod knows;
mod link;
pub mod monitor;
mod port;
mod recent;
pub mod say;
mod state;
pub mod testing;
pub mod text;
mod worker;

/// What a visitor has set in the convers of the node.
pub use ::node::{ConversProfile, mailbox};
pub use api::{
    BEACON_MAX_MINUTES, BEACON_MAX_TEXT, BEACON_MIN_MINUTES, Beacon, BeaconInfo, BeaconState,
    BinaryProtocol, BitErrors, Calibration, ChannelAccess, ChannelInfo, ChannelNo, Charset,
    Command, ConnStatus, ConnectError, ConnectedProgram, Console, CoreRun, DefaultFolders,
    DisconnectReason, Event, ExtensionInfo, ExtensionSettings, FolderEntry, Hardware, HeardFrame,
    HeardSignal, HeardStation, IncomingConnect, Interface, JournalLine, JournalRun, L2Stats,
    LentPort, LineMark, LinkFlags, LinkHandle, LinkOpener, LinkParams, LinkPhase, LinkStats,
    LinkStatus, LoanCommand, LoanEnd, LoanEvent, LoanRefusal, MAX_CHANNELS, MIN_CHANNELS,
    ModemLevel, ModemStage, ModemView, MyCall, NodeDestination, NodeLinkState, NodeMailbox,
    NodeNeighbour, NodeNet, NodeState, NodeVisitor, OutputKind, PortFinding, PortId, PortPoint,
    PortRadio, ProgramServerState, PushPlatform, PushTarget, RadioSetting, RadioState, RawFrame,
    Reach, RecordedFrame, RelayInfo, RemoteClient, RequestId, SavedLink, SendFile, SendProtocol,
    SendSource, Settings, SignalStats, SoundEvent, Station, StationType, Subscription, TestSignal,
    TextKind, TransferProgress, Verdict, Waterfall, monitor as monitor_flags,
};
pub use beacon_text::{beacon_files, literal as literal_beacon};
pub use connection::{own_sid, parse_password_prompt};
pub use core::{
    CoreHandle, CoreLink, Events, LinkState, NODE_RADIO_ID, NodeLine, OldStation, Waker,
    beacon_of_line, connects_to, node_lines, rename_port,
};
pub use device::{BuiltDevice, DeviceFactory, DeviceKind, NoDevices, TestDevices};
/// The link device interface of the devices crate, for [`BuiltDevice::Link`].
pub use devices::hostmode::{
    LinkCommand, LinkDevice, LinkEvent, LinkSink, RadioId, RadioPort, RestoredLink, Startup,
};
pub use ext::{
    ConnectionInfo, DieboxLogin, Extensions, Flow, LineWatcher, NoExtensions, PasswordError,
    PasswordKind, PasswordPrompt, PortsChanged, Protocol, ProtocolIo, RemoteCommands, SendWork,
};
pub use heard::{HeardList, LastHeard, MAX_HEARD};
pub use ids::NoChannel;
pub use port::{DeviceStatus, LoopbackPort, LoopbackSwitch, Port, PortError, PortInfo, PortSink};
pub use say::Say;
pub use state::{ChannelSnapshot, PortSnapshot, RadioPorts, Snapshot};
