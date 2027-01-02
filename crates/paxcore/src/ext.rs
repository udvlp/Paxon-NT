//! Hook points for what phase 3 and 4 add: file transfers (Didadit, AutoBin, 7Plus, GoText),
//! remote commands, password answers, the station database, connect texts with variables.
//! Without them the core runs as a plain terminal.

use std::collections::VecDeque;

use crate::api::{
    ChannelInfo, ChannelNo, ExtensionSettings, IncomingConnect, OutputKind, SendFile, Station,
    StationType, TransferProgress,
};
use crate::ids::PortId;

/// What a hook knows about a connection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConnectionInfo {
    pub channel: ChannelNo,
    pub port: PortId,
    pub my_call: String,
    pub call: String,
    pub digis: String,
    pub outgoing: bool,
    pub station_type: StationType,
    /// The binary protocol of the other station.
    pub bin_mode: Option<crate::api::BinaryProtocol>,
    /// The other station runs Paxon, as its SID says.
    pub paxon: bool,
    /// The link carries a stream of bytes: what is sent at once may arrive in pieces, or
    /// together with what follows (Pactor, extensions).
    pub stream: bool,
}

/// A password prompt of a node or box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PasswordPrompt {
    /// "DB0XYZ> 3 7 1 12 5": the positions of the characters to send (BayCom, TheNet).
    Baycom(Vec<usize>),
    /// "DB0XYZ> \[0123456789\]": the challenge for MD5.
    Md5(String),
    /// "Login \[718\]:": the positions of the characters to send (Winlink at an RMS gateway).
    Winlink([usize; 3]),
}

/// Why the stored password cannot answer a prompt; shown on the console.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasswordError {
    /// The BayCom prompt asks for more than five positions.
    TooManyPositions,
    /// A position of the BayCom or Winlink prompt lies beyond the password.
    TooShort,
}

/// In German; the console gets it worded by the program ([`Extensions::say`]).
impl std::fmt::Display for PasswordError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::Say::Password(*self).fmt(f)
    }
}

impl std::error::Error for PasswordError {}

/// Which stored password a prompt asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasswordKind {
    /// Within the first lines after the connect.
    User,
    /// Later (after "SYS" and the like).
    Sysop,
}

/// What a line means for the DieBox login ([`Extensions::diebox_login`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DieboxLogin {
    /// Lines to send, each without CR ("PRIV ...").
    pub responses: Vec<String>,
    /// Messages of the program for the channel.
    pub messages: Vec<String>,
    /// No more lines need to be looked at.
    pub done: bool,
}

/// What [`Extensions::send_file`] gives the worker to do.
pub type SendWork = Box<dyn FnOnce() -> Result<Vec<Box<dyn Protocol>>, String> + Send>;

/// What a sysop of the node has changed of the ports ([`Extensions::ports_changed`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PortsChanged {
    pub added: Vec<(PortId, config::DeviceKind)>,
    /// Those with other settings
    pub changed: Vec<(PortId, config::DeviceKind)>,
    pub removed: Vec<PortId>,
    /// The ports that are called otherwise now ([`crate::PortInfo::node_id`]): their old name and
    /// the new one
    pub renamed: Vec<(String, String)>,
}

/// Program-wide hooks; every method has a default that does nothing. Called in the core
/// thread: they must not block.
pub trait Extensions: Send + Sync {
    /// A text of the core in the core's language ([`crate::say`]); without the program German.
    fn say(&self, s: &crate::Say) -> String {
        s.to_string()
    }

    /// What VERSION at the prompt of the node says after "PaxNet": version, copyright, website,
    /// a line each. Empty: the version alone.
    fn node_version(&self) -> String {
        String::new()
    }

    /// A station has answered the node's question for the password of the sysop (for the log).
    fn sysop_login(&self, _port: &str, _call: &str, _right: bool) {}

    /// A station has answered the node's question for its own password, on a port where stations
    /// log in (for the log).
    fn user_login(&self, _port: &str, _call: &str, _right: bool) {}

    /// The sysop `call` has changed the settings of the node at its prompt (for the log).
    fn sysop_change(&self, _call: &str, _what: &str) {}

    /// The link of the node to its neighbour `call` on the port with the number `port` has come up
    /// or gone down (for the log).
    fn node_neighbour(&self, _port: u32, _call: &str, _net: crate::NodeNet, _up: bool) {}

    /// The sysop `call` of the node has given these devices other settings, which the core has
    /// taken: they are to be written.
    fn devices_changed(&self, _call: &str, _devices: Vec<(crate::PortId, config::DeviceKind)>) {}

    /// The sysop `call` of the node has added ports, taken some away or given them another
    /// partner: that is to be written, before what [`Extensions::devices_changed`] tells of the
    /// settings of the node then.
    fn ports_changed(&self, _call: &str, _ports: PortsChanged) {}

    /// The beacons kept last, for the start of the core.
    fn kept_beacons(&self) -> Vec<config::BeaconSettings> {
        Vec::new()
    }

    /// The beacons have changed: they are to be written. `call`: the sysop of the node who has
    /// changed them at its prompt, empty for a client.
    fn beacons_changed(&self, _call: &str, _beacons: Vec<config::BeaconSettings>) {}

    /// The first line of a file for the beacons, in the folder for them; None: there is none.
    /// The name has neither a path nor blanks.
    fn beacon_line(&self, _file: &str) -> Option<String> {
        None
    }

    /// The state of the node (PaxNet) at the end of the program, for the next start. It has what
    /// stations have written to each other.
    fn keep_node(&self, _state: &[u8]) {}

    /// What [`Self::keep_node`] has kept last; it is given once.
    fn kept_node(&self) -> Option<Vec<u8>> {
        None
    }

    /// What visitors have set in the convers of the node has changed: it is to be written.
    /// `end`: the program or the node ends, nothing comes after it.
    fn keep_convers(&self, _profiles: Vec<crate::ConversProfile>, _end: bool) {}

    /// What [`Self::keep_convers`] has kept last.
    fn kept_convers(&self) -> Vec<crate::ConversProfile> {
        Vec::new()
    }

    /// Where the messages of the node's mailbox are kept; None: in memory only. Asked for each
    /// node; it is used in a thread of its own.
    fn mail_store(&self) -> Option<Box<dyn node::mailbox::Store>> {
        None
    }

    /// The stations that take no SABME have changed: the list is to be written.
    fn keep_old_stations(&self, _stations: Vec<crate::OldStation>) {}

    /// What [`Self::keep_old_stations`] has kept last.
    fn kept_old_stations(&self) -> Vec<crate::OldStation> {
        Vec::new()
    }

    /// Incoming connects of `call` (station database); None: [`crate::Settings::incoming`].
    fn incoming(&self, _call: &str) -> Option<IncomingConnect> {
        None
    }

    /// Station type stored for `call` (station database).
    fn station_type(&self, _call: &str) -> Option<StationType> {
        None
    }

    /// The text block of `kind` for a connection with `call`: the station's text from the
    /// station database, else the general one, its variables filled in
    /// ([`crate::Command::SendTextKey`]); empty without the program.
    fn text_block(&self, _kind: crate::api::TextKind, _call: &str) -> String {
        String::new()
    }

    /// Whether the station database has an entry for `call` (the SID then lacks the "?").
    fn known_station(&self, _call: &str) -> bool {
        false
    }

    /// Capabilities in the own SID besides "?" ("D" with Didadit).
    fn sid_capabilities(&self) -> String {
        String::new()
    }

    /// Greeting after an incoming connect with its variables expanded;
    /// None: [`crate::Settings::greeting`] as it is.
    fn greeting(&self, _info: &ConnectionInfo) -> Option<String> {
        None
    }

    /// A complete received line that starts a transfer ("#BIN#", "#DIDADIT#", " go_7+. ",
    /// " go_text. ", " go_info. "). A protocol returned takes over the data stream; it gets
    /// this line first.
    fn start_protocol(&self, _line: &[u8], _info: &ConnectionInfo) -> Option<Box<dyn Protocol>> {
        None
    }

    /// The work that makes the protocols to send `file` on the connection
    /// ([`crate::Command::SendFile`]): one, or one per part of a file split into BinSplit
    /// parts. It runs on the core's worker, not in the core thread (splitting a large file
    /// takes a while). Err: why it cannot be sent, for the user.
    fn send_file(&self, _file: SendFile, _info: &ConnectionInfo) -> SendWork {
        Box::new(|| Ok(Vec::new()))
    }

    /// Writes what has changed (the station database) to its file, at once, so that a crash
    /// loses nothing: called in the first round of the core, in every round in which
    /// [`Extensions::station_changes`] had changes, and at the end (`end`). Err: why it could
    /// not be written ([`crate::Event::StationsNotSaved`]).
    fn save(&self, _end: bool) -> Result<(), String> {
        Ok(())
    }

    /// The state of a channel as the core tells it the UI ([`crate::Event::Channel`]): the
    /// list of established connections of `//cstatus`.
    fn channel_changed(&self, _info: &ChannelInfo) {}

    /// The list of the stations heard, for `//mheard`: told once, when the core starts.
    fn heard_list(&self, _list: crate::HeardList) {}

    /// The operator has sent something, connected or disconnected (`//activity`).
    fn operator_input(&self) {}

    /// New settings ([`crate::Command::ExtensionSettings`]).
    fn set_settings(&self, _settings: ExtensionSettings) {}

    /// All stations of the station database ([`crate::Event::Stations`]).
    fn stations(&self) -> Vec<Station> {
        Vec::new()
    }

    /// The stations changed since the last call, as they are now (None: deleted); the core
    /// asks in every round and tells them as [`crate::Event::Station`].
    fn station_changes(&self) -> Vec<(String, Option<Station>)> {
        Vec::new()
    }

    /// Puts a station in place of the one with its callsign ([`crate::Command::PutStation`]).
    fn put_station(&self, _station: Station) {}

    /// Deletes a station ([`crate::Command::DeleteStation`]).
    fn delete_station(&self, _call: &str) {}

    /// Puts `station` in place of the station `call` (None: deletes it) if that is still as
    /// at the revision `base` ([`Station::revision_of`]); else changes nothing and gives the
    /// station as it is now ([`crate::Command::ChangeStation`]).
    fn change_station(
        &self,
        call: &str,
        station: Option<Station>,
        base: u64,
    ) -> Result<(), Box<Option<Station>>> {
        let _ = base;
        match station {
            Some(s) => self.put_station(s),
            None => self.delete_station(call),
        }
        Ok(())
    }

    /// Remote commands ("//...") of a new connection.
    fn remote_commands(&self, _info: &ConnectionInfo) -> Option<Box<dyn RemoteCommands>> {
        None
    }

    /// The answer to a password prompt (station database, BayCom or MD5); without CR. None:
    /// no password; Err: a prompt the password does not fit (told on the console).
    fn password(
        &self,
        _prompt: &PasswordPrompt,
        _kind: PasswordKind,
        _info: &ConnectionInfo,
    ) -> Result<Option<String>, PasswordError> {
        Ok(None)
    }

    /// A line within the first lines of an own connection: the answers to a
    /// DieBox login ("Login: 24.12.26 18:30"). The default looks no further.
    fn diebox_login(&self, _line: &[u8], _info: &ConnectionInfo) -> DieboxLogin {
        DieboxLogin { done: true, ..DieboxLogin::default() }
    }

    /// What a link device says about its status, in words in the language of the program
    /// (the text after the state in the device list). The default is the English text.
    fn device_detail(&self, detail: &devices::Detail) -> String {
        detail.to_string()
    }

    /// What watches the received lines of a new connection (PGPCheck).
    fn line_watcher(&self, _info: &ConnectionInfo) -> Option<Box<dyn LineWatcher>> {
        None
    }
}

/// Sees every complete received line of a connection in text mode; work it hands to another
/// thread reports in [`LineWatcher::poll`].
pub trait LineWatcher: Send {
    /// A complete line, with its CR.
    fn line(&mut self, line: &[u8], io: &mut ProtocolIo);

    /// Work handed elsewhere is not done yet: [`LineWatcher::poll`] is called in every round
    /// of the core ([`ProtocolIo::wake_in`] asks for the next one).
    fn busy(&self) -> bool {
        false
    }

    fn poll(&mut self, _io: &mut ProtocolIo) {}
}

/// Extensions that do nothing.
pub struct NoExtensions;

impl Extensions for NoExtensions {}

/// Remote commands of one connection.
pub trait RemoteCommands: Send {
    /// A received line that may answer a login challenge ("//sys"); true if it did.
    fn check_login(&mut self, _line: &[u8], _io: &mut ProtocolIo) -> bool {
        false
    }

    /// A received "//" line.
    fn command(&mut self, line: &[u8], io: &mut ProtocolIo);

    /// Whether the station may switch the compression on (`//COMP`, which the connection does
    /// itself).
    fn compression(&mut self, _io: &mut ProtocolIo) -> bool {
        false
    }
}

/// Whether a protocol goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Continue,
    /// The protocol has ended; the connection goes back to text.
    Done,
}

/// A protocol that has taken over the data stream of a connection:
/// sending or receiving a file.
pub trait Protocol: Send {
    fn name(&self) -> &str;

    /// Received data.
    fn receive(&mut self, data: &[u8], io: &mut ProtocolIo) -> Flow;

    /// Called in every round of the core: send more when [`ProtocolIo::queued`] is low, check
    /// timeouts ([`ProtocolIo::wake_in`] asks for the next call).
    fn poll(&mut self, _io: &mut ProtocolIo) -> Flow {
        Flow::Continue
    }

    /// Text the user typed meanwhile; false keeps it until the protocol has ended.
    fn user_text(&mut self, _data: &[u8], _io: &mut ProtocolIo) -> bool {
        false
    }

    /// The user cancels.
    fn cancel(&mut self, _io: &mut ProtocolIo) -> Flow {
        Flow::Done
    }

    /// The connection has ended (also for a protocol still waiting for its turn). What the
    /// running protocol still shows in `io` (the end of a file stored meanwhile) appears before
    /// the disconnect line; nothing is sent any more. A waiting protocol's output is dropped.
    fn disconnected(&mut self, _io: &mut ProtocolIo) {}

    /// The file this protocol sends, as the send queue lists it; None for a
    /// protocol that receives.
    fn send_name(&self) -> Option<String> {
        None
    }
}

pub(crate) enum IoAction {
    Output(OutputKind, String),
    /// Sent text shown only with local echo.
    Echo(String),
    Progress(Option<TransferProgress>),
    CanCancel(bool),
    Disconnect,
    StartProtocol(Box<dyn Protocol>),
    PassBack(Vec<u8>),
    SetBinMode(crate::api::BinaryProtocol),
    Sound(crate::api::SoundEvent),
    /// [`crate::Event::CorrectionFile`]: name, lines, file.
    Correction(String, u32, String),
}

/// What a protocol or remote command may do with its connection.
pub struct ProtocolIo<'a> {
    pub(crate) info: &'a ConnectionInfo,
    /// Where [`ProtocolIo::send`] puts the data: the device queue for a protocol; what a
    /// remote command sends goes from here into the send queue (behind text already typed, as
    /// Paxon's `aViaModule`).
    pub(crate) queue: &'a mut VecDeque<Vec<u8>>,
    /// Pieces counted by [`ProtocolIo::queued`] besides `queue`: for a protocol those the link
    /// has not sent or acknowledged yet, for a remote command those in the send and the device
    /// queue.
    pub(crate) behind: usize,
    pub(crate) actions: Vec<IoAction>,
    pub(crate) wake: Option<std::time::Duration>,
    /// FRACK of the link in seconds; 0 if not known.
    pub(crate) frack: u32,
    /// Files in the send queue of the connection, the one being sent included.
    pub(crate) queued_files: usize,
    /// The frames the link takes before the first of them is acknowledged.
    pub(crate) window: usize,
}

impl<'a> ProtocolIo<'a> {
    /// A view without a connection (tests of protocols outside the core); what the protocol
    /// asks for besides sending is dropped.
    #[doc(hidden)]
    pub fn detached(info: &'a ConnectionInfo, queue: &'a mut VecDeque<Vec<u8>>) -> Self {
        Self::new(info, queue, 0, 0, 0)
    }

    /// The same on a link that takes `window` pieces.
    #[doc(hidden)]
    pub fn with_window(self, window: usize) -> Self {
        ProtocolIo { window, ..self }
    }

    /// A view that has asked for nothing yet.
    pub(crate) fn new(
        info: &'a ConnectionInfo,
        queue: &'a mut VecDeque<Vec<u8>>,
        behind: usize,
        frack: u32,
        queued_files: usize,
    ) -> Self {
        ProtocolIo {
            info,
            queue,
            behind,
            actions: Vec::new(),
            wake: None,
            frack,
            queued_files,
            window: crate::link::TX_LIMIT,
        }
    }

    pub fn info(&self) -> &ConnectionInfo {
        self.info
    }

    /// The text shown so far ([`ProtocolIo::display`], [`ProtocolIo::prompt`], echo and what
    /// was handed back), for tests of protocols outside the core.
    #[doc(hidden)]
    pub fn shown(&self) -> String {
        let mut s = String::new();
        for a in &self.actions {
            match a {
                IoAction::Output(_, t) | IoAction::Echo(t) => s.push_str(t),
                IoAction::PassBack(d) => s.push_str(&crate::text::decode_for_console(d)),
                _ => {}
            }
        }
        s
    }

    /// FRACK of the link in seconds as the device reports it (Status.Frack); 0 if not known.
    pub fn frack(&self) -> u32 {
        self.frack
    }

    /// Files in the send queue of the connection, the one being sent included (the limit of
    /// `//read`).
    pub fn queued_files(&self) -> usize {
        self.queued_files
    }

    /// Echo of sent text: only with local echo ("\n" line ends). What
    /// is shown with [`ProtocolIo::display`] as [`OutputKind::Sent`] shows always.
    pub fn echo(&mut self, text: &str) {
        self.actions.push(IoAction::Echo(text.to_string()));
    }

    /// Queues bytes for the link (in pieces of 256). A protocol's go into the device queue; a
    /// remote command's into the send queue, behind text already typed.
    pub fn send(&mut self, data: &[u8]) {
        for c in data.chunks(ax25::MAX_INFO) {
            self.queue.push_back(c.to_vec());
        }
    }

    /// Pieces waiting. For a protocol: in the device queue or not yet acknowledged by the
    /// link. For a remote command: in the send and the device queue (the limit of 100 blocks,
    /// MaxQueuedForRemote).
    pub fn queued(&self) -> usize {
        self.queue.len() + self.behind
    }

    /// So many pieces the link takes ([`ProtocolIo::queued`]) before the first of them is
    /// acknowledged: a transfer that hands over less leaves it waiting.
    pub fn window(&self) -> usize {
        self.window
    }

    /// Text in the console of the channel ("\n" line ends).
    pub fn display(&mut self, text: &str, kind: OutputKind) {
        self.actions.push(IoAction::Output(kind, text.to_string()));
    }

    /// A message of the program, formatted as [`crate::text::format_prompt`].
    pub fn prompt(&mut self, text: &str) {
        self.actions.push(IoAction::Output(OutputKind::Info, crate::text::format_prompt(text)));
    }

    pub fn progress(&mut self, p: Option<TransferProgress>) {
        self.actions.push(IoAction::Progress(p));
    }

    pub fn set_can_cancel(&mut self, can: bool) {
        self.actions.push(IoAction::CanCancel(can));
    }

    /// Ends the connection (as the first disconnect of the user).
    pub fn disconnect(&mut self) {
        self.actions.push(IoAction::Disconnect);
    }

    /// Puts `protocol` into the send queue of the connection, as
    /// `IoAction::StartProtocol` does (a remote command that sends a file). It gets the
    /// data stream once the received text has been handled and no protocol runs.
    pub fn start_protocol(&mut self, protocol: Box<dyn Protocol>) {
        self.actions.push(IoAction::StartProtocol(protocol));
    }

    /// Received data that does not belong to the protocol (what came after the end of a
    /// transfer): it goes through the text handling of the connection as if just received
    /// (lines, remote commands, the start of the next transfer).
    pub fn pass_back(&mut self, data: &[u8]) {
        self.actions.push(IoAction::PassBack(data.to_vec()));
    }

    /// The binary protocol of the other station (`//binmode`); it stays with the connection.
    pub fn set_bin_mode(&mut self, m: crate::api::BinaryProtocol) {
        self.actions.push(IoAction::SetBinMode(m));
    }

    /// The sound of `event` with the station of the connection: told the program as
    /// [`crate::Event::Sound`], which plays it.
    pub fn sound(&mut self, event: crate::api::SoundEvent) {
        self.actions.push(IoAction::Sound(event));
    }

    /// Tells the windows of the correction file `file` with `lines` lines of the file `name`
    /// ([`crate::Event::CorrectionFile`]).
    pub fn correction(&mut self, name: String, lines: u32, file: String) {
        self.actions.push(IoAction::Correction(name, lines, file));
    }

    /// The correction files told so far, for tests of protocols outside the core.
    #[doc(hidden)]
    pub fn corrections(&self) -> Vec<(String, u32, String)> {
        let mut v = Vec::new();
        for a in &self.actions {
            if let IoAction::Correction(name, lines, file) = a {
                v.push((name.clone(), *lines, file.clone()));
            }
        }
        v
    }

    /// The sounds asked for so far, for tests of protocols outside the core.
    #[doc(hidden)]
    pub fn sounds(&self) -> Vec<crate::api::SoundEvent> {
        let mut v = Vec::new();
        for a in &self.actions {
            if let IoAction::Sound(e) = a {
                v.push(*e);
            }
        }
        v
    }

    /// What was handed back to the text stream so far, for tests of protocols outside the core.
    #[doc(hidden)]
    pub fn passed_back(&self) -> Vec<u8> {
        let mut v = Vec::new();
        for a in &self.actions {
            if let IoAction::PassBack(d) = a {
                v.extend_from_slice(d);
            }
        }
        v
    }

    /// Asks to be polled again after `d` at the latest.
    pub fn wake_in(&mut self, d: std::time::Duration) {
        self.wake = Some(self.wake.map_or(d, |w| w.min(d)));
    }
}
