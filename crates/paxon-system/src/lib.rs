//! What Paxon NT has to do with the operating system: the core as a service ([`service`]), the end
//! of the session ([`session`]), programs run with administrator rights ([`elevate`]), the
//! programs in the way of the Windows setup ([`running`]), the core updated on a client's request
//! ([`upgrade`]), the data a system service takes over ([`takeover`]) and
//! who may open a device ([`rights`]).

pub mod elevate;
pub mod rights;
pub mod running;
pub mod service;
pub mod session;
pub mod takeover;
pub mod upgrade;
