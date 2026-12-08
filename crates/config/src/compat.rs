//! Values as earlier versions of the settings file wrote them. Each reader takes the current
//! form and the earlier one; saving writes the current form only.

use serde::{Deserialize, Deserializer};

use crate::comma_text;
use crate::settings::{BinaryProtocol, HostmodeSerialSettings, StationType};

/// A value written by name now, as a number before.
#[derive(Deserialize)]
#[serde(untagged)]
enum NameOrNumber<T> {
    Name(T),
    Number(i64),
}

/// A list now, one string of comma separated items before.
#[derive(Deserialize)]
#[serde(untagged)]
enum ListOrText {
    List(Vec<String>),
    Text(String),
}

/// Channel of a saved connection: missing for none; before, -1 for none.
pub fn channel<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    let n = i64::deserialize(d)?;
    Ok(u32::try_from(n).ok())
}

/// Station type by name; before, as number 1 (unknown) to 6 (cluster).
pub fn station_type<'de, D: Deserializer<'de>>(d: D) -> Result<StationType, D::Error> {
    Ok(match NameOrNumber::deserialize(d)? {
        NameOrNumber::Name(t) => t,
        NameOrNumber::Number(n) => station_type_of_number(n),
    })
}

pub(crate) fn station_type_of_number(n: i64) -> StationType {
    match n {
        2 => StationType::Digi,
        3 => StationType::Box,
        4 => StationType::Convers,
        5 => StationType::Terminal,
        6 => StationType::Cluster,
        _ => StationType::Unknown,
    }
}

/// Binary protocol by name; before, as number: 1 text, 2 AutoBin, 5 DIDADIT, others unknown.
pub fn binary_protocol<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<BinaryProtocol>, D::Error> {
    Ok(match NameOrNumber::deserialize(d)? {
        NameOrNumber::Name(p) => Some(p),
        NameOrNumber::Number(n) => binary_protocol_of_number(n),
    })
}

pub(crate) fn binary_protocol_of_number(n: i64) -> Option<BinaryProtocol> {
    match n {
        1 => Some(BinaryProtocol::Text),
        2 => Some(BinaryProtocol::AutoBin),
        5 => Some(BinaryProtocol::Didadit),
        _ => None,
    }
}

/// Layer 2 state of a saved link: a list; before, its items as one comma separated string.
pub fn link_state<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    Ok(match ListOrText::deserialize(d)? {
        ListOrText::List(v) => v,
        ListOrText::Text(t) => comma_text::parse(&t),
    })
}

/// A text with lines ending in LF; before, in CR (LF was ignored then).
pub fn text<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(lines_from_cr(&String::deserialize(d)?))
}

/// Lines ending in CR as lines ending in LF; a text without CR is taken as it is.
pub(crate) fn lines_from_cr(s: &str) -> String {
    if s.contains('\r') { s.replace('\n', "").replace('\r', "\n") } else { s.to_string() }
}

/// Lines separated by LF; before, by CR LF.
pub fn lines<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(String::deserialize(d)?.replace("\r\n", "\n"))
}

/// A hostmode TNC as written now, or before with the COM port as a number apart from the port
/// name (which was set only for ports without a COM number).
#[derive(Deserialize)]
#[serde(default)]
pub struct HostmodeSerialFile {
    port: String,
    com_port: Option<u32>,
    baudrate: u32,
    init: Vec<String>,
    deinit: Vec<String>,
}

impl Default for HostmodeSerialFile {
    fn default() -> Self {
        let d = HostmodeSerialSettings::default();
        HostmodeSerialFile {
            port: String::new(),
            com_port: None,
            baudrate: d.baudrate,
            init: d.init,
            deinit: d.deinit,
        }
    }
}

impl From<HostmodeSerialFile> for HostmodeSerialSettings {
    fn from(f: HostmodeSerialFile) -> Self {
        let port = match (f.port.is_empty(), f.com_port) {
            (false, _) => f.port,
            (true, Some(n)) => format!("COM{n}"),
            (true, None) => HostmodeSerialSettings::default().port,
        };
        HostmodeSerialSettings { port, baudrate: f.baudrate, init: f.init, deinit: f.deinit }
    }
}
