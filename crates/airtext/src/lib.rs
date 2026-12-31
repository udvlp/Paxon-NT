//! What PaxNet says on the air, in one form: the prompt of the node, its convers and its mailbox
//! write their tables and times with this, so that they look alike.
//!
//! Lines end with a carriage return. Nothing here is longer than [`WIDTH`] characters but a
//! value that is, in a column other than the last.

use std::fmt;

/// The longest line of an answer.
pub const WIDTH: usize = 78;

/// What stands between two columns.
const BETWEEN: &str = "  ";

/// A point in time, as the clock on the wall shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct When {
    pub year: i16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
}

/// "24.12.26 14:05": always whole, today as well, so that the lines of a list are equally wide.
impl fmt::Display for When {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let year = self.year.rem_euclid(100);
        write!(f, "{:02}.{:02}.{year:02} {:02}:{:02}", self.day, self.month, self.hour, self.minute)
    }
}

/// The mark of a line the node says itself: a refusal, a state, something nobody asked for.
pub const MARK: &str = "*** ";

/// A word somebody typed, as an answer shows it: without what is no letter of a line, and no
/// longer than 20 characters.
pub fn word(typed: &str) -> String {
    typed.chars().filter(|c| !c.is_control()).take(20).collect()
}

/// A command nobody knows: `help` is the word that shows them all.
pub fn unknown(typed: &str, help: &str) -> String {
    format!("{MARK}unknown command {}, {help} for help\r", word(typed))
}

/// A command with words it cannot take: how it is written, with the whole word of the command.
pub fn usage(syntax: &str) -> String {
    format!("{MARK}usage: {syntax}\r")
}

/// The lines of a help with the letters that are enough for a command in capitals and the others
/// small: `MHeard [port]`. `enough`: how many letters of a word are, None if it is no command.
/// Only what stands in front of the explanation is looked at (two blanks part them): the first
/// word, and one behind a comma.
pub fn capitals(help: &str, enough: impl Fn(&str) -> Option<usize>) -> String {
    let mut out = String::with_capacity(help.len());
    for line in help.split_inclusive('\r') {
        let Some(gap) = line.find("  ").filter(|g| *g > 0) else {
            out.push_str(line);
            continue;
        };
        let (syntax, rest) = line.split_at(gap);
        let mut command = true;
        for (i, token) in syntax.split(' ').enumerate() {
            if i > 0 {
                out.push(' ');
            }
            let word = token.trim_start_matches('/').trim_end_matches(',');
            let (before, after) = (token.len() - token.trim_start_matches('/').len(), word.len());
            let n = enough(word).filter(|n| command && word.is_ascii() && *n <= word.len());
            match n {
                Some(n) => {
                    out.push_str(&token[..before]);
                    out.push_str(&word[..n].to_ascii_uppercase());
                    out.push_str(&word[n..].to_ascii_lowercase());
                    out.push_str(&token[before + after..]);
                }
                None => out.push_str(token),
            }
            command = token.ends_with(',');
        }
        out.push_str(rest);
    }
    out
}

/// The lines of a help that are about one command, with those that go on below them; empty if
/// there are none. `is_it`: whether a line beginning with this word is.
pub fn about(help: &str, is_it: impl Fn(&str) -> bool) -> String {
    let (mut out, mut taken) = (String::new(), false);
    for line in help.split_inclusive('\r') {
        let word = line.split([' ', '\r']).next().unwrap_or_default();
        let word = word.trim_start_matches('/').trim_end_matches(',');
        taken = if line.starts_with(' ') { taken } else { !word.is_empty() && is_it(word) };
        if taken {
            out.push_str(line);
        }
    }
    out
}

/// The page of a command: an empty line between how it is written (lines with an explanation
/// two blanks behind, or going on below one) and the text that says more.
pub fn page(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 1);
    let mut written = false;
    for (i, line) in text.split_inclusive('\r').enumerate() {
        let syntax = line.starts_with(' ') || line.trim_end().contains("  ");
        if i > 0 && !syntax && !written {
            out.push('\r');
        }
        written |= !syntax;
        out.push_str(line);
    }
    out
}

/// A word of a part of PaxNet in the table of its commands: the command it stands for, how
/// many of its letters are enough, and the lines of the help that tell of it. The table is in
/// the order of the help; a word without lines is told of by those of another.
#[derive(Clone, Copy, Debug)]
pub struct Word<C> {
    pub word: &'static str,
    /// The letters that are enough; all of them for a word that counts only whole.
    pub enough: usize,
    pub command: C,
    pub help: &'static str,
    /// What the help says of it to the sysop besides.
    pub sysop: &'static str,
}

impl<C: Copy> Word<C> {
    pub const fn new(word: &'static str, enough: usize, command: C, help: &'static str) -> Self {
        Self { word, enough, command, help, sysop: "" }
    }

    /// ... with lines for the sysop.
    pub const fn sysop(self, sysop: &'static str) -> Self {
        Self { sysop, ..self }
    }

    /// Whether it counts only written in full.
    pub fn is_whole(&self) -> bool {
        self.enough == self.word.len()
    }
}

/// The word `typed` stands for, shortened or not; `typed` in the letters of the table.
pub fn find<'a, C>(words: &'a [Word<C>], typed: &str) -> Option<&'a Word<C>> {
    words.iter().find(|w| typed.len() >= w.enough && w.word.starts_with(typed))
}

/// The lines of the help, in the order of the table: of the words `shown` lets through.
pub fn help<C: Copy>(words: &[Word<C>], shown: impl Fn(C) -> bool) -> String {
    words.iter().filter(|w| shown(w.command)).map(|w| w.help).collect()
}

/// What breaks the rules of a table, for the test of a part: a shortened word must stand for
/// one word only, and a word for itself.
pub fn faults<C>(words: &[Word<C>]) -> Vec<String> {
    let mut faults = Vec::new();
    for (i, w) in words.iter().enumerate() {
        if w.enough == 0 || w.enough > w.word.len() {
            faults.push(format!("{}: {} letters", w.word, w.enough));
        }
        for n in w.enough..=w.word.len() {
            let typed = &w.word[..n];
            let claim = |o: &&Word<C>| typed.len() >= o.enough && o.word.starts_with(typed);
            let others = words.iter().enumerate().filter(|(j, o)| *j != i && claim(o));
            faults.extend(others.map(|(_, o)| format!("{typed}: {} and {}", w.word, o.word)));
        }
    }
    faults
}

/// A line of a list whose last column is text of any length: cut to [`WIDTH`], with its end.
pub fn row(line: &str) -> String {
    row_at(line, WIDTH)
}

/// [`row`] for a screen that takes lines of `width` characters ([`fit`]).
pub fn row_at(line: &str, width: usize) -> String {
    let cut: String = line.chars().take(width).collect();
    format!("{}\r", cut.trim_end())
}

/// The longest line for a screen of `columns`, as a visitor has set them: two less, as
/// [`WIDTH`] is for the usual 80. 0: the visitor wants no line broken.
pub fn fit(columns: usize) -> usize {
    const WIDEST: usize = 255;
    if columns == 0 { WIDEST } else { columns.saturating_sub(2).clamp(20, WIDEST) }
}

/// The lines of `text` (ending with CR), those longer than `width` broken at a blank, or where
/// there is none. Bytes, as a text may be in any character set.
pub fn wrap(text: &[u8], width: usize) -> Vec<u8> {
    let width = width.max(1);
    let mut out = Vec::with_capacity(text.len());
    for line in text.split_inclusive(|b| *b == b'\r') {
        let (mut line, end) = match line.split_last() {
            Some((b'\r', line)) => (line, &b"\r"[..]),
            _ => (line, &b""[..]),
        };
        while line.len() > width {
            let blank = line[..=width].iter().rposition(|b| *b == b' ').filter(|i| *i > 0);
            let (head, rest) = match blank {
                Some(i) => (&line[..i], &line[i + 1..]),
                None => line.split_at(width),
            };
            out.extend_from_slice(head.trim_ascii_end());
            out.push(b'\r');
            line = rest;
        }
        out.extend_from_slice(line);
        out.extend_from_slice(end);
    }
    out
}

/// A point in time as [`When`] writes it.
pub fn when(year: i16, month: u8, day: u8, hour: u8, minute: u8) -> String {
    When { year, month, day, hour, minute }.to_string()
}

/// How long something has lasted: "5m", "4h05m", "3d04h".
pub fn span(seconds: u64) -> String {
    let m = seconds / 60;
    match (m / 1440, m / 60 % 24, m % 60) {
        (0, 0, m) => format!("{m}m"),
        (0, h, m) => format!("{h}h{m:02}m"),
        (d, h, _) => format!("{d}d{h:02}h"),
    }
}

/// A column of a [`Table`]: its head, and how wide the longest value is that there can be.
#[derive(Clone, Copy, Debug)]
pub struct Column {
    head: &'static str,
    width: usize,
    right: bool,
}

impl Column {
    /// Text: at the left.
    pub const fn left(head: &'static str, width: usize) -> Column {
        Column { head, width, right: false }
    }

    /// Numbers: at the right.
    pub const fn right(head: &'static str, width: usize) -> Column {
        Column { head, width, right: true }
    }

    /// Free text at the end of a line, cut where the line would get too long.
    pub const fn rest(head: &'static str) -> Column {
        Column { head, width: 0, right: false }
    }
}

/// A list with a head line. The unit of a column is in its head, never in the cells.
#[derive(Clone, Debug)]
pub struct Table {
    columns: Vec<Column>,
    text: String,
    rows: usize,
}

impl Table {
    pub fn new(columns: &[Column]) -> Table {
        let mut t = Table { columns: columns.to_vec(), text: String::new(), rows: 0 };
        let heads: Vec<&str> = columns.iter().map(|c| c.head).collect();
        t.line(&heads);
        t
    }

    /// A row: a cell for each column.
    pub fn row(&mut self, cells: &[&str]) {
        self.line(cells);
        self.rows += 1;
    }

    pub fn is_empty(&self) -> bool {
        self.rows == 0
    }

    /// The table, or the line saying that there are no `things`: a head alone says nothing.
    pub fn finish(self, things: &str) -> String {
        if self.is_empty() { format!("*** no {things}\r") } else { self.text }
    }

    fn line(&mut self, cells: &[&str]) {
        debug_assert_eq!(cells.len(), self.columns.len());
        let mut line = String::new();
        let last = self.columns.len().saturating_sub(1);
        for (i, (c, cell)) in self.columns.iter().zip(cells).enumerate() {
            if i > 0 {
                line.push_str(BETWEEN);
            }
            match () {
                _ if c.right => line.push_str(&format!("{cell:>0$}", c.width)),
                _ if i < last => line.push_str(&format!("{cell:<0$}", c.width)),
                _ => line.push_str(cell),
            }
        }
        // only what the last column adds is cut
        if line.chars().count() > WIDTH && self.columns.last().is_some_and(|c| c.width == 0) {
            line = line.chars().take(WIDTH).collect();
        }
        self.text.push_str(line.trim_end());
        self.text.push('\r');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_of_a_table() {
        let words = [
            Word::new("STAT", 1, 1, "STAT  state\r"),
            Word::new("SET", 2, 2, "").sysop("SET name value\r"),
            Word::new("SETSEARCH", 4, 3, "SETSEARCH  ways\r"),
            Word::new("WHO", 3, 4, ""),
        ];
        let found = |typed| find(&words, typed).map(|w| w.command);
        assert_eq!(
            (found("S"), found("SE"), found("SET"), found("SETS")),
            (Some(1), Some(2), Some(2), Some(3))
        );
        assert_eq!(
            (found("W"), found("WHO"), found(""), found("STATS")),
            (None, Some(4), None, None)
        );
        assert!(words[3].is_whole() && !words[1].is_whole());
        assert_eq!(help(&words, |c| c != 3), "STAT  state\r");
        assert_eq!(faults(&words), Vec::<String>::new());
        let twice = [Word::new("SET", 1, 1, ""), Word::new("STAT", 1, 2, "")];
        assert_eq!(faults(&twice), ["S: SET and STAT", "S: STAT and SET"]);
    }

    #[test]
    fn lines_for_a_narrow_screen() {
        assert_eq!((fit(80), fit(40), fit(0), fit(5)), (WIDTH, 38, 255, 20));
        assert_eq!(wrap(b"one two three\rfour\r\r=>", 8), b"one two\rthree\rfour\r\r=>");
        assert_eq!(wrap(b"abcdefghij kl\r", 4), b"abcd\refgh\rij\rkl\r");
        assert_eq!(wrap(b"as it is\r", 8), b"as it is\r");
        assert_eq!(row_at("1 DL1ABC  a long title", 12), "1 DL1ABC  a\r");
    }

    #[test]
    fn times() {
        assert_eq!(when(2026, 12, 24, 14, 5), "24.12.26 14:05");
        assert_eq!(when(2027, 1, 2, 0, 0), "02.01.27 00:00");
        assert_eq!(span(0), "0m");
        assert_eq!(span(5 * 60 + 59), "5m");
        assert_eq!(span(4 * 3600 + 5 * 60), "4h05m");
        assert_eq!(span(3 * 86_400 + 4 * 3600 + 59 * 60), "3d04h");
    }

    #[test]
    fn a_table() {
        let columns = [
            Column::right("Port", 4),
            Column::left("Call", 9),
            Column::right("Frames", 6),
            Column::rest("Text"),
        ];
        let mut t = Table::new(&columns);
        assert!(t.is_empty());
        t.row(&["1", "DL2BBB-15", "12", "hello"]);
        t.row(&["12", "DL3CCC", "123456", ""]);
        t.row(&["N", "DB0AAA", "7", &"long ".repeat(20)]);
        let text = t.finish("stations heard");
        let lines: Vec<&str> = text.split_terminator('\r').collect();
        assert_eq!(lines[0], "Port  Call       Frames  Text");
        assert_eq!(lines[1], "   1  DL2BBB-15      12  hello");
        // nothing behind the last value
        assert_eq!(lines[2], "  12  DL3CCC     123456");
        assert_eq!(lines[3].len(), WIDTH);
        assert!(lines[3].starts_with("   N  DB0AAA          7  long long "));
    }

    /// A value longer than its column moves the rest of its line, and is whole.
    #[test]
    fn a_value_too_long() {
        let mut t = Table::new(&[Column::left("Call", 6), Column::right("Hops", 4)]);
        t.row(&["DB0ABC-15", "3"]);
        assert_eq!(t.finish("nodes"), "Call    Hops\rDB0ABC-15     3\r");
    }

    #[test]
    fn an_empty_table() {
        let t = Table::new(&[Column::left("Call", 6), Column::rest("Name")]);
        assert_eq!(t.finish("users"), "*** no users\r");
    }
}
