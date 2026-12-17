//! What a slicer does with its bits: AX.25 (HDLC) and FX.25 on the bits after NRZI, IL2P on
//! the bits as sliced.

use crate::hdlc::{Deframer, Nrzi};
use crate::{fx25, il2p};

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
    /// G3RUH descrambler made of it); the frames it completes go to `frame`, with the bits
    /// since the frame ended (an FX.25 block delivers its frame at its end).
    pub(crate) fn push(&mut self, level: bool, line: bool, frame: &mut impl FnMut(Vec<u8>, u32)) {
        let bit = self.nrzi.decode(line);
        if let Some(f) = self.deframer.push(bit) {
            frame(f, 0);
        }
        if let Some((f, lag)) = self.fx25.push(bit) {
            frame(f, lag);
        }
        if let Some(f) = self.il2p.push(level) {
            frame(f, 0);
        }
    }

    pub(crate) fn reset(&mut self) {
        self.nrzi = Nrzi::default();
        self.deframer.reset();
        self.fx25.reset();
        self.il2p.reset();
    }
}
