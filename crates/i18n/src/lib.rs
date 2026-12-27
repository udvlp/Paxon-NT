//! The texts of the program in German, English, French, Spanish, Italian, Portuguese and
//! Dutch.
//!
//! The catalogs `texts/de.toml`, `en.toml` and `fr.toml` hold every text under a key; build.rs
//! builds them in, a constant per text: `[connect] ui-destination` is
//! `connect::UI_DESTINATION`, the texts of the forms are below `form`. A text missing in a
//! translation is shown in German. The language is set at the start and again when the user
//! chooses another one ([`set_language`], German until then); [`translate`] finds the
//! translation of a text shown already.
//!
//! ```
//! use i18n::{tr, devices, hostmode};
//! assert_eq!(tr!(devices::REMOVE_DEVICE), "Gerät wirklich entfernen?");
//! assert_eq!(tr!(hostmode::ERROR_COUNT, 3), "3 Fehler");
//! ```
//!
//! [`format()`] formats the texts with arguments (`{}`, `{0}`, `{:02}`, `{:08X}`, `{:.0n}` ...).

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::OnceLock;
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

/// The languages of the program: German (the original), English, French, Spanish, Italian,
/// Portuguese and Dutch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Language {
    #[default]
    German,
    English,
    French,
    Spanish,
    Italian,
    Portuguese,
    Dutch,
}

impl Language {
    /// All languages.
    pub const ALL: [Language; 7] = [
        Language::German,
        Language::English,
        Language::French,
        Language::Spanish,
        Language::Italian,
        Language::Portuguese,
        Language::Dutch,
    ];

    /// The language of a code: the setting's "DE", "EN", "FR", "ES", "IT", "PT", "NL" or the
    /// language directories' "DEU", "ENU", "FRA", "ESP" (also "ESN"), "ITA", "PTG" (also
    /// "PTB"), "NLD" (any case). Other codes (a language file Paxon does not have) give
    /// `None`.
    pub fn from_code(code: &str) -> Option<Language> {
        match code.to_ascii_uppercase().as_str() {
            "DE" | "DEU" => Some(Language::German),
            "EN" | "ENU" => Some(Language::English),
            "FR" | "FRA" => Some(Language::French),
            "ES" | "ESP" | "ESN" => Some(Language::Spanish),
            "IT" | "ITA" => Some(Language::Italian),
            "PT" | "PTG" | "PTB" => Some(Language::Portuguese),
            "NL" | "NLD" => Some(Language::Dutch),
            _ => None,
        }
    }

    /// The code of the setting: "DE", "EN", "FR", "ES", "IT", "PT", "NL".
    pub fn code(self) -> &'static str {
        self.pick("DE", "EN", "FR", "ES", "IT", "PT", "NL")
    }

    fn index(self) -> u8 {
        self as u8
    }

    /// The value for this language, where a layout differs between the languages (a wider
    /// field for a longer text).
    #[allow(clippy::too_many_arguments, reason = "one value per language")]
    pub fn pick<T>(
        self,
        german: T,
        english: T,
        french: T,
        spanish: T,
        italian: T,
        portuguese: T,
        dutch: T,
    ) -> T {
        match self {
            Language::German => german,
            Language::English => english,
            Language::French => french,
            Language::Spanish => spanish,
            Language::Italian => italian,
            Language::Portuguese => portuguese,
            Language::Dutch => dutch,
        }
    }
}

static LANGUAGE: AtomicU8 = AtomicU8::new(0);

thread_local! {
    /// The language of a thread that has one of its own ([`isolate_thread`], [`with_language`]).
    static THREAD_LANGUAGE: Cell<Option<Language>> = const { Cell::new(None) };
}

/// Sets the language of all messages: at the start and when the user chooses another one.
/// In a thread with a language of its own ([`isolate_thread`]) only that one.
pub fn set_language(language: Language) {
    if THREAD_LANGUAGE.with(Cell::get).is_some() {
        THREAD_LANGUAGE.with(|t| t.set(Some(language)));
    } else {
        LANGUAGE.store(language.index(), Ordering::Relaxed);
    }
}

/// Runs `f` with the messages in `language`, in this thread only: a text for another station in
/// the language of that station.
pub fn with_language<R>(language: Language, f: impl FnOnce() -> R) -> R {
    /// Gives the thread back the language it had, after a panic as well.
    struct Back(Option<Language>);
    impl Drop for Back {
        fn drop(&mut self) {
            THREAD_LANGUAGE.with(|t| t.set(self.0));
        }
    }
    let _back = Back(THREAD_LANGUAGE.with(|t| t.replace(Some(language))));
    f()
}

/// The language of the messages.
pub fn language() -> Language {
    if let Some(l) = THREAD_LANGUAGE.with(Cell::get) {
        return l;
    }
    match LANGUAGE.load(Ordering::Relaxed) {
        1 => Language::English,
        2 => Language::French,
        3 => Language::Spanish,
        4 => Language::Italian,
        5 => Language::Portuguese,
        6 => Language::Dutch,
        _ => Language::German,
    }
}

/// For tests that switch the language while others run in the same process: the calling
/// thread gets a language of its own, the current one, which [`set_language`] changes from
/// now on; the other threads keep theirs.
#[doc(hidden)]
pub fn isolate_thread() {
    let l = language();
    THREAD_LANGUAGE.with(|t| t.set(Some(l)));
}

/// The translation into `to` of `text`, a text of the catalogs in `from` (a caption shown in
/// the old language when the user chooses another one); `None` for a text the catalogs do not
/// have in `from` (names, calls, texts with values in them). A text that several keys share
/// takes the translation most of them have (the first key's of equally many).
pub fn translate(text: &str, from: Language, to: Language) -> Option<&'static str> {
    const N: usize = Language::ALL.len();
    static TEXTS: [OnceLock<HashMap<&'static str, Vec<Id>>>; N] = [const { OnceLock::new() }; N];
    let texts = TEXTS[usize::from(from.index())].get_or_init(|| {
        let mut m: HashMap<&'static str, Vec<Id>> = HashMap::new();
        for id in Id::all() {
            let t = id.text_in(from);
            if !t.is_empty() {
                m.entry(t).or_default().push(id);
            }
        }
        m
    });
    let ids = texts.get(text)?;
    let count = |t: &str| ids.iter().filter(|id| id.text_in(to) == t).count();
    let mut best: Option<(&'static str, usize)> = None;
    for id in ids {
        let t = id.text_in(to);
        let n = count(t);
        if best.is_none_or(|(_, m)| n > m) {
            best = Some((t, n));
        }
    }
    best.map(|(t, _)| t)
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

    /// How many arguments the text takes; [`tr!`] checks it when the program is built.
    pub const fn args(self) -> usize {
        ARGS[self.0 as usize] as usize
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
            Language::Spanish => ESP[i],
            Language::Italian => ITA[i],
            Language::Portuguese => PTG[i],
            Language::Dutch => NLD[i],
        }
        .unwrap_or(DEU[i])
    }

    /// The translation into `language`, `None` for German or where there is none.
    pub fn translation(self, language: Language) -> Option<&'static str> {
        match language {
            Language::German => None,
            Language::English => ENU[usize::from(self.0)],
            Language::French => FRA[usize::from(self.0)],
            Language::Spanish => ESP[usize::from(self.0)],
            Language::Italian => ITA[usize::from(self.0)],
            Language::Portuguese => PTG[usize::from(self.0)],
            Language::Dutch => NLD[usize::from(self.0)],
        }
    }
}

impl std::fmt::Display for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.text())
    }
}

/// A text in the language set, as `&'static str`; with arguments formatted by [`format()`] into
/// a `String`.
///
/// `tr!(main::CLEAR_CONSOLE)`, `tr!(hostmode::ERROR_COUNT, n)`. With arguments the text must
/// be a constant, and their number must be the one its placeholders take: the build fails
/// otherwise.
///
/// ```
/// let s = i18n::tr!(i18n::hostmode::ERROR_COUNT, 3); // "{} Fehler"
/// ```
///
/// ```compile_fail
/// let s = i18n::tr!(i18n::hostmode::ERROR_COUNT, 3, 4); // one argument too many
/// ```
#[macro_export]
macro_rules! tr {
    ($id:expr) => {
        $id.text()
    };
    ($id:expr, $($arg:expr),+ $(,)?) => {{
        const _: () = ::core::assert!(
            $id.args() == 0 $(+ { let _ = ::core::stringify!($arg); 1 })+,
            "tr!: the text takes another number of arguments"
        );
        $crate::format($id.text(), &[$($crate::Arg::from($arg)),+])
    }};
}
