//! The state tables of TheFirmware: the action and the next state for each of the 16
//! states, by received frame or timer. The next states are written with the numbers of
//! TheFirmware's tables (see [`State`]).

use super::State;

/// An action of the state tables.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Null,
    /// DM response
    Dm,
    /// UA response
    Ua,
    /// FRMR again
    Frmr,
    /// RR response
    RrRes,
    /// RNR response
    RnrRes,
    /// REJ response
    RejRes,
    /// RR response after T2
    T2Rr,
    /// RNR response after T2
    T2Rnr,
    /// REJ response after T2
    T2Rej,
    /// RR command with poll
    RrCmd,
    /// RNR command with poll
    RnrCmd,
    /// SABM (SABME on a modulo 128 link)
    Sabm,
    Disc,
    /// Poll with an I frame or RR command
    IPoll,
}

use Action::*;

/// The action for each state.
pub(super) type Acts = [Action; 16];
/// The next state for each state.
pub(super) type Next = [State; 16];

/// The next states from TheFirmware's numbers.
const fn next(n: [u8; 16]) -> Next {
    let mut t = [State::Disconnected; 16];
    let mut i = 0;
    while i < 16 {
        t[i] = State::from_number(n[i]);
        i += 1;
    }
    t
}

pub(super) const NO_ACTS: Acts = [Null; 16];
pub(super) const ALL_DISCONNECTED: Next = [State::Disconnected; 16];

// I frame with poll; RR, REJ and RNR commands with poll
#[rustfmt::skip]
pub(super) const POLL_ACTS: Acts = [Dm, Null, Frmr, Dm, RrRes, RrRes, RrRes, RnrRes, RrRes, RnrRes, RnrRes, RrRes, RnrRes, RnrRes, RrRes, RnrRes];
// I frame without poll
#[rustfmt::skip]
pub(super) const STBL01A: Acts = [Null, Null, Null, Null, T2Rr, T2Rr, T2Rr, T2Rnr, T2Rr, T2Rnr, T2Rnr, T2Rr, T2Rnr, T2Rnr, T2Rr, T2Rnr];
pub(super) const STBL00S: Next = next([0, 1, 2, 3, 4, 4, 6, 7, 8, 9, 10, 11, 12, 13, 8, 15]);
// RR or REJ: command (with poll: POLL_ACTS), response without final
pub(super) const STBL02S: Next = next([0, 1, 2, 3, 4, 5, 6, 7, 4, 7, 10, 6, 10, 13, 5, 13]);
// RR or REJ response with final
pub(super) const STBL10S: Next = next([0, 1, 2, 3, 4, 5, 4, 7, 4, 7, 7, 4, 7, 13, 5, 13]);
// RNR: command (with poll: POLL_ACTS), response without final
pub(super) const STBL06S: Next = next([0, 1, 2, 3, 8, 14, 11, 9, 8, 9, 12, 11, 12, 15, 14, 15]);
// RNR response with final
pub(super) const STBL14S: Next = next([0, 1, 2, 3, 8, 14, 8, 9, 8, 9, 9, 8, 9, 15, 14, 15]);
// SABM
pub(super) const STBL08A: Acts = [Ua; 16];
pub(super) const STBL08S: Next = next([4, 4, 4, 0, 4, 4, 4, 7, 4, 7, 7, 4, 7, 7, 4, 7]);
// DISC
#[rustfmt::skip]
pub(super) const STBL09A: Acts = [Dm, Dm, Ua, Ua, Ua, Ua, Ua, Ua, Ua, Ua, Ua, Ua, Ua, Ua, Ua, Ua];
// UA
#[rustfmt::skip]
pub(super) const STBL16A: Acts = [Null, Null, Null, Null, Null, Sabm, Sabm, Sabm, Sabm, Sabm, Sabm, Sabm, Sabm, Sabm, Sabm, Sabm];
pub(super) const STBL16S: Next = next([0, 4, 2, 0, 4, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]);
// FRMR
#[rustfmt::skip]
pub(super) const STBL18A: Acts = [Null, Null, Sabm, Null, Sabm, Sabm, Sabm, Sabm, Sabm, Sabm, Sabm, Sabm, Sabm, Sabm, Sabm, Sabm];
pub(super) const STBL18S: Next = next([0, 1, 1, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]);
// own busy begins
pub(super) const STBL21S: Next = next([0, 1, 2, 3, 7, 13, 10, 7, 9, 9, 10, 12, 12, 13, 15, 15]);
// own busy ends; while a poll is outstanding (wait ack) an RR response, as only one poll may
// be outstanding (AX.25 2.2, 4.2.1; TheFirmware polls again). The RR poll waits for its final
// before I frames go out (TheFirmware goes on sending: a final that does not acknowledge
// them sends them again).
#[rustfmt::skip]
pub(super) const STBL22A: Acts = [Null, Null, Null, Null, Null, Null, Null, RrCmd, Null, RrCmd, RrRes, Null, RrRes, RrCmd, Null, RrCmd];
pub(super) const STBL22S: Next = next([0, 1, 2, 3, 4, 5, 6, 6, 8, 11, 6, 11, 11, 6, 14, 11]);
// own busy ends at a DAMA master, which tells it with its next poll
pub(super) const MASTER22S: Next = next([0, 1, 2, 3, 4, 5, 6, 4, 8, 8, 6, 11, 11, 5, 14, 14]);
// T1 expired
#[rustfmt::skip]
pub(super) const STBL23A: Acts = [Null, Sabm, Frmr, Disc, IPoll, IPoll, IPoll, RnrCmd, RrCmd, RnrCmd, RnrCmd, RrCmd, RnrCmd, RnrCmd, RrCmd, RnrCmd];
pub(super) const STBL23S: Next = next([0, 1, 2, 3, 6, 6, 6, 10, 11, 12, 10, 11, 12, 10, 11, 12]);
// T3 expired (new states as STBL23S)
#[rustfmt::skip]
pub(super) const STBL24A: Acts = [Null, Sabm, Frmr, Disc, RrCmd, RrCmd, Null, RnrCmd, RrCmd, RnrCmd, Null, Null, Null, RnrCmd, RrCmd, RnrCmd];
// I frame out of sequence, without and with poll
#[rustfmt::skip]
pub(super) const STBL26A: Acts = [Null, Null, Null, Null, T2Rej, Null, Null, T2Rnr, T2Rej, T2Rnr, Null, Null, Null, T2Rnr, Null, T2Rnr];
#[rustfmt::skip]
pub(super) const STB26B_A: Acts = [Dm, Null, Frmr, Dm, RejRes, RejRes, RejRes, RnrRes, RejRes, RnrRes, RnrRes, RejRes, RnrRes, RnrRes, RejRes, RnrRes];
pub(super) const STBL26S: Next = next([0, 1, 2, 3, 5, 5, 6, 7, 14, 9, 10, 11, 12, 13, 14, 15]);
