//! What happens when links fail: for how long ways go round in circles or are missing though
//! there is one, and what is told about it.

use super::*;

/// The stations at each node.
const LOCALS: usize = 3;

/// Which nodes are of another program.
type Others = fn(usize) -> Option<Kind>;

fn all_paxnet(_: usize) -> Option<Kind> {
    None
}

/// No two of them are neighbours in the ring: those of PC/FlexNet keep from each other what has
/// changed until their buffer is full.
fn some_xnet(i: usize) -> Option<Kind> {
    (i % 3 == 0).then_some(Kind::Xnet)
}

fn some_flexnet(i: usize) -> Option<Kind> {
    (i % 3 == 0).then_some(Kind::Flex)
}

fn mixed(i: usize) -> Option<Kind> {
    [Some(Kind::Flex), None, None, Some(Kind::Xnet), None, None][i % 6]
}

/// Seconds, added up over all pairs of a node and a station.
#[derive(Clone, Copy, Debug, Default)]
struct Trouble {
    circles: usize,
    /// No way, though there is one.
    missing: usize,
    records: usize,
    /// The second after which all was well.
    end: u64,
}

impl Trouble {
    fn add(&mut self, t: Trouble) {
        self.circles += t.circles;
        self.missing += t.missing;
        self.records += t.records;
        self.end = self.end.max(t.end);
    }

    #[track_caller]
    fn is_within(&self, circles: usize, missing: usize, records: usize, end: u64) {
        let ok = self.circles <= circles && self.missing <= missing;
        assert!(ok && self.records <= records && self.end <= end, "{self:?}");
    }
}

impl Net {
    /// The pairs in circles, those without a way though there is one, and those with a way
    /// though there is none.
    fn wrong(&self) -> [usize; 3] {
        let mut wrong = [0; 3];
        for from in 0..self.routers.len() {
            let reached = self.reached(from);
            for to in (0..self.routers.len()).filter(|t| *t != from) {
                for l in 0..LOCALS {
                    let c = call(&format!("DL{to}L{l}"));
                    let (mut here, mut hops, mut ends) = (from, 0, false);
                    while here != to && hops <= self.routers.len() {
                        let way = self.routers[here].route(c);
                        let wire = way.map(|(n, _)| &self.wires[n.port.0 as usize]);
                        let Some(wire) = wire.filter(|w| w.up) else {
                            ends = true;
                            break;
                        };
                        here = if wire.ends[0] == here { wire.ends[1] } else { wire.ends[0] };
                        hops += 1;
                    }
                    let there = reached.contains(&to);
                    wrong[0] += usize::from(here != to && !ends);
                    wrong[1] += usize::from(ends && there);
                    wrong[2] += usize::from(!there && self.routers[from].route(c).is_some());
                }
            }
        }
        wrong
    }

    fn watch(&mut self, seconds: u64) -> Trouble {
        let mut t = Trouble::default();
        self.records = 0;
        for s in 1..=seconds {
            self.run(1000);
            let wrong = self.wrong();
            t.circles += wrong[0];
            t.missing += wrong[1];
            if wrong != [0; 3] {
                t.end = s;
            }
        }
        t.records = self.records;
        t
    }
}

/// The ring of ten, with everything `slow` times slower, measured and quiet.
fn ring(others: Others, slow: u64) -> Net {
    let links = LINKS.map(|(a, b, delay)| (a, b, delay * slow));
    let mut net = Net::with(10, LOCALS, &links, others);
    net.run(3 * 3_600_000);
    assert_eq!(net.wrong(), [0; 3]);
    net
}

/// Each of the links fails, one in each net.
fn fail(others: Others, slow: u64, links: impl IntoIterator<Item = usize>) -> Trouble {
    let mut all = Trouble::default();
    for w in links {
        let mut net = ring(others, slow);
        net.switch(w, false);
        all.add(net.watch(600));
    }
    all
}

/// Each of the links is away for 10 s.
fn flap(others: Others, links: impl IntoIterator<Item = usize>) -> Trouble {
    let mut all = Trouble::default();
    for w in links {
        let mut net = ring(others, 1);
        net.switch(w, false);
        net.run(10_000);
        net.switch(w, true);
        all.add(net.watch(600));
    }
    all
}

/// The link that cuts off node 9.
const CUT: usize = 13;

// Behind each bound is what it was with the hold of FlexNet, which this node had before: no
// improvement told for 60 to 180 s after a way has become worse.

#[test]
fn another_way_is_taken_soon() {
    fail(all_paxnet, 1, 0..13).is_within(0, 9000, 2800, 60); // 684, 23159, 2811, 195
    fail(all_paxnet, 5, 0..13).is_within(0, 17_000, 2500, 110); // 2478, 27682, 2484, 234
}

#[test]
fn another_way_is_taken_soon_among_others() {
    fail(some_xnet, 1, 0..13).is_within(0, 12_500, 2200, 80); // 777, 22328, 1775, 218
    fail(some_flexnet, 1, 0..13).is_within(0, 10_000, 2200, 220); // 0, 17400, 1882, 241
    fail(mixed, 1, 0..13).is_within(0, 12_500, 2000, 220); // 0, 15132, 1564, 211
}

#[test]
fn what_is_gone_does_not_go_in_circles() {
    fail(all_paxnet, 1, [CUT]).is_within(0, 0, 130, 10); // 345, 0, 301, 31
    fail(all_paxnet, 5, [CUT]).is_within(0, 0, 110, 45); // 768, 0, 169, 99
    fail(some_xnet, 1, [CUT]).is_within(0, 0, 130, 60); // 2724, 0, 221, 208
    fail(some_flexnet, 1, [CUT]).is_within(0, 0, 130, 20); // 0, 0, 97, 64
    fail(mixed, 1, [CUT]).is_within(0, 0, 130, 40); // 0, 0, 98, 75
}

#[test]
fn a_short_outage_is_soon_over() {
    flap(all_paxnet, [4, 5, CUT]).is_within(0, 900, 400, 15); // 420, 12036, 910, 201
    flap(some_xnet, [4, 5, CUT]).is_within(0, 5500, 850, 150); // 2724, 10128, 739, 350
    flap(some_flexnet, [4, 5, CUT]).is_within(0, 4500, 600, 220); // 0, 9786, 843, 233
    flap(mixed, [4, 5, CUT]).is_within(0, 4500, 600, 160); // 0, 8388, 651, 242
}
