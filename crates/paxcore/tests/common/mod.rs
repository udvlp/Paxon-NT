//! A core of a [`TestNet`] with the log of its events, for the tests that drive the core step
//! by step on the virtual clock.

#![allow(dead_code)]

use std::sync::Arc;
use std::time::Duration;

use paxcore::PortId;
use paxcore::testing::{TestCore, TestNet};
use paxcore::{Command, ConnectError, DisconnectReason, Event, MyCall, OutputKind, Settings};

/// Virtual time a test waits for something at most.
pub const TIMEOUT: Duration = Duration::from_secs(120);

pub fn settings(call: &str, ssids: &[u8]) -> Settings {
    Settings {
        my_calls: vec![MyCall::new(call, ssids)],
        version: "3.7".into(),
        ..Settings::default()
    }
}

pub struct Station {
    pub core: TestCore,
    /// All events so far.
    pub log: Vec<Event>,
    /// The events no `wait` has returned yet.
    pending: Vec<Event>,
}

impl Station {
    /// A core without ports.
    pub fn new(net: &TestNet, s: Settings, ext: Arc<dyn paxcore::Extensions>) -> Station {
        Station { core: net.core(s, ext), log: Vec::new(), pending: Vec::new() }
    }

    pub fn net(&self) -> TestNet {
        self.core.net().clone()
    }

    pub fn cmd(&self, c: Command) {
        assert!(self.core.send(c));
    }

    /// Takes the events the core has so far.
    pub fn pump(&mut self) {
        for e in self.core.take_events() {
            self.log.push(e.clone());
            self.pending.push(e);
        }
    }

    /// Ends the core; its last events go into the log too.
    pub fn shutdown(&mut self, keep_links: bool) -> Vec<Event> {
        let events = self.core.shutdown(keep_links);
        self.log.extend(events.iter().cloned());
        events
    }

    /// Runs the net until an event not yet waited for matches; all events go into the log.
    pub fn wait(&mut self, what: &str, f: impl Fn(&Event) -> bool) -> Event {
        let net = self.net();
        let mut found = None;
        net.run_until(TIMEOUT, || {
            self.pump();
            found = self.pending.iter().position(&f).map(|i| self.pending.remove(i));
            found.is_some()
        });
        found.unwrap_or_else(|| panic!("timeout waiting for {what}; events: {:#?}", self.log))
    }

    /// Runs the net until the text of a channel contains `s`.
    pub fn wait_text(&mut self, channel: usize, kind: OutputKind, s: &str) {
        let net = self.net();
        let found = net.run_until(TIMEOUT, || {
            self.pump();
            self.text(channel, kind).contains(s)
        });
        assert!(
            found,
            "timeout waiting for {s:?} in channel {channel}: {:?}",
            self.text(channel, kind)
        );
    }

    /// Lets the virtual time `d` pass and takes the events.
    pub fn advance(&mut self, d: Duration) {
        self.net().advance(d);
        self.pump();
    }

    pub fn text(&self, channel: usize, kind: OutputKind) -> String {
        self.log
            .iter()
            .filter_map(|e| match e {
                Event::Output { channel: c, kind: k, text }
                    if c.index() == channel && *k == kind =>
                {
                    Some(text.as_str())
                }
                _ => None,
            })
            .collect()
    }

    pub fn connected(&mut self, channel: usize) {
        self.wait(
            "connected",
            |e| matches!(e, Event::Connected { channel: c, .. } if c.get() == channel),
        );
    }

    pub fn disconnected(&mut self, channel: usize) -> DisconnectReason {
        match self.wait(
            "disconnected",
            |e| matches!(e, Event::Disconnected { channel: c, .. } if c.get() == channel),
        ) {
            Event::Disconnected { reason, .. } => reason,
            _ => unreachable!(),
        }
    }

    /// A connect on port 0: the channel the core chose, or why not.
    pub fn connect(&mut self, my_call: &str, path: &str) -> Result<usize, ConnectError> {
        self.cmd(Command::Connect {
            request: paxcore::RequestId::default(),
            channel: None,
            port: PortId(0),
            radio: None,
            my_call: my_call.into(),
            path: path.into(),
        });
        match self.wait("connect result", |e| matches!(e, Event::ConnectResult { .. })) {
            Event::ConnectResult { channel, result, .. } => {
                result.map(|_| channel.map_or(0, paxcore::ChannelNo::get))
            }
            _ => unreachable!(),
        }
    }

    /// The first [`Event::LinksSaved`] of `events`.
    pub fn saved(events: &[Event]) -> Vec<paxcore::SavedLink> {
        events
            .iter()
            .find_map(|e| match e {
                Event::LinksSaved { links: v } => Some(v.clone()),
                _ => None,
            })
            .expect("links saved")
    }
}
