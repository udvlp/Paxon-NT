//! Extensions of Paxon NT: programs of their own that the core starts and talks to over stdin
//! and stdout. An extension lies in a folder of its own in the folder `extensions` beside the
//! settings, with its [`description`] and a program for each system.
//!
//! There is one kind so far, a modem with a layer 2 of its own at the sound card. The core
//! keeps the sound card and the PTT: it hands the extension all samples it records, at
//! [`SAMPLE_RATE`], and plays those it gets back, with the transmitter keyed. The clock of the
//! extension is the stream of the samples.
//!
//! - [`description`]: `extension.toml`, read without starting the program.
//! - [`message`]: what goes over the pipes.
//! - [`runtime`]: the extension's side of them, for programs in Rust.

pub mod description;
pub mod message;
pub mod runtime;

pub use description::Description;
pub use message::{FromAddon, ToAddon, Unit};

/// The version of the interface. The core starts extensions of this one and of those before it
/// down to [`OLDEST`]; an extension answers with its own.
pub const VERSION: u32 = 1;
/// The oldest version the core still talks to.
pub const OLDEST: u32 = 1;

/// Samples per second in both directions: one channel, -1 to 1.
pub const SAMPLE_RATE: u32 = 48000;
