//! File transfers over a connection: Didadit, AutoBin, YAPP, 7Plus, GoText, sending files as
//! text.
//!
//! The transfer modules are sans-I/O. A connection in normal text mode feeds received
//! text through a [`Detector`]; a recognised header starts a receiving [`Transfer`] with
//! [`start_receive`]. Files to send go through a [`Preprocessor`] (BinSplit parts, texts before
//! and after) into a [`SendFileQueue`] and start with [`start_send`]. While a transfer runs,
//! the connection hands it every received packet, calls [`Transfer::send_ready`] whenever the
//! link queue is empty, offers user text with [`Transfer::user_text`] and calls
//! [`Transfer::poll`] once a second; it executes the returned [`Action`]s in order. An
//! [`Output`] with `end` set ends the transfer; its leftover bytes go back to text mode, or a
//! [`Drain`] takes the rest of a file whose reception this side has ended. An
//! [`Output`] with `work` asks the connection for work that may take long (an MD5, storing a
//! file); the connection runs it where it does not hold up the link and hands the result to
//! [`Transfer::work_done`]. Received files are written through a [`Storage`]: the folders of
//! the [`Context`] ([`DiskStorage`]) or memory ([`MemStorage`]). How much a remote station can
//! make a transfer collect, write and wait is in [`Limits`]. What a transfer has to say is a
//! [`Notice`]; the caller words it.

mod autobin;
mod binsplit;
mod common;
mod crc;
mod detect;
mod didadit;
mod drain;
mod line_receive;
mod postprocess;
mod send;
mod session;
mod sevenplus;
mod storage;
mod text_send;
mod yapp;

pub use autobin::{
    AutoBinReceive, AutoBinSend, Header as AutoBinHeader, build_header as autobin_header,
    parse_header as parse_autobin_header,
};
pub use binsplit::BinSplitPart;
pub use common::{
    Action, Context, End, EndReason, Limits, LineKind, Notice, Output, PACK_LEN, REMOTE_PROMPT,
    RateMeter, Sound, Transfer, ansi, expand_control_chars, receive_file_name, target_file_name,
    text_after, text_before, text_file_to_ansi, to_ansi,
};
pub use crc::{crc16, crc32_byte, crc32_update};
pub use detect::{
    Detected, Detector, Kind, detect_line, start_receive, start_receive_in, start_receive_with,
};
pub use didadit::{
    DidaditReceive, DidaditSend, decode_block as didadit_decode_block,
    encode_block as didadit_encode_block,
};
pub use drain::{Drain, Drained};
pub use line_receive::{LineReceive, SevenPlusHeader, parse_7plus_header};
pub use postprocess::{create_incomplete_file, parts_as_string};
pub use send::{
    PrepareError, Preprocessor, Protocol, SendFileQueue, SendJob, Source, TempFile, dos_date_time,
    dos_to_system_time, insert_values, open_deny_write, start_send, start_send_until,
};
pub use session::{Core, Finish, Machine, Session};
pub use sevenplus::{
    SevenPlusOutcome, answer_report as answer_7plus_report, decode_received as decode_7plus,
    encode_file as encode_7plus,
};
pub use storage::{
    Commit, DiskPartial, DiskStorage, INCOMPLETE_MAX, INCOMPLETE_MAX_AGE, Md5Check, MemPartial,
    MemStorage, OpenError, PartialFile, PartialKey, Storage, Work, WorkDone, incomplete_quota,
    tidy_incomplete,
};
pub use text_send::TextSend;
pub use yapp::{START as YAPP_START, YappReceive, YappSend};

/// Didadit wire constants and block helpers.
pub mod didadit_proto {
    pub use crate::didadit::{
        BLOCK_ABORT, BLOCK_CHAT, BLOCK_DATA, BLOCK_ECHOREP, BLOCK_ECHOREQ, BLOCK_ERR, BLOCK_FIN,
        BLOCK_FINACK, BLOCK_INFO, BLOCK_REQ, BLOCK_START, Block, DEFAULT_BLOCKSIZE, FEATURE_CHAT,
        VERSION, error_string, md5_to_string,
    };
}

#[cfg(test)]
mod tests;
