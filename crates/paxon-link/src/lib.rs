//! What lies between a window and a core: the window's link to it ([`link`]), the connections of
//! both sides ([`transport`]) and their messages ([`messages`]), the way through a relay
//! ([`relay`]), the clients and their keys ([`clients`], [`access`]), the files that say
//! which core runs ([`lock`], [`folder`], [`failed`]), and the core renewed after an update
//! ([`aside`], [`packages`]).

pub mod access;
pub mod aside;
pub mod clients;
pub mod failed;
pub mod folder;
pub mod link;
pub mod lock;
pub mod messages;
pub mod packages;
pub mod relay;
pub mod transport;
