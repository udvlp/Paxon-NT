//! What lies between a window and a core: the window's link to it ([`link`]), the connections of
//! both sides ([`transport`]) and their messages ([`messages`]), the way through a relay
//! ([`relay`]), the clients and their keys ([`clients`], [`access`]), the files that say
//! which core runs ([`lock`], [`folder`], [`failed`]), and the core renewed after an update
//! ([`aside`], [`packages`]).

pub mod access;
#[cfg(not(target_family = "wasm"))]
pub mod aside;
pub mod clients;
pub mod failed;
pub mod folder;
pub mod link;
pub mod lock;
pub mod messages;
#[cfg_attr(target_family = "wasm", path = "packages_none.rs")]
pub mod packages;
pub mod relay;
pub mod transport;
