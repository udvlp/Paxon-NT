// The protocol of the Paxon relay: the constants and the types of the messages, generated from
// the Rust source by crates/proto-ts. Do not edit; rewritten by: PAXON_BLESS=1 cargo test -p
// proto-ts --test generated
//
// Each message is a CBOR map. An enum of the Rust side is a union tagged by the field `t` (or
// `type`), or a string where it has no data. A field with `?` may be missing (not written when
// empty, read with its default when missing); `| null` is a Rust Option, written as null.
// Integers stay below 2^53. A newer peer may send a `t` (or a name of an enum that has an
// Unknown variant) that is not listed here: it counts as Unknown and is passed over, as the
// Rust side does.

/**
 * The version of the relay's protocol; a peer names its own in its first message, the relay
 * its own in `FromRelay::Challenge`.
 */
export const VERSION = 1;
/** The longest binary message the relay passes on unless it is set up otherwise. */
export const MAX_FRAME = 65536;
/** The path of the core's control connection. */
export const CORE_PATH = '/core';
/** The path a client connects to, followed by the core ID. */
export const CONNECT_PATH = '/connect/';
/**
 * Close codes of the relay (WebSocket close frames).
 *
 * The other side of the session has gone.
 */
export const CLOSE_PEER_GONE = 4000;
/** Nothing passed for too long. */
export const CLOSE_IDLE = 4001;
/** The core's data for the day are used up. */
export const CLOSE_QUOTA = 4002;
/** The core no longer knows the client's ticket. */
export const CLOSE_REVOKED = 4003;
/** The core has logged in again on another control connection. */
export const CLOSE_REPLACED = 4004;
/** A message the relay did not expect. */
export const CLOSE_PROTOCOL = 4005;

/** The messages of the core and the clients to the relay. */
export type ToRelay =
	/** Core, control connection: its key, the challenge signed and its clients' tickets. */
	| {
			t: 'Login';
			version: number;
			key: Uint8Array;
			signature: Uint8Array;
			tickets: TicketHash[];
			/** The core's program (None: not told, before 4.0.4070). */
			program?: Program | null;
	  }
	/** Core, control connection: the tickets now (all of them). */
	| { t: 'Tickets'; tickets: TicketHash[] }
	/** Core, data connection: takes the session of the path. */
	| { t: 'Accept'; version: number; key: Uint8Array; signature: Uint8Array }
	/** Client: asks for the core of the path. */
	| {
			t: 'Connect';
			version: number;
			ticket: Ticket;
			/** The client's program (None: not told, before 4.0.4070). */
			program?: Program | null;
	  }
	/**
	 * Core, control connection: a notification for the app of a client that is not
	 * connected, only to a relay that names `push` in `FromRelay::LoggedIn`. `platform`:
	 * "android" or "ios"; `token`: the device at the push service; `payload`: the content,
	 * encrypted for the app (at most `MAX_PUSH` bytes).
	 */
	| { t: 'Notify'; platform: string; token: string; payload: Uint8Array }
	/** A message of a newer peer. */
	| { t: 'Unknown' };

/** SHA-256 of a `Ticket`: the relay knows only these. */
export type TicketHash = Uint8Array;

/** The program of a core or client, as it names itself. */
export interface Program {
	/** "Paxon NT" */
	name: string;
	/** "4.0.4070" */
	version: string;
	/** Only a release build has one. */
	seal?: Seal | null;
}

/**
 * What a client shows the relay to reach its core: `HMAC-SHA256(client key,
 * "paxon-relay-ticket")`. It tells nothing about the key itself.
 */
export type Ticket = Uint8Array;

/**
 * `HMAC-SHA256(build key, "paxon-relay program\0" | "login\0" key nonce or "connect\0" core
 * ticket | length of the name (u32 BE), name, version)`.
 */
export type Seal = Uint8Array;

/** The relay's messages to the core and the clients. */
export type FromRelay =
	/** To the core, first on each of its connections: the relay's version and what to sign. */
	| { t: 'Challenge'; version: number; nonce: Uint8Array }
	/**
	 * To the core: the login holds. `push`: the relay passes notifications on
	 * (`ToRelay::Notify`; not sent when false, a relay of before sends the same bytes).
	 */
	| { t: 'LoggedIn'; max_frame: number; push?: boolean }
	/**
	 * To the core: the push service no longer knows the device `token` (the app is gone);
	 * the core forgets it.
	 */
	| { t: 'PushGone'; token: string }
	/** To the core: a client waits; open a data connection for `session`. */
	| { t: 'Incoming'; session: SessionId }
	/** To both sides of a session: from now on everything passes through. */
	| { t: 'Ready'; max_frame: number }
	/** The connection is refused; the relay closes it. */
	| { t: 'Refused'; reason: RefusalReason }
	/** A message of a newer relay. */
	| { t: 'Unknown' };

/** A session at the relay: 16 random bytes, 26 characters of Base32 in the path. */
export type SessionId = Uint8Array;

/** Why the relay refuses a connection. */
export type RefusalReason =
	/** The peer's protocol version is not served. */
	| 'version'
	/** The core is not logged in, or did not take the session in time. */
	| 'unreachable'
	/** The core does not know the client's ticket. */
	| 'ticket'
	/** The core has as many sessions as it may. */
	| 'busy'
	/**
	 * A limit of the relay: too many attempts or logins from the address, the core's data for
	 * the day, the number of tickets.
	 */
	| 'limit'
	/** The signature does not fit the key or the challenge. */
	| 'signature'
	/** The session is unknown, already taken or belongs to another core. */
	| 'session'
	/** An unexpected or unreadable message. */
	| 'protocol'
	/** A reason of a newer relay. */
	| 'unknown';
