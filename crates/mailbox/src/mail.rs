//! A message: its head, how both stand in a file, and the names it may go to.

use jiff::Timestamp;
use paxtypes::Callsign;

use crate::text::{clean, from_bytes, to_bytes};

/// Days a message lives on a board of which the settings do not say it.
const BOARD_DAYS: u32 = 90;
/// Days at most, as the lists have room for them.
pub(crate) const MAX_DAYS: u32 = 9999;
/// Characters of a title at most.
pub(crate) const MAX_TITLE: usize = 80;
/// Characters of the name of a board at most: a list has no room for more.
const MAX_BOARD: usize = 8;

/// What is known of a message without its text.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Head {
    /// Its number for good, over all boards; no other message ever gets it. The number visitors
    /// see is its place in its board.
    pub id: u32,
    /// The callsign without SSID, as of whoever reads it.
    pub from: String,
    /// A board, or the callsign of a personal message ([`is_call`] tells them apart).
    pub to: String,
    /// When it has been stored (seconds since 1970, UTC).
    pub date: i64,
    /// Bytes of the text.
    pub size: u32,
    /// The days it is to live, if the sender has said so, who may only shorten it, or the sysop.
    #[serde(default)]
    pub days: Option<u32>,
    /// The sysop has: they count whatever the board has, 0 is for ever.
    #[serde(default)]
    pub fixed: bool,
    /// One character for each byte ([`crate::text`]).
    pub title: String,
    /// When its receiver has read it.
    #[serde(default)]
    pub read: Option<i64>,
    /// When it has been erased, and by whom.
    #[serde(default)]
    pub erased: Option<(i64, String)>,
}

fn stamp(date: i64) -> String {
    let t = Timestamp::from_second(date).unwrap_or_default();
    t.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn read_stamp(text: &str) -> Option<i64> {
    text.parse::<Timestamp>().ok().map(Timestamp::as_second)
}

/// A date for visitors: "30.12.26 08:02", `offset` seconds ahead of UTC.
pub(crate) fn date(unix: i64, offset: i64) -> String {
    let t = Timestamp::from_second(unix.saturating_add(offset)).unwrap_or_default();
    t.strftime("%d.%m.%y %H:%M").to_string()
}

impl Head {
    /// The days it lives, as the lists show them; 0: for ever. `days`: those of its board, or of
    /// personal messages.
    pub(crate) fn life(&self, days: u32) -> u32 {
        match self.days {
            Some(d) if self.fixed || days == 0 || d < days => d,
            _ => days,
        }
    }

    /// When it goes; None: never. `days`: as in [`Head::life`], for a personal message that has
    /// been read (`since`) they count from then on.
    pub(crate) fn end(&self, days: u32, since: Option<i64>) -> Option<i64> {
        let after = |date: i64, days: u32| {
            (days > 0).then(|| date.saturating_add(i64::from(days) * crate::DAY))
        };
        let own = self.days.and_then(|d| after(self.date, d));
        if self.fixed {
            return own;
        }
        after(since.unwrap_or(self.date), days).into_iter().chain(own).min()
    }

    /// The file of the message: lines of text with the head, an empty one, the text as it has
    /// come.
    pub fn file(&self, text: &[u8]) -> Vec<u8> {
        let mut s = format!(
            "From: {}\nTo: {}\nDate: {}\nSize: {}\n",
            self.from,
            self.to,
            stamp(self.date),
            self.size
        );
        if let Some(d) = self.days {
            s.push_str(&format!("Life: {d}{}\n", if self.fixed { " sysop" } else { "" }));
        }
        if let Some(t) = self.read {
            s.push_str(&format!("Read: {}\n", stamp(t)));
        }
        if let Some((t, by)) = &self.erased {
            s.push_str(&format!("Erased: {} {by}\n", stamp(*t)));
        }
        s.push_str(&format!("Title: {}\n\n", self.title));
        let mut file = to_bytes(&s);
        file.extend(text);
        file
    }

    /// Reads the file of the message `id`; the text is behind the first so many bytes. None: it
    /// is none, or not whole.
    pub fn read_file(id: u32, file: &[u8]) -> Option<(Head, usize)> {
        Head::read_start(id, file, file.len() as u64)
    }

    /// As [`Head::read_file`], from the first bytes of a file of `len`, which hold the head.
    pub fn read_start(id: u32, file: &[u8], len: u64) -> Option<(Head, usize)> {
        let mut head = Head { id, ..Head::default() };
        let (mut at, mut date, mut size) = (0, None, None);
        loop {
            let end = at + file.get(at..)?.iter().position(|&b| b == b'\n')?;
            let line = from_bytes(&file[at..end]);
            at = end + 1;
            if line.is_empty() {
                break;
            }
            let (name, value) = line.split_once(": ").or_else(|| line.split_once(':'))?;
            match name {
                "From" => head.from = value.into(),
                "To" => head.to = value.into(),
                "Date" => date = Some(read_stamp(value)?),
                "Size" => size = Some(value.parse().ok()?),
                "Life" => {
                    let days = value.strip_suffix(" sysop");
                    head.fixed = days.is_some();
                    head.days = Some(days.unwrap_or(value).parse().ok()?);
                }
                "Read" => head.read = Some(read_stamp(value)?),
                "Erased" => {
                    let (date, by) = value.split_once(' ')?;
                    head.erased = Some((read_stamp(date)?, by.into()));
                }
                "Title" => head.title = clean(value, MAX_TITLE),
                // (of a newer program)
                _ => {}
            }
        }
        (head.date, head.size) = (date?, size?);
        let whole = len.checked_sub(at as u64) == Some(u64::from(head.size));
        (whole && Callsign::parse(&head.from).is_some() && is_place(&head.to)).then_some((head, at))
    }
}

/// Whether `word` (in capitals, without SSID) looks like the callsign of a station: a prefix of
/// one or two characters, a digit, and up to four letters. Only to such a one a personal message
/// can go; no board has such a name.
pub fn is_call(word: &str) -> bool {
    let b = word.as_bytes();
    let letters = b.iter().rev().take_while(|b| b.is_ascii_uppercase()).count();
    let front = &b[..b.len() - letters];
    let Some((digit, prefix)) = front.split_last() else { return false };
    let prefix = match prefix {
        [a] => a.is_ascii_uppercase(),
        [a, b] => {
            let plain = |c: &u8| c.is_ascii_uppercase() || c.is_ascii_digit();
            plain(a) && plain(b) && !(a.is_ascii_digit() && b.is_ascii_digit())
        }
        // (the numbers of special calls: DL75A)
        [a, b, c] => a.is_ascii_uppercase() && b.is_ascii_uppercase() && c.is_ascii_digit(),
        _ => false,
    };
    prefix && digit.is_ascii_digit() && (1..=4).contains(&letters) && b.len() <= 6
}

/// Whether a board may have the name (in capitals). It is the name of a folder, too: neither a
/// device of Windows nor something with a path in it.
pub fn is_board(name: &str) -> bool {
    let b = name.as_bytes();
    let plain = |b: &u8| b.is_ascii_uppercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-');
    let device =
        |d: &str| name.strip_prefix(d).is_some_and(|n| matches!(n.as_bytes(), [b'0'..=b'9']));
    (1..=MAX_BOARD).contains(&b.len())
        && b.iter().all(plain)
        && b[0].is_ascii_alphanumeric()
        // (else it is a number, or a range of them)
        && b.iter().any(u8::is_ascii_uppercase)
        && !is_call(name)
        && !(matches!(name, "CON" | "PRN" | "AUX" | "NUL") || device("COM") || device("LPT"))
}

/// Whether messages may go to `name`: what is a folder of theirs.
pub fn is_place(name: &str) -> bool {
    is_call(name) || is_board(name)
}

/// A board of the settings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Board {
    pub name: String,
    /// Days a message lives there; 0: for ever.
    pub days: u32,
    /// Only the sysop writes there.
    pub locked: bool,
    /// What it is for, one character for each byte.
    pub about: String,
}

impl Board {
    /// `NAME [DAYS] [S] what it is for`, with S for one only the sysop writes to.
    pub fn parse(line: &[u8]) -> Option<Board> {
        let line = from_bytes(line);
        let (name, rest) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        let name = name.to_ascii_uppercase();
        let rest = rest.trim_start();
        let (word, after) = rest.split_once(' ').unwrap_or((rest, ""));
        let (days, rest) = match word.starts_with(|c: char| c == '-' || c.is_ascii_digit()) {
            true => (word.parse().ok().filter(|d| *d <= MAX_DAYS)?, after),
            false => (BOARD_DAYS, rest),
        };
        let rest = rest.trim();
        let (locked, about) = match rest.split_once(' ').unwrap_or((rest, "")) {
            ("S" | "s", about) => (true, about),
            _ => (false, rest),
        };
        is_board(&name).then(|| Board { name, days, locked, about: clean(about, 50) })
    }
}
