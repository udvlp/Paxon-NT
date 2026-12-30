//! The nodes across a restart of the program ([`Node::resume`]).

use super::*;
use crate::{CIRCUIT, ConversLink, Role};

/// The node as it comes back from its file.
pub(super) fn reread(n: &Node) -> Node {
    let mut file = Vec::new();
    ciborium::into_writer(n, &mut file).unwrap();
    ciborium::from_reader(&file[..]).unwrap()
}

impl Net {
    /// The program of node `n` starts again; the links in `lost` have not come through.
    pub(super) fn restart(&mut self, n: usize, lost: &[LinkId]) {
        let version = self.nodes[n].config().version.clone();
        self.restart_as(n, lost, &version);
    }

    /// ... in this version.
    fn restart_as(&mut self, n: usize, lost: &[LinkId], version: &str) {
        let now = self.clock();
        self.nodes[n].prepare_to_be_kept(now);
        self.act_all(n);
        // (what the store has done for the program that has ended, nobody hears)
        self.queue.retain(|(_, w)| !matches!(w, Way2::Input(m, Input::Mail(_)) if *m == n));
        let mut config = self.nodes[n].config().clone();
        config.version = version.into();
        let ids = |l: &End| if let End::Node(m, l) = l { (*m == n).then_some(*l) } else { None };
        // (those a refusal or an end is under way for as well)
        let links = self.links.keys().filter_map(ids).chain(self.nodes[n].links.keys().copied());
        let links: BTreeSet<LinkId> = links.filter(|l| !lost.contains(l)).collect();
        let links: Vec<LinkId> = links.into_iter().collect();
        self.nodes[n] = reread(&self.nodes[n]).resume(now, config, 7, &links);
        for link in links {
            let up = self.nodes[n].links.get(&link).is_some_and(|l| l.up);
            if up && link.0 & CIRCUIT == 0 {
                self.rooms.push_back(End::Node(n, link));
            }
        }
        self.due[n] = Some(self.ms);
        self.act_all(n);
    }

    /// The link of node `n` to the station.
    fn link_to(&self, n: usize, peer: &str) -> LinkId {
        let mut all = self.nodes[n].links.iter();
        *all.find(|(id, l)| l.peer == call(peer) && id.0 & CIRCUIT == 0).unwrap().0
    }
}

/// One half of a pair does not come back: the caller hears of it, and is at the prompt.
#[test]
fn a_link_that_gets_lost() {
    let mut net = row(&ROW[..2], |_, _| {});
    let caller = net.station(0, 3, "DL1AAA");
    net.station(1, 3, "DL2BBB");
    net.run(30 * 60_000);
    net.call(caller, "DB0AAA", "");
    assert!(net.line(caller, "c db0bbb", 10_000).contains("PaxNet 4.0.1 - DB0BBB"));
    net.stations[caller].text.clear();
    let near = net.link_to(0, "DL1AAA");
    let far = *net.nodes[0].links.iter().find(|(_, l)| matches!(l.role, Role::Far)).unwrap().0;
    assert_ne!(near, far);
    net.restart(0, &[far]);
    net.run(5000);
    let text = &net.stations[caller].text;
    assert!(text.contains("*** reconnected to DB0AAA"), "{text}");
    assert!(net.line(caller, "v", 5000).contains("PaxNet 4.0.1"));
    // the neighbour's link goes on with what was known
    assert!(net.line(caller, "d", 5000).contains("DB0BBB"));
}

/// A partner of the convers whose link has got lost is called again soon, not as one that has
/// failed.
#[test]
fn a_partner_whose_link_gets_lost() {
    let mut net = row(&ROW[..2], |i, c| {
        c.convers = (i == 0).then(|| ConversLink::parse("DB0BBB-7").unwrap()).into_iter().collect();
        c.calls = (0..16).map(|s| call(&format!("{}-{s}", ROW[i]))).collect();
        if i == 1 {
            c.convers = vec![ConversLink::parse("DB0AAA").unwrap()];
        }
    });
    let caller = net.station(0, 3, "DL1AAA");
    net.run(60 * 60_000);
    let up = |net: &Net| net.nodes[0].chat.convers.servers().len();
    assert_eq!(up(&net), 1);
    net.call(caller, "DB0AAA", "");
    net.line(caller, "conv 5", 5000);
    let link =
        *net.nodes[0].links.iter().find(|(_, l)| matches!(l.role, Role::Relay(_))).unwrap().0;
    net.restart(0, &[link]);
    let end = End::Node(0, link);
    net.cut(end, Reason::LinkFailure);
    assert_eq!(up(&net), 0);
    net.run(25_000);
    assert_eq!(up(&net), 1);
    // the visitor is still in there
    assert!(net.line(caller, "/w", 5000).contains("dl1aaa"));
}

/// After an update the partners of the convers learn the new version: their links are set up
/// anew at once, by whoever has called. The visitors stay. Another build alone is no new version.
#[test]
fn a_new_version_in_the_convers() {
    let mut net = row(&ROW[..3], |i, c| {
        let partners: &[&str] = [&["DB0BBB"][..], &["DB0CCC-7", "DB0AAA"], &["DB0BBB"]][i];
        c.convers = partners.iter().map(|l| ConversLink::parse(l).unwrap()).collect();
        c.calls = (0..16).map(|s| call(&format!("{}-{s}", ROW[i]))).collect();
    });
    let caller = net.station(1, 3, "DL1AAA");
    net.run(60 * 60_000);
    let told = |net: &Net| {
        let of = |n: usize| net.nodes[n].chat.convers.servers();
        [0, 2].map(|n| of(n).first().map(|s| s.software.clone()))
    };
    assert_eq!(told(&net), [Some("pax-4.0".to_string()), Some("pax-4.0".to_string())]);
    net.call(caller, "DB0BBB", "");
    net.line(caller, "conv 5", 5000);
    net.line(caller, "/pers Tom, Ulm", 5000);
    // the same version, also in another build: the links stay
    for version in ["4.0.1", "4.0.2"] {
        net.restart_as(1, &[], version);
        net.run(20_000);
        assert!(told(&net).iter().all(Option::is_some), "{version}");
    }
    net.restart_as(1, &[], "4.1.3");
    net.run(10_000);
    assert_eq!(told(&net), [None, None]);
    net.run(80_000);
    assert_eq!(told(&net), [Some("pax-4.1".to_string()), Some("pax-4.1".to_string())]);
    let text = net.line(caller, "/who", 5000);
    assert!(text.contains("dl1aaa"), "{text}");
    // what the visitor has set is handed out while it is still there, also if the program before
    // has left no file with it
    let now = net.clock();
    net.nodes[1].restore_convers_profiles(now, Vec::new());
    let kept = net.nodes[1].take_convers_profiles();
    assert_eq!(kept.unwrap()[0].personal, "Tom, Ulm");
}

/// What a version before has written can still be read. Recorded with
/// `PAXON_BLESS=1 cargo test -p node a_state_of_before`; a change of a type in the state needs no
/// new record as long as this one is read (`#[serde(default)]` for a new field).
#[test]
fn a_state_of_before() {
    const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/net_tests/kept.txt");
    let setup = || {
        let mut net = netrom_row("INP3");
        for (i, n) in net.nodes.iter_mut().enumerate() {
            let mut c = n.config().clone();
            // FlexNet between the first two, NET/ROM (with circuits) beyond them
            let first = |l: &LinkConfig| l.call.to_string() == ["DB0BBB", "DB0AAA"][i];
            for l in c.links.clone().into_iter().filter(|l| i < 2 && first(l)) {
                c.links.push(LinkConfig::parse(&format!("{} {} FLEXNET", l.port, l.call)).unwrap());
            }
            if i == 1 {
                c.convers = vec![ConversLink::parse("1 DB0CCC-5").unwrap()];
            }
            n.set_config(c);
        }
        net
    };
    if std::env::var_os("PAXON_BLESS").is_some() {
        let mut net = setup();
        let one = net.station(1, 3, "DL1AAA");
        let two = net.station(1, 3, "DL2BBB");
        let three = net.station(1, 3, "DL3CCC");
        let four = net.station(1, 3, "DL4DDD");
        net.run(60 * 60_000);
        for s in [one, two, three, four] {
            net.call(s, "DB0BBB", "");
        }
        net.line(one, "convers 5", 5000);
        net.line(one, "/topic about", 5000);
        net.line(one, "/personal Ulf", 5000);
        net.line(two, "c node4", 20_000);
        net.line(three, "c 3:dl4ddd", 20_000);
        net.line(four, "f dl9zzz", 500);
        let now = net.clock();
        net.nodes[1].prepare_to_be_kept(now);
        let mut file = Vec::new();
        ciborium::into_writer(&net.nodes[1], &mut file).unwrap();
        let hex: Vec<String> = file
            .chunks(48)
            .map(|c| c.iter().map(|b| format!("{b:02x}")).collect::<String>())
            .collect();
        std::fs::write(FILE, hex.join("\n") + "\n").unwrap();
    }
    let hex: String = std::fs::read_to_string(FILE).unwrap().split_whitespace().collect();
    let file: Vec<u8> = (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
        .collect();
    let node: Node = ciborium::from_reader(&file[..]).expect("a state of before is not read");
    let net = setup();
    let ids: Vec<LinkId> = node.links.keys().copied().collect();
    let mut now = net.clock();
    now.ms = 61 * 60_000;
    let node = node.resume(now, net.nodes[1].config().clone(), 7, &ids);
    assert_eq!(node.visitors(now).len(), 4, "{:?}", node.visitors(now));
    assert!(node.destinations().len() >= 3);
    assert!(!node.circuits.is_empty());
}
