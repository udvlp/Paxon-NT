//! What the window of PaxNet (Tools › PaxNet, `forms::node_device`) shows of the settings of
//! the node and takes from it: its channels with what it does on each, its neighbours, texts
//! and the other values.

use config::NodeSettings;
use paxcore::PortInfo;
use widgets::Control;
use widgets::lists::{Row, RowCheck};

use crate::controls::{
    checked, memo_lines, read_number, set_checked, set_enabled, set_memo_lines, set_text, text,
};
use crate::forms::node_device::id as node;

/// A row of the channels of PaxNet behind its columns (number, name, properties): the letters of
/// what is chosen for it, in the order of [`NODE_CHOICES`], ...
const NODE_CHOSEN: usize = 3;
/// ... its radio ID, and what the settings name it by ([`PortInfo::node_id`]).
const NODE_RADIO: usize = 4;
const NODE_ID: usize = 5;

/// The choices for a channel of PaxNet: letter, check box, and what the column says while it is
/// (`true`) or is not chosen.
const NODE_CHOICES: [(char, &str, bool, i18n::Id); 4] = {
    use i18n::form::node_device as t;
    [
        ('u', node::USERS, false, t::PORTS_NO_USERS),
        ('f', node::FIND, true, t::PORTS_FIND),
        ('n', node::NETROM, true, t::PORTS_NETROM),
        ('d', node::DAMA, true, t::PORTS_DAMA),
    ]
};

/// The column with the properties for the letters `chosen`.
fn node_properties(chosen: &str) -> String {
    let said = NODE_CHOICES.iter().filter(|(c, _, on, _)| chosen.contains(*c) == *on);
    said.map(|(.., text)| text.text()).collect::<Vec<_>>().join(", ")
}

/// Puts the channels `rows` (radio ID, node ID, whether it is to be in the list) into a list of
/// PaxNet's settings. One that is as it was leaves the list alone; a radio ID alone, which means
/// all channels with it, gives way to the names of the others.
fn put_ports(list: &mut Vec<String>, rows: &[(&String, &String, bool)]) {
    let was: Vec<bool> =
        rows.iter().map(|(radio, id, _)| list.contains(radio) || list.contains(id)).collect();
    for (i, (radio, id, on)) in rows.iter().enumerate() {
        if *on == was[i] {
            continue;
        }
        if list.contains(radio) {
            list.retain(|p| p != *radio);
            for (j, (other, id, _)) in rows.iter().enumerate() {
                if j != i && other == radio && was[j] && !list.contains(id) {
                    list.push((*id).clone());
                }
            }
        }
        list.retain(|p| p != *id);
        if *on {
            list.push((*id).clone());
        }
    }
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
    changed
}

/// Another channel of PaxNet selected, or switched on or off: the check boxes below the list
/// show what is chosen for it.
pub fn channel_changed(form: &mut Control) {
    let row = form
        .find_list(node::PORTS)
        .and_then(|lv| lv.rows.get(widgets::lists::selected_row(lv)?).cloned());
    let on = row.as_ref().is_some_and(|r| r.check.is_checked());
    let chosen = row.and_then(|r| r.cells.get(NODE_CHOSEN).cloned()).unwrap_or_default();
    for (letter, name, ..) in NODE_CHOICES {
        set_checked(form, name, chosen.contains(letter));
        set_enabled(form, name, on);
    }
}

/// A check box of the channel selected was clicked. False: `name` is another control.
pub fn choice_changed(form: &mut Control, name: &str) -> bool {
    if !NODE_CHOICES.iter().any(|(_, n, ..)| *n == name) {
        return false;
    }
    let chosen: String = NODE_CHOICES
        .iter()
        .filter(|(_, n, ..)| checked(form, n) == Some(true))
        .map(|(letter, ..)| *letter)
        .collect();
    if let Some(lv) = form.find_list_mut(node::PORTS)
        && let Some(i) = widgets::lists::selected_row(lv)
    {
        lv.rows[i].cells[2] = node_properties(&chosen);
        lv.rows[i].cells[NODE_CHOSEN] = chosen;
    }
    true
}

/// Puts the settings `n` into the window; `channels`: those the node can work on
/// ([`crate::device_page::DevicePage::node_channels`]).
pub fn show(form: &mut Control, n: &NodeSettings, channels: &[(usize, PortInfo)]) {
    set_text(form, node::CALL, &n.call);
    set_text(form, node::SSID_LOW, &n.ssid_low.to_string());
    set_text(form, node::SSID_HIGH, &n.ssid_high.to_string());
    set_text(form, node::TIMEOUT, &n.timeout.to_string());
    set_text(form, node::CONNECTS, &n.connects.to_string());
    if let Some(lv) = form.find_list_mut(node::PORTS) {
        let row = |(number, info): &(usize, PortInfo)| {
            let chosen: String = [
                ('u', !info.is_in(&n.closed_ports)),
                ('f', info.is_in(&n.find_ports)),
                ('n', info.is_in(&n.netrom_ports)),
                ('d', info.is_in(&n.dama_ports)),
            ]
            .iter()
            .filter(|(_, on)| *on)
            .map(|(letter, _)| *letter)
            .collect();
            let mut row = Row::new([
                number.to_string(),
                info.name.clone(),
                node_properties(&chosen),
                chosen,
                info.id.clone(),
                info.node_id(),
            ]);
            row.check = RowCheck::checked(!info.is_in(&n.ports_off));
            row
        };
        lv.rows = channels.iter().map(row).collect();
        let first = (!lv.rows.is_empty()).then_some(0);
        widgets::lists::select_row(lv, first);
    }
    channel_changed(form);
    set_text(form, node::SYSOP_PASSWORD, &n.sysop_password);
    set_text(form, node::ALIAS, &n.alias);
    set_text(form, node::NODES_MINUTES, &n.nodes_minutes.to_string());
    set_text(form, node::HORIZON, &n.horizon.to_string());
    set_memo_lines(form, node::SHARED, &n.shared);
    set_memo_lines(form, node::LINKS, &n.links);
    set_memo_lines(form, node::SEARCH, &n.search);
    for (name, text) in [
        (node::GREETING, &n.greeting),
        (node::INFO, &n.info),
        (node::NEWS, &n.news),
        (node::HELP, &n.help),
    ] {
        set_text(form, name, text);
    }
    set_memo_lines(form, node::BEACONS, &n.beacons);
    set_memo_lines(form, node::BLOCKED, &n.blocked);
}

/// Takes the values of the window, checked and limited.
pub fn read(n: &mut NodeSettings, dialog: &Control) {
    n.call = text(dialog, node::CALL).unwrap_or_default();
    let ssid = |name: &str, old: u8| read_number(dialog, name, old.into(), 0, 15) as u8;
    n.ssid_low = ssid(node::SSID_LOW, n.ssid_low);
    n.ssid_high = ssid(node::SSID_HIGH, n.ssid_high);
    n.timeout = read_number(dialog, node::TIMEOUT, n.timeout.into(), 0, 1440) as u32;
    n.connects = read_number(dialog, node::CONNECTS, n.connects.into(), 0, 100) as u32;
    // (a channel whose device is gone for now keeps what is set for it)
    let rows = dialog.find_list(node::PORTS).map_or(&[][..], |lv| &lv.rows);
    let listed = |is_in: &dyn Fn(&Row) -> bool| -> Vec<(&String, &String, bool)> {
        let rows = rows.iter().filter(|r| r.cells.len() > NODE_ID);
        rows.map(|r| (&r.cells[NODE_RADIO], &r.cells[NODE_ID], is_in(r))).collect()
    };
    let chosen = |r: &Row, letter: char| r.cells[NODE_CHOSEN].contains(letter);
    put_ports(&mut n.ports_off, &listed(&|r| !r.check.is_checked()));
    put_ports(&mut n.closed_ports, &listed(&|r| !chosen(r, 'u')));
    put_ports(&mut n.find_ports, &listed(&|r| chosen(r, 'f')));
    put_ports(&mut n.netrom_ports, &listed(&|r| chosen(r, 'n')));
    put_ports(&mut n.dama_ports, &listed(&|r| chosen(r, 'd')));
    // (a password may begin or end with a space)
    n.sysop_password = text(dialog, node::SYSOP_PASSWORD).unwrap_or_default();
    n.alias = text(dialog, node::ALIAS).unwrap_or_default();
    n.nodes_minutes =
        read_number(dialog, node::NODES_MINUTES, n.nodes_minutes.into(), 0, 1440) as u32;
    let (min, max) = config::NODE_HORIZON;
    n.horizon = read_number(dialog, node::HORIZON, n.horizon.into(), min.into(), max.into()) as u32;
    n.shared = memo_lines(dialog, node::SHARED);
    n.links = memo_lines(dialog, node::LINKS);
    n.search = memo_lines(dialog, node::SEARCH);
    let text = |name: &str| memo_lines(dialog, name).join("\n");
    n.greeting = text(node::GREETING);
    n.info = text(node::INFO);
    n.news = text(node::NEWS);
    n.help = text(node::HELP);
    n.beacons = memo_lines(dialog, node::BEACONS);
    n.blocked = memo_lines(dialog, node::BLOCKED);
    n.normalize();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dialog of PaxNet: the channels by their radio IDs, a switched off one whose device
    /// is gone stays so; numbers out of range are limited, empty lines dropped.
    #[test]
    fn the_paxnet_dialog_shows_and_keeps_the_settings() {
        let build = crate::forms::by_name(node::FORM).expect("form");
        let mut form = build(i18n::Language::German, &crate::resources::fonts());
        let mut n = NodeSettings {
            call: "DB0ABC".into(),
            ssid_high: 3,
            ports_off: vec!["KISSCOM3".into(), "GONE".into()],
            greeting: "Hallo\nim Netz".into(),
            blocked: vec!["DL9*".into()],
            ..NodeSettings::default()
        };
        let info = |name: &str, id: &str| PortInfo {
            name: name.into(),
            id: id.into(),
            ready_text: String::new(),
        };
        let channels = [(0, info("AXUDP", "AXUDP10093")), (2, info("KISS", "KISSCOM3"))];
        show(&mut form, &n, &channels);
        let rows = &form.find_list(node::PORTS).unwrap().rows;
        let checks: Vec<bool> = rows.iter().map(|r| r.check.is_checked()).collect();
        assert_eq!(checks, [true, false]);
        assert_eq!(rows[1].cells[..2], ["2", "KISS"]);
        // read back unchanged
        let mut same = n.clone();
        read(&mut same, &form);
        same.ports_off.sort();
        assert_eq!(
            same,
            NodeSettings { ports_off: vec!["GONE".into(), "KISSCOM3".into()], ..n.clone() }
        );
        // changed
        let rows = &mut form.find_list_mut(node::PORTS).unwrap().rows;
        rows[0].check = RowCheck::Unchecked;
        rows[1].check = RowCheck::Checked;
        set_text(&mut form, node::CALL, " db0xyz ");
        set_text(&mut form, node::SSID_HIGH, "99");
        set_text(&mut form, node::TIMEOUT, "0");
        set_text(&mut form, node::BLOCKED, "DL9*\n\n2:DL* 3\n");
        read(&mut n, &form);
        assert_eq!((n.call.as_str(), n.ssid_high, n.timeout), ("DB0XYZ", 15, 0));
        assert_eq!(n.ports_off, ["GONE", "AXUDP10093"]);
        assert_eq!(n.blocked, ["DL9*", "2:DL* 3"]);
        assert_eq!(n.greeting, "Hallo\nim Netz");
    }

    /// Two AXUDP devices on one UDP port have the same radio ID: each has choices of its own, and
    /// the radio ID alone, which means both, is told apart once one of them is switched.
    #[test]
    fn the_paxnet_dialog_tells_channels_on_one_udp_port_apart() {
        let build = crate::forms::by_name(node::FORM).expect("form");
        let mut form = build(i18n::Language::German, &crate::resources::fonts());
        let info = |name: &str| PortInfo {
            name: format!("AXUDP {name}"),
            id: "AXUDP10093".into(),
            ready_text: String::new(),
        };
        let channels = [(0, info("Nord")), (1, info("Sued")), (2, info("West"))];
        let mut n = NodeSettings {
            ports_off: vec!["AXUDP10093 Sued".into()],
            closed_ports: vec!["AXUDP10093".into()],
            ..Default::default()
        };
        show(&mut form, &n, &channels);
        let rows = |form: &Control| form.find_list(node::PORTS).unwrap().rows.clone();
        assert_eq!(
            rows(&form).iter().map(|r| r.check.is_checked()).collect::<Vec<_>>(),
            [true, false, true]
        );
        assert!(rows(&form).iter().all(|r| r.cells[2] == "ohne Benutzer"));
        // nothing switched, nothing written anew
        let mut same = n.clone();
        read(&mut same, &form);
        assert_eq!(same, n);
        // users on the first, the others stay without
        set_checked(&mut form, node::USERS, true);
        assert!(choice_changed(&mut form, node::USERS));
        form.find_list_mut(node::PORTS).unwrap().rows[1].check = RowCheck::Checked;
        read(&mut n, &form);
        assert_eq!(n.closed_ports, ["AXUDP10093 Sued", "AXUDP10093 West"]);
        assert!(n.ports_off.is_empty());
    }

    /// A channel renamed, or with another radio ID, keeps what is set for it in PaxNet.
    #[test]
    fn paxnet_knows_a_renamed_channel() {
        let info = |name: &str, id: &str| PortInfo {
            name: name.into(),
            id: id.into(),
            ready_text: String::new(),
        };
        let renamed = |list: &[&str], old, new, shared| {
            let list = list.iter().map(|p| p.to_string()).collect();
            let mut n = NodeSettings { closed_ports: list, ..Default::default() };
            let changed = rename_port(&mut n, old, new, shared);
            assert!(n.ports_off.is_empty());
            (n.closed_ports.join(","), changed)
        };
        let is = |s: &str, changed| (s.to_string(), changed);
        let (nord, ost) = (&info("AXUDP Nord", "AXUDP10093"), &info("AXUDP Ost", "AXUDP10093"));
        assert_eq!(
            renamed(&["X", "AXUDP10093 Nord"], nord, ost, false),
            is("X,AXUDP10093 Ost", true)
        );
        // the radio ID alone means it under any name, but not on another UDP port
        assert_eq!(renamed(&["AXUDP10093"], nord, ost, false), is("AXUDP10093", false));
        let other = &info("AXUDP Nord", "AXUDP93");
        assert_eq!(
            renamed(&["AXUDP10093"], nord, other, false),
            is("AXUDP10093,AXUDP93 Nord", true)
        );
        // another device has the old name still
        let both = is("AXUDP10093 Nord,AXUDP10093 Ost", true);
        assert_eq!(renamed(&["AXUDP10093 Nord"], nord, ost, true), both);
        let (com3, com4) = (&info("KISS COM3", "KISSCOM3"), &info("KISS COM4", "KISSCOM4"));
        assert_eq!(renamed(&["KISSCOM3"], com3, com4, false), is("KISSCOM4", true));
        // not in the list, or not renamed
        assert_eq!(renamed(&["X"], com3, com4, false), is("X", false));
        assert_eq!(renamed(&["KISSCOM3"], com3, com3, true), is("KISSCOM3", false));
    }

    /// What PaxNet does on a channel: the check boxes show and change the one selected, one
    /// switched off has none to choose, and a channel whose device is gone keeps what is set.
    /// The dialog as it opens gives the defaults.
    #[test]
    fn the_paxnet_dialog_chooses_for_each_channel() {
        let build = crate::forms::by_name(node::FORM).expect("form");
        let mut form = build(i18n::Language::German, &crate::resources::fonts());
        let info = |id: &str| PortInfo { id: id.into(), ..Default::default() };
        let channels = [(0, info("AXUDP10093")), (1, info("KISSCOM3"))];
        let mut n = NodeSettings::default();
        show(&mut form, &n, &channels);
        read(&mut n, &form);
        assert_eq!(n, NodeSettings::default());

        n.closed_ports = vec!["KISSCOM3".into()];
        n.netrom_ports = vec!["GONE".into(), "AXUDP10093".into()];
        n.links = vec!["1 DB0XYZ".into()];
        n.sysop_password = " geheim".into();
        show(&mut form, &n, &channels);
        let boxes = |form: &Control| {
            NODE_CHOICES.map(|(_, name, ..)| {
                let on = form.find(name).unwrap().enabled;
                (checked(form, name).unwrap(), on)
            })
        };
        let property = |form: &Control, row: usize| {
            form.find_list(node::PORTS).unwrap().rows[row].cells[2].clone()
        };
        assert_eq!(boxes(&form), [(true, true), (false, true), (true, true), (false, true)]);
        assert_eq!([property(&form, 0), property(&form, 1)], ["NODES", "ohne Benutzer"]);
        // the other channel: DAMA master, and users
        widgets::lists::select_row(form.find_list_mut(node::PORTS).unwrap(), Some(1));
        channel_changed(&mut form);
        assert_eq!(boxes(&form), [(false, true), (false, true), (false, true), (false, true)]);
        set_checked(&mut form, node::USERS, true);
        set_checked(&mut form, node::DAMA, true);
        assert!(choice_changed(&mut form, node::DAMA));
        assert!(!choice_changed(&mut form, node::PORTS));
        assert_eq!(property(&form, 1), "DAMA-Master");
        // switched off there is nothing to choose
        form.find_list_mut(node::PORTS).unwrap().rows[1].check = RowCheck::Unchecked;
        channel_changed(&mut form);
        assert!(boxes(&form).iter().all(|(_, enabled)| !enabled));
        set_text(&mut form, node::HORIZON, "1");
        set_text(&mut form, node::ALIAS, "abcnode");
        let mut m = n.clone();
        read(&mut m, &form);
        assert_eq!(m.ports_off, ["KISSCOM3"]);
        assert_eq!(m.netrom_ports, ["GONE", "AXUDP10093"]);
        assert_eq!(m.dama_ports, ["KISSCOM3"]);
        assert!(m.closed_ports.is_empty() && m.find_ports.is_empty());
        assert_eq!((m.horizon, m.alias.as_str()), (16, "ABCNOD"));
        assert_eq!((&m.links, m.sysop_password.as_str()), (&n.links, " geheim"));
    }
}
