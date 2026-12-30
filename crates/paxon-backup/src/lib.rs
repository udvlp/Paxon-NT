//! File › Backup, `--backup`, `--restore` and `--diagnosis` ([`backup`]), and the ZIP files they
//! and the files sent are packed in ([`archive`]).

pub mod archive;
#[cfg(not(target_family = "wasm"))]
pub mod backup;
