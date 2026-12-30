//! The regional settings of Windows as Delphi 7 read them into its format variables
//! (`SysUtils.GetFormatSettings`), and its `FormatDateTime`.
//!
//! Paxon formatted dates and times with those settings: the timestamp lines (`c`), `//dir`
//! (`ddddd t`) and the hint over the console gutter (`ddddd, tt`); `Format` took the thousands
//! and decimal separators from them. Delphi re-read the settings when Windows announced a
//! change; [`current`] reads them again when its copy is older than a second.
//!
//! Off Windows the POSIX locale of the process stands in ([`Locale::from_env`]): `LC_ALL`, else
//! `LC_TIME` (dates and times) or `LC_NUMERIC` (separators), else `LANG`, each looked up in a
//! small table with the formats Windows has for German, English, French, Spanish, Italian,
//! Portuguese and Dutch ([`Locale::posix`]).
//! `C`, `POSIX`, an unset locale and any other language get neutral formats: ISO dates, a
//! 24-hour clock, English names, no thousands separator and the decimal point, as the C locale
//! has them. On macOS, where programs started from the Finder get no `LANG`, an unset locale
//! takes the formats of the program's language instead ([`set_fallback`]).
//!
//! Tests use [`Locale::fixed`] (German formats), or set it with [`set_current`], to get fixed
//! output.

use portable::time::{Duration, Instant};
use std::sync::{Mutex, RwLock};

use jiff::civil::DateTime;

// the LCTYPE values of GetLocaleInfo
const LOCALE_SDECIMAL: u32 = 0x0E;
const LOCALE_STHOUSAND: u32 = 0x0F;
const LOCALE_SDATE: u32 = 0x1D;
const LOCALE_STIME: u32 = 0x1E;
const LOCALE_SSHORTDATE: u32 = 0x1F;
const LOCALE_SLONGDATE: u32 = 0x20;
const LOCALE_ITIME: u32 = 0x23;
const LOCALE_ITLZERO: u32 = 0x25;
const LOCALE_S1159: u32 = 0x28;
const LOCALE_S2359: u32 = 0x29;
/// Monday; Sunday is the seventh.
const LOCALE_SDAYNAME1: u32 = 0x2A;
const LOCALE_SABBREVDAYNAME1: u32 = 0x31;
const LOCALE_SMONTHNAME1: u32 = 0x38;
const LOCALE_SABBREVMONTHNAME1: u32 = 0x44;
const LOCALE_ITIMEMARKPOSN: u32 = 0x1005;

const DEF_SHORT_MONTHS: [&str; 12] =
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const DEF_LONG_MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DEF_SHORT_DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const DEF_LONG_DAYS: [&str; 7] =
    ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// The names of the months and days of a language (days from Sunday).
struct Names {
    short_months: [&'static str; 12],
    long_months: [&'static str; 12],
    short_days: [&'static str; 7],
    long_days: [&'static str; 7],
}

/// French, as Windows has them for fr-FR.
const FRENCH_NAMES: Names = Names {
    short_months: [
        "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.",
        "déc.",
    ],
    long_months: [
        "janvier",
        "février",
        "mars",
        "avril",
        "mai",
        "juin",
        "juillet",
        "août",
        "septembre",
        "octobre",
        "novembre",
        "décembre",
    ],
    short_days: ["dim.", "lun.", "mar.", "mer.", "jeu.", "ven.", "sam."],
    long_days: ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"],
};

/// Spanish, as Windows has them for es-ES.
const SPANISH_NAMES: Names = Names {
    short_months: [
        "ene.", "feb.", "mar.", "abr.", "may.", "jun.", "jul.", "ago.", "sept.", "oct.", "nov.",
        "dic.",
    ],
    long_months: [
        "enero",
        "febrero",
        "marzo",
        "abril",
        "mayo",
        "junio",
        "julio",
        "agosto",
        "septiembre",
        "octubre",
        "noviembre",
        "diciembre",
    ],
    short_days: ["dom.", "lun.", "mar.", "mié.", "jue.", "vie.", "sáb."],
    long_days: ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"],
};

/// Italian, as Windows has them for it-IT.
const ITALIAN_NAMES: Names = Names {
    short_months: [
        "gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic",
    ],
    long_months: [
        "gennaio",
        "febbraio",
        "marzo",
        "aprile",
        "maggio",
        "giugno",
        "luglio",
        "agosto",
        "settembre",
        "ottobre",
        "novembre",
        "dicembre",
    ],
    short_days: ["dom", "lun", "mar", "mer", "gio", "ven", "sab"],
    long_days: ["domenica", "lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato"],
};

/// Portuguese, as Windows has them for pt-PT.
const PORTUGUESE_NAMES: Names = Names {
    short_months: [
        "jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez",
    ],
    long_months: [
        "janeiro",
        "fevereiro",
        "março",
        "abril",
        "maio",
        "junho",
        "julho",
        "agosto",
        "setembro",
        "outubro",
        "novembro",
        "dezembro",
    ],
    short_days: ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"],
    long_days: [
        "domingo",
        "segunda-feira",
        "terça-feira",
        "quarta-feira",
        "quinta-feira",
        "sexta-feira",
        "sábado",
    ],
};

/// Dutch, as Windows has them for nl-NL.
const DUTCH_NAMES: Names = Names {
    short_months: [
        "jan", "feb", "mrt", "apr", "mei", "jun", "jul", "aug", "sep", "okt", "nov", "dec",
    ],
    long_months: [
        "januari",
        "februari",
        "maart",
        "april",
        "mei",
        "juni",
        "juli",
        "augustus",
        "september",
        "oktober",
        "november",
        "december",
    ],
    short_days: ["zo", "ma", "di", "wo", "do", "vr", "za"],
    long_days: ["zondag", "maandag", "dinsdag", "woensdag", "donderdag", "vrijdag", "zaterdag"],
};

/// Whether none of the variables that name the POSIX locale for dates and numbers is set (or
/// all are empty).
#[cfg(any(test, target_os = "macos"))]
fn posix_unset(env: &impl Fn(&str) -> Option<String>) -> bool {
    ["LC_ALL", "LC_TIME", "LC_NUMERIC", "LANG"].iter().all(|v| env(v).is_none_or(|v| v.is_empty()))
}

/// Delphi's format variables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Locale {
    /// `ShortDateFormat`, a `FormatDateTime` pattern ("dd.MM.yyyy").
    pub short_date_format: String,
    pub long_date_format: String,
    /// `ShortTimeFormat` ("hh:mm").
    pub short_time_format: String,
    /// `LongTimeFormat` ("hh:mm:ss").
    pub long_time_format: String,
    /// What '/' in a pattern stands for; '\0' for nothing.
    pub date_separator: char,
    /// What ':' in a pattern stands for.
    pub time_separator: char,
    pub time_am: String,
    pub time_pm: String,
    pub short_month_names: [String; 12],
    pub long_month_names: [String; 12],
    /// Sunday first, as in Delphi.
    pub short_day_names: [String; 7],
    pub long_day_names: [String; 7],
    /// '\0' if the settings have none.
    pub thousand_separator: char,
    pub decimal_separator: char,
}

impl Locale {
    /// The German formats Paxon NT used before it read the regional settings.
    pub fn fixed() -> Locale {
        let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        Locale {
            short_date_format: "dd.MM.yyyy".into(),
            long_date_format: "dddd, d. MMMM yyyy".into(),
            short_time_format: "hh:mm".into(),
            long_time_format: "hh:mm:ss".into(),
            date_separator: '.',
            time_separator: ':',
            time_am: String::new(),
            time_pm: String::new(),
            short_month_names: names(&[
                "Jan", "Feb", "Mrz", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez",
            ])
            .try_into()
            .unwrap(),
            long_month_names: names(&[
                "Januar",
                "Februar",
                "März",
                "April",
                "Mai",
                "Juni",
                "Juli",
                "August",
                "September",
                "Oktober",
                "November",
                "Dezember",
            ])
            .try_into()
            .unwrap(),
            short_day_names: names(&["So", "Mo", "Di", "Mi", "Do", "Fr", "Sa"]).try_into().unwrap(),
            long_day_names: names(&[
                "Sonntag",
                "Montag",
                "Dienstag",
                "Mittwoch",
                "Donnerstag",
                "Freitag",
                "Samstag",
            ])
            .try_into()
            .unwrap(),
            thousand_separator: '.',
            decimal_separator: ',',
        }
    }

    /// The regional settings of the user as they are now (off Windows: from the POSIX locale of
    /// the process, see the module).
    pub fn user() -> Locale {
        #[cfg(windows)]
        {
            Locale::from_info(windows::info)
        }
        #[cfg(not(windows))]
        {
            let env = |name: &str| std::env::var(name).ok();
            #[cfg(target_os = "macos")]
            if posix_unset(&env)
                && let Some(fallback) = *FALLBACK.read().unwrap_or_else(|e| e.into_inner())
            {
                return Locale::posix(fallback());
            }
            Locale::from_env(env)
        }
    }

    /// The formats of the POSIX locale given by the environment `env` (a lookup of variables):
    /// dates and times from `LC_ALL`, else `LC_TIME`, else `LANG`; the separators of numbers
    /// from `LC_ALL`, else `LC_NUMERIC`, else `LANG` (empty variables count as unset).
    pub fn from_env(env: impl Fn(&str) -> Option<String>) -> Locale {
        let name = |category: &str| {
            ["LC_ALL", category, "LANG"]
                .iter()
                .filter_map(|v| env(v))
                .find(|v| !v.is_empty())
                .unwrap_or_default()
        };
        let mut l = Locale::posix(&name("LC_TIME"));
        let numbers = Locale::posix(&name("LC_NUMERIC"));
        l.thousand_separator = numbers.thousand_separator;
        l.decimal_separator = numbers.decimal_separator;
        l
    }

    /// The formats of a POSIX locale name (`de_DE.UTF-8`, `en_US`, `fr_CA.utf8@euro`, `C`) as
    /// Windows has them for that locale: German (as [`Locale::fixed`]), English, French,
    /// Spanish (as es-ES), Italian (as it-IT), Portuguese (as pt-PT) and Dutch, with the
    /// countries whose formats differ (`en_US` with its 12-hour clock against the other English
    /// ones, Canadian and Swiss French, Swiss German, Belgian Dutch). `C`, `POSIX`, an empty name
    /// and other languages: ISO dates (`yyyy-MM-dd`), a 24-hour clock, English names, no
    /// thousands separator and the decimal point.
    pub fn posix(name: &str) -> Locale {
        let base = name.split(['.', '@']).next().unwrap_or("");
        let (lang, country) = base.split_once(['_', '-']).unwrap_or((base, ""));
        let (lang, country) = (lang.to_ascii_lowercase(), country.to_ascii_uppercase());
        let swiss = country == "CH";
        match lang.as_str() {
            "de" => {
                let mut l = Locale::fixed();
                if swiss {
                    (l.thousand_separator, l.decimal_separator) = ('\u{2019}', '.');
                }
                l
            }
            "en" if country == "US" => Locale::table(
                &[
                    (LOCALE_SSHORTDATE, "M/d/yyyy"),
                    (LOCALE_SLONGDATE, "dddd, MMMM d, yyyy"),
                    (LOCALE_SDATE, "/"),
                    (LOCALE_ITIME, "0"),
                    (LOCALE_ITLZERO, "0"),
                    (LOCALE_S1159, "AM"),
                    (LOCALE_S2359, "PM"),
                    (LOCALE_STHOUSAND, ","),
                    (LOCALE_SDECIMAL, "."),
                ],
                None,
            ),
            "en" => Locale::table(
                &[
                    (LOCALE_SSHORTDATE, "dd/MM/yyyy"),
                    (LOCALE_SLONGDATE, "dd MMMM yyyy"),
                    (LOCALE_SDATE, "/"),
                    (LOCALE_STHOUSAND, ","),
                    (LOCALE_SDECIMAL, "."),
                ],
                None,
            ),
            "fr" => {
                let (short, separator) = match country.as_str() {
                    "CA" => ("yyyy-MM-dd", "-"),
                    "CH" => ("dd.MM.yyyy", "."),
                    _ => ("dd/MM/yyyy", "/"),
                };
                let (thousands, decimal) = if swiss { ("\u{2019}", ".") } else { ("\u{A0}", ",") };
                Locale::table(
                    &[
                        (LOCALE_SSHORTDATE, short),
                        (LOCALE_SLONGDATE, "dddd d MMMM yyyy"),
                        (LOCALE_SDATE, separator),
                        (LOCALE_STHOUSAND, thousands),
                        (LOCALE_SDECIMAL, decimal),
                    ],
                    Some(&FRENCH_NAMES),
                )
            }
            "es" => Locale::table(
                &[
                    (LOCALE_SSHORTDATE, "dd/MM/yyyy"),
                    (LOCALE_SLONGDATE, "dddd, d' de 'MMMM' de 'yyyy"),
                    (LOCALE_SDATE, "/"),
                    (LOCALE_STHOUSAND, "."),
                    (LOCALE_SDECIMAL, ","),
                ],
                Some(&SPANISH_NAMES),
            ),
            "it" => Locale::table(
                &[
                    (LOCALE_SSHORTDATE, "dd/MM/yyyy"),
                    (LOCALE_SLONGDATE, "dddd d MMMM yyyy"),
                    (LOCALE_SDATE, "/"),
                    (LOCALE_STHOUSAND, "."),
                    (LOCALE_SDECIMAL, ","),
                ],
                Some(&ITALIAN_NAMES),
            ),
            "pt" => Locale::table(
                &[
                    (LOCALE_SSHORTDATE, "dd/MM/yyyy"),
                    (LOCALE_SLONGDATE, "dddd, d' de 'MMMM' de 'yyyy"),
                    (LOCALE_SDATE, "/"),
                    (LOCALE_STHOUSAND, "\u{A0}"),
                    (LOCALE_SDECIMAL, ","),
                ],
                Some(&PORTUGUESE_NAMES),
            ),
            "nl" => {
                let (short, separator) =
                    if country == "BE" { ("d/MM/yyyy", "/") } else { ("d-M-yyyy", "-") };
                Locale::table(
                    &[
                        (LOCALE_SSHORTDATE, short),
                        (LOCALE_SLONGDATE, "dddd d MMMM yyyy"),
                        (LOCALE_SDATE, separator),
                        (LOCALE_STHOUSAND, "."),
                        (LOCALE_SDECIMAL, ","),
                    ],
                    Some(&DUTCH_NAMES),
                )
            }
            _ => Locale::table(
                &[
                    (LOCALE_SSHORTDATE, "yyyy-MM-dd"),
                    (LOCALE_SLONGDATE, "dddd, yyyy-MM-dd"),
                    (LOCALE_SDATE, "-"),
                    (LOCALE_STHOUSAND, ""),
                    (LOCALE_SDECIMAL, "."),
                ],
                None,
            ),
        }
    }

    /// The format variables from the values `values` (the 24-hour clock with two-digit hours
    /// and ':' between hours and minutes unless they say otherwise) and the day and month
    /// names `names` (English if None).
    fn table(values: &[(u32, &str)], names: Option<&Names>) -> Locale {
        let defaults = [(LOCALE_STIME, ":"), (LOCALE_ITIME, "1"), (LOCALE_ITLZERO, "1")];
        let value = |t: u32| {
            values.iter().chain(&defaults).find(|(k, _)| *k == t).map(|(_, v)| v.to_string())
        };
        let name = |t: u32| {
            let n = names?;
            // Windows counts the days from Monday, the tables from Sunday
            let day = |i: u32| (i as usize + 1) % 7;
            let at = |first: u32, len: u32| (first..first + len).contains(&t).then(|| t - first);
            at(LOCALE_SMONTHNAME1, 12)
                .map(|i| n.long_months[i as usize])
                .or_else(|| at(LOCALE_SABBREVMONTHNAME1, 12).map(|i| n.short_months[i as usize]))
                .or_else(|| at(LOCALE_SDAYNAME1, 7).map(|i| n.long_days[day(i)]))
                .or_else(|| at(LOCALE_SABBREVDAYNAME1, 7).map(|i| n.short_days[day(i)]))
                .map(str::to_string)
        };
        Locale::from_info(|t| value(t).or_else(|| name(t)))
    }

    /// The format variables from the values of `info` (GetLocaleInfo: None where it fails),
    /// as `GetFormatSettings` of Delphi 7 builds them.
    pub fn from_info(info: impl Fn(u32) -> Option<String>) -> Locale {
        // GetLocaleStr
        let text = |t: u32, default: &str| info(t).unwrap_or_else(|| default.to_string());
        // GetLocaleChar: a buffer of one character and the 0, so a longer value fails
        let one = |t: u32, default: char| match info(t) {
            None => default,
            Some(s) => {
                let mut c = s.chars();
                match (c.next(), c.next()) {
                    (None, _) => '\0',
                    (Some(c), None) => ansi_char(c),
                    _ => default,
                }
            }
        };
        let int = |t: u32| info(t).and_then(|s| s.trim().parse::<i32>().ok()).unwrap_or(0);
        let names = |first: u32, defaults: &[&str], order: &dyn Fn(u32) -> u32| -> Vec<String> {
            (0..defaults.len() as u32)
                .map(|i| text(first + order(i), defaults[i as usize]))
                .collect()
        };
        let months = |i: u32| i;
        // Delphi's day 1 is Sunday, Windows' Monday
        let days = |i: u32| (i + 6) % 7;

        let hour = if int(LOCALE_ITLZERO) == 0 { "h" } else { "hh" };
        let (mut prefix, mut postfix) = ("", "");
        if int(LOCALE_ITIME) == 0 {
            if int(LOCALE_ITIMEMARKPOSN) == 0 {
                postfix = " AMPM";
            } else {
                prefix = "AMPM ";
            }
        }
        Locale {
            short_date_format: translate_date_format(&text(LOCALE_SSHORTDATE, "m/d/yy")),
            long_date_format: translate_date_format(&text(LOCALE_SLONGDATE, "mmmm d, yyyy")),
            short_time_format: format!("{prefix}{hour}:mm{postfix}"),
            long_time_format: format!("{prefix}{hour}:mm:ss{postfix}"),
            date_separator: one(LOCALE_SDATE, '/'),
            time_separator: one(LOCALE_STIME, ':'),
            time_am: text(LOCALE_S1159, "am"),
            time_pm: text(LOCALE_S2359, "pm"),
            short_month_names: names(LOCALE_SABBREVMONTHNAME1, &DEF_SHORT_MONTHS, &months)
                .try_into()
                .unwrap(),
            long_month_names: names(LOCALE_SMONTHNAME1, &DEF_LONG_MONTHS, &months)
                .try_into()
                .unwrap(),
            short_day_names: names(LOCALE_SABBREVDAYNAME1, &DEF_SHORT_DAYS, &days)
                .try_into()
                .unwrap(),
            long_day_names: names(LOCALE_SDAYNAME1, &DEF_LONG_DAYS, &days).try_into().unwrap(),
            thousand_separator: one(LOCALE_STHOUSAND, ','),
            decimal_separator: one(LOCALE_SDECIMAL, '.'),
        }
    }

    /// Thousands separator (None: no grouping) and decimal separator, for `Format`'s `%n`.
    pub fn number_separators(&self) -> (Option<char>, char) {
        let t = self.thousand_separator;
        ((t != '\0').then_some(t), self.decimal_separator)
    }

    /// `dt` as Delphi's `FormatDateTime(pattern, dt)` writes it with these settings.
    pub fn format(&self, pattern: &str, dt: DateTime) -> String {
        let mut f =
            Formatter { locale: self, dt, out: String::new(), level: 0, last: ' ', twelve: false };
        f.append(pattern);
        f.out
    }
}

/// Delphi read the settings through the ANSI functions: a separator Windows-1252 lacks came
/// as its best fit (the narrow no-break space of French as the no-break space).
fn ansi_char(c: char) -> char {
    match c {
        '\u{202F}' => '\u{A0}',
        c => c,
    }
}

/// `TranslateDateFormat`: outside the Japanese, Taiwanese and Korean calendars (whose era
/// handling Paxon NT does not reproduce) the Windows pattern is the Delphi pattern.
fn translate_date_format(s: &str) -> String {
    s.to_string()
}

#[cfg(windows)]
mod windows {
    use windows_sys::Win32::Globalization::GetLocaleInfoEx;

    /// A value of the user's default locale; None if Windows has none.
    pub fn info(lctype: u32) -> Option<String> {
        let mut buf = [0u16; 256];
        // SAFETY: the buffer and its length in characters match; a null name is the user's
        // default locale (LOCALE_NAME_USER_DEFAULT)
        let n = unsafe {
            GetLocaleInfoEx(std::ptr::null(), lctype, buf.as_mut_ptr(), buf.len() as i32)
        };
        // the count includes the terminating 0
        (n > 0).then(|| String::from_utf16_lossy(&buf[..n as usize - 1]))
    }
}

static CURRENT: RwLock<Option<Locale>> = RwLock::new(None);

/// The POSIX locale name of the program's language ("de_DE"), for an unset locale on macOS.
pub type Fallback = fn() -> &'static str;

static FALLBACK: RwLock<Option<Fallback>> = RwLock::new(None);

/// Sets where an unset locale on macOS takes its name from (the program's language). Elsewhere
/// it is not asked.
pub fn set_fallback(fallback: Fallback) {
    *FALLBACK.write().unwrap_or_else(|e| e.into_inner()) = Some(fallback);
}

/// How long the settings read from the system are used before they are read again. Reading
/// them takes some fifty calls of the system, and a `//dir` asks for them for every number
/// and date of every file.
const USER_SETTINGS_AGE: Duration = Duration::from_secs(1);

/// The user's settings as last read, and when.
static USER: Mutex<Option<(Instant, Locale)>> = Mutex::new(None);

/// The settings in `cache` if they are younger than [`USER_SETTINGS_AGE`] at `now`, else those
/// `read` returns, which are then kept.
fn cached(
    cache: &Mutex<Option<(Instant, Locale)>>,
    now: Instant,
    read: impl FnOnce() -> Locale,
) -> Locale {
    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    match &*cache {
        Some((at, l)) if now.saturating_duration_since(*at) < USER_SETTINGS_AGE => l.clone(),
        _ => {
            let l = read();
            *cache = Some((now, l.clone()));
            l
        }
    }
}

/// The settings to format with: those given to [`set_current`], else the user's regional
/// settings as they were at most a second ago.
pub fn current() -> Locale {
    let set = CURRENT.read().unwrap_or_else(|e| e.into_inner()).clone();
    set.unwrap_or_else(|| cached(&USER, Instant::now(), Locale::user))
}

/// Formats with `locale` from now on (tests: [`Locale::fixed`]); None: the user's settings.
pub fn set_current(locale: Option<Locale>) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = locale;
}

/// `DateTimeToString` of Delphi 7.
struct Formatter<'a> {
    locale: &'a Locale,
    dt: DateTime,
    out: String,
    /// Depth of the nested patterns (`ddddd`, `t`, `c`); Delphi stops at two.
    level: u8,
    /// The last letter token, upper case: 'm' right after 'h' means minutes.
    last: char,
    /// `Use12HourClock`
    twelve: bool,
}

/// Whether `p` starts with `word`, ignoring case (`StrLIComp`).
fn starts_with_ignore_case(p: &[char], word: &str) -> bool {
    let w: Vec<char> = word.chars().collect();
    p.len() >= w.len() && p.iter().zip(&w).all(|(a, b)| a.eq_ignore_ascii_case(b))
}

impl Formatter<'_> {
    fn number(&mut self, n: i64, digits: usize) {
        self.out.push_str(&format!("{n:0digits$}"));
    }

    fn append(&mut self, pattern: &str) {
        if self.level >= 2 {
            return;
        }
        self.level += 1;
        let p: Vec<char> = pattern.chars().collect();
        let dt = self.dt;
        let mut i = 0;
        while i < p.len() {
            let starter = p[i];
            i += 1;
            let mut token = starter.to_ascii_uppercase();
            if token.is_ascii_uppercase() {
                if token == 'M' && self.last == 'H' {
                    token = 'N';
                }
                self.last = token;
            }
            // GetCount: the run of the same character
            let mut count = || {
                let from = i;
                while i < p.len() && p[i] == starter {
                    i += 1;
                }
                i - from + 1
            };
            let loc = self.locale;
            match token {
                'Y' => {
                    if count() <= 2 {
                        self.number(i64::from(dt.year()) % 100, 2);
                    } else {
                        self.number(i64::from(dt.year()), 4);
                    }
                }
                'M' => {
                    let month = dt.month() as usize;
                    match count() {
                        c @ (1 | 2) => self.number(month as i64, c),
                        3 => self.out.push_str(&loc.short_month_names[month - 1]),
                        _ => self.out.push_str(&loc.long_month_names[month - 1]),
                    }
                }
                'D' => {
                    let weekday = dt.weekday().to_sunday_zero_offset() as usize;
                    match count() {
                        c @ (1 | 2) => self.number(i64::from(dt.day()), c),
                        3 => self.out.push_str(&loc.short_day_names[weekday]),
                        4 => self.out.push_str(&loc.long_day_names[weekday]),
                        5 => self.append(&loc.short_date_format),
                        _ => self.append(&loc.long_date_format),
                    }
                }
                'H' => {
                    let c = count().min(2);
                    // an AM/PM before the next hour makes it a 12-hour clock
                    let mut quoted = false;
                    for (j, &ch) in p.iter().enumerate().skip(i) {
                        match ch {
                            'A' | 'a' if !quoted => {
                                let rest = &p[j..];
                                if ["AM/PM", "A/P", "AMPM"]
                                    .iter()
                                    .any(|w| starts_with_ignore_case(rest, w))
                                {
                                    self.twelve = true;
                                }
                                break;
                            }
                            'H' | 'h' => break,
                            '\'' | '"' => quoted = !quoted,
                            _ => {}
                        }
                    }
                    let mut h = i64::from(dt.hour());
                    if self.twelve {
                        if h == 0 {
                            h = 12;
                        } else if h > 12 {
                            h -= 12;
                        }
                    }
                    self.number(h, c);
                }
                'N' => {
                    let c = count().min(2);
                    self.number(i64::from(dt.minute()), c);
                }
                'S' => {
                    let c = count().min(2);
                    self.number(i64::from(dt.second()), c);
                }
                'Z' => {
                    let c = count().min(3);
                    self.number(i64::from(dt.subsec_nanosecond() / 1_000_000), c);
                }
                'T' => {
                    if count() == 1 {
                        self.append(&loc.short_time_format);
                    } else {
                        self.append(&loc.long_time_format);
                    }
                }
                'C' => {
                    count();
                    self.append(&loc.short_date_format);
                    if dt.hour() != 0 || dt.minute() != 0 || dt.second() != 0 {
                        self.out.push(' ');
                        self.append(&loc.long_time_format);
                    }
                }
                'A' => {
                    let rest = &p[i - 1..];
                    let pm = dt.hour() >= 12;
                    if starts_with_ignore_case(rest, "AM/PM") {
                        let at = if pm { 3 } else { 0 };
                        self.out.extend(&rest[at..at + 2]);
                        i += 4;
                        self.twelve = true;
                    } else if starts_with_ignore_case(rest, "A/P") {
                        let at = if pm { 2 } else { 0 };
                        self.out.push(rest[at]);
                        i += 2;
                        self.twelve = true;
                    } else if starts_with_ignore_case(rest, "AMPM") {
                        self.out.push_str(if pm { &loc.time_pm } else { &loc.time_am });
                        i += 3;
                        self.twelve = true;
                    } else if starts_with_ignore_case(rest, "AAAA") {
                        let weekday = dt.weekday().to_sunday_zero_offset() as usize;
                        self.out.push_str(&loc.long_day_names[weekday]);
                        i += 3;
                    } else if starts_with_ignore_case(rest, "AAA") {
                        let weekday = dt.weekday().to_sunday_zero_offset() as usize;
                        self.out.push_str(&loc.short_day_names[weekday]);
                        i += 2;
                    } else {
                        self.out.push(starter);
                    }
                }
                '/' => {
                    if loc.date_separator != '\0' {
                        self.out.push(loc.date_separator);
                    }
                }
                ':' => {
                    if loc.time_separator != '\0' {
                        self.out.push(loc.time_separator);
                    }
                }
                '\'' | '"' => {
                    while i < p.len() && p[i] != starter {
                        self.out.push(p[i]);
                        i += 1;
                    }
                    if i < p.len() {
                        i += 1;
                    }
                }
                _ => self.out.push(starter),
            }
        }
        self.level -= 1;
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use jiff::civil::date;

    use super::*;

    fn with(values: &[(u32, &str)]) -> Locale {
        let map: HashMap<u32, String> = values.iter().map(|(k, v)| (*k, v.to_string())).collect();
        Locale::from_info(|t| map.get(&t).cloned())
    }

    fn en_us() -> Locale {
        with(&[
            (LOCALE_SSHORTDATE, "M/d/yyyy"),
            (LOCALE_SLONGDATE, "dddd, MMMM d, yyyy"),
            (LOCALE_SDATE, "/"),
            (LOCALE_STIME, ":"),
            (LOCALE_ITIME, "0"),
            (LOCALE_ITLZERO, "0"),
            (LOCALE_ITIMEMARKPOSN, "0"),
            (LOCALE_S1159, "AM"),
            (LOCALE_S2359, "PM"),
            (LOCALE_STHOUSAND, ","),
            (LOCALE_SDECIMAL, "."),
        ])
    }

    /// The settings of the system are read once a second at most, not for every number.
    #[test]
    fn user_settings_are_read_once_a_second() {
        let cache = Mutex::new(None);
        let reads = std::cell::Cell::new(0);
        let read = |l: Locale| {
            reads.set(reads.get() + 1);
            l
        };
        let t0 = Instant::now();
        let ms = Duration::from_millis;
        assert_eq!(cached(&cache, t0, || read(Locale::fixed())), Locale::fixed());
        for k in 0..1000 {
            let l = cached(&cache, t0 + ms(k), || read(en_us()));
            assert_eq!(l, Locale::fixed());
        }
        assert_eq!(reads.get(), 1);
        // changed settings are seen after a second
        assert_eq!(cached(&cache, t0 + ms(1000), || read(en_us())), en_us());
        assert_eq!(cached(&cache, t0 + ms(1999), || read(Locale::fixed())), en_us());
        assert_eq!(reads.get(), 2);
    }

    #[test]
    fn fixed_is_the_german_format() {
        let l = Locale::fixed();
        let t = date(2026, 12, 7).at(14, 5, 9, 0);
        assert_eq!(l.format("ddddd t", t), "07.12.2026 14:05");
        assert_eq!(l.format("ddddd, tt", t), "07.12.2026, 14:05:09");
        assert_eq!(l.format("c", t), "07.12.2026 14:05:09");
        // no time at midnight
        assert_eq!(l.format("c", date(2026, 12, 7).at(0, 0, 0, 0)), "07.12.2026");
        assert_eq!(l.format("dddddd", t), "Montag, 7. Dezember 2026");
        assert_eq!(l.number_separators(), (Some('.'), ','));
    }

    #[test]
    fn twelve_hour_clock() {
        let l = en_us();
        assert_eq!(l.short_time_format, "h:mm AMPM");
        assert_eq!(l.long_time_format, "h:mm:ss AMPM");
        let t = date(2026, 12, 7).at(14, 5, 9, 0);
        assert_eq!(l.format("ddddd t", t), "12/7/2026 2:05 PM");
        assert_eq!(
            l.format("ddddd, tt", date(2026, 1, 2).at(0, 30, 0, 0)),
            "1/2/2026, 12:30:00 AM"
        );
        assert_eq!(l.format("dddddd", t), "Monday, December 7, 2026");
        assert_eq!(l.format("hh:nn am/pm", t), "02:05 pm");
        assert_eq!(l.format("h a/p", date(2026, 1, 2).at(9, 0, 0, 0)), "9 a");
        assert_eq!(l.number_separators(), (Some(','), '.'));
        // the AM/PM mark in front
        let l = with(&[(LOCALE_ITIME, "0"), (LOCALE_ITIMEMARKPOSN, "1"), (LOCALE_S2359, "오후")]);
        assert_eq!(l.long_time_format, "AMPM h:mm:ss");
        assert_eq!(l.format("tt", t), "오후 2:05:09");
    }

    #[test]
    fn separators_and_names() {
        // Finnish: '.' between the hours and minutes, which ':' in the pattern stands for
        let l = with(&[
            (LOCALE_SSHORTDATE, "d.M.yyyy"),
            (LOCALE_STIME, "."),
            (LOCALE_ITIME, "1"),
            (LOCALE_ITLZERO, "0"),
            (LOCALE_STHOUSAND, "\u{A0}"),
            (LOCALE_SDECIMAL, ","),
        ]);
        let t = date(2026, 3, 4).at(9, 7, 0, 0);
        assert_eq!(l.format("ddddd t", t), "4.3.2026 9.07");
        assert_eq!(l.number_separators(), (Some('\u{A0}'), ','));
        // ISO dates, two-digit years, names, '/' and quoted text
        let l = with(&[(LOCALE_SSHORTDATE, "yyyy-MM-dd"), (LOCALE_SDATE, "-")]);
        assert_eq!(l.format("ddddd", t), "2026-03-04");
        assert_eq!(l.format("yy/m/d", t), "26-3-4");
        assert_eq!(l.format("ddd d mmm", t), "Wed 4 Mar");
        assert_eq!(l.format("'d' \"mm\" dd", t), "d mm 04");
        // French: the narrow no-break space comes as the no-break space; empty means none; a
        // longer value does not fit into Delphi's buffer and gives the default
        let l = with(&[(LOCALE_STHOUSAND, "\u{202F}")]);
        assert_eq!(l.thousand_separator, '\u{A0}');
        let l = with(&[(LOCALE_STHOUSAND, ""), (LOCALE_SDECIMAL, "<>")]);
        assert_eq!(l.number_separators(), (None, '.'));
    }

    #[test]
    fn defaults_without_settings() {
        let l = Locale::from_info(|_| None);
        assert_eq!(l.short_date_format, "m/d/yy");
        assert_eq!(l.short_time_format, "h:mm AMPM");
        let t = date(2026, 12, 7).at(14, 5, 9, 0);
        assert_eq!(l.format("c", t), "12/7/26 2:05:09 pm");
    }

    /// The variables of a process environment, for [`Locale::from_env`].
    fn env(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
        let map: HashMap<String, String> =
            vars.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        move |name| map.get(name).cloned()
    }

    #[test]
    fn posix_locales() {
        let t = date(2026, 12, 7).at(14, 5, 9, 0);
        let f = |name: &str| {
            let l = Locale::posix(name);
            (l.format("c", t), l.format("dddddd", t), l.number_separators())
        };
        // German as before, whatever the encoding and the modifier
        for name in ["de_DE.UTF-8", "de_DE", "de_AT.utf8@euro", "de"] {
            assert_eq!(Locale::posix(name), Locale::fixed(), "{name}");
        }
        let swiss = Locale::posix("de_CH.UTF-8");
        assert_eq!(swiss.format("c", t), "07.12.2026 14:05:09");
        assert_eq!(swiss.number_separators(), (Some('\u{2019}'), '.'));
        assert_eq!(
            f("en_US.UTF-8"),
            ("12/7/2026 2:05:09 PM".into(), "Monday, December 7, 2026".into(), (Some(','), '.'))
        );
        assert_eq!(
            f("en_GB.UTF-8"),
            ("07/12/2026 14:05:09".into(), "07 December 2026".into(), (Some(','), '.'))
        );
        assert_eq!(
            f("fr_FR.UTF-8"),
            ("07/12/2026 14:05:09".into(), "lundi 7 décembre 2026".into(), (Some('\u{A0}'), ','))
        );
        assert_eq!(Locale::posix("fr_FR").format("ddd d mmm", t), "lun. 7 déc.");
        assert_eq!(Locale::posix("fr_CA").format("ddddd", t), "2026-12-07");
        assert_eq!(Locale::posix("fr_CH").format("ddddd", t), "07.12.2026");
        assert_eq!(Locale::posix("fr_CH").number_separators(), (Some('\u{2019}'), '.'));
        assert_eq!(Locale::posix("es_ES").format("dddddd", t), "lunes, 7 de diciembre de 2026");
        assert_eq!(Locale::posix("es_MX.UTF-8").format("ddd d mmm", t), "lun. 7 dic.");
        assert_eq!(Locale::posix("it_IT").format("dddddd", t), "lunedì 7 dicembre 2026");
        assert_eq!(Locale::posix("it_CH").number_separators(), (Some('.'), ','));
        assert_eq!(
            Locale::posix("pt_PT.UTF-8").format("dddddd", t),
            "segunda-feira, 7 de dezembro de 2026"
        );
        assert_eq!(Locale::posix("pt_PT").format("ddddd", t), "07/12/2026");
        assert_eq!(Locale::posix("pt_PT").number_separators(), (Some('\u{A0}'), ','));
        assert_eq!(
            f("nl_NL.UTF-8"),
            ("7-12-2026 14:05:09".into(), "maandag 7 december 2026".into(), (Some('.'), ','))
        );
        assert_eq!(Locale::posix("nl_NL").format("ddd d mmm", t), "ma 7 dec");
        assert_eq!(Locale::posix("nl_BE").format("ddddd", t), "7/12/2026");
        // neutral: C, POSIX, nothing and other languages
        for name in ["C", "C.UTF-8", "POSIX", "", "sv_SE.UTF-8"] {
            assert_eq!(
                f(name),
                ("2026-12-07 14:05:09".into(), "Monday, 2026-12-07".into(), (None, '.')),
                "{name:?}"
            );
        }
    }

    #[test]
    fn the_posix_locale_comes_from_the_environment() {
        let t = date(2026, 12, 7).at(14, 5, 9, 0);
        let of = |vars: &[(&str, &str)]| {
            let l = Locale::from_env(env(vars));
            (l.format("c", t), l.number_separators())
        };
        let german = ("07.12.2026 14:05:09".to_string(), (Some('.'), ','));
        let us = ("12/7/2026 2:05:09 PM".to_string(), (Some(','), '.'));
        let neutral = ("2026-12-07 14:05:09".to_string(), (None, '.'));
        assert_eq!(of(&[("LANG", "de_DE.UTF-8")]), german);
        assert_eq!(of(&[("LANG", "en_US.UTF-8")]), us);
        assert_eq!(of(&[]), neutral);
        assert_eq!(of(&[("LANG", "C.UTF-8")]), neutral);
        // LC_ALL before all others, empty values count as unset
        assert_eq!(of(&[("LC_ALL", "en_US.UTF-8"), ("LC_TIME", "de_DE"), ("LANG", "de_DE")]), us);
        assert_eq!(of(&[("LC_ALL", ""), ("LANG", "de_DE.UTF-8")]), german);
        // dates and numbers each from their own category
        assert_eq!(
            of(&[("LANG", "en_US.UTF-8"), ("LC_TIME", "de_DE.UTF-8")]),
            ("07.12.2026 14:05:09".to_string(), (Some(','), '.'))
        );
        assert_eq!(
            of(&[("LANG", "C"), ("LC_NUMERIC", "fr_FR.UTF-8")]),
            ("2026-12-07 14:05:09".to_string(), (Some('\u{A0}'), ','))
        );
        assert!(posix_unset(&env(&[("LANG", ""), ("LC_MESSAGES", "de_DE")])));
        assert!(!posix_unset(&env(&[("LC_NUMERIC", "C")])));
    }

    #[test]
    fn nesting_stops_at_two_levels() {
        let mut l = Locale::fixed();
        l.short_date_format = "ddddd".into();
        // the inner ddddd is the second level, its own ddddd would be the third
        assert_eq!(l.format("ddddd|", date(2026, 1, 1).at(0, 0, 0, 0)), "|");
    }

    /// Random patterns, also in the settings that `ddddd`, `t` and `c` take in, never panic.
    #[test]
    fn random_patterns_never_panic() {
        // xorshift64*
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = move || {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16) as usize
        };
        const PIECES: [&str; 32] = [
            "y", "m", "d", "h", "n", "s", "z", "t", "c", "a", "A", "M", "D", "H", "/", ":", "'",
            "\"", "AM/PM", "am/pm", "A/P", "AMPM", "aaa", "AAAA", "ddddd", "dddddd", " ", "ä",
            "😀", "x", "\0", "%",
        ];
        let pattern = |next: &mut dyn FnMut() -> usize| {
            let n = next() % 12;
            (0..n).map(|_| PIECES[next() % PIECES.len()]).collect::<String>()
        };
        for _ in 0..20_000 {
            let mut l = if next() % 2 == 0 { Locale::fixed() } else { en_us() };
            if next() % 4 == 0 {
                l.short_date_format = pattern(&mut next);
                l.long_date_format = pattern(&mut next);
                l.short_time_format = pattern(&mut next);
                l.long_time_format = pattern(&mut next);
                l.date_separator = ['\0', '/', '.', 'ä'][next() % 4];
                l.time_separator = ['\0', ':', '.'][next() % 3];
            }
            let t =
                date(1 + (next() % 9999) as i16, 1 + (next() % 12) as i8, 1 + (next() % 28) as i8)
                    .at(
                        (next() % 24) as i8,
                        (next() % 60) as i8,
                        (next() % 60) as i8,
                        (next() % 1_000_000_000) as i32,
                    );
            let p = pattern(&mut next);
            let _ = l.format(&p, t);
        }
    }

    #[cfg(windows)]
    #[test]
    fn user_settings_are_read() {
        let l = Locale::user();
        assert!(!l.short_date_format.is_empty());
        assert!(l.long_time_format.contains("mm:ss"));
    }
}
