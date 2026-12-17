//! Paxon without UI: ports bound to the AX.25 engine, connections, channels.
//!
//! The core runs in its own thread ([`CoreHandle::spawn`]). The UI sends [`Command`]s and
//! receives [`Event`]s; a waker callback tells it when events wait (winit's EventLoopProxy).
//! The core itself has no thread and no clock (time and inputs are handed in, events come
//! out); [`testing`] drives it that way on a virtual clock.
//! A port is either a frame port ([`Port`]: AXUDP, KISS, 6PACK; layer 2 is the `ax25` engine
//! of the core) or a link port ([`LinkDevice`]: hostmode TNCs, FlexNet; layer 2 runs in the
//! device, see [`Command::AddLinkPort`]). Connections, channels, texts and hooks are the same
//! for both. [`LoopbackPort`] connects two cores in tests. File transfers, remote commands,
//! passwords and the station database plug in through [`Extensions`].

mod api;
pub mod aprs;
pub mod boxlist;
mod channel;
mod clock;
mod connection;
mod core;
mod ext;
mod link;
pub mod monitor;
mod port;
pub mod testing;
pub mod text;
mod worker;

pub use api::{
    BinMode, ChannelInfo, Charset, Command, ConnStatus, ConnectError, DisconnectReason, Event,
    IncomingConnect, L2Stats, LinkFlags, LinkOpener, LinkParams, LinkPhase, LinkStats, LinkStatus,
    MAX_CHANNELS, MIN_CHANNELS, MyCall, OutputKind, SavedLink, Settings, StationType,
    TransferProgress, monitor as monitor_flags,
};
pub use connection::{GUTTER_CONNECTED, GUTTER_DISCONNECTED, own_sid, parse_password_prompt};
pub use core::{CoreHandle, Events, Waker};
/// The link device interface of the devices crate, for [`Command::AddLinkPort`].
pub use devices::hostmode::{
    LinkCommand, LinkDevice, LinkEvent, LinkSink, RadioPort, RestoredLink, Startup,
};
pub use ext::{
    ConnectionInfo, DieboxLogin, Extensions, Flow, LineWatcher, NoExtensions, PasswordError,
    PasswordKind, PasswordPrompt, Protocol, ProtocolIo, RemoteCommands,
};
pub use port::{
    DeviceStatus, LoopbackPort, LoopbackSwitch, Port, PortError, PortInfo, PortSink, StatusText,
};
