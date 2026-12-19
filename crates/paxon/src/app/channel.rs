//! One channel of the program: what the core reports of it and what the main window keeps of
//! it besides its controls. The monitor is channel 0.

use paxcore::{ChannelInfo, ChannelNo, LinkStatus};

use super::{actions::ChannelUi, model::Model};

#[derive(Default)]
pub(super) struct Channel {
    /// The connection as the core last reported it.
    pub(super) info: ChannelInfo,
    /// The link of a link device (hostmode, FlexNet), as last reported.
    pub(super) link: Option<LinkStatus>,
    /// Log file, transfer, send queue and mailbox list (actions).
    pub(super) ui: ChannelUi,
    /// Something came while it was not the active channel (its button shows it).
    pub(super) unread: bool,
    /// The text of its input line and its colours as last written (textbuffers).
    pub(super) input_written: Option<(String, Vec<widgets::Rgb>)>,
}

impl Channel {
    /// Channel `no`; the monitor (0) has no connection, its `info` is never told.
    pub(super) fn new(no: usize) -> Channel {
        Channel {
            info: ChannelInfo {
                channel: ChannelNo::new(no).unwrap_or_default(),
                ..ChannelInfo::default()
            },
            ..Channel::default()
        }
    }
}

impl Model {
    /// The channels with a console besides the monitor.
    pub(super) fn channel_count(&self) -> usize {
        self.channels.len() - 1
    }

    /// Makes `n` channels besides the monitor: new ones empty, those above dropped.
    pub(super) fn set_channel_count(&mut self, n: usize) {
        let old = self.channels.len();
        self.channels.truncate(n + 1);
        self.channels.extend((old..=n).map(Channel::new));
    }

    pub(super) fn info(&self, no: usize) -> Option<&ChannelInfo> {
        self.channels.get(no).map(|c| &c.info)
    }

    pub(super) fn info_mut(&mut self, no: usize) -> Option<&mut ChannelInfo> {
        self.channels.get_mut(no).map(|c| &mut c.info)
    }

    pub(super) fn channel_ui(&self, no: usize) -> Option<&ChannelUi> {
        self.channels.get(no).map(|c| &c.ui)
    }

    pub(super) fn channel_ui_mut(&mut self, no: usize) -> Option<&mut ChannelUi> {
        self.channels.get_mut(no).map(|c| &mut c.ui)
    }

    /// Something came on `channel` (received text, connected, disconnected): marked unless it
    /// is the active one.
    pub(super) fn mark_received(&mut self, channel: usize) {
        if channel != self.active
            && channel > 0
            && let Some(c) = self.channels.get_mut(channel)
        {
            c.unread = true;
        }
    }

    /// The channel became the active one: nothing new on it.
    pub(super) fn mark_read(&mut self, no: usize) {
        if let Some(c) = self.channels.get_mut(no) {
            c.unread = false;
        }
    }
}
