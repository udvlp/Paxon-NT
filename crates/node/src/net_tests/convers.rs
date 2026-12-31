//! The convers of several nodes.

use super::*;
use crate::ConversLink;

/// The row with all SSIDs, and the convers partners of each node.
fn row_with(partners: [&[&str]; 4]) -> Net {
    row(&ROW, |i, c| {
        c.calls = (0..16).map(|s| call(&format!("{}-{s}", ROW[i]))).collect();
        c.convers = partners[i].iter().map(|l| ConversLink::parse(l).unwrap()).collect();
    })
}

fn servers(net: &Net) -> Vec<usize> {
    net.nodes.iter().map(|n| n.chat.convers.servers().len()).collect()
}

/// Lets two visitors of the first and the last node talk.
fn talk(net: &mut Net, a: usize, b: usize) {
    net.call(a, "DB0AAA", "");
    net.call(b, "DB0DDD", "");
    let text = net.line(a, "conv 7", 10_000);
    assert!(text.starts_with("\n*** starting convers at db0aaa, pax-4.0\n"), "{text}");
    assert!(net.line(b, "convers 7", 20_000).contains("on channel 7 with 1 user\n"));
    net.stations[b].text.clear();
    net.line(a, "hello there", 20_000);
    assert_eq!(net.stations[b].text, "<dl1aaa>: hello there\r");
}

#[test]
fn a_talk_over_the_nodes_of_a_row() {
    a_talk_over_a_row(false);
}

/// ... with the programs of the nodes starting again all the time.
#[test]
fn a_talk_across_restarts() {
    a_talk_over_a_row(true);
}

fn a_talk_over_a_row(restarting: bool) {
    // each side names the other one
    let mut net =
        row_with([&["DB0BBB"], &["DB0AAA", "DB0CCC"], &["DB0BBB", "DB0DDD"], &["DB0CCC"]]);
    net.restarting = restarting;
    let (a, b) = (net.station(0, 3, "DL1AAA"), net.station(3, 3, "DL2BBB"));
    net.run(30 * 60_000);
    assert_eq!(servers(&net), [1, 2, 2, 1]);
    talk(&mut net, a, b);
    // the way out
    let text = net.line(a, "/quit", 10_000);
    assert_eq!(text, "*** 73 de db0aaa\n\n=>");
    assert!(net.line(a, "v", 5000).contains("PaxNet 4.0.1"));
    let text = net.line(a, "find dl2bbb", 5000);
    assert!(text.starts_with("*** DL2BBB is in the convers at db0ddd\n"), "{text}");
    // which SSID it is there with nobody knows: one that is asked for is looked for
    let text = net.line(a, "find dl2bbb-3", 60_000);
    assert!(text.starts_with("searching on ports "), "{text}");
    let end = "*** DL2BBB-3 not found, DL2BBB is in the convers at db0ddd\n\n=>";
    assert!(text.ends_with(end), "{text}");
    assert!(net.stations[b].text.ends_with("dl1aaa@db0aaa left channel 7\r"));
    // a wire fails, and works again
    net.line(a, "conv 7", 5000);
    net.stations[b].text.clear();
    net.switch(1, false);
    net.run(60_000);
    let text = &net.stations[b].text;
    assert!(text.contains("dl1aaa@db0aaa left channel 7 (db0ccc<>db0bbb)\r"), "{text}");
    net.switch(1, true);
    net.run(3 * 3_600_000);
    assert_eq!(servers(&net), [1, 2, 2, 1]);
    net.stations[b].text.clear();
    net.line(a, "again", 20_000);
    assert_eq!(net.stations[b].text, "<dl1aaa>: again\r");
}

/// Only one side calls, over the nodes between them; the other one only knows it.
#[test]
fn a_partner_far_away() {
    let mut net = row_with([&["DB0DDD"], &[], &[], &["DB0AAA"]]);
    let (a, b) = (net.station(0, 3, "DL1AAA"), net.station(3, 3, "DL2BBB"));
    net.run(3 * 3_600_000);
    assert_eq!(servers(&net), [1, 0, 0, 1]);
    talk(&mut net, a, b);
    assert!(net.nodes[0].convers_text().contains("\r     DB0DDD     up, db0ddd pax-4.0, "));
}

/// The port before the partner, with a colon or with a blank as on the page of the neighbours.
#[test]
fn a_partner_on_a_port() {
    let mut net = row_with([&["1 DB0BBB"], &["2:DB0AAA", "1 DB0CCC-5"], &["2 DB0BBB"], &[]]);
    net.run(30 * 60_000);
    assert_eq!(servers(&net), [1, 2, 1, 0]);
    // (in the columns of LINKS)
    let text = net.nodes[1].convers_text();
    let lines: Vec<&str> = text.split('\r').collect();
    assert!(lines[1].starts_with("   2 DB0AAA     up, db0aaa "), "{text}");
    assert!(lines[2].starts_with("   1 DB0CCC-5   up, db0ccc "), "{text}");
}

/// The nodes in a ring: one link stays away, and takes over when another one fails.
#[test]
fn a_ring_of_partners() {
    let mut net = row_with([
        &["DB0BBB", "DB0DDD"],
        &["DB0AAA", "DB0CCC"],
        &["DB0BBB", "DB0DDD"],
        &["DB0CCC", "DB0AAA"],
    ]);
    let (a, b) = (net.station(0, 3, "DL1AAA"), net.station(3, 3, "DL2BBB"));
    net.run(4 * 3_600_000);
    assert_eq!(servers(&net).iter().sum::<usize>(), 6);
    talk(&mut net, a, b);
}

/// A station that is no partner gets into the convers as a visitor, whatever it says; one that
/// is none any more is thrown out.
#[test]
fn others_are_visitors() {
    let mut net = row_with([&["DB0BBB"], &["DB0AAA"], &[], &[]]);
    let s = net.station(0, 3, "DB0EVL");
    net.run(30 * 60_000);
    net.call(s, "DB0AAA", "");
    let text = net.line(s, "/\u{0}HOST x", 5000);
    assert!(text.contains("unknown command"), "{text}");
    net.line(s, "convers", 5000);
    assert_eq!(servers(&net), [1, 1, 0, 0]);
    assert!(net.line(s, "/\u{fffd}HOST db0evl x Admpu", 5000).contains("unknown command"));
    let mut c = net.nodes[1].config().clone();
    c.convers.clear();
    net.nodes[1].set_config(c);
    net.due[1] = Some(net.ms);
    net.run(10_000);
    assert_eq!(servers(&net), [0, 0, 0, 0]);
}

/// A node with one call only cannot call the neighbour it has a link with already, but one
/// behind it.
#[test]
fn a_node_with_one_call() {
    let partners = [&["DB0BBB", "DB0CCC"][..], &[], &["DB0AAA"], &[]];
    let mut net = row(&ROW, |i, c| {
        c.convers = partners[i].iter().map(|l| ConversLink::parse(l).unwrap()).collect();
    });
    net.run(3_600_000);
    assert_eq!(servers(&net), [1, 0, 1, 0]);
    assert!(net.nodes[0].convers_text().contains("\r     DB0BBB     down\r"));
    assert_eq!(net.nodes[0].flexnet.destinations().count(), 3);
}

#[test]
fn a_partner_over_tcp() {
    let mut net = row_with([&["convers.test"], &[], &[], &[]]);
    net.run(60_000);
    let dials = |net: &mut Net| {
        let all: Vec<Action> = std::mem::take(&mut net.actions).into_iter().map(|a| a.1).collect();
        let dial = |a: Action| match a {
            Action::Dial { link, address } => Some((link, address)),
            _ => None,
        };
        all.into_iter().filter_map(dial).collect::<Vec<_>>()
    };
    let d = dials(&mut net);
    assert_eq!((d.len(), d[0].1.as_str()), (1, "convers.test:3600"));
    let link = d[0].0;
    net.stations.push(Station::default());
    let s = net.stations.len() - 1;
    net.links.insert(End::Node(0, link), End::Station(s));
    net.links.insert(End::Station(s), End::Node(0, link));
    net.stations[s].link = Some(End::Node(0, link));
    net.input(0, Input::Up { link });
    net.input(0, Input::Room { link, frames: WINDOW, most: WINDOW });
    net.run(5000);
    assert!(net.stations[s].text.ends_with("HOST db0aaa pax-4.0 Admpu\n"));
    let data = b"/\xFF\x80HOST internet PP-3.12 Admpu\n/\xFF\x80DEST other 5 x\n".to_vec();
    net.input(0, Input::Data { link, pid: PID_TEXT, data });
    net.run(5000);
    assert_eq!(net.nodes[0].chat.convers.servers()[0].hosts, 2);
    // it is called again, later each time
    net.input(0, Input::Down { link, reason: Reason::LinkFailure });
    net.run(76_000);
    let d = dials(&mut net);
    assert_eq!(d.len(), 1);
    net.input(0, Input::Down { link: d[0].0, reason: Reason::LinkFailure });
    net.run(140_000);
    assert_eq!(dials(&mut net).len(), 0);
    net.run(20_000);
    assert_eq!(dials(&mut net).len(), 1);
}
