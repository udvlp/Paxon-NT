// The protocol between the Paxon NT core and its clients: the constants and the types of the
// messages, generated from the Rust source by crates/proto-ts. Do not edit; rewritten by:
// PAXON_BLESS=1 cargo test -p proto-ts --test generated
//
// Each message is a CBOR map. An enum of the Rust side is a union tagged by the field `t` (or
// `type`), or a string where it has no data. A field with `?` may be missing (not written when
// empty, read with its default when missing); `| null` is a Rust Option, written as null.
// Integers stay below 2^53. A newer peer may send a `t` (or a name of an enum that has an
// Unknown variant) that is not listed here: it counts as Unknown and is passed over, as the
// Rust side does.

/**
 * The protocol version: raised by a change an older peer cannot read (a field removed,
 * renamed or changed, a message removed, a required field added, framing, Noise or encoding
 * changed). Client and core connect only with the same version; the app also one ahead, and
 * one behind where the core keeps that version's messages (K-2, `paxon_core::dialect::prev`).
 */
export const VERSION = 2;
/** The first 4 bytes of the prelude: `PXNT`. */
export const MAGIC = new Uint8Array([0x50, 0x58, 0x4e, 0x54]);
/** The prelude: `PXNT`, the protocol version (u16 BE), the role (u16 BE). */
export const PRELUDE_LEN = 8;
/** The roles of the prelude. */
export const ROLE_CORE = 0;
export const ROLE_DESKTOP = 1;
/** The mobile app: one protocol version apart is allowed. */
export const ROLE_APP = 2;
export const NOISE_PATTERN = 'Noise_NNpsk0_25519_ChaChaPoly_BLAKE2s';
/** The longest Noise message, and the tag each one carries. */
export const NOISE_MAX = 65535;
/** The longest plain piece of a message. */
export const PIECE = 65519;
/** The length of a short key (5.09 bits each: 127 bits), and of its groups in its text. */
export const SHORT_LEN = 25;
/** The longest key name. */
export const MAX_KEY_NAME = 64;
/**
 * The longest message of the protocol taken (a page of a journal, the station database); a
 * longer one ends the connection.
 */
export const MAX_MESSAGE = 16777216;
/** The first byte of a piece's plain text: more pieces follow, or this is the last one. */
export const MORE = 0;
export const LAST = 1;
/** As `LAST`, and the message is deflated (raw deflate, RFC 1951). */
export const LAST_DEFLATED = 2;
/** The bytes of a message in one piece. */
export const PIECE_DATA = 65518;
/**
 * The port a core listens at and a client connects to when the address names none
 * (`'P' * 'X'` in ASCII).
 */
export const DEFAULT_PORT = 7040;
/** The path a client asks for at a core (the core takes any). */
export const WS_PATH = '/';
/** The longest HTTP head of the opening handshake (a browser's comes with some headers). */
export const MAX_HEAD = 4096;
/** Least and most connection channels. */
export const MIN_CHANNELS = 1;
export const MAX_CHANNELS = 40;
/** The flags of `Settings.monitor`. */
export const MONITOR_STATUS = 2;
export const MONITOR_INFORMATION = 4;
export const MONITOR_INFORMATION_CONTENT = 8;
export const MONITOR_UNPROTO = 16;
export const MONITOR_LOCAL = 64;
export const MONITOR_INFORMATION_BINARY = 128;
export const MONITOR_PORT = 256;
/** The monitor runs when one of these is set. */
export const MONITOR_ENABLED = 22;
/** The default of a new installation. */
export const MONITOR_DEFAULT = 350;

/** Each side's first message: who it is and what it knows. */
export interface Hello {
	/** The program version ("4.0.4034"). */
	program: string;
	/** The client's name (the computer, the app) or the core's. */
	name: string;
	/**
	 * The messages this side knows beyond those of its protocol version (their `t`): what
	 * the other side may send it.
	 */
	knows?: string[];
	/**
	 * The newest protocol version this side speaks (0: not told, before 4.0.4041), set by
	 * `stream`: an app in the version before the core's sees here that a newer one
	 * is due (K-2).
	 */
	protocol?: number;
	/**
	 * This side reads deflated messages (`stream::LAST_DEFLATED`; from 4.0.4070, beyond
	 * protocol version 2), set by `stream`.
	 */
	deflate?: boolean;
}

/** From a client to the core. */
export type ToCore<C> =
	| { t: 'Command'; command: C }
	/** Sent when nothing else was for a while; the core ends a connection silent for long. */
	| { t: 'Heartbeat' }
	| { t: 'Unknown' };

/** From the core to a client. */
export type ToClient<E> =
	/** An event, numbered for the client to name the last one it has when it connects again. */
	{ t: 'Event'; seq: number; event: E } | { t: 'Heartbeat' } | { t: 'Unknown' };

/**
 * Requests to the core. On the wire (CBOR) a map with the variant's name under `t`; a variant
 * the core does not know comes as `Command::Unknown` and is ignored.
 */
export type Command =
	/**
	 * Asks which devices the computer of the core has: `Event::Hardware` answers. They are
	 * looked for beside the core thread.
	 */
	| { t: 'ListHardware'; request: RequestId }
	/**
	 * Asks for the serial ports of the core's computer only (`Event::SerialPorts`): quick
	 * enough to be asked again and again while a dialog lists them (USB adapters come and
	 * go), which looking for the sound cards is not.
	 */
	| { t: 'SerialPorts'; request: RequestId }
	/** Replaces the settings; a changed channel count works as `Command::SetChannels`. */
	| { t: 'Settings'; settings: Settings }
	/** Replaces the settings of the extensions. */
	| { t: 'ExtensionSettings'; settings: ExtensionSettings }
	/**
	 * Adds a port with the device `device` describes and opens it; `saved`: links of this
	 * port kept at the last end of the program. The core's
	 * `DeviceFactory` builds the
	 * device: a frame port (layer 2 in the core) or a link port (hostmode TNC, FlexNet: layer
	 * 2 runs in the device; its radio ports come as `Event::RadioPorts` once it has
	 * started). The port opens in the background (`Event::PortStatus` tells how it went);
	 * commands that need a frame port (a connect) wait until then, and the commands after
	 * them too.
	 */
	| { t: 'AddPort'; port: PortId; device: DeviceKind; saved: SavedLink[] }
	/**
	 * Ends the links of the port and closes it. The port is gone at once; its device is
	 * closed in the background, before the next port is opened.
	 */
	| { t: 'RemovePort'; port: PortId }
	/**
	 * The links of the port use these parameters; those that are up take them over as well
	 * (`ax25::Engine::set_params`), in a core before 4.0.4074 only T2, T3 and the like.
	 */
	| { t: 'SetParams'; port: PortId; params: Params }
	/** Sets the number of connection channels; channels in use at the end stay. */
	| { t: 'SetChannels'; channels: number }
	/**
	 * Sets up a link from `my_call` to `path` ("CALL DIGI DIGI", "VIA" allowed). Without SSID
	 * in `my_call`, the first free SSID of the own call is used. `channel`: the channel to use
	 * if it is free, else the next free one. Answered with `Event::ConnectResult`.
	 * On a link port the connect goes through the radio port `radio` (`RadioPort::handle`
	 * of `Event::RadioPorts`; none: the first one) and the answer comes once the device has
	 * answered. On a frame port `radio` is ignored.
	 */
	| {
			t: 'Connect';
			request: RequestId;
			channel: ChannelNo | null;
			port: PortId;
			radio: RadioId | null;
			my_call: string;
			path: string;
	  }
	/**
	 * First call: disconnect after all data has gone; second: at once; third: without
	 * waiting for the other station.
	 */
	| { t: 'Disconnect'; channel: ChannelNo }
	/**
	 * Text typed into the channel: line ends become CR, code page as set for the channel,
	 * control characters ("^G"), wrapped at 78 columns for terminals and boxes, echoed.
	 * In the monitor: UI frames to the destination of the settings.
	 */
	| { t: 'SendText'; channel: Console; text: string }
	/** A text block (Ctrl+0..9) on the connection of the channel: as `Command::SendText`. */
	| { t: 'SendTextBlock'; channel: ChannelNo; text: string }
	/**
	 * A command line of the program (the box commands): line ends become
	 * CR, code page as set for the channel, echoed; no control characters, not wrapped.
	 */
	| { t: 'SendCommand'; channel: ChannelNo; text: string }
	/** Bytes as they are: no conversion, no echo. */
	| { t: 'SendBytes'; channel: ChannelNo; data: Uint8Array }
	| { t: 'SetLocalEcho'; channel: ChannelNo; on: boolean }
	/** The character set of the connection on `channel`. */
	| { t: 'SetCharset'; channel: ChannelNo; charset: Charset }
	/** Asks for the figures of the link on `channel` (`Event::LinkStats`). */
	| { t: 'LinkStats'; request: RequestId; channel: ChannelNo }
	/** Asks how the modem of `port` receives (`Event::SignalStats`). */
	| { t: 'SignalStats'; request: RequestId; port: PortId }
	/**
	 * Sets `radio` on the transceiver of `port` (`config::DeviceKind::radio`) while the port
	 * goes on running; the core has the settings of the device written itself. With `disconnect`
	 * the links of the port end first, if the transceiver goes to another frequency or mode
	 * (from 4.0.4063, as the next one beyond protocol version 2).
	 */
	| { t: 'SetRadio'; port: PortId; radio: RadioSetting; disconnect: boolean }
	/** Asks how the transceiver of `port` stands (`Event::RadioState`). */
	| { t: 'RadioState'; request: RequestId; port: PortId }
	/**
	 * The channel access of the TNC of `port` from now on
	 * (`config::DeviceKind::channel_access`); the port goes on running and its links stay (from
	 * 4.0.4074, beyond protocol version 2).
	 */
	| { t: 'SetChannelAccess'; port: PortId; access: ChannelAccess }
	/**
	 * Sends one TEST frame from `my_call` to `path` ("CALL DIGI DIGI") on the frame port `port`,
	 * which the station sends back (from 4.0.4065, beyond protocol version 2); on that of an
	 * extension its ping. Answered with `Event::PingResult`.
	 */
	| { t: 'Ping'; request: RequestId; port: PortId; my_call: string; path: string }
	/**
	 * Asks what can be told of `port` without sending: whether its device works, what it hears
	 * and whether its settings fit together (`Event::PortCheck`; from 4.0.4066, beyond
	 * protocol version 2).
	 */
	| { t: 'CheckPort'; request: RequestId; port: PortId }
	/**
	 * Asks how the modem of `port` stands (an extension), for a window that shows it
	 * (`Event::ModemView`; from 4.0.4066, beyond protocol version 2).
	 */
	| { t: 'ModemView'; request: RequestId; port: PortId }
	/**
	 * Asks for the spectrum of what the soundmodem of `port` records, line by line, for a
	 * window that shows it (`Event::Waterfall`): the lines from number `from` on (0: all
	 * that the core keeps, those of the last half minute; from 4.0.4070, beyond protocol
	 * version 2).
	 */
	| { t: 'Waterfall'; request: RequestId; port: PortId; from: number }
	/**
	 * Asks for the stations heard (`Event::Heard`); `revision`: that of the list the client
	 * has, 0 without one.
	 */
	| { t: 'Heard'; request: RequestId; revision: number }
	/**
	 * Asks for the frames of all radio channels, received and sent, for a recording or to
	 * read along a connection (`Event::Frames`): those after number `after`; None: none yet,
	 * only the number of the last one. The core keeps the last 2000.
	 */
	| { t: 'Frames'; request: RequestId; after: number | null }
	/**
	 * For clients that know only one beacon, the one of `Event::Beacon`: sends a beacon once,
	 * or again and again in place of that one. None: that one is switched off. Its text has no
	 * variables (from 4.0.4049, beyond protocol version 2).
	 */
	| { t: 'Beacon'; beacon: Beacon | null }
	/**
	 * Changes the beacon with this `BeaconInfo::id`, or adds one (0). The core keeps them in
	 * its settings and tells all with `Event::Beacons`. One that is switched on goes out at
	 * once (as the two that follow beyond protocol version 2).
	 */
	| { t: 'PutBeacon'; id: number; beacon: BeaconSettings }
	/** Sends a beacon once, now. */
	| { t: 'SendBeacon'; beacon: BeaconSettings }
	| { t: 'DeleteBeacon'; id: number }
	/**
	 * Asks how the servers for other programs stand (`Event::ProgramServers`; from 4.0.4057,
	 * beyond protocol version 2).
	 */
	| { t: 'ProgramServers'; request: RequestId }
	/**
	 * Asks what the node (PaxNet) knows and who uses it (`Event::NodeState`; from 4.0.4049,
	 * as the two that follow beyond protocol version 2).
	 */
	| { t: 'NodeState'; request: RequestId }
	/** Ends a connect to the node or through it (`NodeVisitor::link`). */
	| { t: 'NodeDisconnect'; link: number }
	/**
	 * Sets the link of the node to a neighbour up anew (`NodeNeighbour::port`,
	 * `NodeNeighbour::call`).
	 */
	| { t: 'NodeReconnect'; port: number; call: string }
	/**
	 * The ports of the devices in the order of the device list (None: a device without a
	 * port): the monitor shows a port by its place there (renumbered when devices
	 * are added, removed or moved); a port not listed by its own number.
	 */
	| { t: 'DeviceNumbers'; numbers: (PortId | null)[] }
	/**
	 * Keeps a channel for a connect being entered in the connect dialog: incoming
	 * connects and connects without a channel take another one; `Connect` to it still works.
	 */
	| { t: 'Reserve'; channel: ChannelNo; reserved: boolean }
	/**
	 * Puts a file into the send queue of the connection: the core has the protocols made
	 * that send it (`Extensions::send_file`; one per part of
	 * a split file), each gets the data stream once those before it have ended. A file that
	 * cannot be sent is told with `Event::Message`.
	 */
	| { t: 'SendFile'; channel: ChannelNo; file: SendFile }
	/**
	 * Puts a station into the station database, in place of the one with its callsign
	 * (`Event::Station` follows if it has changed).
	 */
	| { t: 'PutStation'; station: Station }
	/**
	 * Puts `station` in place of the station `call` (None: deletes it) if that is still as
	 * the window had it: at the revision `base` (`Station::revision_of`, 0: none); then
	 * `Event::StationChanged` answers (and `Event::Station` goes to all). Else nothing
	 * changes and `Event::StationRefused` answers.
	 */
	| {
			t: 'ChangeStation';
			request: RequestId;
			call: string;
			station: Station | null;
			base: number;
	  }
	/** Deletes a station of the station database (`Event::Station` follows). */
	| { t: 'DeleteStation'; call: string }
	/** The user stops a transfer. */
	| { t: 'CancelTransfer'; channel: ChannelNo }
	/** The user removes the files waiting in the send queue; the one being sent stays. */
	| { t: 'RemoveWaitingFiles'; channel: ChannelNo }
	/** New init commands for the TNC of a link port, sent at once (hostmode). */
	| { t: 'SetInitCommands'; port: PortId; lines: string[] }
	/** New deinit commands for the TNC of a link port, sent when it ends (hostmode). */
	| { t: 'SetDeinitCommands'; port: PortId; lines: string[] }
	/**
	 * A new keepalive time in s (0: none) for the running transport of a frame port (AXUDP,
	 * AXIP).
	 */
	| { t: 'SetKeepalive'; port: PortId; seconds: number }
	/**
	 * Calibrates the TNC of a frame port for `minutes` (6PACK); 0 starts no more
	 * calibrations.
	 */
	| { t: 'Calibrate'; port: PortId; minutes: number }
	/** The soundmodem of the port sends a test signal for `seconds`, 60 at most; 0 ends it. */
	| { t: 'TestSignal'; port: PortId; signal: TestSignal; seconds: number }
	/** Pactor: break in ("%I") on the link of the channel (PTC on a hostmode port). */
	| { t: 'PactorBreakIn'; channel: ChannelNo }
	/** Pactor: change over ("%O") on the link of the channel. */
	| { t: 'PactorChangeOver'; channel: ChannelNo }
	/**
	 * Ends the core. With `keep_links` the links in information transfer stay up and come
	 * back as `Event::LinksSaved`; the others are disconnected. A link device is closed
	 * with `keep_links` (`LinkDevice::close`): all its links stay in the TNC or kernel,
	 * those not saved come back as incoming links at the next start.
	 */
	| { t: 'Shutdown'; keep_links: boolean }
	/**
	 * The last `count` lines of the journal of a channel's console before line `before`
	 * (None: the newest), answered by `Event::JournalPage`.
	 */
	| {
			t: 'JournalPage';
			request: RequestId;
			channel: Console;
			before: number | null;
			count: number;
	  }
	/** Empties the journal of a channel's console (Edit › Clear). */
	| { t: 'ClearJournal'; channel: Console }
	/** The state of the core, answered by `Event::Snapshot`. */
	| { t: 'Snapshot'; request: RequestId }
	/**
	 * Which consoles the client wants the output of (`Event::Output`, `Event::LineMark`,
	 * `Event::BoxListLine`): the channels `channels` (None: all) and, with `monitor`, the
	 * monitor. Until then: all of them.
	 */
	| { t: 'Subscribe'; channels: ChannelNo[] | null; monitor: boolean }
	/**
	 * Asks for the settings of a core in a process of its own (the text of its settings file,
	 * without the window's part: `config::Config::settings_toml`): `Event::CoreSettings`
	 * answers. A core in the window's process ignores it.
	 */
	| { t: 'CoreSettings'; request: RequestId }
	/** The clients with a key of their own (`Event::Clients` answers). */
	| { t: 'ListClients'; request: RequestId }
	/**
	 * A new client `name` with a new key: `Event::Clients` answers with the key, shown
	 * once to be given to the other computer.
	 */
	| { t: 'AddClient'; request: RequestId; name: string }
	/**
	 * Takes the key of the client `name` back: it cannot connect any more (a lost laptop).
	 * `Event::Clients` answers.
	 */
	| { t: 'RemoveClient'; request: RequestId; name: string }
	/**
	 * After a connection that broke: the events since `after` (the `seq` of the last event
	 * had) of the core's run `run` (`Event::Session`), as far as the core still has them
	 * (`Event::Resumed` follows them). Comes after the `Command::Subscribe` of the new
	 * connection.
	 */
	| { t: 'Resume'; run: number; after: number }
	/**
	 * The core's settings as a window has changed them (a text as `Event::CoreSettings`
	 * has it): a core in a process of its own writes them to its settings file. They take
	 * effect through the commands that go with the change (`Command::Settings`, the ports).
	 * `base`: the revision of the settings the change was made from (`config::revision`);
	 * if the core's have changed since, the change is refused
	 * (`Event::CoreSettingsRefused`). None: written without that check.
	 */
	| { t: 'PutCoreSettings'; settings: string; base?: number | null }
	/**
	 * A piece of a file the client puts on the core's computer (to send it from there,
	 * `SendSource::File`): `data` at `offset` of the file `name` of the upload `upload`
	 * (a number of the client's, new for every file); `last`, the file is complete.
	 * `Event::Uploaded` answers every piece (the client sends the next then).
	 */
	| {
			t: 'Upload';
			request: RequestId;
			upload: number;
			name: string;
			offset: number;
			data: Uint8Array;
			last: boolean;
	  }
	/**
	 * The files and folders in `path` on the core's computer; empty: the places to start
	 * from (the folder of received files, the home folder, the drives). `Event::Folder`
	 * answers.
	 */
	| { t: 'ListFolder'; request: RequestId; path: string }
	/**
	 * A piece of the file `path` on the core's computer from `offset`
	 * (`Event::Downloaded`).
	 */
	| { t: 'Download'; request: RequestId; path: string; offset: number }
	/**
	 * A core that ends without clients goes on running once the last client is gone this
	 * time (the user chose it when closing a window with connections up); the next client
	 * that comes and goes ends it again. A core that keeps running anyway is not changed.
	 */
	| { t: 'KeepRunning' }
	/**
	 * The text block of `key` (1 to 9, 0) on the connection of the channel, made by the
	 * core as the window makes it for Ctrl+1..9: the text of the other station from the
	 * station database, else the general one, with its variables; nothing for an empty text
	 * or without a connection (from 4.0.4041, beyond protocol version 2).
	 */
	| { t: 'SendTextKey'; channel: ChannelNo; key: number }
	/**
	 * Which text keys give a text for the connection of the channel now (`Event::TextKeys`;
	 * from 4.0.4041, beyond protocol version 2).
	 */
	| { t: 'TextKeys'; request: RequestId; channel: ChannelNo }
	/**
	 * Which notifications the core sends this client while it is not connected, through its
	 * relay and the push service of the phone; None: none (any more). Kept for the client's
	 * key until told otherwise, so the app tells it at each connection (from 4.0.4048,
	 * beyond protocol version 2).
	 */
	| { t: 'SetPush'; push: PushTarget | null }
	/**
	 * Asks for the ports lent to other Paxons (`Event::LentPorts`; from 4.0.4060, as those
	 * that follow beyond protocol version 2).
	 */
	| { t: 'LentPorts'; request: RequestId }
	/**
	 * Asks the core for the ports that the Paxon of the access line `access`
	 * (`paxon://connect?...`) lends (`Event::OtherPorts`).
	 */
	| { t: 'OtherPorts'; request: RequestId; access: string }
	/**
	 * Borrows the lent port `port` (`LentPort::id`): this client alone uses it until it goes
	 * (`Event::PortBorrowed`). `by`: the name of its key, which the core fills in.
	 */
	| { t: 'BorrowPort'; request: RequestId; port: string; by?: string }
	/** For the borrowed port `loan` (`Event::PortBorrowed`). */
	| { t: 'Loan'; loan: number; what: LoanCommand }
	/**
	 * Gives the port `port` (`LentPort::id`) back: it is no longer lent, and its owner uses it
	 * again.
	 */
	| { t: 'ReturnPort'; port: string }
	/** A command of a newer client that this core does not know; ignored. */
	| { t: 'Unknown' };

/**
 * Names a command the asker waits for an answer to (`Command::Connect`,
 * `Command::LinkStats`, `Command::ListHardware`); the answer carries it, so that the asker
 * knows its own answer. The asker chooses it; the core only hands it back.
 */
export type RequestId = number;

/** Settings of the core. */
export interface Settings {
	/** Connection channels (1..=40); the monitor is a console besides them (`Console`). */
	channels: number;
	my_calls: MyCall[];
	/** `monitor` flags. */
	monitor: number;
	/**
	 * The monitor shows only frames from, to or over these callsigns ("DB0ABC DG1FAZ-7
	 * DB0*"; without an SSID: with any); empty: all.
	 */
	monitor_calls?: string;
	/**
	 * The monitor shows only the radio channel with this radio ID (as `ui_radio`); empty, or
	 * one that no port has now: all.
	 */
	monitor_radio?: string;
	/** Default for stations without an entry of their own (see `Extensions`). */
	incoming: IncomingConnect;
	/** Send the SID on incoming connects and as answer to the SID of a station called. */
	send_sid: boolean;
	hide_sent_sid: boolean;
	hide_received_sid: boolean;
	/** Echo of sent text in the channel (default of new connections). */
	local_echo: boolean;
	/**
	 * Date and time at the end of "Connected to" and "Disconnected from", the time of day to
	 * the millisecond in front of each monitor header (Timestamp; Paxon: a line with date
	 * and time below the status lines, nothing in the monitor).
	 */
	timestamp: boolean;
	/**
	 * Sent after an incoming connect (after the SID); empty: none. Variables are not
	 * expanded here (see `Extensions::greeting`).
	 */
	greeting: string;
	/** Program version for the SID ("4.0.4030"). */
	version: string;
	/**
	 * UI frames from the monitor channel: the stored radio ID (Config.UIPort: "AXUDP10093",
	 * "HM31", "FLEX03"), looked up when sending among the open frame ports and the radio
	 * ports of the link ports; failing that `ui_port`. Then destination path and own call.
	 */
	ui_radio: string;
	ui_port: PortId | null;
	ui_destination: string;
	ui_my_call: string;
	/** Lines the journal of each console keeps. */
	console_rows: number;
}

/**
 * The settings of the extensions (`Extensions::set_settings`): the parts of the
 * program's settings that transfers, remote commands, texts and PGP checks use.
 */
export interface ExtensionSettings {
	texts: Texts;
	/** Remote command name (lower case) -> allowed. */
	remote_commands: { [key: string]: boolean };
	/** Event name -> sound. */
	sounds: Partial<Record<SoundEvent, Sound>>;
	files: Files;
	extended: Extended;
}

/**
 * A port of the core: the number the program gives a device of its settings when it adds it
 * (`Command::AddPort`). Not the number the monitor shows for it
 * (`Command::DeviceNumbers`).
 */
export type PortId = number;

export type DeviceKind =
	/** KISS TNC on a serial port; Paxon runs AX.25 */
	| ({ type: 'kiss' } & TncSettings)
	/** 6PACK TNC on a serial port (TX tail, KISS port and sending the parameters unused) */
	| ({ type: 'sixpack' } & TncSettings)
	/** AX.25 over UDP */
	| ({ type: 'axudp' } & AxudpSettings)
	/** The FlexNet kernel: no settings but its name */
	| ({ type: 'flexnet' } & FlexnetSettings)
	/** Hostmode TNC on a serial port; the TNC runs AX.25 */
	| ({ type: 'hostmode_serial' } & HostmodeSerialSettings)
	/**
	 * PACTOR modem of SCS (PTC-II family, DR-7x00, DR-9400), a hostmode TNC with PACTOR as a
	 * radio channel of its own; the modem runs AX.25
	 */
	| ({ type: 'pactor' } & PactorSettings)
	/**
	 * AATiS USB modem AS296 or AS607; Paxon runs AX.25. `port` names the modem (empty: the
	 * first one found), `baudrate` the mode (`AATIS_MODES`); RTS/CTS, TX tail, KISS port
	 * and sending the parameters unused
	 */
	| ({ type: 'aatis' } & TncSettings)
	/**
	 * PR430 transceiver on a serial port (6PACK with its commands at 57600 baud);
	 * Paxon runs AX.25
	 */
	| ({ type: 'pr430' } & Pr430Settings)
	/** The software TNC Direwolf, KISS over TCP; Paxon runs AX.25 */
	| ({ type: 'direwolf' } & DirewolfSettings)
	/**
	 * The AGW Packet Engine or another program with its TCP interface, raw frames; Paxon
	 * runs AX.25
	 */
	| ({ type: 'agwpe' } & AgwpeSettings)
	/** The soundmodem: a sound card as the modem (AFSK, G3RUH); Paxon runs AX.25 */
	| ({ type: 'soundmodem' } & SoundmodemSettings)
	/** AX.25 straight over IP (protocol 93); Paxon runs AX.25 */
	| ({ type: 'axip' } & AxipSettings)
	/**
	 * A port of a ring of TNCs with the Serial Ring Protocol, `kiss_port`, on a serial port
	 * (sending the parameters unused); Paxon runs AX.25
	 */
	| ({ type: 'srp' } & TncSettings)
	/**
	 * The TNC7multi on a serial port in its FlexNet mode, which takes the settings of its modem
	 * from Paxon; Paxon runs AX.25
	 */
	| ({ type: 'tnc7multi' } & Tnc7multiSettings)
	/**
	 * A radio port of a TNC on the network (TNC4e with IPKISS), over AXUDP or AXIP; Paxon runs
	 * AX.25
	 */
	| ({ type: 'ipkiss' } & IpkissSettings)
	/** AX.25 over UDP for stations nobody has entered, from any address; Paxon runs AX.25 */
	| ({ type: 'axudp_users' } & AxudpUsersSettings)
	/** The port of another Paxon, which lends it */
	| ({ type: 'paxon' } & PaxonSettings)
	/** A modem that is an extension, with a layer 2 of its own */
	| ({ type: 'extension' } & AddonSettings)
	/**
	 * PaxNet, the node (digipeater) on the ports on which Paxon runs AX.25. No device, but a
	 * port for the program: its operator connects to and through the node over it. Paxon can
	 * run only one
	 */
	| ({ type: 'node' } & NodeSettings);

/**
 * A link kept across an end of the program: the layer 2 state from
 * `ax25::Engine::link_snapshot` and the connection.
 * Storing it is the caller's business; it comes back with `Command::AddPort`.
 */
export interface SavedLink {
	port: PortId;
	/** The link on the port. */
	handle: LinkHandle;
	/** Frame port: the layer 2 state; link port: none (the TNC or kernel keeps it). */
	l2: LinkSnapshot | null;
	my_call: string;
	/** Current path (after connects through digipeaters). */
	path: string;
	/** The path the link was set up with. */
	real_path: string;
	outgoing: boolean;
	history: string[];
	/** The channel it had; None (0 on the wire): the next free one. */
	channel: number;
	station_type: StationType;
	local_echo: boolean;
	/** The other station's protocol for files; none: not known yet. */
	bin_mode: BinaryProtocol | null;
	/** Compression is on (`//COMP`). */
	compression?: boolean;
	charset?: Charset;
	/** The other station writes UTF-8 (counts for `Charset::Auto`). */
	utf8?: boolean;
}

/** Parameters of an `Engine`; times in ms. */
export interface Params {
	/** O: I frames per burst, 1..7. */
	max_frame: number;
	/** How the burst follows O. */
	window: Window;
	/** F: initial round trip time. */
	irtt: number;
	/** N: tries, 0 = unlimited. */
	n2: number;
	/**
	 * @L: in information transfer a link fails only after N2 tries and when the other station
	 * has not answered for this long (from the first unanswered poll); 0 = after N2 tries.
	 */
	min_outage: number;
	/** @T2: delay of the acknowledgement; with `AirTime` at least this. */
	t2: number;
	/** T2 from the air time of the channel. */
	air: AirTime;
	/** @T3: link check, 0 = off. */
	t3: number;
	/** @I: poll with an I frame shorter than this (bytes). */
	ipoll: number;
	/** R: digipeater. */
	digipeat: boolean;
	/** Y: links at most; incoming SABMs above are refused. */
	max_links: number;
	/** @U: UI frames with poll bit. */
	ui_poll: boolean;
	/** @V: AX.25 version; None (not in the text): `Accept`. */
	version: Version | null;
	/** @K: I frames per burst on a modulo 128 link, 1..127. */
	max_frame_ext: number;
}

/**
 * A connection channel, 1..=`MAX_CHANNELS`. The monitor is no channel but a
 * `Console`.
 */
export type ChannelNo = number;

/**
 * A radio port of a link device as connects and UI frames name it. On the wire the number
 * of the Delphi version: the port's, -1 for `RadioId::Only`.
 */
export type RadioId = number;

/**
 * A console: the monitor or the console of a connection channel. On the wire the number of
 * the channel, 0 for the monitor.
 */
export type Console = number;

/**
 * The character set a connection sends text in (menu Connection › Character set). Received
 * text is always read character by character, as UTF-8 where the bytes form a UTF-8
 * character, else as code page 1252.
 */
export type Charset =
	/** UTF-8 once the other station has written UTF-8, else code page 1252. */
	| 'Auto'
	/** Code page 1252 (the Latin-1 of Windows); the default. */
	| 'Latin1'
	/** UTF-8. */
	| 'Utf8';

/** What is set on the transceiver, in the numbers of its device's settings. */
export interface RadioSetting {
	/** Hz, receiving; 0 leaves it as the transceiver has it. */
	frequency?: number;
	/** The frequency for sending minus the one for receiving, Hz. */
	shift?: number;
	/** 0 unchanged, 1 FSK 9600 baud, 2 AFSK 1200 baud (reported also 3: FM). */
	mode?: number;
	/** 0 unchanged, 1 low, 2 medium, 3 high. */
	power?: number;
}

/** The channel access of a TNC or soundmodem, as far as it takes another one while it runs. */
export interface ChannelAccess {
	/** 10 ms */
	tx_delay?: number;
	persistence?: number;
	/** 10 ms */
	slot_time?: number;
	/** 10 ms */
	tx_tail?: number;
	full_duplex?: boolean;
	/** The TNC is told these values (KISS); otherwise it keeps its own. */
	send_params?: boolean;
	/** The transmit level of a soundmodem in percent of full scale. */
	level?: number;
	/** dB by which the soundmodem sends 2200 Hz louder than 1200 Hz at 1200 baud. */
	emphasis?: number;
}

/** A beacon (`Command::Beacon`): a text sent as UI frame. */
export interface Beacon {
	/** The ID of the radio channel (as `Settings::ui_radio`). */
	radio: string;
	my_call: string;
	/** The destination and the digipeaters ("BEACON DB0ABC"). */
	destination: string;
	/** At most `BEACON_MAX_TEXT` bytes in code page 1252. */
	text: string;
	/**
	 * Sent again every so many minutes (`BEACON_MIN_MINUTES` to `BEACON_MAX_MINUTES`);
	 * 0: once.
	 */
	minutes: number;
}

/** A beacon: a text sent as UI frame again and again. */
export interface BeaconSettings {
	/**
	 * The radio channel by its ID, with AXUDP and the name of the device (as
	 * `NodeSettings::ports_off`); "*": every port of the sender, default
	 */
	channel?: string;
	/** The callsign it is sent under; empty, default: that of PaxNet, without which it rests */
	call?: string;
	/** Destination and digipeaters ("BEACON DB0ABC") */
	destination?: string;
	/** The text with its variables (`%T`, `%(file)`, ...) */
	text?: string;
	/** Sent every so many minutes (`BEACON_MINUTES`), default 30 */
	minutes?: number;
	/** Switched on, default true */
	active?: boolean;
	/** Sent again after a new start of the core, default true; else it is switched off then */
	restart?: boolean;
}

/** A file to send (`Command::SendFile`). */
export interface SendFile {
	source: SendSource;
	protocol: SendProtocol;
	/**
	 * Text sent before and after the file as typed (CR LF line ends, `%n` and the other
	 * values filled in by the core); None: none.
	 */
	text_before: string | null;
	text_after: string | null;
	/**
	 * Size of a BinSplit part in kB; None: the file is sent whole. Only AutoBin and Didadit
	 * split.
	 */
	part_kb: number | null;
}

/** One station. */
export interface Station {
	/** Callsign in upper case, with SSID if the entry is for one SSID only. */
	call: string;
	name?: string;
	type?: StationType;
	/** The station's own handling of incoming connects ("Firewall"); none: the global setting. */
	incoming_connect?: IncomingConnect | null;
	/**
	 * The language of the program's texts to the station (greeting, answers of the remote
	 * commands), a code as in `general.language` ("DE"); empty: that of the program.
	 */
	language?: string;
	notes?: string;
	passwords?: Password[];
	/** By event ID. */
	sounds?: { [key: number]: SoundSetting };
	/** By text ID. */
	texts?: { [key: number]: TextSetting };
	/** Remote command permissions in stored order: command, allowed. */
	remote_commands?: [string, boolean][];
	/**
	 * Streams of the legacy file this version does not understand, kept byte for byte so that
	 * an export gives them back.
	 */
	extra?: { [key: string]: string };
}

/** What the soundmodem sends without frames, to adjust the transceiver by. */
export type TestSignal =
	/** The mark tone (AFSK). */
	| 'mark'
	/** The space tone (AFSK). */
	| 'space'
	/** Mark and space bit by bit; at 9600 baud a tone of 4800 Hz. */
	| 'alternating'
	/** 9600 baud: a signal whose wrong bits the receiver counts (`BitErrors`). */
	| 'biterrors';

/** Where the notifications of a client go and which it wants (`Command::SetPush`). */
export interface PushTarget {
	platform: PushPlatform;
	/** The device at the push service (Firebase Cloud Messaging). */
	token: string;
	/** A station has connected. */
	incoming?: boolean;
	/** A station has sent text (told together, at most once a minute for each channel). */
	text?: boolean;
	/** A connection has ended, or did not come about. */
	disconnected?: boolean;
	/** A file transfer is done, cancelled or has failed. */
	transfer?: boolean;
}

/** What the borrower wants of a port (`Command::Loan`). */
export type LoanCommand =
	/** Sends the frames, all together. */
	| { Frames: { frames: RawFrame[] } }
	/** A DAMA master controls the channel (`Port::set_dama`). */
	| { Dama: { on: boolean } }
	/** As `Command::Calibrate`. */
	| { Calibrate: { minutes: number } }
	/** As `Command::TestSignal`. */
	| { TestSignal: { signal: TestSignal; seconds: number } }
	/** The borrower goes; the port stays lent. */
	| 'End';

/** An own call and the SSIDs to use with it. */
export interface MyCall {
	/** Without SSID. */
	call: string;
	ssids: number[];
}

/**
 * What happens to an incoming connect. A station of the database may have its own
 * (`Option<IncomingConnect>`, `None`: the global setting applies).
 */
export type IncomingConnect =
	/**
	 * On the next free channel; without one the other station gets a message and is
	 * disconnected.
	 */
	| 'accept'
	/** No answer at all. */
	| 'ignore'
	/** Answered with DM (busy). */
	| 'busy';

/** The global texts; lines end with LF (sent as CR). */
export interface Texts {
	/** Sent on connect; none: the greeting of the program in its current language */
	greeting?: string | null;
	/**
	 * Sent on connect instead of the greeting while no window is connected to the core; empty
	 * or blank: the greeting (from 4.0.4049)
	 */
	away_greeting?: string;
	/** Sent on //quit; none: the text of the program in its current language */
	end?: string | null;
	/** Answer to //info */
	info?: string;
	/** Answer to //news */
	news?: string;
	/** The text keys 1..9, 0 */
	text_1?: string;
	text_2?: string;
	text_3?: string;
	text_4?: string;
	text_5?: string;
	text_6?: string;
	text_7?: string;
	text_8?: string;
	text_9?: string;
	text_0?: string;
}

/**
 * An event with a sound: number of its settings key (`Sounds\NN` of the earlier Paxon, the
 * key in the station database) and name in the settings file.
 */
export type SoundEvent =
	| 'connecting'
	| 'connected_out'
	| 'connected_in'
	| 'disconnecting'
	| 'disconnected'
	| 'link_failure'
	| 'ring'
	| 'rx_active'
	| 'rx_inactive'
	| 'tx'
	| 'transfer_start'
	| 'transfer_success'
	| 'transfer_cancel'
	| 'transfer_error'
	| 'pgp_valid'
	| 'pgp_unknown'
	| 'pgp_wrong'
	| 'channel_switch'
	| 'program_start'
	| 'program_end';

export interface Sound {
	signal?: Signal;
	/** Wave file of the signal; a bare file name is in the program's Sound\Default folder */
	wav_file?: string;
	announcement?: Announcement;
}

/**
 * Folders; "" means the default: the user's downloads for received files, "Paxon" below the
 * user's documents for the remote commands.
 */
export interface Files {
	/** Folder for received files */
	receive?: string;
	/** Root folder of the remote file commands */
	remote?: string;
	/**
	 * Which stations may start a file transfer to Paxon by sending its header line, default
	 * all (as Paxon did); written only when set otherwise
	 */
	auto_receive?: AutoReceive;
	/**
	 * Received 7Plus parts are decoded once all parts of the file are there; default on,
	 * written only when off
	 */
	decode_7plus?: boolean;
	/** The parts of a decoded 7Plus file are deleted; default on, written only when off */
	delete_7plus_parts?: boolean;
}

export interface Extended {
	pgp?: Pgp;
	sid?: Sid;
}

/** KISS, 6PACK and SRP TNC on a serial port. */
export interface TncSettings {
	/** Serial port: "COM3", "/dev/ttyUSB0" */
	port?: string;
	/** The name shown after the device's status ("Ready - name"); empty for none */
	name?: string;
	/** Bits per second, 50..4000000, default 9600 */
	baudrate?: number;
	/** RTS/CTS handshake, default false */
	rts_cts?: boolean;
	/** Delay from keying the transmitter to the data, 10 ms, 0..255, default 25 */
	tx_delay?: number;
	/** Chance of sending on a free channel, 256ths minus one, 0..255, default 63 */
	persistence?: number;
	/** Wait between checks of the channel, 10 ms, 0..255, default 10 */
	slot_time?: number;
	/** Hold of the transmitter after the data (KISS, SRP), 10 ms, 0..255, default 3 */
	tx_tail?: number;
	/** Send without waiting for a free channel, default false */
	full_duplex?: boolean;
	/**
	 * Port of a multi-port KISS TNC, 0..15, default 0; for 6PACK the number of the TNC in its
	 * ring, 0..6, for SRP the port of the ring
	 */
	kiss_port?: number;
	/**
	 * Checksum of the data frames between computer and TNC (KISS), default none; SMACK leaves
	 * the KISS ports 0..7, RMNC port 0; written only when set
	 */
	kiss_checksum?: KissChecksum;
	/**
	 * The TNC tells when each frame has gone out (KISS with ACKMODE), default false; not
	 * together with a checksum; written only when set
	 */
	kiss_ack?: boolean;
	/**
	 * Lines for the command mode of the TNC that switch it into KISS (KISS, SRP), `^` for control
	 * characters, at most 32 with 256 characters each; none: it is in KISS already. For SRP
	 * only when the ring does not answer. This and the next two are written only when set
	 */
	kiss_init?: string[];
	/** Leave KISS when the device closes (KISS, SRP), default false */
	kiss_leave?: boolean;
	/** Lines for the command mode after that (KISS, SRP), as `kiss_init` */
	kiss_exit?: string[];
	/** Send TX delay and the others to the TNC (KISS), default true */
	send_params?: boolean;
	/** Layer 2 parameters, one per line (see `DEFAULT_AX25_PARAMETERS`) */
	parameters?: string;
}

/** AX.25 over UDP. */
export interface AxudpSettings {
	/** Host name or address of the other station */
	host?: string;
	/** The name shown after the device's status ("Ready - name"); empty for none */
	name?: string;
	/** UDP port of the other station, 1..65535, default 10093 */
	remote_port?: number;
	/** Own UDP port, 1..65535, default 10093 */
	local_port?: number;
	/**
	 * Seconds without a sent datagram until an empty one goes out, 0 never, 0..3600,
	 * default 25
	 */
	keepalive?: number;
	/** Layer 2 parameters, one per line (see `DEFAULT_AX25_PARAMETERS`) */
	parameters?: string;
}

/** The FlexNet kernel. */
export interface FlexnetSettings {
	/** The name shown after the device's status ("Ready - name"); empty for none */
	name?: string;
}

/** Hostmode TNC on a serial port or in the network. */
export interface HostmodeSerialSettings {
	/**
	 * Serial port: "COM3", "/dev/ttyUSB0"; "COMn" outside Windows means the n-th serial
	 * port. "host:port" for a modem in the network ("pxdragon-lan:3000", over Telnet).
	 * Default "COM1".
	 */
	port?: string;
	/** The name shown after the device's status ("Ready - name"); empty for none */
	name?: string;
	/** Bits per second, default 38400 (without meaning in the network) */
	baudrate?: number;
	/** Commands sent on start, at most 256 characters each */
	init?: string[];
	/** Commands sent on end, at most 256 characters each */
	deinit?: string[];
}

/** PACTOR modem of SCS on a serial port or in the network. */
export type PactorSettings = {
	/**
	 * Modulation of the packet port of a DR modem, one of `PACTOR_PACKET_RATES`; empty: as the
	 * modem has it, default
	 */
	packet_rate?: string;
	/**
	 * Delay from keying the transmitter to the data on the packet port of a DR modem, ms,
	 * 0..30000; 0: as the modem has it, default
	 */
	tx_delay?: number;
	/** Show the PACTOR connections of others (listen mode), default true */
	listen?: boolean;
} & HostmodeSerialSettings;

/** The PR430 transceiver on a serial port. */
export interface Pr430Settings {
	/** Serial port: "COM3", "/dev/ttyUSB0" */
	port?: string;
	/** The name shown after the device's status ("Ready - name"); empty for none */
	name?: string;
	/**
	 * Delay from keying the transmitter to the data, 10 ms, 0..255 (at most 251 sent),
	 * default 6
	 */
	tx_delay?: number;
	/** Chance of sending on a free channel, 256ths minus one, 0..255, default 63 */
	persistence?: number;
	/** Wait between checks of the channel, 10 ms, 0..255, default 10 */
	slot_time?: number;
	/**
	 * Frequency set on the transceiver, Hz, 430000000..440000000 (12.5 kHz raster), on a
	 * UV-K5 V3 also 144000000..146000000; 0 leaves the transceiver's, default 0
	 */
	frequency?: number;
	/**
	 * Repeater shift set with the frequency, Hz (100 kHz steps, -12700000..12700000),
	 * default 0
	 */
	shift?: number;
	/** Mode set on the transceiver: 0 unchanged, 1 FSK 9600 baud, 2 AFSK 1200 baud, default 0 */
	mode?: number;
	/** Transmit power: 0 unchanged, 1 low, 2 medium, 3 high, default 0 */
	power?: number;
	/** Layer 2 parameters, one per line (see `DEFAULT_AX25_PARAMETERS`) */
	parameters?: string;
}

/**
 * The software TNC Direwolf, reached over TCP with KISS (or another program that offers KISS
 * over TCP). Unless `send_params` is set, Direwolf keeps the timing of its configuration file.
 */
export interface DirewolfSettings {
	/** Computer Direwolf runs on, name or address, default "localhost" */
	host?: string;
	/** The name shown after the device's status ("Ready - name"); empty for none */
	name?: string;
	/** Its KISS TCP port, 1..65535, default 8001 */
	port?: number;
	/** Radio channel of Direwolf (KISS port), 0..15, default 0 */
	kiss_port?: number;
	/** Delay from keying the transmitter to the data, 10 ms, 0..255, default 30 */
	tx_delay?: number;
	/** Chance of sending on a free channel, 256ths minus one, 0..255, default 63 */
	persistence?: number;
	/** Wait between checks of the channel, 10 ms, 0..255, default 10 */
	slot_time?: number;
	/** Hold of the transmitter after the data, 10 ms, 0..255, default 10 */
	tx_tail?: number;
	/** Send without waiting for a free channel, default false */
	full_duplex?: boolean;
	/** Send TX delay and the others to Direwolf, default false (its configuration rules) */
	send_params?: boolean;
	/** Layer 2 parameters, one per line (see `DEFAULT_AX25_PARAMETERS`) */
	parameters?: string;
	/** Start Direwolf when it does not run on this computer, default false */
	start?: boolean;
	/** The program started, a path or a name on the PATH, default "direwolf" */
	program?: string;
	/** Its configuration file (passed with `-c`), empty: Direwolf looks for its own */
	config_file?: string;
}

/**
 * The AGW Packet Engine, or another program that offers its TCP interface (Direwolf, UZ7HO's
 * soundmodem). The timing of the transmitter is the server's.
 */
export interface AgwpeSettings {
	/** Computer the server runs on, name or address, default "localhost" */
	host?: string;
	/** The name shown after the device's status ("Ready - name"); empty for none */
	name?: string;
	/** Its TCP port, 1..65535, default 8000 */
	port?: number;
	/** Radio port of the server as it counts them ("Port1"), 1..100, default 1 */
	radio_port?: number;
	/** User for a server that asks for a login, empty: none */
	user?: string;
	/** Password of the user (the interface sends it as it is) */
	password?: string;
	/** Layer 2 parameters, one per line (see `DEFAULT_AX25_PARAMETERS`) */
	parameters?: string;
}

/** The soundmodem: a sound card as the modem. */
export interface SoundmodemSettings {
	/** The recording device as the system names it; empty: the system's default */
	input?: string;
	/** The playing device as the system names it; empty: the system's default */
	output?: string;
	/** The name shown after the device's status ("Ready - name"); empty for none */
	name?: string;
	/**
	 * The mode by its baud rate (`SOUNDMODEM_MODES`: 200 and 600 are Robust Packet), default
	 * 1200
	 */
	baudrate?: number;
	/** Forward error correction of the frames sent, default none */
	fec?: SoundmodemFec;
	/** Keying the transmitter, default none */
	ptt?: PttMethod;
	/** The serial port of the PTT (RTS, DTR, CI-V) or the CM108 device (empty: the first one found) */
	ptt_port?: string;
	/** The GPIO pin of the CM108, 1..8, default 3 */
	gpio?: number;
	/** Transmit level in percent of full scale, 1..100, default 50 */
	level?: number;
	/** Delay from keying the transmitter to the data, 10 ms, 0..255, default 30 */
	tx_delay?: number;
	/** Chance of sending on a free channel, 256ths minus one, 0..255, default 63 */
	persistence?: number;
	/** Wait between checks of the channel, 10 ms, 0..255, default 10 */
	slot_time?: number;
	/** Flags after the data, 10 ms, 0..255, default 3 */
	tx_tail?: number;
	/** Send without waiting for a free channel, and listen while sending, default false */
	full_duplex?: boolean;
	/** Layer 2 parameters, one per line (see `DEFAULT_AX25_PARAMETERS`) */
	parameters?: string;
	/**
	 * Keying over CI-V in place of `ptt`, which is `none` then; default not. (Not one of
	 * `PttMethod`: a window of before could not read the settings.)
	 */
	civ?: CivSettings | null;
	/** The channel of the recording device that is heard, default left */
	input_channel?: SoundChannel;
	/** The channel of the playing device that is used, default all */
	output_channel?: SoundChannel | null;
	/** Tells the soundmodems with one recording device apart (`number_soundmodems`), default 0 */
	number?: number;
	/**
	 * At 1200 baud 2200 Hz go out louder than 1200 Hz by so many dB (negative: quieter), up to
	 * `SOUNDMODEM_MAX_EMPHASIS` either way, default 0
	 */
	emphasis?: number;
}

/**
 * AX.25 straight over IP. There are no ports: a device is told from the others by its other
 * station alone.
 */
export interface AxipSettings {
	/** Host name or address of the other station */
	host?: string;
	/** The name shown after the device's status ("Ready - name"); empty for none */
	name?: string;
	/** Seconds without a sent packet until an empty one goes out, 0 never, 0..3600, default 0 */
	keepalive?: number;
	/** Layer 2 parameters, one per line (see `DEFAULT_AX25_PARAMETERS`) */
	parameters?: string;
}

/** The TNC7multi on a serial port, its switch in the position for FlexNet. */
export interface Tnc7multiSettings {
	/** Serial port: "COM3", "/dev/ttyUSB0" */
	port?: string;
	/** The name shown after the device's status ("Ready - name"); empty for none */
	name?: string;
	/**
	 * Bits per second of the serial port, 50..4000000, default 460800 (that of the TNC on the
	 * USB with firmware 1.22; before 115200, on RS232 38400)
	 */
	baudrate?: number;
	/** Speed on the air, one of `TNC7MULTI_RATES`, default 9600 */
	rate?: number;
	/** Voltage of the modulation, mV peak to peak, 100..2200 (sent in steps of 10), default 1000 */
	modulation?: number;
	/** Number of the filter of the modulation (TxFIR), 0..15, default 0 */
	tx_filter?: number;
	/** Receiver mute after sending, ms, 0..255, default 0 */
	mute?: number;
	/** Delay from keying the transmitter to the data, 10 ms, 0..51, default 15 */
	tx_delay?: number;
	/** Chance of sending on a free channel, 256ths minus one, 0..255, default 63 */
	persistence?: number;
	/** Wait between checks of the channel, 10 ms, 0..255, default 10 */
	slot_time?: number;
	/** Send without waiting for a free channel, default false */
	full_duplex?: boolean;
	/** Layer 2 parameters, one per line (see `DEFAULT_AX25_PARAMETERS`) */
	parameters?: string;
}

/** A radio port of a TNC on the network (TNC4e with IPKISS), told from the others by its address. */
export interface IpkissSettings {
	/** Address or host name of the radio port of the TNC */
	host?: string;
	/** The name shown after the device's status ("Ready - name"); empty for none */
	name?: string;
	/** AXIP (IP protocol 93) instead of AXUDP, default false */
	axip?: boolean;
	/** UDP port of the TNC (AXUDP), 1..65535, default 93 */
	remote_port?: number;
	/** Own UDP port (AXUDP), 1..65535, default 93, to which the TNC sends */
	local_port?: number;
	/** The TNC sends a checksum with its frames, default true; false for `ipkiss -c` */
	crc?: boolean;
	/** Delay from keying the transmitter to the data, 10 ms, 0..255, default 25 */
	tx_delay?: number;
	/** Chance of sending on a free channel, 256ths minus one, 0..255, default 63 */
	persistence?: number;
	/** Wait between checks of the channel, 10 ms, 0..255, default 10 */
	slot_time?: number;
	/** Hold of the transmitter after the data, 10 ms, 0..255, default 3 */
	tx_tail?: number;
	/** Send without waiting for a free channel, default false */
	full_duplex?: boolean;
	/** Layer 2 parameters, one per line (see `DEFAULT_AX25_PARAMETERS`) */
	parameters?: string;
}

/**
 * AX.25 over UDP for users: stations from any address, whose callsigns the device remembers
 * with the address they came from. Told from the others by its UDP port, on which AXUDP devices
 * may be too: they have their stations first.
 */
export interface AxudpUsersSettings {
	/** The name shown after the device's status ("Ready - name"); empty for none */
	name?: string;
	/** Own UDP port, 1..65535, default 10093, to which the users send */
	local_port?: number;
	/**
	 * Frames of a user for another one go there directly too, default false: users hear only
	 * this station
	 */
	direct?: boolean;
	/**
	 * The users log in at the prompt of PaxNet (LOGIN), default false. Until then they get
	 * nowhere else, and nothing is repeated for them
	 */
	login?: boolean;
	/**
	 * Who may log in, a line each: callsign and password ("DL1ABC password"), for every SSID.
	 * A password has `NODE_MIN_PASSWORD` characters at least
	 */
	users?: string[];
	/** Layer 2 parameters, one per line (see `DEFAULT_AX25_PARAMETERS`) */
	parameters?: string;
}

/**
 * The port of another Paxon that lends it (`Device::lent` there): the radio is on that
 * computer, AX.25 runs here.
 */
export interface PaxonSettings {
	/** The name shown after the device's status ("Ready - name"); empty for none */
	name?: string;
	/**
	 * The access line of a key the other Paxon has made for this one
	 * (`paxon://connect?name=...&key=...&address=...`). It has the key in it.
	 */
	access?: string;
	/**
	 * Where the other Paxon is ("192.0.2.34", "shack:7040"); empty: as the access line says
	 * (one made without a relay names no address)
	 */
	address?: string;
	/** The port there, as PaxNet's settings name it ("KISSCOM3", "AXUDP10093 Name") */
	port?: string;
	/** Layer 2 parameters, one per line (see `DEFAULT_AX25_PARAMETERS`) */
	parameters?: string;
}

/**
 * A modem that is an extension: a program in the folder `extensions` beside the settings, which
 * the core gives the sound card, keyed as that of the soundmodem.
 */
export interface AddonSettings {
	/** The recording device as the system names it; empty: the system's default */
	input?: string;
	/** The playing device as the system names it; empty: the system's default */
	output?: string;
	/** The name shown after the device's status ("Ready - name"); empty for none */
	name?: string;
	/** The extension: the name of its folder */
	extension?: string;
	/**
	 * The values of its own settings; those it does not know are passed over, and the defaults
	 * are not written
	 */
	values?: { [key: string]: string };
	/** Keying the transmitter, default none */
	ptt?: PttMethod;
	/** The serial port of the PTT (RTS, DTR, CI-V) or the CM108 device (empty: the first one found) */
	ptt_port?: string;
	/** The GPIO pin of the CM108, 1..8, default 3 */
	gpio?: number;
	/** Transmit level in percent of full scale, 1..100, default 50 */
	level?: number;
	/** Keying over CI-V in place of `ptt`, which is `none` then; default not */
	civ?: CivSettings | null;
	/** The channel of the recording device that is heard, default left */
	input_channel?: SoundChannel;
	/** The channel of the playing device that is used, default all */
	output_channel?: SoundChannel | null;
}

/** PaxNet, the node (digipeater). */
export interface NodeSettings {
	/** Callsign of the node without SSID; empty: it does not run */
	call?: string;
	/** The node takes connects to this SSID, which it also names itself with, ... */
	ssid_low?: number;
	/** ... up to this one, 0..15 */
	ssid_high?: number;
	/**
	 * The ports the node does not work on, by the radio ID, with AXUDP and the name of the
	 * device ("KISSCOM3", "AXUDP10093 host:10093"; "AXUDP10093": all on that UDP port),
	 * default none
	 */
	ports_off?: string[];
	/**
	 * The radio channels of devices with layer 2 of their own (TNC in host mode, FlexNet) on
	 * which visitors reach the node, and it stations, by the radio ID ("HM31"), default none
	 */
	link_ports?: string[];
	/** Minutes without a frame after which a visitor is disconnected, default 0 = never */
	timeout?: number;
	/** Connects a station may have at a time, 0 = any number, default 16 */
	connects?: number;
	/**
	 * Stations that may not connect, or only so often: `[port:]pattern [connects]`, with "*"
	 * and "?" in the pattern
	 */
	blocked?: string[];
	/**
	 * Beacons as they were written before `Config::beacons`, which the core puts them into:
	 * `minutes port destination [digipeaters] :text`, port "*" = all
	 */
	beacons?: string[];
	/** Greeting, on the same line after "PaxNet" and the version */
	greeting?: string;
	/** Answer to INFO */
	info?: string;
	/** Answer to AKTUELL */
	news?: string;
	/** Answer to HELP, empty: the list of the commands */
	help?: string;
	/**
	 * Commands of the prompt that connect to a certain station: `name [port:]call
	 * [digipeaters]`, also `name -ssid` for one of the node's callsign
	 */
	commands?: string[];
	/**
	 * Neighbours: `port call [digipeaters] [FLEXNET|NETROM|INP3|LOCAL] [number] [character]`,
	 * the number the quality (NETROM) or the upper SSID (LOCAL), the character one of
	 * `- ! > ) + = <` (what a FlexNet link may do), or FlexNet's `$` for LOCAL, `#` for one
	 * the users do not see and `@` for one that is tested. A LOCAL may have one of the node's own
	 * SSIDs: it gets the connects to it, the node while it does not answer
	 */
	links?: string[];
	/** Destinations that cost this much (100 ms) or more are not reached, 16..5000, default 3000 */
	horizon?: number;
	/** Alias of the node in NET/ROM, up to 6 characters; empty: no NET/ROM */
	alias?: string;
	/** Minutes between the NODES broadcasts, 0 = none, default 60 */
	nodes_minutes?: number;
	/** The ports (named as in `Self::ports_off`) on which only nodes may connect, default none */
	closed_ports?: string[];
	/** The ports on which FlexNet neighbours find each other, default none */
	find_ports?: string[];
	/** The ports on which NODES broadcasts are sent and taken, default none */
	netrom_ports?: string[];
	/** The ports on which the node is DAMA master, default none */
	dama_ports?: string[];
	/**
	 * Ports on one transmitter: their numbers and the baud rate, "1 2 9600" (300 or more, 1200
	 * without one)
	 */
	shared?: string[];
	/** Ways FIND asks on: `port [digipeaters]` */
	search?: string[];
	/**
	 * The convers servers of other nodes that of PaxNet is joined with: `[port:]call
	 * [digipeaters]` or `host[:port]` on the Internet (port 3600 without one)
	 */
	convers?: string[];
	/**
	 * The numbers of the ports, for users, in the lines of these settings and in the monitor:
	 * "3 KISSCOM3" (named as in `Self::ports_off`); one that is not here has that of its
	 * place among the devices
	 */
	port_numbers?: string[];
	/**
	 * The ports that are for the node alone: the program takes no connects there and does not
	 * offer them for its own, default none
	 */
	only_ports?: string[];
	/**
	 * Password of the sysop; empty, or shorter than `NODE_MIN_PASSWORD`: no sysop from
	 * outside (`NodeSettings::sysop`)
	 */
	sysop_password?: string;
	/** Its mailbox */
	mailbox?: MailboxSettings;
}

/**
 * A link on a port: on a frame port the handle of its AX.25 engine, on a link port the
 * device's (TNC channel, FlexNet QSO). Unique on its port only.
 */
export type LinkHandle = number;

/**
 * A link across a restart of the program: what the link shares with the other station
 * (calls, path, sequence numbers, I frames not yet acknowledged or not yet sent, received ones
 * not yet passed to the host). `Engine::link_snapshot` takes it, `Engine::restore_link`
 * sets the link up again.
 */
export interface LinkSnapshot {
	/** The own call of the link. */
	my: string;
	/** The other station and the digipeaters towards it ("CALL DIGI DIGI"). */
	path: string;
	vs: number;
	vr: number;
	va: number;
	/** The smoothed round trip time in ms. */
	srtt: number;
	/** AX.25 2.2 with modulo 128. */
	modulo_128?: boolean;
	/**
	 * What the other station takes (XID): the window, the bytes of an I field. 0: not known
	 * (kept by a version before).
	 */
	window?: number;
	info?: number;
	/** I frames not yet acknowledged or not yet sent (hexadecimal in the files). */
	send?: string[];
	/** I frames received, not yet passed to the host. */
	received?: string[];
	/** Segments received of a longer data unit: data, PID, segments still to come. */
	segments?: [number[], number, number] | null;
}

/**
 * Kind of the other station of a connection. In the station database `Unknown` is
 * "Automatisch": the type then comes from the connect text.
 */
export type StationType = 'unknown' | 'digi' | 'box' | 'convers' | 'terminal' | 'cluster';

/**
 * The protocol the other station of a connection uses for files: set by `//binmode`, or
 * DIDADIT when its SID offers it; the send dialog starts with it. Not known yet: `None` where
 * it is kept (`Option<BinaryProtocol>`).
 */
export type BinaryProtocol = 'text' | 'autobin' | 'didadit';

/** How many I frames a burst has (not part of the stored text; for measurements). */
export type Window =
	/** Always O (TheFirmware). */
	| 'Fixed'
	/** From 2, one more after each burst acknowledged whole, up to O (FlexNet). */
	| 'Grow'
	/**
	 * As `Grow`, and after a burst acknowledged in part the frames acknowledged + 1 (FlexNet
	 * under DAMA).
	 */
	| 'Adapt';

/**
 * How T2 follows the air time of the channel (not part of the stored text; the device sets
 * it).
 */
export type AirTime =
	/** No radio channel (AXUDP): T2 as set. */
	| 'Off'
	/** A radio channel of this many bit/s. */
	| { Rate: number }
	/** A radio channel of unknown speed: measured from the I frames of a burst. */
	| 'Learn';

/** Which AX.25 version links speak. */
export type Version =
	/** 2.0 only, as TheFirmware: SABME and XID get an FRMR (`@V 0`). */
	| 'V20'
	/**
	 * A station that connects with SABME gets AX.25 2.2 (modulo 128, XID, selective reject);
	 * own connects use SABM (`@V 1`).
	 */
	| 'Accept'
	/**
	 * As `Accept`, and own connects try SABME first; FRMR, DM or no answer fall back to SABM
	 * (`@V 2`).
	 */
	| 'Connect';

/** Where the data of a file to send comes from. */
export type SendSource =
	/**
	 * A file on the machine of the core; `parts`: the BinSplit parts to send (index = part
	 * - 1), None: all.
	 */
	| { File: { path: string; parts: boolean[] | null } }
	/** Data from the user (typed text, a file signed with PGP), sent as `name`. */
	| { Data: { name: string; data: Uint8Array } };

/** The protocol a file is sent with. */
export type SendProtocol =
	/** As text, line endings converted to CR. */
	| 'Text'
	| 'AutoBin'
	| 'Didadit'
	/** Encoded with 7Plus, its parts as text (since `proto::VERSION` 2). */
	| 'SevenPlus'
	/** As text between ` go_text. NAME` and ` stop_text.` (since `proto::VERSION` 2). */
	| 'GoText'
	/** Only for a core that names it (`knows::SEND_YAPP`). */
	| 'Yapp';

/** A stored password: plain text (decided in the review 12/2026). */
export type Password = { value: string } & PasswordKey;

/**
 * Sound of one event for the station (stream `S` + two-digit event ID); undefined means
 * "global". Signal and announcement are stored as their numbers (0 to 3), as in the legacy
 * file.
 */
export interface SoundSetting {
	signal: number;
	wav_file?: string;
	announcement: number;
}

/**
 * Text of one kind for the station (stream `X` + two-digit text ID: 0 greeting, 1 farewell,
 * 2 info, 3 news, 4..13 text blocks 1..0, 14 greeting while no window is connected).
 */
export interface TextSetting {
	/** The global text is sent before this one. */
	default_before: boolean;
	text: string;
}

/** The system of a phone (`PushTarget`). */
export type PushPlatform = 'android' | 'ios';

/** An AX.25 frame without flags and checksum. */
export interface RawFrame {
	data: Uint8Array;
}

/**
 * What sounds for an event; undefined: the default of the event (for a station: the global
 * setting). The order is that of the stored numbers.
 */
export type Signal = 'undefined' | 'silence' | 'pc_speaker' | 'wave';

/**
 * The announcement of an event: voice or Morse code of the call (stored, but not played by
 * Paxon); undefined: the default. The order is that of the stored numbers.
 */
export type Announcement = 'undefined' | 'silence' | 'voice' | 'cw';

/**
 * Whether a header line (`#BIN#`, `#DIDADIT#`, ` go_7+.`, ` go_text.`) from the other
 * station starts a reception.
 */
export type AutoReceive =
	| 'always'
	/**
	 * Not from a station the database calls a mailbox or a digipeater/node: a file
	 * header in a message or a node's text would take over the connection.
	 */
	| 'not_box_or_digi'
	| 'never';

/** PGP signatures and keys. */
export interface Pgp {
	/** Take public keys from received text into the key ring, default false */
	collect_public_keys?: boolean;
	/** Show the full output of gpg, default false */
	detailed_output?: boolean;
	/** Comment line of signed text */
	comment?: string;
	/** Fingerprint of the key last used for signing */
	key?: string;
}

/** The system identifier ([PAXON-3.7-…$]). */
export interface Sid {
	/** Send it after a connect, default true */
	send?: boolean;
	/** Hide the sent one in the console, default true */
	hide_sent?: boolean;
	/** Hide received ones in the console, default true */
	hide_received?: boolean;
}

/**
 * The checksum of the data frames between the computer and a KISS TNC: a line that loses or
 * changes bytes then costs a frame, not a wrong one on the air or in the text. The TNC must
 * know it; its parameters go without one always.
 */
export type KissChecksum =
	/** Plain KISS */
	| 'none'
	/**
	 * SMACK: CRC-16, announced by the highest bit of the type byte. The TNC sends its frames
	 * with it too once it has got one.
	 */
	| 'smack'
	/**
	 * The checksum of RMNC and FlexNet, announced by the type byte 0x20 (in plain KISS that is
	 * port 2, so only port 0 is used with it).
	 */
	| 'rmnc';

/** The forward error correction of the frames the soundmodem sends; it receives all of them. */
export type SoundmodemFec =
	/** Plain AX.25 */
	| 'none'
	/** FX.25, readable by AX.25 receivers too */
	| 'fx25'
	/** IL2P */
	| 'il2p'
	/** IL2P with the trailing CRC (required of the IL2P packets received too) */
	| 'il2p_crc';

/** How the soundmodem keys the transmitter. */
export type PttMethod =
	/** Not at all: VOX of the transceiver or of the interface */
	| 'none'
	/** The RTS line of a serial port */
	| 'rts'
	/** The DTR line of a serial port */
	| 'dtr'
	/** A GPIO pin of a USB sound chip of the CM108 family */
	| 'cm108';

/** The CI-V interface of an Icom transceiver, over which the soundmodem keys it. */
export interface CivSettings {
	/** The address of the transceiver, 1..239, default 164 (A4h, the IC-705) */
	address?: number;
	/** Paxon's own address, 1..239, default 224 (E0h) */
	own?: number;
	/** Baud rate, default 19200 */
	baudrate?: number;
}

/** A channel of a stereo sound card. */
export type SoundChannel =
	/** The first channel, of a mono device too */
	'left' | 'right';

/** The mailbox of PaxNet. */
export interface MailboxSettings {
	on?: boolean;
	/** The SSID of the node's callsign that leads straight into it; None: only MAIL at the prompt */
	ssid?: number | null;
	/** Greeting, on a line of its own */
	greeting?: string;
	/** Answer to INFO in the mailbox */
	info?: string;
	/**
	 * The boards: `NAME [DAYS] [S] description`; the days a message lives there, 0 = for ever,
	 * default 90; S: only the sysop writes there
	 */
	boards?: string[];
	/** kB of a message at most, 1..1000, default 64 */
	max_size?: number;
	/** Messages a station may send in 24 hours, 0 = any number, default 50 */
	max_day?: number;
	/** MB of all messages at most, 1..1000, default 50 */
	max_total?: number;
	/** Days a personal message is kept after it has been read, 0 = for ever, default 30 */
	read_days?: number;
	/** ... and one that has not been, default 180 */
	unread_days?: number;
	/** The hour of the day (0..23) from which on it is tidied up, default 4 */
	hour?: number;
}

/** Key of a password: own callsign (case-insensitive, as the storage names), kind, method. */
export interface PasswordKey {
	my_call: string;
	kind: PasswordKind;
	method: PasswordMethod;
}

/** Kind of a password. */
export type PasswordKind = 'user' | 'sysop';

/** How the password answers the prompt of the station. */
export type PasswordMethod =
	/** Five positions from the password ("DB0XYZ> 3 7 1 12 5"). */
	| 'baycom'
	/** MD5 of challenge and password ("DB0XYZ> \[1234567890\]"). */
	| 'md5'
	/** DieBox: a table of 1620 characters. */
	| 'diebox'
	/**
	 * Winlink at an RMS gateway: three positions from the password ("Login \[718\]:"). A window
	 * or core of before does not know it (`paxcore::knows::WINLINK_PASSWORDS`).
	 */
	| 'winlink';

/**
 * What the core reports. On the wire (CBOR) a map with the variant's name under `t`; a
 * variant the client does not know comes as `Event::Unknown` and is ignored.
 */
export type Event =
	/**
	 * The status of a port. The client words the status in its own language; `detail` is what
	 * the device says beyond it ("host:10093", an error), in the core's, empty when nothing.
	 */
	| {
			t: 'PortStatus';
			port: PortId;
			status: DeviceStatus;
			detail: string;
			info: PortInfo | null;
	  }
	/**
	 * The radio ports of a link port, for the connect dialog (replacing earlier ones); sent
	 * when the device has started.
	 */
	| {
			t: 'RadioPorts';
			port: PortId;
			/** "TNC2", "TNC3", "PTC-II", "Hostmode", "PC/FlexNet" */
			device_name: string;
			/** What the TNC or kernel says about itself. */
			version: string;
			ports: RadioPort[];
			/** The device asks stations whether they hear this one (`Command::Ping`). */
			pings?: boolean;
			/** It tells how its modem stands (`Command::ModemView`). */
			views?: boolean;
	  }
	/** Text for a console. Lines end in "\n". */
	| { t: 'Output'; channel: Console; kind: OutputKind; text: string }
	/**
	 * The line a mailbox just sent (the one above the console's cursor line, after its
	 * `Output`) is a line of a message list.
	 */
	| { t: 'BoxListLine'; channel: Console }
	/**
	 * A digipeater connected on to another station ("*** connected to") or back to one on
	 * the way ("*** reconnected to"); the `Channel` with the new call came before.
	 */
	| { t: 'PathChanged'; channel: ChannelNo; reconnect: boolean }
	/**
	 * The console's cursor line (after the `Output` so far) starts a status line of this kind
	 * (the console marks it in its gutter).
	 */
	| { t: 'LineMark'; channel: Console; mark: LineMark }
	/** The connection of a channel changed (status, call, station type). */
	| { t: 'Channel'; info: ChannelInfo }
	/** Layer 2 state of the connection of a channel changed. */
	| { t: 'LinkStatus'; channel: ChannelNo; status: LinkStatus }
	/** Answer to `Command::LinkStats`; None: no connection on the channel. */
	| { t: 'LinkStats'; request: RequestId; channel: ChannelNo; stats: LinkStats | null }
	/**
	 * Answer to `Command::SignalStats`; None: the device does not run, or is no modem that
	 * tells (only the soundmodem does).
	 */
	| { t: 'SignalStats'; request: RequestId; port: PortId; stats: SignalStats | null }
	/**
	 * Answer to `Command::RadioState`; None: there is no transceiver that the settings tune
	 * (from 4.0.4063, beyond protocol version 2).
	 */
	| { t: 'RadioState'; request: RequestId; port: PortId; radio: PortRadio | null }
	/**
	 * Answer to `Command::Ping`: the ms from the frame to its answer, with the wait for the
	 * channel; None: no answer has come, or the frame could not be sent (`error`; from
	 * 4.0.4065, beyond protocol version 2).
	 */
	| { t: 'PingResult'; request: RequestId; ms: number | null; error: ConnectError | null }
	/**
	 * Answer to `Command::CheckPort`: what has been found, in the order to look at it. A port
	 * that does not work has only the points that say why (from 4.0.4066, beyond protocol
	 * version 2).
	 */
	| { t: 'PortCheck'; request: RequestId; port: PortId; points: PortPoint[] }
	/**
	 * Answer to `Command::ModemView`; None: the device does not run, or is no such modem
	 * (from 4.0.4066, beyond protocol version 2).
	 */
	| { t: 'ModemView'; request: RequestId; port: PortId; view: ModemView | null }
	/**
	 * Answer to `Command::Waterfall`; None: the device does not run, or is no soundmodem
	 * (from 4.0.4070, beyond protocol version 2).
	 */
	| { t: 'Waterfall'; request: RequestId; port: PortId; lines: Waterfall | null }
	/**
	 * Answer to `Command::Heard`: the stations heard, the last one first; None: nothing has
	 * changed since `revision`.
	 */
	| { t: 'Heard'; request: RequestId; revision: number; stations: HeardStation[] | null }
	/**
	 * Answer to `Command::Frames`: the frames up to number `last`, which count up one by
	 * one; the core keeps the last 2000.
	 */
	| { t: 'Frames'; request: RequestId; last: number; frames: RecordedFrame[] }
	/**
	 * For clients that know only one beacon: the first one of the program that repeats has been
	 * started or has gone out, or waits for its radio channel; None: it has been ended (from
	 * 4.0.4049, beyond protocol version 2).
	 */
	| { t: 'Beacon'; state: BeaconState | null }
	/**
	 * The beacons, in the order of the list: one has changed, has gone out or waits (beyond
	 * protocol version 2).
	 */
	| { t: 'Beacons'; beacons: BeaconInfo[] }
	/** Answer to `Command::ProgramServers` (from 4.0.4057, beyond protocol version 2). */
	| {
			t: 'ProgramServers';
			request: RequestId;
			kiss: ProgramServerState;
			agwpe: ProgramServerState;
	  }
	/**
	 * Answer to `Command::NodeState`; without a node one without a call (from 4.0.4049,
	 * beyond protocol version 2).
	 */
	| { t: 'NodeState'; request: RequestId; state: NodeState }
	/** Answer to `Command::Connect`; `channel` is the one used (None, 0 on the wire: none). */
	| { t: 'ConnectResult'; request: RequestId; channel: number; result: ConnectError | null }
	| { t: 'Connected'; channel: ChannelNo; outgoing: boolean }
	| { t: 'Disconnected'; channel: ChannelNo; reason: DisconnectReason }
	/** Transfer progress; None when the transfer has ended. */
	| { t: 'Transfer'; channel: ChannelNo; progress: TransferProgress | null }
	/** Whether a transfer can be cancelled now. */
	| { t: 'CanCancel'; channel: ChannelNo; can: boolean }
	/**
	 * The send queue of the connection of a channel changed (SendFileQueue): the names of
	 * the files, the one being sent first until it is done. `waiting` of them are not being
	 * sent yet (WaitingCount).
	 */
	| { t: 'SendQueue'; channel: ChannelNo; files: string[]; waiting: number }
	/**
	 * A disconnect asked for again (the second level): the sound of
	 * the disconnect once more; the first level shows as `ConnStatus::Disconnecting`.
	 */
	| { t: 'DisconnectAgain'; channel: ChannelNo }
	/** The number of connection channels changed. */
	| { t: 'Channels'; count: number }
	/** A message for the user in a message box, e.g. why a UI frame was not sent. */
	| { t: 'Message'; text: string }
	/**
	 * All stations of the station database: the first state of the program's copy, sent
	 * when the core starts (if there are any).
	 */
	| { t: 'Stations'; stations: Station[] }
	/** The answer to `Command::ListHardware`. */
	| { t: 'Hardware'; request: RequestId; hardware: Hardware }
	/** The answer to `Command::SerialPorts`: as `Hardware::serial_ports`. */
	| { t: 'SerialPorts'; request: RequestId; ports: string[] }
	/**
	 * The station database could not be written to its file: why. Tried again with the
	 * next change.
	 */
	| { t: 'StationsNotSaved'; error: string }
	/**
	 * A station of the station database has changed (by the core, or by
	 * `Command::PutStation`/`Command::DeleteStation`): as it is now, None: deleted.
	 */
	| { t: 'Station'; call: string; station: Station | null }
	/**
	 * The answer to `Command::ListClients`, `Command::AddClient` and
	 * `Command::RemoveClient`: the clients now; `key`, the text of the key of a client just
	 * added; `error`, why the command could not be done (empty: done).
	 */
	| {
			t: 'Clients';
			request: RequestId;
			clients: RemoteClient[];
			key?: string | null;
			error?: string;
			/** The core's link to a relay (None: a core without one). */
			relay?: RelayInfo | null;
			/**
			 * How other computers reach the core directly (None: an older core, whose address
			 * changes from its next start).
			 */
			reach?: Reach | null;
	  }
	/**
	 * The answer to a piece of `Command::Upload`: `path`, where the file is on the core's
	 * computer once the last piece is written; `error`, why it was not (the upload ends).
	 */
	| { t: 'Uploaded'; request: RequestId; path?: string; error?: string }
	/**
	 * The answer to `Command::ListFolder`: the folder as the core names it (its full path,
	 * empty for the places) and what is in it, folders first.
	 */
	| { t: 'Folder'; request: RequestId; path: string; entries: FolderEntry[]; error?: string }
	/**
	 * The answer to `Command::Download`: `data` from `offset` of the file `path` of `size`
	 * bytes (empty at its end).
	 */
	| {
			t: 'Downloaded';
			request: RequestId;
			path: string;
			offset: number;
			size: number;
			data: Uint8Array;
			error?: string;
	  }
	/**
	 * The first event of a connection: the run of the core (a number new at each start of
	 * the core) that `Command::Resume` names.
	 */
	| { t: 'Session'; run: number }
	/**
	 * The answer to `Command::Resume`: `complete`, every event since was told again;
	 * else some were not kept and the client asks for the state anew.
	 */
	| { t: 'Resumed'; complete: boolean }
	/**
	 * The answer to a `Command::ChangeStation` that came too late: the station had been
	 * changed since; as it is now (None: deleted).
	 */
	| { t: 'StationRefused'; request: RequestId; call: string; station: Station | null }
	/**
	 * The answer to a `Command::ChangeStation` that was taken (from 4.0.4036; an older core
	 * answers only a refusal).
	 */
	| { t: 'StationChanged'; request: RequestId }
	/**
	 * A hook asks for the sound of `event` with the station `call` (a transfer, `//ring`, a
	 * PGP check); the program plays it by its own sound settings. The sounds that go with
	 * the other events (connects, received text) are the program's business.
	 */
	| { t: 'Sound'; event: SoundEvent; call: string | null }
	/** Answer to `Command::JournalPage`: lines of the journal, oldest first. */
	| { t: 'JournalPage'; request: RequestId; channel: Console; lines: JournalLine[] }
	/** Answer to `Command::Snapshot`. */
	| { t: 'Snapshot'; request: RequestId; snapshot: Snapshot }
	/** An error the program logs and does not show (a journal file that could not be made). */
	| { t: 'LogError'; text: string }
	/** The links kept by `Command::Shutdown`. */
	| { t: 'LinksSaved'; links: SavedLink[] }
	/**
	 * The core has ended; no more events follow. `restart`: it comes back (updated, or
	 * stopped by its service manager or a signal): its windows connect again instead of
	 * closing. Not sent when false (a core of before reads the same bytes).
	 */
	| { t: 'Stopped'; restart?: boolean }
	/**
	 * A message of a core in a process of its own for the user (its station database could
	 * not be checked at its start): the window shows it.
	 */
	| { t: 'Report'; text: string }
	/**
	 * Answer to `Command::CoreSettings`: the text of the core's settings file; empty if it
	 * could not be read. `device_numbers`: the port of each device of the settings as a
	 * window last told them (`Command::DeviceNumbers`); None: numbered by their place.
	 * `folders`: what empty folders in them mean (None: a core before 4.0.4044).
	 */
	| {
			t: 'CoreSettings';
			request: RequestId;
			settings: string;
			device_numbers?: (PortId | null)[] | null;
			folders?: DefaultFolders | null;
	  }
	/**
	 * A change of the core's settings (`Command::PutCoreSettings`) made from settings that
	 * `by` (a client, or the settings file) has changed since: not written. The settings
	 * now, the ports of the devices as with `Event::CoreSettings`; only to the window that
	 * made the change.
	 */
	| {
			t: 'CoreSettingsRefused';
			by: string;
			settings: string;
			device_numbers: (PortId | null)[] | null;
	  }
	/**
	 * Another window has changed the core's settings (`Command::PutCoreSettings`): the
	 * settings now, the ports of the devices as with `Event::CoreSettings`.
	 */
	| { t: 'CoreSettingsChanged'; settings: string; device_numbers: (PortId | null)[] | null }
	/**
	 * Another window (on the computer `by`, as its Hello names it) sent text in channel
	 * `channel`: told to the other windows before the echo, which they show (K-14).
	 */
	| { t: 'SentBy'; channel: Console; by: string }
	/**
	 * A client on another computer (`by`, its key name and address) asked the core, which
	 * runs without a service to start it again, to update to `version`: the window on the
	 * core's computer updates the program as Help › Check for Updates does, after a notice,
	 * and starts again with the new core (from 4.0.4040, beyond protocol version 2).
	 */
	| { t: 'UpdateProgram'; version: string; by: string }
	/**
	 * How the core runs: told to each client when it connects and whenever it changes (from
	 * 4.0.4040, beyond protocol version 2).
	 */
	| {
			t: 'CoreState';
			run: CoreRun;
			/** How long the core has been running, in seconds, when this was told. */
			up: number;
			/** The clients connected now (windows, apps), the one told included. */
			clients: number;
			/** How other computers reach it directly. */
			reach?: Reach | null;
			/** Its link to a relay (None: none set). */
			relay?: RelayInfo | null;
	  }
	/**
	 * The answer to `Command::TextKeys`: the keys (1 to 9, 0, in that order) whose text
	 * block is not empty for the connection of the channel; none without a connection (from
	 * 4.0.4041, beyond protocol version 2).
	 */
	| { t: 'TextKeys'; request: RequestId; channel: ChannelNo; keys: number[] }
	/**
	 * The station of channel `channel` sent an error report on the file `name`, sent to it
	 * with 7Plus: the core has written the correction file `file` (a path on its computer) with
	 * the `lines` it asks for. The window asks whether to send it, as text
	 * (`Command::SendFile`) (from 4.0.4049, beyond protocol version 2).
	 */
	| { t: 'CorrectionFile'; channel: ChannelNo; name: string; lines: number; file: string }
	/**
	 * Answer to `Command::LentPorts` (from 4.0.4060, as those that follow beyond protocol
	 * version 2).
	 */
	| { t: 'LentPorts'; request: RequestId; ports: LentPort[] }
	/**
	 * Answer to `Command::OtherPorts`; `error`: why the other Paxon does not tell (empty: it
	 * has).
	 */
	| { t: 'OtherPorts'; request: RequestId; ports: LentPort[]; error?: string }
	/**
	 * Answer to `Command::BorrowPort`: the number of the loan, or why there is none.
	 * `LoanEvent::Ready` or `LoanEvent::Lost` follows a loan at once. `calibration`: how the
	 * device is calibrated (`LoanCommand::Calibrate`, `LoanCommand::TestSignal`).
	 */
	| {
			t: 'PortBorrowed';
			request: RequestId;
			loan?: number | null;
			refused?: LoanRefusal | null;
			calibration?: Calibration;
	  }
	/** From the borrowed port `loan`, for its borrower alone. */
	| { t: 'Loan'; loan: number; what: LoanEvent }
	/** An event of a newer core that this client does not know; ignored. */
	| { t: 'Unknown' };

/** State of a device, as the device list shows it. */
export type DeviceStatus = 'Ready' | 'Init' | 'Error' | 'Inactive';

/** What an opened port tells about itself. */
export interface PortInfo {
	/** Shown in the connect dialog ("AXUDP host:10093", "AXUDP" and the name of a named device). */
	name: string;
	/**
	 * Stored in settings (UI port, connect history); must stay the same when ports are added,
	 * removed or moved ("AXUDP10093").
	 */
	id: string;
	/** Text of the ready status ("host:10093"). */
	ready_text: string;
	/**
	 * The port of another Paxon: how the device there is calibrated (from 4.0.4060); of one's
	 * own devices the settings tell it.
	 */
	calibration?: Calibration;
}

/** A radio port of the device, offered for connects and UI frames. */
export interface RadioPort {
	/** "TNC3 Port 1", "PTC-II PACTOR" */
	name: string;
	handle: RadioId;
	/** Stored (UI channel, connect history): "HM31". */
	id: string;
}

/** Kind of console output; decides the colour. */
export type OutputKind =
	/** Text of the other station. */
	| 'Received'
	/** Echo of sent text. */
	| 'Sent'
	/** Connected, disconnected. */
	| 'Status'
	/** Messages of the program (prompts, transfers). */
	| 'Info'
	/** Monitor header of a received frame. */
	| 'MonitorRx'
	/** Monitor header of a sent frame. */
	| 'MonitorTx'
	/** Monitor: the content of a frame. */
	| 'MonitorText'
	/** Monitor: local events of a TNC (init answers, Pactor commands). */
	| 'MonitorLocal';

/** What a status line on a console reports (`Event::LineMark`). */
export type LineMark = 'Connected' | 'Disconnected';

/** What a channel shows about its connection (button caption and hint, status bar). */
export interface ChannelInfo {
	channel: ChannelNo;
	status: ConnStatus;
	port: PortId;
	my_call: string;
	/** The other station (changes with connects through digipeaters). */
	call: string;
	digis: string;
	station_type: StationType;
	outgoing: boolean;
	/** Own text is shown in the console. */
	local_echo: boolean;
	/** The link runs on the Pactor port of a PTC. */
	pactor: boolean;
	/**
	 * The other station's protocol for files: set by `//binmode`, or DIDADIT when its SID
	 * offers it; the send dialog starts with it. None: not known yet.
	 */
	bin_mode: BinaryProtocol | null;
	charset: Charset;
}

/** Layer 2 state of a connection for the status bar. */
export interface LinkStatus {
	flags: LinkFlags;
	/** Frames not yet acknowledged or waiting. */
	unack: number;
	tries: number;
	/** T1 in seconds; 0 stands for DAMA (the link sends only when the master polls). */
	frack: number | null;
	max_frame: number | null;
}

/** The figures of the link of a connection for the link inspector (`Command::LinkStats`). */
export interface LinkStats {
	/** The layer 2 state as the status bar shows it; None before the link reports one. */
	status: LinkStatus | null;
	/** Bytes of data received from the link and handed to it since the connect. */
	rx_bytes: number;
	tx_bytes: number;
	/**
	 * What Paxon's own AX.25 layer knows of the link (frame ports); None on a link port,
	 * whose layer 2 is in the device.
	 */
	l2: L2Stats | null;
}

/** What the soundmodem hears, and what came of it since the device started. */
export interface SignalStats {
	/**
	 * The peak of the recording in the last moment, in dB below the end of the sound card's
	 * range: 0 at most, -99 for silence.
	 */
	level: number;
	/** It was too strong for the sound card. */
	clipped: boolean;
	/** The modem hears a signal of its mode (DCD). */
	dcd: boolean;
	/** Frames received, the corrected ones included. */
	frames: number;
	/** Frames only FX.25 or IL2P got whole. */
	corrected: number;
	/** Frames damaged on the air: known by their addresses, but lost. */
	damaged: number;
	/** The last frame received. */
	last: HeardFrame | null;
	/**
	 * The bit errors of the test signal (`TestSignal::BitErrors`) of another station that is
	 * or was last on the channel.
	 */
	bit_errors?: BitErrors | null;
}

/** The transceiver of a port (`Event::RadioState`). */
export interface PortRadio {
	/** What its settings set on it. */
	setting?: RadioSetting;
	/** How it stands; None: its port does not run, or it has not told yet. */
	state?: RadioState | null;
	/**
	 * The other stations of the links on the port, those of the node and of other programs
	 * among them.
	 */
	links?: string[];
	/** The links end, then the transceiver is set (`Command::SetRadio`). */
	ending?: boolean;
}

/** Why a connect was not started. */
export type ConnectError =
	/** Invalid call or path. */
	| 'Unknown'
	/** No such port. */
	| 'NoDevice'
	| 'ChannelAlreadyConnected'
	/** Links exist with every SSID of the own call. */
	| 'NoSsid'
	/** The port is not open. */
	| 'DeviceError'
	| 'NoFreeChannel'
	/** The device did not answer in time (link ports). */
	| 'DeviceTimeout'
	/** Pactor and packet are not possible at once (PTC). */
	| 'NotSimultaneous';

/** A point of the check of a port (`Event::PortCheck`). */
export interface PortPoint {
	verdict: Verdict;
	finding: PortFinding;
}

/** The modem at one moment. */
export interface ModemView {
	stage?: ModemStage;
	/** The bandwidth, as the modem names it. */
	width?: string;
	my_call?: string;
	/** The other station and the digipeaters. */
	path?: string;
	/** The transmitter is on. */
	sends?: boolean;
	/** Somebody else is on the air. */
	hears?: boolean;
	/** The level of the last frames sent and heard; None: no frame yet. */
	sent?: ModemLevel | null;
	heard?: ModemLevel | null;
	/** The signal to noise ratio of what was heard last, in dB (on HF in 2500 Hz). */
	snr?: number | null;
	/** By how much the other station is too high, in Hz; None: the modem does not measure it. */
	offset?: number | null;
	/** The peak of the recording in the last moment, as `SignalStats::level`. */
	input?: number;
	clipped?: boolean;
	/** Bytes not with the other side yet. */
	waiting?: number;
	/** What the link has brought, in bytes, and how long there is one, in seconds. */
	bytes_sent?: number;
	bytes_heard?: number;
	seconds?: number;
	/** Frames heard since the device started, and those that could not be read. */
	frames?: number;
	damaged?: number;
	/**
	 * The spectrum of the recording from 0 Hz to `top`, in steps of half a dB: 255 is the end
	 * of the sound card's range.
	 */
	top?: number;
	spectrum?: number[];
	/**
	 * The points of the last frame heard; those sent have a mean power of `ModemView::ONE`
	 * squared.
	 */
	points?: number[][];
}

/** Lines of the spectrum of a recording, about ten a second. */
export interface Waterfall {
	/**
	 * The number of the line after the last one here: they are counted from the start of the
	 * device.
	 */
	next?: number;
	/** The end of a line in Hz; it begins at 0. */
	top?: number;
	/** The values of a line. */
	width?: number;
	/** Where the signal of the modem lies, in Hz: its two tones, or the outer ones of several. */
	marks?: number[];
	/**
	 * The lines one after the other, the oldest first, in steps of half a dB: 255 is the end of
	 * the sound card's range.
	 */
	lines?: Uint8Array;
}

/** A station heard on a radio channel (`Event::Heard`). */
export interface HeardStation {
	call: string;
	port: PortId;
	/** The radio port of a device with several, as its monitor numbers them; else 0. */
	radio: number;
	/** The seconds since it was heard last. */
	ago: number;
	/** The digipeaters it came through, in their order; empty: heard directly. */
	via: string[];
	/** Frames heard of it, the repeated ones too. */
	frames: number;
	/** How its last frame came in, where the modem tells (the soundmodem, a receiver on AXUDP). */
	signal: HeardSignal | null;
}

/** A frame of a radio channel for a recording (`Event::Frames`). */
export interface RecordedFrame {
	port: PortId;
	/** The radio port of a device with several, as its monitor numbers them; else 0. */
	radio: number;
	/** Sent by this station, as far as the device tells. */
	sent: boolean;
	/** When, in milliseconds since 1970 (UTC). */
	at: number;
	/**
	 * The AX.25 frame without flags and checksum; of a device with a layer 2 of its own put
	 * together from what its monitor reports.
	 */
	data: Uint8Array;
}

/** The beacon that repeats (`Event::Beacon`). */
export interface BeaconState {
	beacon: Beacon;
	/** The seconds until it goes out next, when this was told. */
	next: number;
	/** It is due, but its radio channel is not ready: it goes out once that is. */
	waiting: boolean;
	/** How often it went out since it was started. */
	sent: number;
}

/** A beacon of the core as it runs (`Event::Beacons`). */
export interface BeaconInfo {
	/** Names it in `Command::PutBeacon` while the core runs. */
	id: number;
	beacon: BeaconSettings;
	/** The seconds until it goes out next, when this was told; None: it is switched off. */
	next: number | null;
	/** The seconds since it went out last; None: not yet since the start of the core. */
	last: number | null;
	/**
	 * It is due, but its radio channel is not ready, or PaxNet does not run: it goes out once
	 * that has changed.
	 */
	waiting: boolean;
	/** It was not sent the last time: this file it names was not there. */
	missing: string | null;
	/** How often it went out since the core was started. */
	sent: number;
}

/** How a server for other programs stands (`Event::ProgramServers`). */
export interface ProgramServerState {
	/** Where it is to listen ("127.0.0.1:8001"); empty: it is off. */
	listen: string;
	listening: boolean;
	/** Why it does not, as the system says; it tries again. */
	error: string;
	/** It does not, since a device of the core connects to this port (Direwolf, AGWPE). */
	device_port: boolean;
	programs: ConnectedProgram[];
	/** The names of its radio channels in the order of their numbers, the first one 0. */
	radios: string[];
}

/** What the node (PaxNet) knows and who uses it (`Event::NodeState`). */
export interface NodeState {
	/** The call it names itself with; empty: it does not run. */
	call: string;
	/** Seconds since it was started. */
	uptime: number;
	neighbours: NodeNeighbour[];
	destinations: NodeDestination[];
	visitors: NodeVisitor[];
	/** None: it has no mailbox, or one whose messages cannot be read. */
	mailbox?: NodeMailbox | null;
}

/** Why a link ended. */
export type DisconnectReason =
	/** DISCONNECTED fm, LINK RESET */
	| 'Normal'
	/** BUSY fm */
	| 'Busy'
	/** LINK FAILURE, or the TNC no longer has the link */
	| 'LinkFailure';

/** Progress of a transfer (set by a `Protocol`). */
export interface TransferProgress {
	file_name: string;
	percent: number;
	bytes: number;
	/** Size of the file; 0 while not known. */
	total: number;
	/** Effective baud rate in bit/s; 0 while not known. */
	baud: number;
	/** The file is being prepared (its checksum computed) and nothing has gone out yet. */
	preparing: boolean;
}

/**
 * The devices of the core's computer the settings of a device can choose from
 * (`Command::ListHardware`, `DeviceFactory::hardware`).
 */
export interface Hardware {
	/** Serial ports by name ("COM3", "/dev/ttyUSB0"). */
	serial_ports: string[];
	/** AATiS USB modems. */
	modems: string[];
	/** Sound cards for recording and playing (the soundmodem). */
	sound_inputs: string[];
	sound_outputs: string[];
	/**
	 * Always empty: the AX.25 interfaces of the Linux kernel, for a device there was up to
	 * 4.0.4048. A window or an app of protocol version 2 does not read the message without
	 * it; it goes with the next version.
	 */
	interfaces: Interface[];
	/**
	 * The operating system of the core's computer as Rust names it
	 * (`std::env::consts::OS`: "windows", "linux", "macos"): which kinds of device it can
	 * run and how it names serial ports. Empty: a core of before that did not tell it.
	 */
	system?: string;
	/** The core keys the soundmodem over CI-V too (`config::SoundmodemSettings::civ`). */
	civ_ptt?: boolean;
	/**
	 * The core uses the channel of the sound card a soundmodem is set to
	 * (`config::SoundmodemSettings::input_channel`).
	 */
	sound_channels?: boolean;
	/**
	 * The core sends the tones of a soundmodem at different levels
	 * (`config::SoundmodemSettings::emphasis`).
	 */
	sound_emphasis?: boolean;
	/** The core's soundmodem has Robust Packet (`config::is_robust`). */
	robust_packet?: boolean;
	/**
	 * The users of the core's access over AXUDP can log in
	 * (`config::AxudpUsersSettings::login`).
	 */
	user_login?: boolean;
	/**
	 * USB sound chips of the CM108 family, which key the transmitter. Empty from a core of
	 * before too, which did not tell them.
	 */
	cm108?: string[];
	/** The extensions in the core's folder for them, those that cannot be used too. */
	extensions?: ExtensionInfo[];
}

/** A client with a key of its own (`Event::Clients`). */
export interface RemoteClient {
	name: string;
	/** When its key was made (as the core wrote it down). */
	created: string;
	/** When it last connected (RFC 3339, UTC); empty: never, or an older core. */
	last?: string;
	/** Connected now. */
	connected?: boolean;
}

/** The core's link to a relay (`Event::Clients`). */
export interface RelayInfo {
	/** The relay's address as set; empty: off. */
	url: string;
	/** The core's ID at the relay; empty: none yet (made when the relay is first used). */
	core_id?: string;
	/** Logged in at the relay. */
	online?: boolean;
	/** Why the last attempt failed. */
	error?: string;
	/** The relay passes notifications on (`Command::SetPush`). */
	push?: boolean;
}

/** How other computers reach the core directly, not through a relay (`Event::Clients`). */
export interface Reach {
	/**
	 * The address set for other computers (`general.listen` with its port, "0.0.0.0:7040");
	 * empty: this computer only.
	 */
	listen?: string;
	/** Listening there now. */
	listening?: boolean;
	/** Why it does not (it tries again a while later). */
	error?: string;
	/** The addresses of the core's computer at which others reach it ("192.168.0.34"). */
	addresses?: string[];
	/** The port it listens on (0: none). */
	port?: number;
	/** Given on the core's command line (`--listen`): the setting does not change it. */
	fixed?: boolean;
}

/** A file or folder on the core's computer (`Event::Folder`). */
export interface FolderEntry {
	name: string;
	/** A folder (else a file). */
	folder?: boolean;
	size?: number;
	/** Last changed, `YYYY-MM-DD HH:MM` local time of the core (empty: not known). */
	modified?: string;
}

/**
 * A line of the journal of a console: the text between two line breaks, as the core wrote it
 * (`Event::Output`, `Event::LineMark`, `Event::BoxListLine`). The console wraps it to
 * its width.
 */
export interface JournalLine {
	/** The number of the line, counting all lines of the channel's journal. */
	no: number;
	/** The text, in the pieces it was written in. */
	runs: JournalRun[];
	/**
	 * When the line was ended (seconds since 1970, UTC); None: the last line, open, the
	 * cursor on it.
	 */
	end: number | null;
	/** The line starts a status line of this kind. */
	mark: LineMark | null;
	/** The line is a line of a mailbox's message list. */
	list: boolean;
}

/**
 * What `Event::Snapshot` tells: the state of the core without the journals of the
 * consoles (those come page by page, `Command::JournalPage`).
 */
export interface Snapshot {
	settings: Settings;
	/** Counts the changes of the settings (`Command::Settings`). */
	revision: number;
	/** The ports, by number. */
	ports: PortSnapshot[];
	/** The connection channels, channel 1 first (the monitor has none). */
	channels: ChannelSnapshot[];
	/**
	 * All stations of the station database, as `Event::Stations` tells them at the
	 * start: for a client that comes later (None: a core before 4.0.4036).
	 */
	stations?: Station[] | null;
	/** The beacons (`Event::Beacons`); None: a core that knows only one. */
	beacons?: BeaconInfo[] | null;
	/**
	 * The first beacon that repeats, for clients that know only one
	 * (`Event::Beacon`); None: none, or an older core.
	 */
	beacon?: BeaconState | null;
}

/**
 * The folders on the core's computer that empty folders in its settings mean, as the core
 * works them out there (a client on another computer cannot).
 */
export interface DefaultFolders {
	/** Received files. */
	receive: string;
	/** The root of the remote file commands. */
	remote: string;
}

/** How the core runs (`Event::CoreState`). */
export type CoreRun =
	/** Started by a window, it ends after the last one has gone. */
	| 'window'
	/** It goes on running without a window (started by hand, or kept running). */
	| 'background'
	/** As a service of the system or of the user. */
	| 'service';

/**
 * A port of this core that is lent (`Event::LentPorts`): another Paxon can use it as a device
 * of its own.
 */
export interface LentPort {
	/** Its name in settings (`PortInfo::node_id`), by which it is borrowed. */
	id: string;
	/** As the lists show it. */
	name: string;
	/** Who uses it now: the name of the key; empty: nobody. */
	by?: string;
}

/** Why a port cannot be borrowed (`Event::PortBorrowed`). */
export type LoanRefusal =
	/** There is no such port. */
	| 'UnknownPort'
	/** It is not lent (any more). */
	| 'NotLent'
	/** Another Paxon uses it, with the key `by`. */
	| { InUse: { by: string } };

/** How a device can be calibrated, for the window that offers it. */
export interface Calibration {
	/** Its TNC calibrates by itself for a time. */
	tnc?: boolean;
	/** The test signals it sends. */
	signals?: TestSignal[];
}

/** What comes from a borrowed port (`Event::Loan`). */
export type LoanEvent =
	/** A received frame. */
	| { Frame: { frame: RawFrame } }
	/** As `PortSink::waiting`. */
	| { Waiting: { on: boolean } }
	/** As `PortSink::signal`. */
	| { Signal: { stats: SignalStats } }
	/** As `PortSink::heard`. */
	| { Heard: { frame: HeardFrame } }
	/** The device there does not work, with what it says; it may come back. */
	| { Lost: { text: string } }
	/** It works (again). */
	| 'Ready'
	/** The loan has ended. */
	| { Ended: { why: LoanEnd } };

/** State of a connection. */
export type ConnStatus = 'Disconnected' | 'Disconnecting' | 'Connecting' | 'Connected';

/** The state of a link as the status bar shows it. */
export interface LinkFlags {
	phase: LinkPhase;
	/** The own side is busy. */
	busy: boolean;
	/** The other station is busy. */
	remote_busy: boolean;
}

/** The figures of Paxon's own AX.25 layer for a link (see `ax25::LinkInfo`). */
export interface L2Stats {
	/** Smoothed round trip time and T1, in ms. */
	srtt: number;
	t1: number;
	/** I frames sent (the repeated ones included), sent again, received in sequence. */
	i_sent: number;
	i_resent: number;
	i_received: number;
	/** REJ and SREJ frames received. */
	rejects: number;
	/** The other station is a DAMA master. */
	dama: boolean;
}

/** How a frame came in. */
export interface HeardFrame {
	/** The callsign of the station heard: the last digipeater, else the source. */
	from: string;
	/** As `SignalStats::level`, while it came. */
	level: number;
	clipped: boolean;
	/** How clean its bits were, in percent. */
	quality: number;
	/** The bytes the error correction has corrected. */
	corrected: number;
}

/** The bit errors of a test signal received. */
export interface BitErrors {
	/** The bits since it came, and how many of them were wrong. */
	bits: number;
	errors: number;
	/** Those of about the last second. */
	last_bits: number;
	last_errors: number;
}

/** How a transceiver stands. */
export interface RadioState {
	/** What it is to have: what follows is about that. */
	wanted?: RadioSetting;
	/** It answers. */
	here?: boolean;
	/**
	 * What it reports; what it has not reported is 0. It does not report its power: that is the
	 * one last set on it.
	 */
	reported?: RadioSetting;
	/** It has what is wanted. */
	settled?: boolean;
	/** It was told several times what is wanted and reports something else, or it cannot be told. */
	refused?: boolean;
	/** The strength of what it receives, 0 to 63. */
	s_meter?: number;
	/** It hears a signal. */
	dcd?: boolean;
	/** It has frames that are not sent yet. */
	sending?: boolean;
}

/** What a point of a check means. */
export type Verdict =
	| 'good'
	| 'bad'
	/** It cannot be told (yet). */
	| 'unknown';

/**
 * What the check of a port has found. First comes the device: `Self::Off` to
 * `Self::Works`.
 */
export type PortFinding =
	/** The core has no such port: its device is switched off. */
	| 'Off'
	/** The device is still being opened. */
	| 'Opening'
	/** It does not work, with what it says. */
	| { Failed: { text: string } }
	/** The interface or sound card is open. */
	| 'Works'
	| 'TncAnswers'
	| 'TncSilent'
	/** A TNC that never says whether it is there (KISS), and nothing has been heard yet. */
	| 'TncUnknown'
	/** The sound card hands over nothing. */
	| 'NoSound'
	/** It hands over nothing but silence. */
	| 'Silence'
	/** The recording is too strong for the sound card. */
	| 'Overdriven'
	/** The level of the last frame in dB, as `SignalStats::level`. */
	| { LevelGood: { level: number } }
	| { LevelLow: { level: number } }
	/** No frame yet to judge the level by; the peak of the last minute. */
	| { LevelUnknown: { level: number } }
	/** The channel gets free. */
	| 'ChannelGood'
	/** It has been busy for so long without a break. */
	| { ChannelBusy: { minutes: number } }
	/** So many stations were heard in the last `minutes` (60, less after the start). */
	| { Heard: { stations: number; minutes: number } }
	| { HeardNothing: { minutes: number } }
	/** So many percent of the `frames` that came were damaged. */
	| { Damaged: { percent: number; frames: number } }
	/** Too few frames to say how many are damaged. */
	| { DamagedUnknown: { frames: number } }
	/**
	 * The longest transmission of a connection: `frames` full frames take `ms` at `rate`
	 * bit/s, and `tx_delay` ms come before them if these settings set it.
	 */
	| { AirTimeGood: { rate: number; frames: number; ms: number; tx_delay: number | null } }
	/** It takes too long. */
	| { AirTimeLong: { rate: number; frames: number; ms: number } }
	/** Keying the transmitter takes longer than the frames. */
	| { TxDelayLong: { rate: number; frames: number; ms: number; tx_delay: number } }
	/** The speed on the air is not known yet. */
	| 'AirTimeUnknown';

/** How far the link of the modem is. */
export type ModemStage =
	/** The sound card or the PTT cannot be used. */
	| 'closed'
	/** There is none. */
	| 'free'
	/** The call waits until nobody is on the air. */
	| 'waiting'
	| 'calling'
	| 'linked'
	| 'ending';

/** A level of the modem and its bits per second. */
export interface ModemLevel {
	level: number;
	rate: number;
}

/** As `HeardFrame` tells it. */
export interface HeardSignal {
	/** In dB below the end of the sound card's range; of other receivers their field strength. */
	level: number;
	/** In percent; 0: not told. */
	quality: number;
}

/** A program connected to a server (`ProgramServerState`). */
export interface ConnectedProgram {
	/** "127.0.0.1:50123" */
	address: string;
	/** Its connections with stations, who has called first: "DL1ABC-7 > DB0ABC". */
	links: string[];
}

/** A node or station next to the node. */
export interface NodeNeighbour {
	/** The port (`PortId`) its link is on. */
	port: number;
	/** The radio port of a device with layer 2 of its own. */
	radio?: RadioId | null;
	call: string;
	net: NodeNet;
	state: NodeLinkState;
	/** The time of the link as the node measures it and as the neighbour does, in 100 ms. */
	own: number | null;
	other: number | null;
	/** What the link costs, as `NodeDestination::cost`. */
	cost: number | null;
	/** Destinations it has told of. */
	destinations: number;
}

/** A destination the node knows a way to. */
export interface NodeDestination {
	/** With its lowest SSID. */
	call: string;
	/** Its highest SSID. */
	high: number;
	/** Its name in NET/ROM; empty: none. */
	alias: string;
	net: NodeNet;
	/** In 100 ms; with `NodeNet::NetRom` the quality, 255 the best. */
	cost: number;
	/** The neighbour the way goes through. */
	via: string;
}

/** A station connected to the node or through it. */
export interface NodeVisitor {
	/** A number of the core's for `Command::NodeDisconnect`, below 2^53 (JavaScript). */
	link: number;
	/** The port (`PortId`) it comes in on; None: NET/ROM, or the operator of the program. */
	port: number | null;
	/** The radio port of a device with layer 2 of its own. */
	radio?: RadioId | null;
	call: string;
	/** Seconds since its connect. */
	since: number;
	/** The station it is connected to; empty: at the prompt. */
	to: string;
	/** The link to that station is up; at the prompt always. */
	up: boolean;
}

/** What the mailbox of the node has. */
export interface NodeMailbox {
	messages: number;
	/** Those to a callsign that have not been read. */
	unread: number;
	/** Bytes of all messages. */
	bytes: number;
}

/** An AX.25 interface of the Linux kernel (`Hardware::interfaces`). */
export interface Interface {
	/** "ax0" */
	name: string;
	/** Its call ("DB0XYZ-10"); `None` if it cannot be read. */
	call: string | null;
	mtu: number | null;
	up: boolean;
}

/** An extension of the core's computer (`Hardware::extensions`). */
export interface ExtensionInfo {
	/** The name of its folder (`config::AddonSettings::extension`). */
	id: string;
	/** What it is; None: it cannot be used. */
	description: Description | null;
	/** Why it cannot be used, in the core's language. */
	fault?: string;
}

/** Text of one kind written in one second, part of a `JournalLine`. */
export interface JournalRun {
	kind: OutputKind;
	/** Seconds since 1970, UTC. */
	time: number;
	text: string;
}

/** A port as its events last told it. */
export interface PortSnapshot {
	port: PortId;
	status: DeviceStatus;
	/** What the device says beyond its status (`Event::PortStatus`). */
	detail: string;
	info: PortInfo | null;
	/** The radio ports of a link port (`Event::RadioPorts`). */
	radio: RadioPorts | null;
}

/** A channel as its events last told it. */
export interface ChannelSnapshot {
	info: ChannelInfo;
	link: LinkStatus | null;
	transfer: TransferProgress | null;
	/** A transfer can be cancelled (`Event::CanCancel`). */
	can_cancel: boolean;
	/** The files of the send queue and how many of them wait (`Event::SendQueue`). */
	send_queue: string[];
	waiting: number;
	/** Kept for a connect being entered (`Command::Reserve`). */
	reserved: boolean;
}

/** Why a loan has ended (`LoanEvent::Ended`). */
export type LoanEnd =
	/** The owner has taken the port back. */
	| 'Returned'
	/** The device has gone there (removed, or started anew with other settings). */
	| 'Gone'
	/** The same key has borrowed it again. */
	| 'Replaced';

/** What a link is busy with besides sending and receiving, for the status bar. */
export type LinkPhase =
	| 'Normal'
	/** A frame reject is pending. */
	| 'FrameReject'
	/** A REJ has been sent. */
	| 'Reject'
	/** Waiting for an acknowledgement (polling). */
	| 'Polling';

/** A protocol between nodes. */
export type NodeNet =
	| 'FlexNet'
	| 'NetRom'
	/** NET/ROM with times measured in place of qualities. */
	| 'Inp3'
	/** None: a station the operator has entered. */
	| 'Local';

/** The link of the node to a neighbour. */
export type NodeLinkState =
	| 'Down'
	| 'Connecting'
	/** Set up, but the neighbour has not answered as a node yet. */
	| 'Waiting'
	| 'Up';

export interface Description {
	id: string;
	name: string;
	version: string;
	interface: number;
	kind: Kind;
	pings?: boolean;
	views?: boolean;
	digipeaters?: number;
	/**
	 * What the stored names of its radio channel begin with; the ID in capital letters without
	 * it.
	 */
	radio?: string | null;
	text: Text;
	setting?: Setting[];
}

/** What `Event::RadioPorts` told of a link port. */
export interface RadioPorts {
	device_name: string;
	version: string;
	ports: RadioPort[];
	pings?: boolean;
	views?: boolean;
}

/** What an extension is. */
export type Kind =
	/** A modem at the sound card with links of its own. */
	| 'modem'
	/** One of a later version. */
	| 'other';

/** A text in the languages of the program. */
export type Text = { [key: string]: string };

/** Something that can be set. */
export type Setting = { key: string; label: Text; default: string } & Value;

export type Value =
	| { type: 'choice'; choice: Choice[] }
	| { type: 'number'; min: number; max: number }
	/** "yes" or "no". */
	| { type: 'switch' }
	| {
			type: 'text';
			/** Characters at most. */
			max: number;
	  }
	/** One of a later version. */
	| { type: 'other' };

export interface Choice {
	value: string;
	label: Text;
	/** Stands below the settings while it is chosen. */
	hint?: Text | null;
	name?: string | null;
	radio?: string | null;
	pings?: boolean | null;
	digipeaters?: number | null;
}
