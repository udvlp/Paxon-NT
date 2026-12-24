//! Services around connections: remote commands, sounds, notifications, PGP.

pub mod notify;
pub mod pgp;
pub mod remote;
pub mod sounds;

// The feature `audio` switches on the sound card of the soundmodem too (`soundcard/audio`),
// so that one feature gives the programs all their sound.
#[cfg(feature = "audio")]
use soundcard as _;
