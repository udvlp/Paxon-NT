//! The numbers the core and its clients name things by: connection channels, consoles. Each
//! goes over the wire as the plain number it was before (the golden files of `proto` and
//! `paxcore` hold the bytes).

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::api::MAX_CHANNELS;

/// A connection channel, 1..=[`MAX_CHANNELS`]. The monitor is no channel but a
/// [`Console`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(into = "u8", try_from = "u8")]
pub struct ChannelNo(u8);

impl ChannelNo {
    /// The first channel.
    pub const FIRST: ChannelNo = ChannelNo(1);

    /// Channel `n`; None for 0 and above [`MAX_CHANNELS`].
    pub const fn new(n: usize) -> Option<ChannelNo> {
        if n == 0 || n > MAX_CHANNELS { None } else { Some(ChannelNo(n as u8)) }
    }

    /// The number, 1..=[`MAX_CHANNELS`].
    pub const fn get(self) -> usize {
        self.0 as usize
    }

    /// Channels 1..=`count`.
    pub fn up_to(count: usize) -> impl DoubleEndedIterator<Item = ChannelNo> + Clone {
        (1..=count.min(MAX_CHANNELS)).filter_map(ChannelNo::new)
    }
}

/// Compared with its number.
impl PartialEq<usize> for ChannelNo {
    fn eq(&self, n: &usize) -> bool {
        self.get() == *n
    }
}

/// The first channel (for `..Default::default()` of the values that name their channel).
impl Default for ChannelNo {
    fn default() -> Self {
        ChannelNo::FIRST
    }
}

impl fmt::Display for ChannelNo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl From<ChannelNo> for u8 {
    fn from(c: ChannelNo) -> u8 {
        c.0
    }
}

/// Why a number is no [`ChannelNo`] or [`Console`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoChannel(pub usize);

impl fmt::Display for NoChannel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "no channel {}", self.0)
    }
}

impl std::error::Error for NoChannel {}

impl TryFrom<u8> for ChannelNo {
    type Error = NoChannel;

    fn try_from(n: u8) -> Result<ChannelNo, NoChannel> {
        ChannelNo::new(n.into()).ok_or(NoChannel(n.into()))
    }
}

/// A console: the monitor or the console of a connection channel. On the wire the number of
/// the channel, 0 for the monitor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(into = "u8", try_from = "u8")]
pub enum Console {
    Monitor,
    Channel(ChannelNo),
}

impl Console {
    /// Console `n`: 0 the monitor, else the channel.
    pub const fn new(n: usize) -> Option<Console> {
        if n == 0 {
            return Some(Console::Monitor);
        }
        match ChannelNo::new(n) {
            Some(c) => Some(Console::Channel(c)),
            None => None,
        }
    }

    /// The number: 0 for the monitor, else the channel's (the index of the journals and the
    /// consoles of the window).
    pub const fn index(self) -> usize {
        match self {
            Console::Monitor => 0,
            Console::Channel(c) => c.get(),
        }
    }

    /// The channel; None for the monitor.
    pub const fn channel(self) -> Option<ChannelNo> {
        match self {
            Console::Monitor => None,
            Console::Channel(c) => Some(c),
        }
    }

    pub const fn is_monitor(self) -> bool {
        matches!(self, Console::Monitor)
    }

    /// The monitor and channels 1..=`count`.
    pub fn up_to(count: usize) -> impl DoubleEndedIterator<Item = Console> + Clone {
        std::iter::once(Console::Monitor).chain(ChannelNo::up_to(count).map(Console::Channel))
    }
}

/// Compared with its number (0: the monitor).
impl PartialEq<usize> for Console {
    fn eq(&self, n: &usize) -> bool {
        self.index() == *n
    }
}

impl From<ChannelNo> for Console {
    fn from(c: ChannelNo) -> Console {
        Console::Channel(c)
    }
}

impl From<Console> for u8 {
    fn from(c: Console) -> u8 {
        match c {
            Console::Monitor => 0,
            Console::Channel(c) => c.into(),
        }
    }
}

impl TryFrom<u8> for Console {
    type Error = NoChannel;

    fn try_from(n: u8) -> Result<Console, NoChannel> {
        Console::new(n.into()).ok_or(NoChannel(n.into()))
    }
}

impl fmt::Display for Console {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.index().fmt(f)
    }
}

/// A port of the core: the number the program gives a device of its settings when it adds it
/// ([`Command::AddPort`](crate::Command::AddPort)). Not the number the monitor shows for it
/// ([`Command::DeviceNumbers`](crate::Command::DeviceNumbers)).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct PortId(pub u32);

impl fmt::Display for PortId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A link on a port: on a frame port the handle of its AX.25 engine, on a link port the
/// device's (TNC channel, FlexNet QSO). Unique on its port only.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct LinkHandle(pub u32);

/// The handle of a device's link (hostmode channel, FlexNet QSO).
impl From<u16> for LinkHandle {
    fn from(handle: u16) -> LinkHandle {
        LinkHandle(u32::from(handle))
    }
}

impl fmt::Display for LinkHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A channel or none, as 0 on the wire ([`Event::ConnectResult`](crate::Event::ConnectResult)).
pub(crate) mod channel_or_zero {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::ChannelNo;

    pub fn serialize<S: Serializer>(c: &Option<ChannelNo>, s: S) -> Result<S::Ok, S::Error> {
        c.map_or(0, u8::from).serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<ChannelNo>, D::Error> {
        let n = u8::deserialize(d)?;
        if n == 0 {
            Ok(None)
        } else {
            ChannelNo::try_from(n).map(Some).map_err(serde::de::Error::custom)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(ChannelNo::new(0), None);
        assert_eq!(ChannelNo::new(MAX_CHANNELS + 1), None);
        assert_eq!(ChannelNo::new(40).map(ChannelNo::get), Some(40));
        assert_eq!(Console::new(0), Some(Console::Monitor));
        assert_eq!(Console::new(3).map(Console::index), Some(3));
        assert!(Console::Monitor < Console::Channel(ChannelNo::FIRST));
        let all: Vec<usize> = Console::up_to(3).map(Console::index).collect();
        assert_eq!(all, [0, 1, 2, 3]);
    }

    #[test]
    fn wire() {
        let mut b = Vec::new();
        ciborium::into_writer(&Console::new(7).unwrap(), &mut b).unwrap();
        let mut n = Vec::new();
        ciborium::into_writer(&7usize, &mut n).unwrap();
        assert_eq!(b, n);
        let c: Result<ChannelNo, _> = ciborium::from_reader(&[0u8][..]);
        assert!(c.is_err());
        let m: Console = ciborium::from_reader(&[0u8][..]).unwrap();
        assert_eq!(m, Console::Monitor);
    }
}
