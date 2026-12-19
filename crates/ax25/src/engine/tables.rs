//! The state tables of TheFirmware: the action and the next state for each of the 16
//! states, by received frame or timer.

// actions of the state tables
pub(super) const A_NULL: u8 = 0;
pub(super) const A_DM: u8 = 1; // DM response
pub(super) const A_UA: u8 = 2; // UA response
pub(super) const A_FRMR: u8 = 3; // FRMR again
pub(super) const A_RRR: u8 = 4; // RR response
pub(super) const A_RNRR: u8 = 5; // RNR response
pub(super) const A_REJR: u8 = 6; // REJ response
pub(super) const A_T2RR: u8 = 7; // RR response after T2
pub(super) const A_T2RNR: u8 = 8; // RNR response after T2
pub(super) const A_T2REJ: u8 = 9; // REJ response after T2
pub(super) const A_RRC: u8 = 10; // RR command with poll
pub(super) const A_RNRC: u8 = 11; // RNR command with poll
pub(super) const A_SABM: u8 = 12;
pub(super) const A_DISC: u8 = 13;
pub(super) const A_IPOLL: u8 = 14; // poll with an I frame or RR command

pub(super) type Row = [u8; 16];

pub(super) const NO_ACTS: Row = [0; 16];
pub(super) const ALL_ZERO: Row = [0; 16];

// I frame with poll; RR, REJ and RNR commands with poll
#[rustfmt::skip]
pub(super) const POLL_ACTS: Row = [A_DM, A_NULL, A_FRMR, A_DM, A_RRR, A_RRR, A_RRR, A_RNRR, A_RRR, A_RNRR, A_RNRR, A_RRR, A_RNRR, A_RNRR, A_RRR, A_RNRR];
// I frame without poll
#[rustfmt::skip]
pub(super) const STBL01A: Row = [A_NULL, A_NULL, A_NULL, A_NULL, A_T2RR, A_T2RR, A_T2RR, A_T2RNR, A_T2RR, A_T2RNR, A_T2RNR, A_T2RR, A_T2RNR, A_T2RNR, A_T2RR, A_T2RNR];
pub(super) const STBL00S: Row = [0, 1, 2, 3, 4, 4, 6, 7, 8, 9, 10, 11, 12, 13, 8, 15];
// RR or REJ: command (with poll: POLL_ACTS), response without final
pub(super) const STBL02S: Row = [0, 1, 2, 3, 4, 5, 6, 7, 4, 7, 10, 6, 10, 13, 5, 13];
// RR or REJ response with final
pub(super) const STBL10S: Row = [0, 1, 2, 3, 4, 5, 4, 7, 4, 7, 7, 4, 7, 13, 5, 13];
// RNR: command (with poll: POLL_ACTS), response without final
pub(super) const STBL06S: Row = [0, 1, 2, 3, 8, 14, 11, 9, 8, 9, 12, 11, 12, 15, 14, 15];
// RNR response with final
pub(super) const STBL14S: Row = [0, 1, 2, 3, 8, 14, 8, 9, 8, 9, 9, 8, 9, 15, 14, 15];
// SABM
pub(super) const STBL08A: Row = [A_UA; 16];
pub(super) const STBL08S: Row = [4, 4, 4, 0, 4, 4, 4, 7, 4, 7, 7, 4, 7, 7, 4, 7];
// DISC
#[rustfmt::skip]
pub(super) const STBL09A: Row = [A_DM, A_DM, A_UA, A_UA, A_UA, A_UA, A_UA, A_UA, A_UA, A_UA, A_UA, A_UA, A_UA, A_UA, A_UA, A_UA];
// UA
#[rustfmt::skip]
pub(super) const STBL16A: Row = [A_NULL, A_NULL, A_NULL, A_NULL, A_NULL, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM];
pub(super) const STBL16S: Row = [0, 4, 2, 0, 4, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1];
// FRMR
#[rustfmt::skip]
pub(super) const STBL18A: Row = [A_NULL, A_NULL, A_SABM, A_NULL, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM, A_SABM];
pub(super) const STBL18S: Row = [0, 1, 1, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1];
// own busy begins
pub(super) const STBL21S: Row = [0, 1, 2, 3, 7, 13, 10, 7, 9, 9, 10, 12, 12, 13, 15, 15];
// own busy ends; while a poll is outstanding (wait ack) an RR response, as only one poll may
// be outstanding (AX.25 2.2, 4.2.1; TheFirmware polls again). The RR poll waits for its final
// before I frames go out (TheFirmware goes on sending: a final that does not acknowledge
// them sends them again).
#[rustfmt::skip]
pub(super) const STBL22A: Row = [A_NULL, A_NULL, A_NULL, A_NULL, A_NULL, A_NULL, A_NULL, A_RRC, A_NULL, A_RRC, A_RRR, A_NULL, A_RRR, A_RRC, A_NULL, A_RRC];
pub(super) const STBL22S: Row = [0, 1, 2, 3, 4, 5, 6, 6, 8, 11, 6, 11, 11, 6, 14, 11];
// T1 expired
#[rustfmt::skip]
pub(super) const STBL23A: Row = [A_NULL, A_SABM, A_FRMR, A_DISC, A_IPOLL, A_IPOLL, A_IPOLL, A_RNRC, A_RRC, A_RNRC, A_RNRC, A_RRC, A_RNRC, A_RNRC, A_RRC, A_RNRC];
pub(super) const STBL23S: Row = [0, 1, 2, 3, 6, 6, 6, 10, 11, 12, 10, 11, 12, 10, 11, 12];
// T3 expired (new states as STBL23S)
#[rustfmt::skip]
pub(super) const STBL24A: Row = [A_NULL, A_SABM, A_FRMR, A_DISC, A_RRC, A_RRC, A_NULL, A_RNRC, A_RRC, A_RNRC, A_NULL, A_NULL, A_NULL, A_RNRC, A_RRC, A_RNRC];
// I frame out of sequence, without and with poll
#[rustfmt::skip]
pub(super) const STBL26A: Row = [A_NULL, A_NULL, A_NULL, A_NULL, A_T2REJ, A_NULL, A_NULL, A_T2RNR, A_T2REJ, A_T2RNR, A_NULL, A_NULL, A_NULL, A_T2RNR, A_NULL, A_T2RNR];
#[rustfmt::skip]
pub(super) const STB26B_A: Row = [A_DM, A_NULL, A_FRMR, A_DM, A_REJR, A_REJR, A_REJR, A_RNRR, A_REJR, A_RNRR, A_RNRR, A_REJR, A_RNRR, A_RNRR, A_REJR, A_RNRR];
pub(super) const STBL26S: Row = [0, 1, 2, 3, 5, 5, 6, 7, 14, 9, 10, 11, 12, 13, 14, 15];
