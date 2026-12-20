//! Texts with arguments. A placeholder is `{}` (the next argument) or `{1}` (the argument of
//! that index, from 0), optionally with a format after a colon: `{:5}` (at least 5 wide,
//! right-aligned), `{:<5}` (left-aligned), `{:03}` (numbers with leading zeros), `{:.2}` (at most
//! 2 characters of a text, 2 decimals of a number), and a type: `X` (hexadecimal), `n` (with
//! thousands separators). `{{` and `}}` are braces. Separators are those of
//! [`set_separator_source`], else of the language set.
//!
//! A placeholder without an argument is written as it is.

use std::borrow::Cow;
use std::sync::RwLock;

use crate::Language;

/// An argument of [`format()`].
#[derive(Clone, Debug, PartialEq)]
pub enum Arg<'a> {
    Str(Cow<'a, str>),
    Int(i64),
    UInt(u64),
    Float(f64),
}

impl<'a> From<&'a str> for Arg<'a> {
    fn from(s: &'a str) -> Self {
        Arg::Str(Cow::Borrowed(s))
    }
}

impl<'a> From<&'a String> for Arg<'a> {
    fn from(s: &'a String) -> Self {
        Arg::Str(Cow::Borrowed(s))
    }
}

impl From<String> for Arg<'_> {
    fn from(s: String) -> Self {
        Arg::Str(Cow::Owned(s))
    }
}

impl<'a> From<Cow<'a, str>> for Arg<'a> {
    fn from(s: Cow<'a, str>) -> Self {
        Arg::Str(s)
    }
}

impl From<char> for Arg<'_> {
    fn from(c: char) -> Self {
        Arg::Str(Cow::Owned(c.to_string()))
    }
}

macro_rules! signed {
    ($($t:ty),*) => {$(
        impl From<$t> for Arg<'_> {
            fn from(n: $t) -> Self {
                Arg::Int(n as i64)
            }
        }
        impl From<&$t> for Arg<'_> {
            fn from(n: &$t) -> Self {
                Arg::Int(*n as i64)
            }
        }
    )*};
}
macro_rules! unsigned {
    ($($t:ty),*) => {$(
        impl From<$t> for Arg<'_> {
            fn from(n: $t) -> Self {
                Arg::UInt(n as u64)
            }
        }
        impl From<&$t> for Arg<'_> {
            fn from(n: &$t) -> Self {
                Arg::UInt(*n as u64)
            }
        }
    )*};
}
signed!(i8, i16, i32, i64, isize);
unsigned!(u8, u16, u32, u64, usize);

impl From<f64> for Arg<'_> {
    fn from(n: f64) -> Self {
        Arg::Float(n)
    }
}

impl From<f32> for Arg<'_> {
    fn from(n: f32) -> Self {
        Arg::Float(f64::from(n))
    }
}

impl Arg<'_> {
    fn is_number(&self) -> bool {
        !matches!(self, Arg::Str(_))
    }

    fn int(&self) -> Option<i128> {
        match self {
            Arg::Int(n) => Some(i128::from(*n)),
            Arg::UInt(n) => Some(i128::from(*n)),
            Arg::Float(f) => Some(*f as i128),
            Arg::Str(s) => s.trim().parse().ok(),
        }
    }

    fn float(&self) -> Option<f64> {
        match self {
            Arg::Int(n) => Some(*n as f64),
            Arg::UInt(n) => Some(*n as f64),
            Arg::Float(f) => Some(*f),
            Arg::Str(s) => s.trim().parse().ok(),
        }
    }

    fn string(&self) -> Cow<'_, str> {
        match self {
            Arg::Str(s) => Cow::Borrowed(s),
            Arg::Int(n) => Cow::Owned(n.to_string()),
            Arg::UInt(n) => Cow::Owned(n.to_string()),
            Arg::Float(f) => Cow::Owned(fixed(*f, None, false)),
        }
    }
}

/// Where the separators come from: thousands (`None`: no grouping) and decimal separator.
pub type SeparatorSource = fn() -> (Option<char>, char);

/// The source set with [`set_separator_source`].
static SEPARATOR_SOURCE: RwLock<Option<SeparatorSource>> = RwLock::new(None);

/// Takes the separators of every number from `source` from now on (the program: the regional
/// settings of Windows, as Delphi's `%n` and `FloatToStr` use them in every language). Without
/// it they are those of the language set.
pub fn set_separator_source(source: SeparatorSource) {
    *SEPARATOR_SOURCE.write().unwrap_or_else(|e| e.into_inner()) = Some(source);
}

/// Thousands (`None`: no grouping) and decimal separator: from the source set, else of the
/// language set.
fn separators() -> (Option<char>, char) {
    if let Some(source) = *SEPARATOR_SOURCE.read().unwrap_or_else(|e| e.into_inner()) {
        return source();
    }
    match crate::language() {
        Language::German => (Some('.'), ','),
        Language::English => (Some(','), '.'),
        Language::French | Language::Portuguese => (Some(' '), ','),
        Language::Spanish | Language::Italian | Language::Dutch => (Some('.'), ','),
    }
}

/// `n` with thousands separators (`{:n}`): "1.234.567" in German.
pub fn thousands(n: u64) -> String {
    group(&n.to_string(), separators().0)
}

fn group(digits: &str, sep: Option<char>) -> String {
    let Some(sep) = sep else { return digits.to_string() };
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(c);
    }
    out
}

/// A number with `decimals` decimals (all it has: `None`) and the separators of the language,
/// optionally grouped.
fn fixed(value: f64, decimals: Option<usize>, grouped: bool) -> String {
    let (thousands, decimal) = separators();
    let text = match decimals {
        Some(d) => format!("{:.*}", d, value.abs()),
        None => value.abs().to_string(),
    };
    let (int, frac) = text.split_once('.').unwrap_or((&text, ""));
    let mut out = String::new();
    if value < 0.0 && text.chars().any(|c| c.is_ascii_digit() && c != '0') {
        out.push('-');
    }
    out.push_str(&if grouped { group(int, thousands) } else { int.to_string() });
    if !frac.is_empty() {
        out.push(decimal);
        out.push_str(frac);
    }
    out
}

/// The largest width and precision of a placeholder; more is cut to this, so that a pattern
/// cannot ask for any amount of memory.
const MAX_FIELD: usize = 4096;

/// A width or precision cut to `MAX_FIELD`; parsed as u64, so that the same patterns are valid
/// on 32-bit systems.
fn field(digits: &str) -> Option<usize> {
    Some(digits.parse::<u64>().ok()?.min(MAX_FIELD as u64) as usize)
}

/// The format of a placeholder: `[<][0][width][.precision][type]`.
#[derive(Default)]
struct Spec {
    left: bool,
    zero: bool,
    width: usize,
    precision: Option<usize>,
    kind: Option<char>,
}

impl Spec {
    fn parse(s: &str) -> Option<Spec> {
        let mut spec = Spec::default();
        let mut rest = s;
        if let Some(r) = rest.strip_prefix('<') {
            spec.left = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix('>') {
            rest = r;
        }
        if let Some(r) = rest.strip_prefix('0') {
            spec.zero = true;
            rest = r;
        }
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 {
            spec.width = field(&rest[..digits])?;
            rest = &rest[digits..];
        }
        if let Some(r) = rest.strip_prefix('.') {
            let digits = r.chars().take_while(char::is_ascii_digit).count();
            spec.precision = Some(field(&r[..digits])?);
            rest = &r[digits..];
        }
        let mut chars = rest.chars();
        spec.kind = chars.next();
        if chars.next().is_some() || !matches!(spec.kind, None | Some('X' | 'x' | 'n')) {
            return None;
        }
        Some(spec)
    }

    fn apply(&self, arg: &Arg) -> String {
        let text = match self.kind {
            Some('X') => format!("{:X}", hex(arg)),
            Some('x') => format!("{:x}", hex(arg)),
            Some('n') => fixed(arg.float().unwrap_or(0.0), Some(self.precision.unwrap_or(2)), true),
            _ => match arg {
                Arg::Float(f) => fixed(*f, self.precision, false),
                Arg::Str(s) => match self.precision {
                    Some(p) => s.chars().take(p).collect(),
                    None => s.to_string(),
                },
                _ => arg.string().into_owned(),
            },
        };
        let len = text.chars().count();
        if len >= self.width {
            return text;
        }
        let pad = self.width - len;
        if self.zero && arg.is_number() {
            match text.strip_prefix('-') {
                Some(digits) => format!("-{}{digits}", "0".repeat(pad)),
                None => format!("{}{text}", "0".repeat(pad)),
            }
        } else if self.left {
            format!("{text}{}", " ".repeat(pad))
        } else {
            format!("{}{text}", " ".repeat(pad))
        }
    }
}

/// A number for `X`: negative ones as 32-bit two's complement (an HRESULT).
fn hex(arg: &Arg) -> u128 {
    let n = arg.int().unwrap_or(0);
    if n < 0 && n >= i128::from(i32::MIN) { u128::from(n as i32 as u32) } else { n as u64 as u128 }
}

/// `pattern` with its placeholders replaced by `args`.
pub fn format(pattern: &str, args: &[Arg]) -> String {
    let mut out = String::with_capacity(pattern.len() + 16);
    let mut next = 0usize;
    let mut rest = pattern;
    while let Some(i) = rest.find(['{', '}']) {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        if tail.starts_with("{{") || tail.starts_with("}}") {
            out.push_str(&tail[..1]);
            rest = &tail[2..];
            continue;
        }
        let Some(end) = tail.find('}').filter(|_| tail.starts_with('{')) else {
            out.push_str(&tail[..1]);
            rest = &tail[1..];
            continue;
        };
        let inner = &tail[1..end];
        let (index, spec) = inner.split_once(':').unwrap_or((inner, ""));
        let index = if index.is_empty() { Some(next) } else { index.parse().ok() };
        match (index.and_then(|i| args.get(i).map(|a| (i, a))), Spec::parse(spec)) {
            (Some((i, arg)), Some(spec)) => {
                out.push_str(&spec.apply(arg));
                next = i + 1;
            }
            _ => out.push_str(&tail[..=end]),
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}
