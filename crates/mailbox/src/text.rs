//! Text on its way: a string of this crate holds one character (U+0000 to U+00FF) for each byte,
//! which goes both ways without loss, whatever character set the visitors use.

/// The bytes as a string of this crate.
pub fn from_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

/// ... and back.
pub fn to_bytes(text: &str) -> Vec<u8> {
    text.chars().map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?')).collect()
}

/// What a visitor has typed as a name or a title: without control characters, at most `most`
/// characters.
pub(crate) fn clean(text: &str, most: usize) -> String {
    let shown = |c: &char| *c >= ' ' && *c != '\u{7F}';
    text.trim().chars().filter(shown).take(most).collect::<String>().trim_end().into()
}

/// Whether `text` has `part` in it, whatever the case of its letters.
pub(crate) fn has(text: &str, part: &str) -> bool {
    text.to_ascii_uppercase().contains(&part.to_ascii_uppercase())
}
