//! Connects through a net of FlexNet nodes whose ways are not what they were told.

use super::*;

/// Nodes with a port to each neighbour, numbered as `wires` names them, and port 9 for stations.
fn net(names: &[&str], wires: &[(usize, usize)], change: impl Fn(usize, &mut Config)) -> Net {
    let mut configs: Vec<Config> = names.iter().map(|n| node_config(n, 9)).collect();
    let mut ports = vec![0; names.len()];
    let mut ends = Vec::new();
    for &(a, b) in wires {
        let [a, b] = [(a, b), (b, a)].map(|(here, there)| {
            ports[here] += 1;
            let link = format!("{} {}", ports[here], names[there]);
            configs[here].links.push(LinkConfig::parse(&link).unwrap());
            (here, ports[here])
        });
        ends.push((a, b));
    }
    for (i, c) in configs.iter_mut().enumerate() {
        change(i, c);
    }
    let mut net = Net::new(configs);
    for (a, b) in ends {
        net.wire(a, b);
    }
    net
}

/// Node `n` hears from its neighbour on `port` what DB0TTT costs over it.
fn tell(net: &mut Net, n: usize, port: u32, from: &str, cost: u32) {
    let from = Neighbour { port: Port(port), call: call(from) };
    let data = format!("3DB0TTT00{cost} \r");
    net.nodes[n].flexnet.received(net.ms, from, false, data.as_bytes());
}

/// The neighbour over which node `n` reaches `to`.
fn over(net: &Net, n: usize, to: &str) -> Option<String> {
    net.nodes[n].flexnet.route(call(to)).map(|(n, _)| n.call.to_string())
}

const CIRCLE: [&str; 5] = ["DB0AAA", "DB0BBB", "DB0CCC", "DB0EEE", "DB0DDD"];

/// A circle of three nodes, the one the callers come from, and one behind the circle, which may
/// have the destination.
fn circle(there: bool) -> Net {
    let wires = [(0, 1), (1, 2), (2, 0), (3, 0), (0, 4)];
    let local = |i, c: &mut Config| {
        if i == 4 && there {
            c.links.push(LinkConfig::parse("9 DB0TTT LOCAL").unwrap());
        }
    };
    let mut net = net(&CIRCLE, &wires, local);
    net.run(30 * 60_000);
    net
}

/// Each node of the circle takes the next one for the way to the destination.
fn lead_round(net: &mut Net) {
    tell(net, 0, 1, CIRCLE[1], 100);
    tell(net, 1, 2, CIRCLE[2], 100);
    tell(net, 2, 2, CIRCLE[0], 100);
    let ways = [0, 1, 2].map(|n| over(net, n, "DB0TTT").unwrap());
    assert_eq!(ways, [CIRCLE[1], CIRCLE[2], CIRCLE[0]]);
}

#[test]
fn a_connect_that_goes_round_is_refused() {
    let mut net = circle(false);
    let caller = net.station(3, 9, "DL1AAA");
    lead_round(&mut net);
    net.call(caller, "DB0TTT", "DB0EEE*");
    net.run(5000);
    assert_eq!(net.stations[caller].link, None, "told soon, not after the time-out");
    assert_ne!(over(&net, 0, "DB0TTT").as_deref(), Some(CIRCLE[1]));
    // nothing is left of it
    let left = net.nodes.iter().flat_map(|n| n.links.values());
    assert!(left.into_iter().all(|l| matches!(l.role, Role::Trunk(_))));
}

#[test]
fn a_connect_that_goes_round_takes_another_way() {
    let mut net = circle(true);
    let caller = net.station(3, 9, "DL1AAA");
    let there = net.station(4, 9, "DB0TTT");
    tell(&mut net, 0, 4, CIRCLE[4], 105);
    // (a way that has just become worse is not left for one that may lead back)
    net.run(3 * 60_000);
    lead_round(&mut net);
    net.call(caller, "DB0TTT", "DB0EEE*");
    net.run(5000);
    assert!(net.stations[there].link.is_some());
    assert_eq!(net.stations[there].from, "DL1AAA DB0EEE DB0DDD*");
    assert_eq!(over(&net, 0, "DB0TTT").as_deref(), Some(CIRCLE[4]));
    net.line(caller, "hello", 5000);
    assert_eq!(net.stations[there].text, "hello\r");
}

/// Two ways to the last node; the link to the first node on the one in use fails while a
/// connect over it is being set up.
#[test]
fn a_link_that_fails_during_a_connect() {
    for prompt in [false, true] {
        let mut net = net(&ROW, &[(0, 1), (1, 3), (0, 2), (2, 3)], |_, _| {});
        let caller = net.station(0, 9, "DL1AAA");
        net.run(30 * 60_000);
        assert_eq!(over(&net, 0, ROW[3]).as_deref(), Some(ROW[1]));
        if prompt {
            net.call(caller, ROW[0], "");
            net.line(caller, "", 5000);
            net.stations[caller].text.clear();
            net.line(caller, "c db0ddd", 250);
        } else {
            net.call_for(caller, ROW[3], "DB0AAA*", 250);
        }
        net.switch(0, false);
        net.run(5000);
        let text = &net.stations[caller].text;
        assert!(text.contains("PaxNet 4.0.1 - DB0DDD"), "{text}");
        assert!(!text.contains("failure"), "{text}");
        assert_eq!(over(&net, 0, ROW[3]).as_deref(), Some(ROW[2]));
    }
}

/// ... and without a second way the caller hears of it.
#[test]
fn a_link_that_fails_during_a_connect_without_another_way() {
    let mut net = row(&ROW[..3], |_, _| {});
    let caller = net.station(0, 3, "DL1AAA");
    net.run(30 * 60_000);
    net.call_for(caller, ROW[2], "DB0AAA*", 250);
    net.switch(0, false);
    net.run(5000);
    assert_eq!(net.stations[caller].link, None);
}

/// The frames the core counts for a link go into the cost of the neighbour.
#[test]
fn repetitions_on_the_link_to_a_neighbour_count() {
    let mut net = row(&ROW[..2], |_, _| {});
    net.run(30 * 60_000);
    let cost = |net: &Net| net.nodes[0].flexnet.route(call(ROW[1])).unwrap().1;
    let before = cost(&net);
    let trunk = |(_, l): &(&LinkId, &Link)| matches!(l.role, Role::Trunk(_));
    let link = *net.nodes[0].links.iter().find(trunk).unwrap().0;
    net.nodes[0].carried(link, 100, 80);
    net.run(10 * 60_000);
    assert!(cost(&net) > before, "{before}, {}", cost(&net));
}
