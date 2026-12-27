//! `--list-devices`: what this computer has for the devices of the settings, written as it
//! stands there. No core is asked.

use std::fmt::Write as _;
use std::path::Path;

use paxcore::DeviceFactory;
use paxon_engine::ports::Devices;

/// Where Linux names the serial ports of USB devices by the device.
const BY_ID: &str = "/dev/serial/by-id";

/// Prints them.
pub(super) fn run() {
    let f = Found::here();
    let groups = [
        ("serial ports (kiss, sixpack, srp, tnc7multi, pr430, ptt_port)", "port", f.serial),
        ("AATiS modems (aatis)", "port", f.modems),
        ("sound cards, recording (soundmodem)", "input", f.inputs),
        ("sound cards, playing (soundmodem)", "output", f.outputs),
        ("CM108 for the PTT (soundmodem)", "ptt_port", f.cm108),
    ];
    print!("{}", text(&groups));
}

/// A name as the settings have it and what else is to be said about it.
pub(super) type Entry = (String, Option<String>);

/// What there is.
#[derive(Default)]
pub(super) struct Found {
    pub serial: Vec<Entry>,
    pub modems: Vec<Entry>,
    pub inputs: Vec<Entry>,
    pub outputs: Vec<Entry>,
    pub cm108: Vec<Entry>,
}

impl Found {
    /// Looks through this computer.
    pub fn here() -> Found {
        let h = Devices::default().hardware();
        let plain = |v: Vec<String>| v.into_iter().map(|n| (n, None)).collect::<Vec<Entry>>();
        Found {
            serial: names(Path::new(BY_ID), &h.serial_ports),
            modems: plain(h.modems),
            inputs: plain(h.sound_inputs),
            outputs: plain(h.sound_outputs),
            cm108: plain(devices::ptt::list_cm108()),
        }
    }
}

/// The serial ports `ports`, those of the folder `by_id` with their names there, which stay
/// the same whatever is plugged in.
fn names(by_id: &Path, ports: &[String]) -> Vec<Entry> {
    let links = std::fs::read_dir(by_id).into_iter().flatten().flatten().map(|e| e.path());
    let mut lasting: Vec<(String, String)> = links
        .filter_map(|link| {
            let to = std::fs::canonicalize(&link).ok()?;
            Some((to.to_str()?.to_string(), link.to_str()?.to_string()))
        })
        .collect();
    lasting.sort();
    let name = |port: &String| match lasting.iter().find(|(to, _)| to == port) {
        Some((_, name)) => (name.clone(), Some(port.clone())),
        None => (port.clone(), None),
    };
    ports.iter().map(name).collect()
}

fn text(groups: &[(&str, &str, Vec<Entry>)]) -> String {
    let mut t = String::new();
    for (i, (what, key, entries)) in groups.iter().enumerate() {
        let _ = writeln!(t, "{}{what}:", if i > 0 { "\n" } else { "" });
        for (name, also) in entries {
            let also = also.as_ref().map(|a| format!("  # {a}")).unwrap_or_default();
            // (quoted as the settings file has it)
            let _ = writeln!(t, "  {key} = {}{also}", toml::Value::String(name.clone()));
        }
        if entries.is_empty() {
            t.push_str("  none\n");
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_it_stands_in_the_settings() {
        let port = ("/dev/serial/by-id/x".to_string(), Some("/dev/ttyUSB0".to_string()));
        let card = ("USB \"Codec\"".to_string(), None);
        let t = text(&[("a", "port", vec![port]), ("b", "input", vec![card]), ("c", "x", vec![])]);
        let mut blocks = t.split("\n\n");
        let line = blocks.next().unwrap();
        assert_eq!(line, "a:\n  port = \"/dev/serial/by-id/x\"  # /dev/ttyUSB0");
        // whatever quotes it takes, the settings read it
        let (_, line) = blocks.next().unwrap().split_once('\n').unwrap();
        let read: toml::Table = line.parse().unwrap();
        assert_eq!(read["input"].as_str(), Some("USB \"Codec\""));
        assert_eq!(blocks.next(), Some("c:\n  none\n"));
    }

    #[cfg(unix)]
    #[test]
    fn a_port_with_a_lasting_name() {
        let dir = tempfile::tempdir().unwrap();
        let port = |n: &str| {
            let p = dir.path().canonicalize().unwrap().join(n);
            std::fs::write(&p, "").unwrap();
            p.to_str().unwrap().to_string()
        };
        let ports = [port("ttyACM0"), port("ttyS0")];
        let by_id = dir.path().join("by-id");
        std::fs::create_dir(&by_id).unwrap();
        std::os::unix::fs::symlink("../ttyACM0", by_id.join("usb-TNC")).unwrap();
        let named = names(&by_id, &ports);
        let lasting = by_id.join("usb-TNC").to_str().unwrap().to_string();
        assert_eq!(named, [(lasting, Some(ports[0].clone())), (ports[1].clone(), None)]);
        assert_eq!(names(&dir.path().join("none"), &ports[1..]), [(ports[1].clone(), None)]);
    }
}
