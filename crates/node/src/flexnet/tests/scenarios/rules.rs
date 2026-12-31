//! How the costs of the links and what is told follow what happens on the links.

use super::*;

const SIDE: &str = "DB0YYY";

impl Bed {
    /// The neighbour takes the right to send, tells its records and gives it back.
    fn tells(&mut self, n: &str, records: &str) -> Vec<String> {
        self.gets(n, &format!("3{records}-\r"))
    }

    /// The next round trip of a neighbour, in ms, and the time it tells.
    fn measure(&mut self, n: &str, ms: u64, told: u32) -> Vec<String> {
        let start = self.now;
        let mut all = Vec::new();
        while !all.contains(&format!("{n}:2")) {
            assert!(self.now < start + 200_000, "no poll: {all:?}");
            all.extend(self.wait(10));
        }
        self.now += ms - 10;
        self.gets(n, &format!("1{told}\r"))
    }

    /// So many destinations from [`SIDE`], ten to a frame. What has gone to [`HIGH`] meanwhile.
    fn many(&mut self, c: char, n: usize, cost: u32) -> Vec<String> {
        let mut all = Vec::new();
        for first in (0..n).step_by(10) {
            let rs = (first..n.min(first + 10)).map(|i| format!("D{c}{i:03}A00{cost} "));
            all.extend(self.tells(SIDE, &rs.collect::<String>()));
        }
        all.retain(|s| s.starts_with("DB0XXX:3"));
        all
    }
}

fn with_two(cost: u64) -> Bed {
    let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL), (SIDE, NORMAL)]);
    b.link(HIGH, cost);
    b.link(SIDE, 1);
    b
}

#[test]
fn bad_news_goes_before_a_whole_table() {
    let mut b = with_two(1);
    b.many('A', 3, 50);
    b.wait(2000);
    b.stuck = true;
    b.many('B', 300, 5);
    b.tells(SIDE, "DA001A000 DA002A00500 ");
    b.stuck = false;
    b.now += 1000;
    b.flex.waiting(b.now, at(HIGH), 0);
    let out = b.taken();
    assert!(out[0].starts_with("DB0XXX:3DA001A000 DA002A00563 DB"), "{}", out[0]);
}

#[test]
fn fewer_frames_wait_on_a_slow_link() {
    for (cost, frames) in [(1, 5), (20, 5), (50, 2)] {
        let mut b = with_two(cost);
        b.wait(2000);
        b.stuck = true;
        assert_eq!(b.many('B', 300, 5).len(), frames, "{cost}");
    }
}

/// PC/FlexNet begins its mean with 16 times 60 s, FlexNet32 after a failure with one.
#[test]
fn a_new_link_to_pc_flexnet_is_not_dear() {
    let all = |trip: u32, k: u32| (trip * k.min(16) + 600 * (16 - k.min(16)) + 8) / 16;
    let one = |trip: u32, k: u32| match k {
        ..16 => (trip * k + 600 + k.div_ceil(2)) / (k + 1),
        _ => trip,
    };
    let means: [fn(u32, u32) -> u32; 2] = [all, one];
    for (trip, mean) in [10, 300].into_iter().flat_map(|t| means.map(|m| (t, m))) {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL)]);
        b.flex.up(b.now, at(HIGH));
        b.taken();
        b.gets(HIGH, "0?%!\r");
        b.now += u64::from(trip) * 100;
        // (it has not measured yet, then it has as often as it has been answered)
        b.gets(HIGH, "1600\r");
        for k in 1..=20 {
            b.gets(HIGH, "2  \r");
            let told = mean(trip, k);
            b.measure(HIGH, u64::from(trip) * 100, told);
            let cost = b.cost(HIGH).unwrap();
            assert!(cost.abs_diff(trip) <= trip / 5, "{k}: {told}, {cost}");
        }
    }
    // others tell what they have measured, also when that is much, or more than here
    let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL)]);
    b.link(HIGH, 1);
    for _ in 0..3 {
        b.gets(HIGH, "2  \r");
        b.measure(HIGH, 100, 100);
        assert_eq!(b.cost(HIGH), Some(51));
    }
    let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL)]);
    b.link(HIGH, 100);
    for _ in 0..3 {
        b.gets(HIGH, "2  \r");
        b.measure(HIGH, 10_000, 100);
        assert_eq!(b.cost(HIGH), Some(100));
    }
}

#[test]
fn frames_sent_again_make_a_link_dearer() {
    // (sent, again), and the own round trip of 10 it leads to
    for ((sent, again), own) in
        [((10, 9), 10), ((100, 0), 10), ((100, 50), 20), ((100, 99), 40), ((1000, 200), 12)]
    {
        let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL)]);
        b.link(HIGH, 10);
        b.flex.carried(at(HIGH), sent, again);
        assert_eq!(b.flex.peers[&at(HIGH)].link.own(), Some(own), "{sent}, {again}");
        b.measure(HIGH, 1000, 10);
        let cost = b.cost(HIGH).unwrap();
        assert!(cost.abs_diff((10 + own).div_ceil(2)) <= 2, "{sent}, {again}: {cost}");
    }
    // it is forgotten as frames get through
    let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL)]);
    b.link(HIGH, 10);
    b.flex.carried(at(HIGH), 100, 50);
    for sent in (150..=700).step_by(50) {
        b.flex.carried(at(HIGH), sent, 50);
    }
    assert_eq!(b.flex.peers[&at(HIGH)].link.own(), Some(10));
    // counted anew after the link has been set up again
    b.flex.carried(at(HIGH), 40, 0);
    assert_eq!(b.flex.peers[&at(HIGH)].link.own(), Some(10));
}

#[test]
fn a_link_that_has_become_slow_is_dear_after_three_round_trips() {
    let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL)]);
    b.link(HIGH, 10);
    for _ in 0..15 {
        b.measure(HIGH, 1000, 10);
    }
    // one or two late ones are load
    for _ in 0..2 {
        b.measure(HIGH, 5000, 10);
    }
    let own = |b: &Bed| b.flex.peers[&at(HIGH)].link.own().unwrap();
    assert!(own(&b) <= 15, "{}", own(&b));
    b.measure(HIGH, 5000, 10);
    assert!(own(&b) >= 40, "{}", own(&b));
}

#[test]
fn nothing_is_nearer_than_the_neighbour() {
    let mut b = Bed::new(OWN, 0, &[(HIGH, NORMAL)]);
    b.link(HIGH, 90);
    b.tells(HIGH, "DB0QQQ005 DB0RRR0095 ");
    assert_eq!((b.cost("DB0QQQ"), b.cost("DB0RRR")), (Some(60), Some(95)));
    // ... and as near as it says once the link has got better
    for _ in 0..15 {
        b.measure(HIGH, 100, 1);
    }
    assert_eq!((b.cost("DB0QQQ"), b.cost("DB0RRR")), (Some(5), Some(95)));
}

/// How many destinations a frame tells.
fn told(out: &[String]) -> usize {
    out.iter().filter(|s| s.starts_with("DB0XXX:3D")).map(|s| s.matches("A00").count()).sum()
}

/// Round trips that vary by a quarter: 40 destinations told over a link that is
/// measured 200 times.
#[test]
fn round_trips_that_vary_are_told_to_nobody() {
    let mut b = with_two(1);
    b.many('A', 40, 50);
    let mut r = Random(7);
    let (mut first, mut later) = (0, 0);
    for i in 0..200 {
        let ms = 3000 + r.below(1500) as u64;
        let mut out = b.measure(HIGH, ms, 30 + r.below(15) as u32);
        out.extend(b.wait(5000));
        let records = told(&out);
        // (a new link: its mean settles)
        *(if i < 20 { &mut first } else { &mut later }) += records;
    }
    assert!(first >= 40 && later == 0, "{first}, {later}");
}
