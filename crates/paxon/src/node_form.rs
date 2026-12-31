//! What the window of PaxNet (Tools › PaxNet, `forms::node_device`) shows of the settings of
//! the node and takes from it: its channels with what it does on each, its neighbours, texts
//! and the other values.

use config::node_lines::{renumber_command, renumber_rule, renumber_shared, renumber_word};
use config::{NODE_MAX_PORT, NodeSettings};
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
/// Its number in the lines of the settings ([`take_numbers`]); empty for a core that takes none.
const NODE_NUMBER: usize = 6;

/// The choices for a channel of PaxNet: letter, check box, and what the column says while it is
/// (`true`) or is not chosen.
const NODE_CHOICES: [(char, &str, bool, i18n::Id); 5] = {
    use i18n::form::node_device as t;
    [
        ('u', node::USERS, false, t::PORTS_NO_USERS),
        ('o', node::ONLY, true, t::PORTS_ONLY),
        ('f', node::FIND, true, t::PORTS_FIND),
        ('n', node::NETROM, true, t::PORTS_NETROM),
        ('d', node::DAMA, true, t::PORTS_DAMA),
    ]
};

/// The letter of a channel of a device with layer 2 of its own: nothing can be chosen there.
const NODE_ACCESS: char = 'a';

/// The column with the properties for the letters `chosen`.
fn node_properties(chosen: &str) -> String {
    if chosen.contains(NODE_ACCESS) {
        return i18n::form::node_device::PORTS_ACCESS.text().to_string();
    }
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

/// Gives each of the channels a number of its own that has none in the settings `n`: that of its
/// place among the devices, as it has had it, else the lowest free one. A channel whose device
/// is gone keeps its own for its return.
pub fn number_ports(n: &mut NodeSettings, channels: &[(usize, PortInfo)]) {
    // (the further channels of a device after all others)
    let first = |i: &usize| channels[..*i].iter().all(|(place, _)| *place != channels[*i].0);
    let (firsts, others): (Vec<usize>, Vec<usize>) = (0..channels.len()).partition(first);
    for (place, info) in firsts.into_iter().chain(others).map(|i| &channels[i]) {
        let id = info.node_id();
        if n.port_number(&id).is_some() {
            continue;
        }
        let place = u32::try_from(*place).unwrap_or(u32::MAX);
        let free = |i: &u32| *i <= NODE_MAX_PORT && n.numbered_ports().all(|(no, _)| no != *i);
        if let Some(number) = [place].into_iter().chain(0..=NODE_MAX_PORT).find(free) {
            n.set_port_number(&id, number);
        }
    }
}

/// Whether each channel has a number of its own that can be one.
pub fn numbers_fit(form: &Control) -> bool {
    let rows = form.find_list(node::PORTS).map_or(&[][..], |lv| &lv.rows);
    let mut seen: Vec<(u32, &String)> = Vec::new();
    rows.iter().filter(|r| r.cells.get(NODE_NUMBER).is_some_and(|c| !c.is_empty())).all(|r| {
        let Some(number) = r.cells[0].parse().ok().filter(|n| *n <= NODE_MAX_PORT) else {
            return false;
        };
        // (devices with the same name are one channel for PaxNet)
        let id = &r.cells[NODE_ID];
        let own = seen.iter().all(|(n, other)| *n != number || *other == id);
        seen.push((number, id));
        own
    })
}

/// The numbers entered for the channels count now, if each has its own: the lines of the
/// window that name a port by its number name it by the new one.
pub fn take_numbers(form: &mut Control) {
    if !numbers_fit(form) {
        return;
    }
    let mut changed = Vec::new();
    for r in form.find_list_mut(node::PORTS).into_iter().flat_map(|lv| &mut lv.rows) {
        let number = |c: Option<&String>| c.and_then(|c| c.parse::<u32>().ok());
        let (old, new) = (number(r.cells.get(NODE_NUMBER)), number(r.cells.first()));
        let (Some(old), Some(new)) = (old, new) else { continue };
        r.cells[0] = new.to_string();
        if old != new {
            r.cells[NODE_NUMBER] = new.to_string();
            changed.push((old, new));
        }
    }
    if changed.is_empty() {
        return;
    }
    let mut change = |name: &str, line: &dyn Fn(&str) -> String| {
        let old = memo_lines(form, name);
        let new: Vec<String> = old.iter().map(|l| line(l)).collect();
        if new != old {
            set_memo_lines(form, name, &new);
        }
    };
    change(node::LINKS, &|l| renumber_word(l, 0, &changed));
    change(node::SEARCH, &|l| renumber_word(l, 0, &changed));
    change(node::CONVERS_LINKS, &|l| renumber_rule(l, &changed));
    change(node::COMMANDS, &|l| renumber_command(l, &changed));
    change(node::BLOCKED, &|l| renumber_rule(l, &changed));
    change(node::SHARED, &|l| renumber_shared(l, &changed));
}

/// The number of the channel selected was edited: its row shows it.
pub fn number_changed(form: &mut Control) {
    let number = text(form, node::NUMBER).unwrap_or_default();
    if let Some(lv) = form.find_list_mut(node::PORTS)
        && let Some(i) = widgets::lists::selected_row(lv)
    {
        lv.rows[i].cells[0] = number.trim().to_string();
    }
}

/// Another channel of PaxNet selected, or switched on or off: the check boxes below the list
/// show what is chosen for it.
pub fn channel_changed(form: &mut Control) {
    let row = form
        .find_list(node::PORTS)
        .and_then(|lv| lv.rows.get(widgets::lists::selected_row(lv)?).cloned());
    let on = row.as_ref().is_some_and(|r| r.check.is_checked());
    let cell = |i: usize| row.as_ref().and_then(|r| r.cells.get(i)).cloned().unwrap_or_default();
    let (number, numbered) = (cell(0), !cell(NODE_NUMBER).is_empty());
    set_text(form, node::NUMBER, &number);
    set_enabled(form, node::NUMBER, numbered);
    let chosen = row.and_then(|r| r.cells.get(NODE_CHOSEN).cloned()).unwrap_or_default();
    let access = chosen.contains(NODE_ACCESS);
    for (letter, name, ..) in NODE_CHOICES {
        set_checked(form, name, chosen.contains(letter) || access && name == node::USERS);
        set_enabled(form, name, on && !access && (numbered || name != node::ONLY));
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
/// ([`crate::device_page::DevicePage::node_channels`]); `access`: those of devices with layer 2
/// of their own ([`crate::device_page::DevicePage::access_channels`]); `numbers`: whether the
/// core takes numbers for them ([`paxcore::CoreLink::numbers_ports`]).
pub fn show(
    form: &mut Control,
    n: &NodeSettings,
    channels: &[(usize, PortInfo)],
    access: &[(usize, PortInfo)],
    numbers: bool,
) {
    set_text(form, node::CALL, &n.call);
    set_text(form, node::SSID_LOW, &n.ssid_low.to_string());
    set_text(form, node::SSID_HIGH, &n.ssid_high.to_string());
    set_text(form, node::TIMEOUT, &n.timeout.to_string());
    set_text(form, node::CONNECTS, &n.connects.to_string());
    if let Some(lv) = form.find_list_mut(node::PORTS) {
        let row = |(place, info): &(usize, PortInfo), access: bool| {
            let own = n.port_number(&info.node_id()).filter(|_| numbers);
            let number = own.map_or_else(|| place.to_string(), |n| n.to_string());
            let chosen: String = [
                ('u', !info.is_in(&n.closed_ports)),
                ('o', info.is_in(&n.only_ports)),
                ('f', info.is_in(&n.find_ports)),
                ('n', info.is_in(&n.netrom_ports)),
                ('d', info.is_in(&n.dama_ports)),
            ]
            .iter()
            .filter(|(_, on)| *on)
            .map(|(letter, _)| *letter)
            .collect();
            let chosen = if access { NODE_ACCESS.to_string() } else { chosen };
            let on = if access { info.is_in(&n.link_ports) } else { !info.is_in(&n.ports_off) };
            let mut row = Row::new([
                number.clone(),
                info.name.clone(),
                node_properties(&chosen),
                chosen,
                info.id.clone(),
                info.node_id(),
                if numbers { number } else { String::new() },
            ]);
            row.check = RowCheck::checked(on);
            row
        };
        let all = channels.iter().map(|c| row(c, false));
        lv.rows = all.chain(access.iter().map(|c| row(c, true))).collect();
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
    set_memo_lines(form, node::CONVERS_LINKS, &n.convers);
    set_memo_lines(form, node::COMMANDS, &n.commands);
    let m = &n.mailbox;
    set_checked(form, node::MAILBOX_ON, m.on);
    set_text(form, node::MAILBOX_SSID, &m.ssid.map(|s| s.to_string()).unwrap_or_default());
    for (name, value) in [
        (node::READ_DAYS, m.read_days),
        (node::UNREAD_DAYS, m.unread_days),
        (node::MAX_SIZE, m.max_size),
        (node::MAX_DAY, m.max_day),
        (node::MAX_TOTAL, m.max_total),
    ] {
        set_text(form, name, &value.to_string());
    }
    set_memo_lines(form, node::BOARDS, &m.boards);
    for (name, text) in [
        (node::MAILBOX_GREETING, &m.greeting),
        (node::MAILBOX_INFO, &m.info),
        (node::GREETING, &n.greeting),
        (node::INFO, &n.info),
        (node::NEWS, &n.news),
        (node::HELP, &n.help),
    ] {
        set_text(form, name, text);
    }
    set_memo_lines(form, node::BLOCKED, &n.blocked);
}

/// The SSID entered for the mailbox; None: none.
fn mailbox_ssid(dialog: &Control) -> Option<u32> {
    text(dialog, node::MAILBOX_SSID)?.trim().parse().ok()
}

/// Whether the SSID entered for the mailbox is one of the node's own behind the first, which leads
/// to the prompt, if it is switched on.
pub fn mailbox_fits(dialog: &Control) -> bool {
    let ssid = |name: &str| read_number(dialog, name, 0, 0, 15) as u32;
    let (low, high) = (ssid(node::SSID_LOW), ssid(node::SSID_HIGH));
    let own = |s: u32| (low + 1..=high).contains(&s);
    checked(dialog, node::MAILBOX_ON) != Some(true) || mailbox_ssid(dialog).is_none_or(own)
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
    let chosen = |r: &Row, letter: char| r.cells[NODE_CHOSEN].contains(letter);
    let rows_of = |access: bool, is_in: &dyn Fn(&Row) -> bool| -> Vec<(&String, &String, bool)> {
        let rows = rows.iter().filter(|r| r.cells.len() > NODE_ID);
        let rows = rows.filter(|r| chosen(r, NODE_ACCESS) == access);
        rows.map(|r| (&r.cells[NODE_RADIO], &r.cells[NODE_ID], is_in(r))).collect()
    };
    put_ports(&mut n.link_ports, &rows_of(true, &|r| r.check.is_checked()));
    let listed = |is_in: &dyn Fn(&Row) -> bool| rows_of(false, is_in);
    put_ports(&mut n.ports_off, &listed(&|r| !r.check.is_checked()));
    put_ports(&mut n.closed_ports, &listed(&|r| !chosen(r, 'u')));
    put_ports(&mut n.only_ports, &listed(&|r| chosen(r, 'o')));
    put_ports(&mut n.find_ports, &listed(&|r| chosen(r, 'f')));
    put_ports(&mut n.netrom_ports, &listed(&|r| chosen(r, 'n')));
    put_ports(&mut n.dama_ports, &listed(&|r| chosen(r, 'd')));
    for r in rows {
        if let Some(number) = r.cells.get(NODE_NUMBER).and_then(|c| c.parse().ok()) {
            n.set_port_number(&r.cells[NODE_ID], number);
        }
    }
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
    n.convers = memo_lines(dialog, node::CONVERS_LINKS);
    n.commands = memo_lines(dialog, node::COMMANDS);
    let m = &mut n.mailbox;
    m.on = checked(dialog, node::MAILBOX_ON).unwrap_or(m.on);
    m.ssid = mailbox_ssid(dialog).and_then(|s| u8::try_from(s).ok());
    let number = |name: &str, old: u32, min: i64, max: i64| {
        read_number(dialog, name, old.into(), min, max) as u32
    };
    m.read_days = number(node::READ_DAYS, m.read_days, 0, 9999);
    m.unread_days = number(node::UNREAD_DAYS, m.unread_days, 0, 9999);
    m.max_size = number(node::MAX_SIZE, m.max_size, 1, 1000);
    m.max_day = number(node::MAX_DAY, m.max_day, 0, 10_000);
    m.max_total = number(node::MAX_TOTAL, m.max_total, 1, 1000);
    m.boards = memo_lines(dialog, node::BOARDS);
    // (blank lines at the end are the sysop's; nothing but line breaks is no text)
    let text = |name: &str| {
        let t = text(dialog, name).unwrap_or_default().replace("\r\n", "\n").replace('\r', "\n");
        if t.trim_matches('\n').is_empty() { String::new() } else { t }
    };
    m.greeting = text(node::MAILBOX_GREETING);
    m.info = text(node::MAILBOX_INFO);
    n.greeting = text(node::GREETING);
    n.info = text(node::INFO);
    n.news = text(node::NEWS);
    n.help = text(node::HELP);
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
            mailbox: config::MailboxSettings {
                on: true,
                ssid: Some(3),
                greeting: "Hallo\nin der Box".into(),
                boards: vec!["ALL 90 Alles".into(), "NEWS 0 S".into()],
                max_day: 0,
                ..Default::default()
            },
            ..NodeSettings::default()
        };
        let info = |name: &str, id: &str| PortInfo {
            name: name.into(),
            id: id.into(),
            ready_text: String::new(),
            ..Default::default()
        };
        let channels = [(0, info("AXUDP", "AXUDP10093")), (2, info("KISS", "KISSCOM3"))];
        number_ports(&mut n, &channels);
        show(&mut form, &n, &channels, &[], true);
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
        // an SSID of the mailbox that is none of the node's
        assert!(mailbox_fits(&form));
        set_text(&mut form, node::MAILBOX_SSID, "4");
        assert!(!mailbox_fits(&form));
        set_text(&mut form, node::MAILBOX_SSID, "0");
        assert!(!mailbox_fits(&form));
        set_checked(&mut form, node::MAILBOX_ON, false);
        assert!(mailbox_fits(&form));
        set_text(&mut form, node::MAILBOX_SSID, "");
        set_text(&mut form, node::BOARDS, "\nALL\n");
        set_text(&mut form, node::MAX_SIZE, "0");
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
        let m = &n.mailbox;
        assert_eq!((m.on, m.ssid, m.max_size, m.max_day), (false, None, 1, 0));
        assert_eq!(
            (&m.boards[..], m.greeting.as_str()),
            (&["ALL".into()][..], "Hallo\nin der Box")
        );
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
            ..Default::default()
        };
        let channels = [(0, info("Nord")), (1, info("Sued")), (2, info("West"))];
        let mut n = NodeSettings {
            ports_off: vec!["AXUDP10093 Sued".into()],
            closed_ports: vec!["AXUDP10093".into()],
            ..Default::default()
        };
        number_ports(&mut n, &channels);
        show(&mut form, &n, &channels, &[], true);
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
            ..Default::default()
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
        number_ports(&mut n, &channels);
        let numbered = n.clone();
        show(&mut form, &n, &channels, &[], true);
        read(&mut n, &form);
        assert_eq!(n, numbered);

        n.closed_ports = vec!["KISSCOM3".into()];
        n.netrom_ports = vec!["GONE".into(), "AXUDP10093".into()];
        n.links = vec!["1 DB0XYZ".into()];
        n.sysop_password = " geheim".into();
        show(&mut form, &n, &channels, &[], true);
        let boxes = |form: &Control| {
            NODE_CHOICES.map(|(_, name, ..)| {
                let on = form.find(name).unwrap().enabled;
                (checked(form, name).unwrap(), on)
            })
        };
        let (on, off) = ((true, true), (false, true));
        let property = |form: &Control, row: usize| {
            form.find_list(node::PORTS).unwrap().rows[row].cells[2].clone()
        };
        assert_eq!(boxes(&form), [on, off, off, on, off]);
        assert_eq!([property(&form, 0), property(&form, 1)], ["NODES", "ohne Benutzer"]);
        // the other channel: DAMA master, and users
        widgets::lists::select_row(form.find_list_mut(node::PORTS).unwrap(), Some(1));
        channel_changed(&mut form);
        assert_eq!(boxes(&form), [off; 5]);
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

    /// The radio channels of a TNC in host mode: off until they are switched on, with nothing to
    /// choose. The first has the number of the device, the second one that is free.
    #[test]
    fn the_paxnet_dialog_has_the_channels_of_a_tnc() {
        let build = crate::forms::by_name(node::FORM).expect("form");
        let mut form = build(i18n::Language::German, &crate::resources::fonts());
        let info = |id: &str| PortInfo { id: id.into(), ..Default::default() };
        let channels = [(1, info("KISSCOM3"))];
        let access = [(0, info("HM31")), (0, info("HM32"))];
        let mut n = NodeSettings { link_ports: vec!["FLEX01".into()], ..Default::default() };
        number_ports(&mut n, &[&channels[..], &access].concat());
        assert_eq!(n.port_numbers, ["1 KISSCOM3", "0 HM31", "2 HM32"]);
        show(&mut form, &n, &channels, &access, true);
        let mut same = n.clone();
        read(&mut same, &form);
        assert_eq!(same, n);

        let lv = form.find_list_mut(node::PORTS).unwrap();
        let checks: Vec<bool> = lv.rows.iter().map(|r| r.check.is_checked()).collect();
        assert_eq!(
            (checks, lv.rows[1].cells[2].as_str()),
            (vec![true, false, false], "nur Zugang")
        );
        lv.rows[2].check = RowCheck::Checked;
        widgets::lists::select_row(lv, Some(2));
        channel_changed(&mut form);
        for (_, name, ..) in NODE_CHOICES {
            assert!(!form.find(name).unwrap().enabled);
            assert_eq!(checked(&form, name), Some(name == node::USERS));
        }
        read(&mut n, &form);
        assert_eq!(n.link_ports, ["FLEX01", "HM32"]);
        assert!(n.ports_off.is_empty() && n.closed_ports.is_empty());
    }

    /// The channels have numbers of their own: their place at first, then what is entered for
    /// them. The lines that name a port follow, also when two change places; two channels with
    /// one number, or one without, are not taken.
    #[test]
    fn the_paxnet_dialog_numbers_the_channels() {
        let build = crate::forms::by_name(node::FORM).expect("form");
        let mut form = build(i18n::Language::German, &crate::resources::fonts());
        let info = |id: &str| PortInfo { id: id.into(), ..Default::default() };
        let channels = [(0, info("A")), (1, info("B")), (3, info("C"))];
        // 3 belongs to a device that is gone, so C gets the lowest free one
        let mut n = NodeSettings { port_numbers: vec!["3 GONE".into()], ..Default::default() };
        number_ports(&mut n, &channels);
        assert_eq!(n.port_numbers, ["3 GONE", "0 A", "1 B", "2 C"]);
        n.links = vec!["1 DB0XYZ".into(), "0 DB0NET DB0DIG NETROM 1".into(), "x".into()];
        n.blocked = vec!["1:DL* 1".into(), "DL1ABC".into()];
        n.shared = vec!["0 1 1200".into()];
        n.search = vec!["1 DB0DIG".into(), "2".into()];
        show(&mut form, &n, &channels, &[], true);
        let mut same = n.clone();
        read(&mut same, &form);
        assert_eq!(same, n);

        let enter = |form: &mut Control, row: usize, number: &str| {
            widgets::lists::select_row(form.find_list_mut(node::PORTS).unwrap(), Some(row));
            channel_changed(form);
            set_text(form, node::NUMBER, number);
            number_changed(form);
            take_numbers(form);
            numbers_fit(form)
        };
        assert!(!enter(&mut form, 0, ""));
        assert!(!enter(&mut form, 0, "100"));
        // A and B change places
        assert!(!enter(&mut form, 0, "1"));
        assert_eq!(memo_lines(&form, node::LINKS), n.links);
        assert!(enter(&mut form, 1, "0"));
        assert!(enter(&mut form, 2, "12"));
        assert_eq!(text(&form, node::NUMBER).as_deref(), Some("12"));
        read(&mut n, &form);
        let mut numbers: Vec<(u32, &str)> = n.numbered_ports().collect();
        numbers.sort();
        assert_eq!(numbers, [(0, "B"), (1, "A"), (3, "GONE"), (12, "C")]);
        assert_eq!(n.links, ["0 DB0XYZ", "1 DB0NET DB0DIG NETROM 1", "x"]);
        assert_eq!(n.blocked, ["0:DL* 1", "DL1ABC"]);
        assert_eq!(
            (&n.shared[..], &n.search[..]),
            (&["1 0 1200".into()][..], &["0 DB0DIG".into(), "12".into()][..])
        );

        // a core of before: no numbers and nothing for PaxNet alone
        show(&mut form, &NodeSettings::default(), &channels, &[], false);
        for name in [node::NUMBER, node::ONLY] {
            assert!(!form.find(name).unwrap().enabled, "{name}");
        }
        let mut old = NodeSettings::default();
        read(&mut old, &form);
        assert_eq!(old, NodeSettings::default());
    }

    /// The texts are kept as they are entered, blank lines too, also over several times OK; one
    /// of nothing but line breaks is none. They wrap in their fields, the lists do not.
    #[test]
    fn the_paxnet_dialog_keeps_blank_lines_of_the_texts() {
        let build = crate::forms::by_name(node::FORM).expect("form");
        let mut form = build(i18n::Language::German, &crate::resources::fonts());
        let mut n = NodeSettings::default();
        show(&mut form, &n, &[], &[], true);
        let names = [node::GREETING, node::INFO, node::NEWS, node::MAILBOX_GREETING];
        for name in names.into_iter().chain([node::MAILBOX_INFO]) {
            set_text(&mut form, name, "\nGießen\n\nJN40\n\n");
        }
        set_text(&mut form, node::HELP, "\n");
        for _ in 0..3 {
            read(&mut n, &form);
            for t in [&n.greeting, &n.info, &n.news, &n.mailbox.greeting, &n.mailbox.info] {
                assert_eq!(t, "\nGießen\n\nJN40\n\n");
            }
            assert_eq!(n.help, "");
            show(&mut form, &n, &[], &[], true);
        }
        let wraps = |name: &str| match &form.find(name).unwrap().kind {
            widgets::widget::Kind::Edit(e) => e.word_wrap,
            _ => unreachable!(),
        };
        assert!(names.into_iter().chain([node::MAILBOX_INFO, node::HELP]).all(wraps));
        assert!(![node::LINKS, node::BLOCKED, node::BOARDS].into_iter().any(wraps));
    }

    /// A channel renamed keeps its number.
    #[test]
    fn paxnet_keeps_the_number_of_a_renamed_channel() {
        let info = |id: &str| PortInfo { id: id.into(), ..Default::default() };
        let mut n = NodeSettings { port_numbers: vec!["7 A".into()], ..Default::default() };
        assert!(rename_port(&mut n, &info("A"), &info("B"), false));
        assert_eq!(n.port_numbers, ["7 B"]);
        assert!(!rename_port(&mut n, &info("B"), &info("C"), true));
        assert_eq!(n.port_numbers, ["7 B"]);
    }
}
