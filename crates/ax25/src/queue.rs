//! The queue of a device that waits for a free channel itself (soundmodem, AATiS).

use std::collections::VecDeque;

/// Address field and control field of a frame without FCS.
struct Head<'a> {
    addresses: &'a [u8],
    control: &'a [u8],
}

impl Head<'_> {
    fn of(frame: &[u8]) -> Option<Head<'_>> {
        let end = frame.iter().position(|b| b & 0x01 != 0)? + 1;
        let (addresses, control) = frame.split_at(end);
        (end >= 14 && end % 7 == 0 && !control.is_empty()).then_some(Head { addresses, control })
    }

    /// The same way from the same station to the same one, command or response.
    fn same_link(&self, other: &Head) -> bool {
        self.addresses.len() == other.addresses.len()
            && self.addresses.iter().zip(other.addresses).enumerate().all(|(i, (a, b))| {
                let c_bit = if i == 6 || i == 13 { 0x80 } else { 0 };
                a | c_bit == b | c_bit
            })
    }

    /// UI, XID, TEST: they belong to no link and may be repeated on purpose.
    fn outside_links(&self) -> bool {
        matches!(self.control[0] & !0x10, 0x03 | 0xAF | 0xE3)
    }

    /// RR without P/F: it says nothing but N(R) and that its sender is not busy.
    fn plain_rr(&self) -> bool {
        match self.control {
            [c] => c & 0x1F == 0x01,
            // modulo 128: P/F in the second byte
            [0x01, c] => c & 0x01 == 0,
            _ => false,
        }
    }

    /// RR, RNR or REJ: it carries N(R) and says whether its sender is busy.
    fn supervises(&self) -> bool {
        matches!(self.control[0] & 0x0F, 0x01 | 0x05 | 0x09)
    }
}

/// Whether a frame (without FCS) is a UI frame: it belongs to no link, and nobody repeats it.
pub fn is_ui(frame: &[u8]) -> bool {
    Head::of(frame).is_some_and(|h| h.control[0] & !0x10 == 0x03)
}

/// Drops from the frames waiting for the channel (without FCS, oldest first) what tells the
/// other station nothing by the time they go out, all in one transmission: an RR without P/F
/// followed by another RR, an RNR or a REJ of the link (N(R) only grows), and a frame that
/// follows the same frame of the link (SABMs or polls repeated while the channel was busy).
/// An I frame does not stand for the RR: it does not end an RNR sent before. Nothing is
/// dropped across a U frame of the link, and the order of the rest stays.
pub fn drop_outdated<F: AsRef<[u8]>>(queue: &mut VecDeque<F>) {
    if queue.len() < 2 {
        return;
    }
    let outdated = |i: usize| {
        let Some(head) = Head::of(queue[i].as_ref()) else { return false };
        if head.outside_links() {
            return false;
        }
        let of_link =
            |f: &&[u8]| Head::of(f).is_some_and(|h| h.same_link(&head) && !h.outside_links());
        if queue.range(..i).rev().map(F::as_ref).find(of_link) == Some(queue[i].as_ref()) {
            return true;
        }
        head.plain_rr()
            && queue
                .range(i + 1..)
                .map(F::as_ref)
                .filter(of_link)
                .filter_map(Head::of)
                .take_while(|h| h.control[0] & 0x03 != 0x03)
                .any(|h| h.supervises())
    };
    let keep: Vec<bool> = (0..queue.len()).map(|i| !outdated(i)).collect();
    let mut keep = keep.into_iter();
    queue.retain(|_| keep.next() != Some(false));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Control, Frame, Supervisory, Unnumbered, parse_path};

    fn frame(to: &str, control: impl Into<Control>, cmd: bool, pf: bool, ext: bool) -> Vec<u8> {
        let (dest, via) = parse_path(to).unwrap();
        let (src, _) = parse_path("DG1FAZ-1").unwrap();
        let control = control.into();
        Frame { dest, src, via, control, v2: true, cmd, pf, ext, ..Frame::default() }.encode()
    }

    fn s(kind: Supervisory, nr: u8) -> Vec<u8> {
        frame("DB0TST", Control::S { kind, nr }, false, false, false)
    }

    fn i(ns: u8, nr: u8) -> Vec<u8> {
        frame("DB0TST", Control::I { ns, nr }, true, false, false)
    }

    fn u(kind: Unnumbered, pf: bool) -> Vec<u8> {
        frame("DB0TST", kind, true, pf, false)
    }

    #[track_caller]
    fn check(frames: &[Vec<u8>], left: &[usize]) {
        let mut q: VecDeque<Vec<u8>> = frames.iter().cloned().collect();
        drop_outdated(&mut q);
        let left: Vec<_> = left.iter().map(|&n| frames[n].clone()).collect();
        assert_eq!(q, left);
    }

    use Supervisory::{Rej, Rnr, Rr};

    #[test]
    fn only_the_last_acknowledgement_goes_out() {
        check(&[s(Rr, 1), s(Rr, 2), s(Rr, 3)], &[2]);
        check(&[s(Rr, 1), i(0, 1), s(Rr, 2)], &[1, 2]);
        check(&[s(Rr, 1), s(Rnr, 2)], &[1]);
        check(&[s(Rr, 1), s(Rej, 2)], &[1]);
        // modulo 128
        let rr = |nr, pf| frame("DB0TST", Control::S { kind: Rr, nr }, false, pf, true);
        check(&[rr(100, false), rr(101, false), rr(102, true), rr(103, false)], &[2, 3]);
    }

    #[test]
    fn what_says_more_than_its_number_stays() {
        // the RR ends the RNR, which the I frame would not
        check(&[s(Rnr, 1), s(Rr, 1), i(0, 1)], &[0, 1, 2]);
        check(&[s(Rej, 1), s(Rr, 2)], &[0, 1]);
        // the final of a poll
        let last = frame("DB0TST", Control::S { kind: Rr, nr: 1 }, false, true, false);
        check(&[last, s(Rr, 2)], &[0, 1]);
        // the numbers start again after a SABM or UA
        check(&[s(Rr, 5), u(Unnumbered::Sabm, true), s(Rr, 0)], &[0, 1, 2]);
        // another station, or another way to it
        for to in ["DB0XYZ", "DB0TST-1", "DB0TST DB0DIG"] {
            let other = frame(to, Control::S { kind: Rr, nr: 2 }, false, false, false);
            check(&[s(Rr, 1), other], &[0, 1]);
        }
    }

    #[test]
    fn a_frame_repeated_while_it_waits_goes_out_once() {
        let sabm = u(Unnumbered::Sabm, true);
        check(&[sabm.clone(), sabm.clone(), sabm.clone()], &[0]);
        let poll = frame("DB0TST", Control::S { kind: Rr, nr: 1 }, true, true, false);
        check(&[i(0, 1), poll.clone(), poll.clone()], &[0, 1]);
        // something between them
        check(&[poll.clone(), i(0, 1), poll], &[0, 1, 2]);
        check(&[sabm.clone(), u(Unnumbered::Disc, true), sabm], &[0, 1, 2]);
        // a beacon sent twice is meant so
        let ui = u(Unnumbered::Ui, false);
        check(&[ui.clone(), ui], &[0, 1]);
        assert!(is_ui(&u(Unnumbered::Ui, false)) && is_ui(&u(Unnumbered::Ui, true)));
        assert!(![u(Unnumbered::Sabm, true), i(0, 1), s(Rr, 1), vec![]].iter().any(|f| is_ui(f)));
        // no frame at all
        check(&[vec![], vec![1], vec![1]], &[0, 1, 2]);
    }
}
