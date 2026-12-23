//! What a slicer does with its bits: AX.25 (HDLC) and FX.25 on the bits after NRZI, IL2P on
//! the bits as sliced.

use crate::hdlc::{Deframer, End, Nrzi};
use crate::{fx25, il2p};

/// What a slicer has found in its bits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Found {
    /// A frame, whole or corrected.
    Frame {
        frame: Vec<u8>,
        /// The bytes the error correction has corrected.
        corrected: usize,
        /// The length of the frame on the air in bits.
        bits: u32,
        /// The bits since its end (an FX.25 block delivers its frame at the block's end).
        lag: u32,
    },
    /// A frame that began `bits` ago and is damaged.
    Damaged { bits: u32 },
}

#[cfg(test)]
impl Found {
    pub(crate) fn frame(self) -> Option<Vec<u8>> {
        match self {
            Found::Frame { frame, .. } => Some(frame),
            Found::Damaged { .. } => None,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Decoders {
    nrzi: Nrzi,
    deframer: Deframer,
    fx25: fx25::Receiver,
    il2p: il2p::Receiver,
}

impl Decoders {
    /// `il2p_crc`: IL2P packets carry the trailing CRC, and it must fit.
    pub(crate) fn new(il2p_crc: bool) -> Decoders {
        Decoders {
            nrzi: Nrzi::default(),
            deframer: Deframer::default(),
            fx25: fx25::Receiver::default(),
            il2p: il2p::Receiver::new(il2p_crc),
        }
    }

    /// The next bit: `level` as sliced, `line` the level NRZI decodes (the same, or what the
    /// G3RUH descrambler made of it); the frames it completes go to `found`.
    pub(crate) fn push(&mut self, level: bool, line: bool, found: &mut Vec<Found>) {
        let bit = self.nrzi.decode(line);
        found.extend(self.deframer.feed(bit).map(|end| match end {
            End::Frame(frame, bits) => Found::Frame { frame, corrected: 0, bits, lag: 0 },
            End::Damaged(bits) => Found::Damaged { bits },
        }));
        found.extend(self.fx25.push(bit));
        found.extend(self.il2p.push(level));
    }

    pub(crate) fn reset(&mut self) {
        self.nrzi = Nrzi::default();
        self.deframer.reset();
        self.fx25.reset();
        self.il2p.reset();
    }
}
