//! A frame: its length (u32 big-endian), then as many bytes.

use std::io::{Read, Write};

use crate::Error;

/// The longest frame taken (a page of a journal, the station database); a longer one ends the
/// connection.
pub const MAX_FRAME: usize = 16 << 20;

/// `payload` as a frame.
pub fn frame(payload: &[u8]) -> Vec<u8> {
    let mut f = Vec::with_capacity(4 + payload.len());
    f.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    f.extend_from_slice(payload);
    f
}

pub fn write_frame(w: &mut impl Write, payload: &[u8]) -> Result<(), Error> {
    if payload.len() > MAX_FRAME {
        return Err(Error::TooLarge(payload.len()));
    }
    w.write_all(&frame(payload))?;
    w.flush()?;
    Ok(())
}

pub fn read_frame(r: &mut impl Read) -> Result<Vec<u8>, Error> {
    read_frame_up_to(r, MAX_FRAME)
}

/// A frame of at most `max` bytes. The memory grows with the bytes as they come, not with
/// the length the peer claims (CC-8).
pub fn read_frame_up_to(r: &mut impl Read, max: usize) -> Result<Vec<u8>, Error> {
    let mut len = [0; 4];
    r.read_exact(&mut len)?;
    let len = u32::from_be_bytes(len) as usize;
    if len > max {
        return Err(Error::TooLarge(len));
    }
    let mut payload = Vec::with_capacity(len.min(64 * 1024));
    r.take(len as u64).read_to_end(&mut payload)?;
    if payload.len() < len {
        return Err(Error::Io(std::io::ErrorKind::UnexpectedEof.into()));
    }
    Ok(payload)
}

/// Frames out of bytes as they come (a socket read, a WebSocket message).
#[derive(Default)]
pub struct FrameDecoder {
    buf: Vec<u8>,
}

impl FrameDecoder {
    pub fn push(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// The next whole frame, if one has come.
    pub fn next_frame(&mut self) -> Result<Option<Vec<u8>>, Error> {
        let Some(len) = self.buf.first_chunk::<4>() else {
            return Ok(None);
        };
        let len = u32::from_be_bytes(*len) as usize;
        if len > MAX_FRAME {
            return Err(Error::TooLarge(len));
        }
        if self.buf.len() < 4 + len {
            return Ok(None);
        }
        let payload = self.buf[4..4 + len].to_vec();
        self.buf.drain(..4 + len);
        Ok(Some(payload))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_come_whole_however_the_bytes_are_cut() {
        let mut bytes = frame(b"abc");
        bytes.extend(frame(b""));
        bytes.extend(frame(&[7; 300]));
        let mut d = FrameDecoder::default();
        let mut got = Vec::new();
        for b in &bytes {
            d.push(&[*b]);
            while let Some(f) = d.next_frame().unwrap() {
                got.push(f);
            }
        }
        assert_eq!(got, [b"abc".to_vec(), vec![], vec![7; 300]]);
        assert_eq!(read_frame(&mut &bytes[..]).unwrap(), b"abc");
    }

    #[test]
    fn a_frame_too_long_is_refused() {
        let mut d = FrameDecoder::default();
        d.push(&(MAX_FRAME as u32 + 1).to_be_bytes());
        assert!(matches!(d.next_frame(), Err(Error::TooLarge(_))));
    }
}
