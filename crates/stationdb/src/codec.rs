//! Byte-level encodings of the station database file of the earlier Paxon (Delphi):
//! Windows-1252 strings.

/// Decodes Windows-1252 bytes (the five undefined bytes are the C1 control characters).
/// Lossless: [`encode_ansi`] gives the bytes back.
pub fn decode_ansi(bytes: &[u8]) -> String {
    cp1252::decode(bytes)
}

/// Encodes as Windows-1252. Characters outside it become `?`; the flag tells
/// whether that happened.
pub fn encode_ansi(text: &str) -> (Vec<u8>, bool) {
    let mut lossy = false;
    let bytes = text
        .chars()
        .map(|c| {
            cp1252::encode_char(c).unwrap_or_else(|| {
                lossy = true;
                b'?'
            })
        })
        .collect();
    (bytes, lossy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ansi_round_trip_all_bytes() {
        let bytes: Vec<u8> = (0..=255).collect();
        let text = decode_ansi(&bytes);
        assert_eq!(text.chars().count(), 256);
        assert_eq!(encode_ansi(&text), (bytes, false));
        assert_eq!(decode_ansi(&[0xE4, 0x80]), "ä€");
        assert_eq!(encode_ansi("a\u{4E2D}"), (b"a?".to_vec(), true));
    }
}
