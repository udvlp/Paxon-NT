//! Settings files of earlier formats, brought to the current one before they are read. The
//! file names its format (`version`); what an earlier format wrote in another way is rewritten
//! here, in the table of the file, so that the settings themselves know the current form only.

use toml::{Table, Value};

use crate::color::Color;
use crate::settings::{BinaryProtocol, StationType};
use delphi::comma_text;

/// The format this program writes. A file without `version` has the format 0.
pub const CURRENT_VERSION: u32 = 1;

/// Format 0 (files without `version`) to format 1:
///
/// - colours as BGR values (`"$7F0000"`, `"$80000005"`) become `"#RRGGBB"` or the name of
///   the system colour; `output_connstat` is `output_status`
/// - texts with lines ending in CR get lines ending in LF (LF was ignored then)
/// - the layer 2 parameters of a device, lines separated by CR LF, get LF ([`line_ends`])
/// - a hostmode TNC with `com_port = n` and no `port` gets `port = "COMn"`
/// - saved connections: `channel = -1` is no channel; `station_type` and `bin_mode` as
///   numbers become names (`bin_mode` is `binary_protocol`); `l2`, one comma separated
///   string, is the list `link_state` (see [`saved_links`])
///
/// Values of another type than expected stay as they are: reading the settings reports them.
pub fn v0_to_v1(root: &mut Table) {
    if let Some(display) = table(root, "display") {
        if let Some(colors) = table(display, "colors") {
            rename(colors, "output_connstat", "output_status");
            for (_, v) in colors.iter_mut() {
                bgr_color(v);
            }
        }
        if let Some(Value::Array(custom)) = display.get_mut("custom_colors") {
            custom.iter_mut().for_each(bgr_color);
        }
    }
    if let Some(texts) = table(root, "texts") {
        for (_, v) in texts.iter_mut() {
            if let Value::String(s) = v {
                *s = lines_from_cr(s);
            }
        }
    }
    for device in tables(root, "devices") {
        if device.get("type").and_then(Value::as_str) == Some("hostmode_serial") {
            com_port(device);
        }
        for c in tables(device, "saved_connections") {
            saved_connection(c);
        }
    }
}

/// Every format: the layer 2 state of a saved connection as the lines "Name=value" of the
/// Delphi version and earlier versions of this program (`link_state`) is the table `link`
/// ([`ax25::LinkSnapshot`]). Lines that describe no link go with it: the link could not have
/// been restored from them either.
pub fn saved_links(root: &mut Table) {
    for device in tables(root, "devices") {
        for c in tables(device, "saved_connections") {
            let Some(Value::Array(lines)) = c.remove("link_state") else { continue };
            let lines: Vec<&str> = lines.iter().filter_map(Value::as_str).collect();
            if let Some(link) = ax25::LinkSnapshot::from_values(&lines)
                && let Ok(v) = Value::try_from(link)
            {
                c.insert("link".into(), v);
            }
        }
    }
}

/// Every format: lines of the texts and of the layer 2 parameters of the devices that end
/// in CR LF end in LF. The file itself may have such line ends (saved by an editor), and
/// they are part of a text over several lines then; sent, a line end is CR, and CR LF would
/// be two. A CR alone stays what it is.
pub fn line_ends(root: &mut Table) {
    let lf = |v: &mut Value| {
        if let Value::String(s) = v
            && s.contains("\r\n")
        {
            *s = s.replace("\r\n", "\n");
        }
    };
    if let Some(texts) = table(root, "texts") {
        texts.iter_mut().for_each(|(_, v)| lf(v));
    }
    for device in tables(root, "devices") {
        if let Some(p) = device.get_mut("parameters") {
            lf(p);
        }
    }
}

fn table<'a>(t: &'a mut Table, key: &str) -> Option<&'a mut Table> {
    t.get_mut(key).and_then(Value::as_table_mut)
}

/// The tables of the array `key`.
fn tables<'a>(t: &'a mut Table, key: &str) -> impl Iterator<Item = &'a mut Table> {
    t.get_mut(key)
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .filter_map(Value::as_table_mut)
}

/// The value `old` under the name `new`, unless there is one already.
fn rename(t: &mut Table, old: &str, new: &str) {
    if let Some(v) = t.remove(old)
        && !t.contains_key(new)
    {
        t.insert(new.to_string(), v);
    }
}

/// `"$00BBGGRR"` (a BGR colour value in hex) in the current form.
fn bgr_color(v: &mut Value) {
    if let Value::String(s) = v
        && let Some(c) = s.strip_prefix('$').and_then(|h| u32::from_str_radix(h, 16).ok())
    {
        *s = Color::from_bgr_value(c).to_string();
    }
}

/// The COM port as a number apart from the port name, which was set only for ports without a
/// COM number.
fn com_port(device: &mut Table) {
    let number = device.remove("com_port");
    let named = device.get("port").is_some_and(|p| p.as_str() != Some(""));
    if let Some(Value::Integer(n)) = number
        && !named
    {
        device.insert("port".into(), Value::String(format!("COM{n}")));
    } else if !named {
        // an empty name is the default port
        device.remove("port");
    }
}

fn saved_connection(c: &mut Table) {
    // -1: no channel
    if let Some(Value::Integer(n)) = c.get("channel")
        && u32::try_from(*n).is_err()
    {
        c.remove("channel");
    }
    if let Some(v) = c.get_mut("station_type")
        && let Value::Integer(n) = *v
    {
        *v = name(station_type_of_number(n));
    }
    rename(c, "bin_mode", "binary_protocol");
    if let Some(Value::Integer(n)) = c.get("binary_protocol") {
        match binary_protocol_of_number(*n) {
            Some(p) => c.insert("binary_protocol".into(), name(p)),
            None => c.remove("binary_protocol"),
        };
    }
    rename(c, "l2", "link_state");
    if let Some(v) = c.get_mut("link_state")
        && let Value::String(s) = v
    {
        *v = Value::Array(comma_text::parse(s).into_iter().map(Value::String).collect());
    }
}

/// The name a value has in the file.
fn name<T: serde::Serialize>(value: T) -> Value {
    Value::try_from(value).unwrap_or_else(|_| Value::String(String::new()))
}

/// Station type as number: 1 (unknown) to 6 (cluster).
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

/// Binary protocol as number: 1 text, 2 AutoBin, 5 DIDADIT, others unknown.
pub(crate) fn binary_protocol_of_number(n: i64) -> Option<BinaryProtocol> {
    match n {
        1 => Some(BinaryProtocol::Text),
        2 => Some(BinaryProtocol::AutoBin),
        5 => Some(BinaryProtocol::Didadit),
        _ => None,
    }
}

/// Lines ending in CR as lines ending in LF; a text without CR is taken as it is.
pub(crate) fn lines_from_cr(s: &str) -> String {
    if s.contains('\r') { s.replace('\n', "").replace('\r', "\n") } else { s.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_of_format_0() {
        let mut v = Value::String("$7F0000".into());
        bgr_color(&mut v);
        // $7F0000 is dark blue as a BGR value
        assert_eq!(v.as_str(), Some("#00007F"));
        let mut v = Value::String("$80000005".into());
        bgr_color(&mut v);
        assert_eq!(v.as_str(), Some("window"));
        // what is no BGR value stays for the reader to report
        let mut v = Value::String("$red".into());
        bgr_color(&mut v);
        assert_eq!(v.as_str(), Some("$red"));
    }

    #[test]
    fn com_port_of_format_0() {
        let port = |text: &str| {
            let mut t: Table = toml::from_str(text).unwrap();
            com_port(&mut t);
            assert!(!t.contains_key("com_port"));
            t.get("port").and_then(Value::as_str).map(str::to_string)
        };
        assert_eq!(port("com_port = 4").as_deref(), Some("COM4"));
        assert_eq!(port("com_port = 4\nport = \"\"").as_deref(), Some("COM4"));
        assert_eq!(port("com_port = 1\nport = \"/dev/ttyUSB0\"").as_deref(), Some("/dev/ttyUSB0"));
        assert_eq!(port("port = \"\""), None);
        assert_eq!(port(""), None);
    }
}
