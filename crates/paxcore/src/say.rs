//! The texts the core writes itself: the lines of a connect and its end, APRS in plain text,
//! messages on the console and what goes to a station refused for lack of a channel. They go
//! into the journal and on the air, so they are worded in the core's language; the program
//! words them ([`crate::Extensions::say`]). Without it they come in German, the program's
//! source language (`Display`).

use std::fmt;

use crate::api::DisconnectReason;
use crate::ext::PasswordError;

/// A text of the core; the program words it ([`crate::Extensions::say`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Say {
    /// "DG1FAZ: Verbunden mit DB0ABC".
    Connected {
        my_call: String,
        call: String,
    },
    /// After [`Say::Connected`]: the digipeaters.
    ConnectedVia(String),
    /// "DG1FAZ: Getrennt von DB0ABC (via DB0XY)": `call` with its digipeaters
    /// ([`Say::DisconnectedVia`]).
    Disconnected {
        my_call: String,
        call: String,
        reason: DisconnectReason,
    },
    /// After the call of [`Say::Disconnected`]: the digipeaters.
    DisconnectedVia(String),
    /// Remote commands are not evaluated (`//` typed on a connection without them).
    NoRemote,
    /// `//COMP`: the compression has been switched on or off.
    Compression(bool),
    NoUiDestination,
    NoUiMyCall,
    NoUiPort,
    /// The radio channel chosen for UI frames (its ID) is not there or not ready.
    UiPortGone(String),
    /// A beacon names a file that is not there.
    NoBeaconFile(String),
    /// The node has no callsign, or only ones the program itself has.
    NoNodeCall,
    /// A beacon or a blocked station of the node's settings that means nothing.
    NodeBadLine(String),
    /// The port is lent to another Paxon, which has borrowed it with the key of this name (empty:
    /// nobody has now).
    Lent(String),
    /// A frame reject the device reported, with its bytes.
    FrameReject(String),
    /// A link kept across the end of the program found no free channel; the call.
    LinkNotResumed(String),
    /// To a station refused for lack of a free channel.
    AllPortsBusy,
    /// The stored password cannot answer the prompt.
    Password(PasswordError),
    /// A part of an APRS frame in plain text.
    Aprs(Aprs),
}

/// The parts of an APRS frame in plain text.
#[derive(Clone, Debug, PartialEq)]
pub enum Aprs {
    Position,
    Status,
    Weather,
    /// Degrees.
    Course(u32),
    /// km/h.
    Speed(u32),
    /// Metres.
    Altitude(i32),
    /// A symbol without a name: its table and code ("/x").
    Symbol(String),
    /// A symbol with a name.
    Named(Symbol),
    /// A message to the call.
    Message(String),
    /// The number of a message.
    MessageNumber(String),
    /// The message acknowledges this one of the other station.
    ReplyAck(String),
    /// The acknowledgement to `to` for message `id`.
    Ack {
        to: String,
        id: String,
    },
    /// The rejection to `to` of message `id`.
    Reject {
        to: String,
        id: String,
    },
    /// A bulletin and its name.
    Bulletin(String),
    Object(String),
    ObjectKilled(String),
    /// Wind direction (degrees) and speed (km/h).
    Wind {
        direction: i64,
        kmh: u32,
    },
    /// Wind speed (km/h) without a direction.
    WindSpeed(u32),
    /// Gusts, km/h.
    Gust(u32),
    /// °C.
    Temperature(i64),
    /// mm in the last hour.
    Rain(f64),
    /// cm of snow in the last 24 hours.
    Snow(f64),
    /// "50 %".
    Humidity(String),
    /// hPa.
    Pressure(f64),
    /// A frame from another network, its source.
    ThirdParty(String),
    /// The status a Mic-E radio is set to.
    MicE(MicEStatus),
    /// Power in watts, the antenna's height above the terrain in metres and its gain in dBi.
    Antenna {
        watts: u32,
        height: i32,
        gain: u32,
    },
    /// The direction the antenna favours, degrees.
    Beam(u32),
    /// The range of a station, km.
    Range(u32),
    /// The number and the values of a telemetry report, as sent.
    Telemetry {
        number: String,
        values: String,
    },
    /// The eight bits of a telemetry report ("01101001").
    Bits(String),
    /// What the telemetry values of the station mean (names, units, factors).
    TelemetrySetup(String),
    /// A waypoint of a GPS receiver, its name.
    Waypoint(String),
}

/// The status a Mic-E radio can be set to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MicEStatus {
    OffDuty,
    EnRoute,
    InService,
    Returning,
    Committed,
    Special,
    Priority,
    /// One of the seven without a fixed meaning (0 to 6).
    Custom(u8),
    Emergency,
}

/// The APRS symbols with a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    Car,
    House,
    Digi,
    Gateway,
    WeatherStation,
    Person,
    Bicycle,
    Motorcycle,
    Truck,
    Van,
    Camper,
    Bus,
    Ship,
    Aircraft,
    Helicopter,
    Balloon,
    Repeater,
}

impl Symbol {
    /// Every symbol with a name.
    pub const ALL: [Symbol; 17] = [
        Symbol::Car,
        Symbol::House,
        Symbol::Digi,
        Symbol::Gateway,
        Symbol::WeatherStation,
        Symbol::Person,
        Symbol::Bicycle,
        Symbol::Motorcycle,
        Symbol::Truck,
        Symbol::Van,
        Symbol::Camper,
        Symbol::Bus,
        Symbol::Ship,
        Symbol::Aircraft,
        Symbol::Helicopter,
        Symbol::Balloon,
        Symbol::Repeater,
    ];

    fn german(self) -> &'static str {
        match self {
            Symbol::Car => "Auto",
            Symbol::House => "Haus",
            Symbol::Digi => "Digipeater",
            Symbol::Gateway => "Gateway",
            Symbol::WeatherStation => "Wetterstation",
            Symbol::Person => "Fußgänger",
            Symbol::Bicycle => "Fahrrad",
            Symbol::Motorcycle => "Motorrad",
            Symbol::Truck => "Lkw",
            Symbol::Van => "Transporter",
            Symbol::Camper => "Wohnmobil",
            Symbol::Bus => "Bus",
            Symbol::Ship => "Schiff",
            Symbol::Aircraft => "Flugzeug",
            Symbol::Helicopter => "Hubschrauber",
            Symbol::Balloon => "Ballon",
            Symbol::Repeater => "Relais",
        }
    }
}

/// How the core has its texts worded.
pub type Words<'a> = &'a dyn Fn(&Say) -> String;

/// The German words of [`Say`] (`Display`), for a core without a program.
pub fn german(s: &Say) -> String {
    s.to_string()
}

/// A number with one decimal and the German decimal comma.
fn decimal(v: f64) -> String {
    format!("{v:.1}").replace('.', ",")
}

/// In German, as `crates/i18n/texts/de.toml` has them.
impl fmt::Display for Say {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Say::Connected { my_call, call } => write!(f, "{my_call}: Verbunden mit {call}"),
            Say::ConnectedVia(digis) | Say::DisconnectedVia(digis) => write!(f, " (via {digis})"),
            Say::Disconnected { my_call, call, reason } => match reason {
                DisconnectReason::Normal => write!(f, "{my_call}: Getrennt von {call}"),
                DisconnectReason::LinkFailure => {
                    write!(f, "{my_call}: Verbindungsfehler. Getrennt von {call}")
                }
                DisconnectReason::Busy => write!(f, "{my_call}: Besetzt. Getrennt von {call}"),
            },
            Say::NoRemote => f.write_str("Keine Auswertung von Fernsteuerbefehlen."),
            Say::Compression(true) => f.write_str("Kompression eingeschaltet."),
            Say::Compression(false) => f.write_str("Kompression ausgeschaltet."),
            Say::NoUiDestination => f.write_str("Kein Ziel für UI-Pakete ausgewählt."),
            Say::NoUiMyCall => f.write_str("Kein eigenes Rufzeichen für UI-Pakete ausgewählt."),
            Say::NoUiPort => f.write_str("Kein Kanal für UI-Pakete ausgewählt."),
            Say::UiPortGone(id) => write!(f, "Der Kanal für UI-Pakete ist nicht verfügbar: {id}"),
            Say::NoNodeCall => f.write_str("Kein eigenes Rufzeichen für PaxNet eingetragen"),
            Say::Lent(by) if by.is_empty() => f.write_str("verliehen, nicht in Benutzung"),
            Say::Lent(by) => write!(f, "verliehen an {by}"),
            Say::NodeBadLine(l) => write!(f, "Zeile nicht verstanden: {l}"),
            Say::FrameReject(bytes) => write!(f, "Frame Reject ({bytes})"),
            Say::LinkNotResumed(call) => write!(
                f,
                "Die Verbindung mit {call} wurde getrennt, weil kein Kanal für sie frei ist."
            ),
            Say::AllPortsBusy => f.write_str("Alle Kanäle sind belegt."),
            Say::Password(PasswordError::TooManyPositions) => {
                f.write_str("Passwort-Prompt enthält zu viele Positionen.")
            }
            Say::Password(PasswordError::TooShort) => {
                f.write_str("Gespeichertes Passwort zu kurz.")
            }
            Say::NoBeaconFile(name) => {
                write!(f, "Die Datei {name} der Bake fehlt oder ist leer.")
            }
            Say::Aprs(a) => a.fmt(f),
        }
    }
}

impl fmt::Display for Aprs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Aprs::Position => f.write_str("Position"),
            Aprs::Status => f.write_str("Status"),
            Aprs::Weather => f.write_str("Wetter"),
            Aprs::Course(c) => write!(f, "Kurs {c}°"),
            Aprs::Speed(s) => write!(f, "{s} km/h"),
            Aprs::Altitude(m) => write!(f, "Höhe {m} m"),
            Aprs::Symbol(s) => write!(f, "Symbol {s}"),
            Aprs::Named(s) => f.write_str(s.german()),
            Aprs::Message(to) => write!(f, "Nachricht an {to}"),
            Aprs::MessageNumber(n) => write!(f, "Nr. {n}"),
            Aprs::ReplyAck(n) => write!(f, "bestätigt Nr. {n}"),
            Aprs::Ack { to, id } => write!(f, "Bestätigung an {to} für Nr. {id}"),
            Aprs::Reject { to, id } => write!(f, "Ablehnung an {to} für Nr. {id}"),
            Aprs::Bulletin(n) => write!(f, "Rundspruch {n}"),
            Aprs::Object(n) => write!(f, "Objekt {n}"),
            Aprs::ObjectKilled(n) => write!(f, "Objekt {n} gelöscht"),
            Aprs::Wind { direction, kmh } => write!(f, "Wind {direction}° {kmh} km/h"),
            Aprs::WindSpeed(kmh) => write!(f, "Wind {kmh} km/h"),
            Aprs::Gust(kmh) => write!(f, "Böen {kmh} km/h"),
            Aprs::Temperature(c) => write!(f, "{c} °C"),
            Aprs::Rain(mm) => write!(f, "Regen {} mm in 1 h", decimal(*mm)),
            Aprs::Snow(cm) => write!(f, "Schnee {} cm in 24 h", decimal(*cm)),
            Aprs::Humidity(h) => write!(f, "Luftfeuchte {h}"),
            Aprs::Pressure(hpa) => write!(f, "Luftdruck {} hPa", decimal(*hpa)),
            Aprs::ThirdParty(src) => write!(f, "weitergeleitet von {src}"),
            Aprs::MicE(s) => match s {
                MicEStatus::OffDuty => f.write_str("außer Dienst"),
                MicEStatus::EnRoute => f.write_str("unterwegs"),
                MicEStatus::InService => f.write_str("im Dienst"),
                MicEStatus::Returning => f.write_str("auf dem Rückweg"),
                MicEStatus::Committed => f.write_str("im Einsatz"),
                MicEStatus::Special => f.write_str("Sonderfall"),
                MicEStatus::Priority => f.write_str("dringend"),
                MicEStatus::Custom(n) => write!(f, "eigener Status {n}"),
                MicEStatus::Emergency => f.write_str("NOTFALL"),
            },
            Aprs::Antenna { watts, height, gain } => {
                write!(f, "{watts} W, Antenne {height} m, {gain} dBi")
            }
            Aprs::Beam(d) => write!(f, "Richtung {d}°"),
            Aprs::Range(km) => write!(f, "Reichweite {km} km"),
            Aprs::Telemetry { number, values } => write!(f, "Telemetrie {number}: {values}"),
            Aprs::Bits(b) => write!(f, "Bits {b}"),
            Aprs::TelemetrySetup(call) => write!(f, "Telemetrie-Angaben von {call}"),
            Aprs::Waypoint(name) => write!(f, "Wegpunkt {name}"),
        }
    }
}
