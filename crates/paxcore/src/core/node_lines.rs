//! The lines of the settings of PaxNet as they are read, for whoever checks them.

use config::{BeaconSettings, NodeSettings};
use node::{Beacon, ConversLink, LinkConfig, OwnCommand, Rule, Way};

use super::transmitter::Shared;
use crate::PortInfo;
use crate::beacon_text::beacon_files;
use crate::text;

/// A line of a list of the settings of PaxNet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeLine<'a> {
    /// The name of the list in the settings file.
    pub list: &'static str,
    pub line: &'a str,
    /// The numbers of the ports it names; None: the line means nothing, and PaxNet passes over
    /// it.
    pub ports: Option<Vec<u32>>,
}

/// A beacon written as a line, as the sysop of PaxNet does ([`node::Beacon`]); `channel` names
/// the port with a number ([`crate::PortInfo::node_id`]). None: the line is none, or there is no
/// such port.
pub fn beacon_of_line(
    line: &str,
    channel: impl Fn(u32) -> Option<String>,
) -> Option<BeaconSettings> {
    let b = Beacon::parse(&text::encode(line))?;
    let (head, text) = line.split_once(':')?;
    beacon_files(text).ok()?;
    let channel = match b.port {
        Some(number) => channel(number)?,
        None => BeaconSettings::ALL.to_string(),
    };
    let destination: Vec<&str> = head.split_whitespace().skip(2).collect();
    let (destination, text) = (destination.join(" "), text.trim().to_string());
    let mut beacon =
        BeaconSettings { channel, destination, text, minutes: b.minutes, ..Default::default() };
    beacon.normalize();
    Some(beacon)
}

/// The lines of `s` that are not empty.
pub fn node_lines(s: &NodeSettings) -> impl Iterator<Item = NodeLine<'_>> {
    type Read = fn(&str) -> Option<Vec<u32>>;
    let lists: [(&'static str, &[String], Read); 8] = [
        ("beacons", &s.beacons, |l| {
            beacon_files(l.split_once(':')?.1).ok()?;
            Some(Vec::from_iter(Beacon::parse(&text::encode(l))?.port))
        }),
        ("blocked", &s.blocked, |l| Some(Vec::from_iter(Rule::parse(l)?.port))),
        ("links", &s.links, |l| Some(vec![LinkConfig::parse(l)?.port])),
        ("search", &s.search, |l| Some(vec![Way::parse(l)?.port])),
        ("convers", &s.convers, |l| match ConversLink::parse(l)? {
            ConversLink::Station { port, .. } => Some(Vec::from_iter(port)),
            ConversLink::Internet(_) => Some(Vec::new()),
        }),
        ("commands", &s.commands, |l| Some(Vec::from_iter(OwnCommand::parse(l)?.port))),
        ("shared", &s.shared, |l| Some(Shared::parse(l)?.ports)),
        ("mailbox.boards", &s.mailbox.boards, |l| {
            node::mailbox::Board::parse(&text::encode(l)).map(|_| Vec::new())
        }),
    ];
    lists.into_iter().flat_map(|(list, lines, read)| {
        let there = lines.iter().filter(|l| !l.trim().is_empty());
        there.map(move |line| NodeLine { list, line, ports: read(line) })
    })
}

/// The channel of a device was `old` and is `new` now (renamed, another partner or port): the
/// lists of PaxNet's settings that had it have it still. `shared`: another device has the old
/// name too. Whether something changed.
pub fn rename_port(n: &mut NodeSettings, old: &PortInfo, new: &PortInfo, shared: bool) -> bool {
    let (old_id, new_id) = (old.node_id(), new.node_id());
    let mut changed = false;
    if old_id == new_id {
        return changed;
    }
    for list in [
        &mut n.ports_off,
        &mut n.closed_ports,
        &mut n.find_ports,
        &mut n.netrom_ports,
        &mut n.dama_ports,
        &mut n.only_ports,
    ] {
        if !old.is_in(list) {
            continue;
        }
        let before = list.clone();
        if !shared {
            list.retain(|p| *p != old_id);
        }
        // (the radio ID alone means it as well, unless that is another one now)
        if !new.is_in(list) {
            list.push(new_id.clone());
        }
        changed |= *list != before;
    }
    // (with two of the old name the number stays with it)
    if let Some(number) = n.port_number(&old_id)
        && !shared
    {
        n.set_port_number(&new_id, number);
        changed = true;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_with_their_ports() {
        let lines = |l: &[&str]| l.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        let s = NodeSettings {
            links: lines(&["1 DB0ABC NETROM 1", " ", "nonsense"]),
            beacons: lines(&["10 * QST :all", "10 2 QST :one"]),
            blocked: lines(&["DL1*", "3:DL1* 1"]),
            search: lines(&["4 DB0ABC"]),
            convers: lines(&["1.example:3600", "5:DB0XYZ"]),
            commands: lines(&["M DB0ABC", "DX 3:DB0XYZ", "CONNECT DB0XYZ"]),
            shared: lines(&["1 2 9600", "1"]),
            mailbox: config::MailboxSettings {
                boards: lines(&["ALL 30 Everything", "DL1ABC 30"]),
                ..Default::default()
            },
            ..NodeSettings::default()
        };
        let read: Vec<_> = node_lines(&s).map(|l| (l.list, l.ports)).collect();
        let ports = |p: &[u32]| Some(p.to_vec());
        let expected = [
            ("beacons", ports(&[])),
            ("beacons", ports(&[2])),
            ("blocked", ports(&[])),
            ("blocked", ports(&[3])),
            ("links", ports(&[1])),
            ("links", None),
            ("search", ports(&[4])),
            ("convers", ports(&[])),
            ("convers", ports(&[5])),
            ("commands", ports(&[])),
            ("commands", ports(&[3])),
            ("commands", None),
            ("shared", ports(&[1, 2])),
            ("shared", None),
            ("mailbox.boards", ports(&[])),
            ("mailbox.boards", None),
        ];
        assert_eq!(read, expected);
    }
}
