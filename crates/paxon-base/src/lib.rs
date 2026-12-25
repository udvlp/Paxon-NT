//! What every program of Paxon NT needs, the window and the core: the version, the log, where the
//! files are ([`paths`]) and how those with keys are written ([`private`]), programs run without a
//! console ([`quiet`]), and the starters of the shared library (`shared`, with the feature of that
//! name).

pub mod log;
pub mod paths;
pub mod private;
pub mod quiet;
#[cfg(feature = "shared")]
pub mod shared;
pub mod version;
