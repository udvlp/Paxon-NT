//! Didadit 0.9.1.
//!
//! Wire format: the sender sends `#DIDADIT#` CR and an INFO block; the receiver answers `#OK#`
//! CR and a START block (with the resume offset). Then blocks only, each framed by FEND (0xC0)
//! with KISS escaping: block id (u16 LE), for ERR/DATA/FIN/REQ/FINACK the file MD5 (16 bytes),
//! the data, then the CRC-16 of all that (u16 LE). DATA carries offset (i32 LE), length (u16 LE)
//! and the bytes; REQ a list of (offset i32 LE, length i32 LE). The sender ends with FIN; the
//! receiver answers REQ for gaps or FINACK when the MD5 of the file matches. The only timeout
//! is the receiver's wait for the INFO block: what follows `#OK#` without being one ends the
//! reception and goes back to the text stream. A partial file stays in the folder for incomplete files, named after MD5 and
//! callsign, with an index file (`.pxi`) of the received ranges for a later resume, for 30 days;
//! one without any data is removed. DATA is taken only up to 64 blocks beyond the highest byte
//! received, and a file that would take the folder beyond min(8 GiB, half the free space) is
//! refused (error 300). An empty file (SIZE=0) is a valid transfer, as in Paxon, although the
//! text of error 203 (missing SIZE) also speaks of an empty file.

mod blocklist;
mod receive;
mod send;
mod wire;

pub use blocklist::BlockList;
pub use receive::DidaditReceive;
pub use send::DidaditSend;
pub use wire::*;

use crate::common::*;

/// What was received after the last block of a transfer: it belongs to the text stream again
/// (`End::leftover`). Without a connection there is no text stream; then it is only shown.
fn take_leftover(buffer: &mut Vec<u8>, why: EndReason, out: &mut Output) -> Vec<u8> {
    let rest = std::mem::take(buffer);
    if why == EndReason::Disconnected {
        if !rest.is_empty() {
            out.push(Action::ShowReceived(rest));
        }
        return Vec::new();
    }
    rest
}
