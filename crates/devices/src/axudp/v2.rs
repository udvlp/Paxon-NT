//! AXUDP version 2, as the receivers of dxlAPRS (AFSK, FSK, LoRa) can send it: before the frame
//! goes a text that says how it came in, and the FCS is over both.
//!
//! The text begins with the byte 1 and the state of the other station's modem, a digit whose
//! bits mean its PTT (1), its DCD (2) and frames that wait there (4), or a `?` that asks for this
//! state. Fields follow, each a letter, a decimal number and a space, and a NUL ends it. The
//! fields read here are `V`, the level in dB, and `Q`, the quality in percent; others (`T` the
//! TXDELAY heard, `S` the signal-to-noise ratio, `A` the frequency offset) are passed over. A
//! message without a frame tells the state alone.
//!
//! Paxon reads version 2 and sends version 1, which everybody reads.

/// The longest text before a frame.
const MAX_HEADER: usize = 100;

/// How a frame came in at the other station.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Signal {
    /// In dB: below full scale of a sound card, or the field strength of a receiver.
    pub level: i8,
    /// In percent; 0: not told.
    pub quality: u8,
}

/// What a datagram whose FCS is right holds.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Content<'a> {
    /// A frame, with the signal if version 2 has told it.
    Frame(&'a [u8], Option<Signal>),
    /// Version 2 without an AX.25 frame.
    Other,
}

/// The text before a frame: its signal and its length; None: there is none.
fn header(content: &[u8]) -> Option<(Option<Signal>, usize)> {
    let [1, b'0'..=b'7' | b'?', rest @ ..] = content else { return None };
    let end = rest.iter().take(MAX_HEADER).position(|&b| b == 0)?;
    let (mut level, mut quality) = (None, 0);
    for field in rest[..end].split_inclusive(|&b| b == b' ') {
        let [name, number @ .., b' '] = field else { return None };
        let number: i32 = std::str::from_utf8(number).ok()?.parse().ok()?;
        match name {
            // (a receiver that does not know it says -32768)
            b'V' if number > i32::from(i16::MIN) => {
                level = Some(number.clamp(i8::MIN.into(), i8::MAX.into()) as i8);
            }
            b'Q' => quality = number.clamp(0, 100) as u8,
            n if n.is_ascii_alphabetic() => {}
            _ => return None,
        }
    }
    Some((level.map(|level| Signal { level, quality }), 2 + end + 1))
}

/// Splits what a datagram holds (without its FCS). A frame of version 1 never looks like a text
/// before a frame, but for one with the short header of FlexNet, whose second byte is odd: there
/// an AX.25 frame must follow.
pub(super) fn split(content: &[u8]) -> Content<'_> {
    let Some((signal, length)) = header(content) else { return Content::Frame(content, None) };
    let frame = &content[length..];
    if ax25::Frame::decode(frame).is_some() {
        return Content::Frame(frame, signal);
    }
    if content[1] & 1 == 0 || frame.is_empty() {
        return Content::Other;
    }
    Content::Frame(content, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::queue::tests::frame;

    fn with(header: &str, frame: &[u8]) -> Vec<u8> {
        [header.as_bytes(), &[0], frame].concat()
    }

    #[test]
    fn the_text_before_a_frame() {
        let f = frame(0x03, "hello");
        let signal = |level, quality| Some(Signal { level, quality });
        for (header, told) in [
            ("\x010", None),
            ("\x012T300 V-9 Q100 ", signal(-9, 100)),
            // LoRa
            ("\x010T0 V-117 S-12 A-300 Q43 ", signal(-117, 43)),
            // no quality, one that is none, a level beyond the range
            ("\x010V-12 S30 ", signal(-12, 0)),
            ("\x010V-200 Q-5 ", signal(-128, 0)),
            ("\x010V-32768 Q50 ", None),
            // a field to come
            ("\x013z7 V3 ", signal(3, 0)),
            ("\x01?V-1 ", signal(-1, 0)),
        ] {
            assert_eq!(split(&with(header, &f)), Content::Frame(&f, told), "{header:?}");
        }
    }

    #[test]
    fn no_frame_for_layer_2() {
        for (header, rest) in [
            ("\x010", &b""[..]),
            ("\x013D0 B1200 t250 ", b""),
            // no callsigns of AX.25
            ("\x010V-90 X2 ", b"DL/OE5ABC-10>APRS:!4800.00N/01300.00E>"),
        ] {
            assert_eq!(split(&with(header, rest)), Content::Other, "{header:?}");
        }
    }

    /// What is no text before a frame is a frame of version 1.
    #[test]
    fn frames_of_version_1_stay() {
        let f = frame(0x03, "hello");
        let long = format!("\x010{}", "V1 ".repeat(50));
        let mut others = vec![f.clone(), b"\x011\0text of a short frame".to_vec()];
        for header in ["\x010V", "\x010V-", "\x010V1", "\x0101 ", "\x010 ", "\x018", "\x020", &long]
        {
            others.push(with(header, &f));
        }
        for o in &others {
            assert_eq!(split(o), Content::Frame(o, None), "{o:?}");
        }
    }
}
