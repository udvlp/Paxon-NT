//! Links kept across the end of the program: saved at the end, resumed at the next start.

use std::sync::atomic::Ordering;

use super::{Core, FrameLayer};
use crate::api::{ChannelNo, ConnStatus, DisconnectReason, Event, SavedLink};
use crate::channel::Out;
use crate::connection::{Connection, split_path};
use crate::ids::PortId;
use crate::link::{DiscLevel, LinkLayer, LinkRef};
use crate::say::Say;

impl Core {
    /// A saved link that cannot continue: its connection ends with a link failure.
    pub(super) fn drop_saved(&mut self, s: &SavedLink) {
        let Some(ch) = self.restore_channel(s.channel) else {
            return;
        };
        let handle = LinkRef::Link(s.handle);
        let mut c = Connection::new(s.port, handle, ch, &s.my_call, &s.path, s.outgoing);
        c.status = ConnStatus::Connected;
        let stamp = self.settings.timestamp.then_some(self.now.wall);
        let mut out = Out { events: &mut self.events, chan: &mut self.channels[ch.get()] };
        c.disconnected(DisconnectReason::LinkFailure, stamp, &mut out, self.ext.as_ref());
    }

    /// The channel a restored connection had, if free, else the next free one.
    pub(super) fn restore_channel(&self, ch: Option<ChannelNo>) -> Option<ChannelNo> {
        ch.filter(|ch| self.channels.get(ch.get()).is_some_and(|c| !c.used))
            .or_else(|| self.next_free_channel())
    }

    /// The connection of a saved link on port `port`, channel `ch`, up again without texts.
    pub(super) fn restore_connection(&mut self, port: PortId, ch: ChannelNo, s: &SavedLink) {
        let handle = LinkRef::Link(s.handle);
        let mut c = Connection::new(port, handle, ch, &s.my_call, &s.path, s.outgoing);
        c.real_path = s.real_path.clone();
        c.history = s.history.clone();
        c.station_type = s.station_type;
        c.local_echo = s.local_echo;
        c.bin_mode = s.bin_mode;
        c.compression.on = s.compression;
        c.charset = s.charset;
        c.utf8 = s.utf8;
        c.send_connect_text = false;
        self.equip(&mut c);
        let ci = self.add_connection(c);
        self.with_conn(ci, |c, cx| c.established(true, cx));
    }

    /// The links kept at the last end of the program continue on the frame port `pi`.
    pub(super) fn resume_links(&mut self, pi: usize, saved: Vec<SavedLink>) {
        let port = self.ports[pi].no;
        for s in saved {
            let imported = self.ports[pi].frame().is_some_and(|f| {
                s.l2.as_ref().is_some_and(|l2| f.engine.restore_link(s.handle.0, l2))
            });
            let Some(ch) = self.restore_channel(s.channel) else {
                // no channel for it: the other station is told with a DISC instead of holding
                // the link until its link failure, and the user learns why it is gone
                if imported && let Some(f) = self.ports[pi].frame() {
                    f.disconnect(s.handle, DiscLevel::Cancel);
                    let (call, _) = split_path(&s.path);
                    self.events.push(Event::Message {
                        text: self.ext.say(&Say::LinkNotResumed(call.to_string())),
                    });
                }
                continue;
            };
            if !imported {
                self.drop_saved(&s);
                continue;
            }
            self.restore_connection(port, ch, &s);
        }
    }

    /// The links of port `pi` in information transfer leave layer 2 (a frame port without
    /// DISC; a link port leaves them in the TNC or kernel, the data still waiting goes to the
    /// device first).
    fn save_links(&mut self, pi: usize) -> Vec<SavedLink> {
        let no = self.ports[pi].no;
        let mut kept = Vec::new();
        let mut ci = 0;
        while ci < self.conns.len() {
            let c = &mut self.conns[ci];
            let link = match c.handle {
                LinkRef::Link(link) if c.port == no && c.status == ConnStatus::Connected => link,
                _ => {
                    ci += 1;
                    continue;
                }
            };
            let Some(l2) = self.ports[pi].layer().save(link, &mut c.device_queue) else {
                ci += 1;
                continue;
            };
            let c = self.conns.remove(ci);
            self.channels[c.channel.get()].used = false;
            kept.push(SavedLink {
                port: no,
                handle: link,
                l2,
                my_call: c.my_call.clone(),
                path: c.path(),
                real_path: c.real_path.clone(),
                outgoing: c.outgoing,
                history: c.history.clone(),
                channel: Some(c.channel),
                station_type: c.station_type,
                local_echo: c.local_echo,
                bin_mode: c.bin_mode,
                compression: c.compression.on,
                charset: c.charset,
                utf8: c.utf8,
            });
        }
        kept
    }

    pub(super) fn shutdown(&mut self, keep_links: bool) {
        self.keep_convers(true);
        self.save_radios(true);
        let mut kept = Vec::new();
        if keep_links && self.node.is_some() {
            // the node with all its links at one moment, when nothing is under way inside
            self.end_access_links();
            self.run_ports();
            for i in 0..self.ports.len() {
                if self.ports[i].running {
                    kept.extend(self.save_links(i));
                }
            }
            self.keep_node();
        }
        self.quit = true;
        self.end_program_links();
        for i in 0..self.ports.len() {
            // a port not yet open: its links stay as they were saved
            if let Some(o) = self.ports[i].opening.take() {
                o.cancel.store(true, Ordering::SeqCst);
                if keep_links {
                    kept.extend(o.saved);
                }
                continue;
            }
            // nor those of a port whose transport has not come yet
            if let Some((saved, _)) = self.ports[i].waiting.take()
                && keep_links
            {
                kept.extend(saved);
            }
            if self.ports[i].running {
                if keep_links {
                    kept.extend(self.save_links(i));
                }
                self.stop_port(i, true, None, keep_links);
            }
            // also the transport of a port that has gone and waits to open again
            if let Some(t) = self.ports[i].frame().and_then(|f| f.transport.take()) {
                self.worker.run(FrameLayer::close_job(t));
            }
        }
        if keep_links {
            self.events.push(Event::LinksSaved { links: kept });
        }
    }
}
