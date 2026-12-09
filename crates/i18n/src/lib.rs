//! The texts of the program in German, English and French.
//!
//! The catalogs `texts/de.toml`, `en.toml` and `fr.toml` hold every text under a key; build.rs
//! builds them in, a constant per text: `[connect] ui-destination` is
//! `connect::UI_DESTINATION`, the texts of the forms are below `form`. A text missing in a
//! translation is shown in German. The language is set once at the start ([`set_language`],
//! German until then).
//!
//! ```
//! use i18n::{tr, devices, hostmode};
//! assert_eq!(tr!(devices::REMOVE_DEVICE), "Gerät wirklich entfernen?");
//! assert_eq!(tr!(hostmode::ERROR_COUNT, 3), "3 Fehler");
//! ```
//!
//! [`format`] formats the texts with arguments (`{}`, `{0}`, `{:02}`, `{:08X}`, `{:.0n}` ...).

use std::sync::atomic::{AtomicU8, Ordering};

// part of build.rs; here for its tests
#[cfg(test)]
mod catalog;
mod format;
#[cfg(test)]
mod tests;

pub use format::{Arg, SeparatorSource, format, set_separator_source, thousands};

include!(concat!(env!("OUT_DIR"), "/tables.rs"));

/// A text of the catalogs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Id(u16);

/// The languages of the program: German (the original), English and French.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Language {
    #[default]
    German,
    English,
    French,
}

impl Language {
    /// All languages.
    pub const ALL: [Language; 3] = [Language::German, Language::English, Language::French];

    /// The language of a code: the setting's "DE", "EN", "FR" or the language directories'
    /// "DEU", "ENU", "FRA" (any case). Other codes (a language file Paxon does not have) give
    /// `None`.
    pub fn from_code(code: &str) -> Option<Language> {
        match code.to_ascii_uppercase().as_str() {
            "DE" | "DEU" => Some(Language::German),
            "EN" | "ENU" => Some(Language::English),
            "FR" | "FRA" => Some(Language::French),
            _ => None,
        }
    }

    /// The code of the setting: "DE", "EN", "FR".
    pub fn code(self) -> &'static str {
        self.pick("DE", "EN", "FR")
    }

    fn index(self) -> u8 {
        self as u8
    }

    /// The value for this language, where a layout differs between the languages (a wider
    /// field for a longer text).
    pub fn pick<T>(self, german: T, english: T, french: T) -> T {
        match self {
            Language::German => german,
            Language::English => english,
            Language::French => french,
        }
    }
}

static LANGUAGE: AtomicU8 = AtomicU8::new(0);

/// Sets the language of all messages. Called once at the start.
pub fn set_language(language: Language) {
    LANGUAGE.store(language.index(), Ordering::Relaxed);
}

/// The language of the messages.
pub fn language() -> Language {
    match LANGUAGE.load(Ordering::Relaxed) {
        1 => Language::English,
        2 => Language::French,
        _ => Language::German,
    }
}

impl Id {
    /// The text `section.key`, e.g. `"devices.remove-device"`.
    pub fn by_name(name: &str) -> Option<Id> {
        NAMES.iter().position(|n| *n == name).map(|i| Id(i as u16))
    }

    /// All texts.
    pub fn all() -> impl Iterator<Item = Id> {
        (0..COUNT).map(|i| Id(i as u16))
    }

    /// `section.key`.
    pub fn name(self) -> &'static str {
        NAMES[usize::from(self.0)]
    }

    /// The text in the language set.
    pub fn text(self) -> &'static str {
        self.text_in(language())
    }

    /// The text in `language`; German where there is no translation.
    pub fn text_in(self, language: Language) -> &'static str {
        let i = usize::from(self.0);
        match language {
            Language::German => None,
            Language::English => ENU[i],
            Language::French => FRA[i],
        }
        .unwrap_or(DEU[i])
    }

    /// The translation into `language`, `None` for German or where there is none.
    pub fn translation(self, language: Language) -> Option<&'static str> {
        match language {
            Language::German => None,
            Language::English => ENU[usize::from(self.0)],
            Language::French => FRA[usize::from(self.0)],
        }
    }
}

impl std::fmt::Display for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.text())
    }
}

/// A text in the language set, as `&'static str`; with arguments formatted by [`format`] into
/// a `String`.
///
/// `tr!(main::CLEAR_CONSOLE)`, `tr!(hostmode::ERROR_COUNT, n)`.
#[macro_export]
macro_rules! tr {
    ($id:expr) => {
        $id.text()
    };
    ($id:expr, $($arg:expr),+ $(,)?) => {
        $crate::format($id.text(), &[$($crate::Arg::from($arg)),+])
    };
}
