//! The client's side of a core in a process of its own: [`RemoteLink`], a
//! [`paxcore::CoreLink`] over a WebSocket; [`connect_local`], which finds the core of a settings
//! file by its lock file or starts it and connects with the local key; and which core a window
//! runs on ([`CoreChoice`], [`Favorites`]).

mod choice;
#[cfg(not(target_family = "wasm"))]
mod local;
mod remote;
#[cfg(test)]
mod tests;

#[cfg(not(target_family = "wasm"))]
pub use choice::request_local_update;
pub use choice::{CoreChoice, Favorite, Favorites, Tried, UpdateRequestError, default_label};
#[cfg(not(target_family = "wasm"))]
pub use local::{connect_local, core_program, end_core, pull_brake, service_settings};
#[cfg(target_family = "wasm")]
pub use remote::OTHER_VERSION;
pub use remote::{ConnectError, RemoteLink, computer_name};
