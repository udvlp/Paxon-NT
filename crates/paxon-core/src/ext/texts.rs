//! The stored texts (greeting, end, info, news) and their variables.

/// Text kinds (the ids of the stored texts).
pub mod text_kind {
    pub const GREETING: u8 = 0;
    pub const END: u8 = 1;
    pub const INFO: u8 = 2;
    pub const NEWS: u8 = 3;
}

/// The global text of a kind (the settings' texts), with CR line ends as sent.
pub fn global_text(texts: &config::Texts, kind: u8) -> String {
    wire_text(&settings_text(texts, kind, i18n::language()))
}

/// The global text of a kind as the settings keep it (lines ending in LF). A greeting or
/// end that is not set is the program's in `language`: it follows the language of the
/// program until the user sets a text.
pub fn settings_text(texts: &config::Texts, kind: u8, language: i18n::Language) -> String {
    match texts.get(kind as usize) {
        Some(t) => t.to_string(),
        None => default_text(kind, language).unwrap_or_default(),
    }
}

/// The program's greeting and end (`//quit`) in `language`, lines ending in LF; None for
/// the other kinds, which are empty until set.
pub fn default_text(kind: u8, language: i18n::Language) -> Option<String> {
    let id = match kind {
        text_kind::GREETING => i18n::texts::DEFAULT_CONNECT_TEXT,
        text_kind::END => i18n::texts::DEFAULT_QUIT_TEXT,
        _ => return None,
    };
    // the catalog has them as they are sent
    Some(id.text_in(language).replace('\r', "\n"))
}

/// A text of the settings (lines ending in LF) with the line ends of packet radio (CR).
pub fn wire_text(s: &str) -> String {
    s.replace('\n', "\r")
}

/// The station's text of the kind (the entry of the call, else of the call
/// without SSID), after the global one if the entry says so or has none; "%N" is the station's
/// name from the database, else its call ("?" without connection), "%%" a percent sign, other
/// sequences stay; LF is dropped.
pub fn station_text(
    db: &stationdb::Repository,
    texts: &config::Texts,
    kind: u8,
    call: Option<&str>,
) -> String {
    let global = global_text(texts, kind);
    let s = match call.and_then(|c| db.text(c, kind)) {
        Some(t) if t.default_before => global + &t.text,
        Some(t) => t.text,
        None => global,
    };
    let name = match call {
        Some(c) => {
            let n = db.name(c);
            if n.is_empty() { c.to_string() } else { n.to_string() }
        }
        None => "?".to_string(),
    };
    expand_variables(&s, &name)
}

/// The variables of a text: "%N" is `name`, "%%" a percent sign, other sequences stay; LF is
/// dropped.
pub fn expand_variables(text: &str, name: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '%' => match chars.next() {
                None => out.push('%'),
                Some('n' | 'N') => out.push_str(name),
                Some('%') => out.push('%'),
                Some('\n') => out.push('%'),
                Some(o) => {
                    out.push('%');
                    out.push(o);
                }
            },
            '\n' => {}
            c => out.push(c),
        }
    }
    out
}
