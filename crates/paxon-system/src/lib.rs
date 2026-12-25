//! What Paxon NT has to do with the operating system: the core as a service ([`service`]), the end
//! of the session ([`session`]), programs run with administrator rights ([`elevate`]), the
//! programs in the way of the Windows setup ([`running`]), the core updated on a client's request
//! ([`upgrade`]) and the data a system service takes over ([`takeover`]).

pub mod elevate;
pub mod running;
pub mod service;
pub mod session;
pub mod takeover;
pub mod upgrade;
