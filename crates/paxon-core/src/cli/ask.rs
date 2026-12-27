//! Questions in the terminal (`--edit`, `--setup-core`, `--setup-paxnet`), in German or English.

use std::io::{BufRead, Write};
use std::ops::RangeInclusive;

/// The input has ended before the last question.
const ENDED: &str = "no more input; nothing changed";

/// The one who asks.
pub(super) struct Ask<'a> {
    input: &'a mut dyn BufRead,
    out: &'a mut dyn Write,
    pub german: bool,
}

impl<'a> Ask<'a> {
    pub fn new(input: &'a mut dyn BufRead, out: &'a mut dyn Write, german: bool) -> Ask<'a> {
        Ask { input, out, german }
    }

    /// The text in the language asked in.
    pub fn t<T>(&self, en: T, de: T) -> T {
        if self.german { de } else { en }
    }

    /// Writes a line.
    pub fn say(&mut self, text: &str) {
        // (a terminal that is gone ends the next question)
        let _ = writeln!(self.out, "{text}");
    }

    /// The answer to `question`, `default` for an empty one.
    pub fn line(&mut self, question: &str, default: &str) -> Result<String, String> {
        let shown = if default.is_empty() { String::new() } else { format!(" [{default}]") };
        let _ = write!(self.out, "{question}{shown}: ");
        let _ = self.out.flush();
        let mut line = String::new();
        match self.input.read_line(&mut line) {
            Ok(n) if n > 0 => {}
            Ok(_) => return Err(ENDED.into()),
            Err(e) => return Err(e.to_string()),
        }
        let line = line.trim();
        Ok(if line.is_empty() { default.to_string() } else { line.to_string() })
    }

    /// The answer `read` understands; asked again with what it says until then.
    pub fn until<T>(
        &mut self,
        question: &str,
        default: &str,
        read: impl Fn(&str) -> Result<T, &'static str>,
    ) -> Result<T, String> {
        loop {
            match read(&self.line(question, default)?) {
                Ok(v) => return Ok(v),
                Err(why) => self.say(&format!("  {why}")),
            }
        }
    }

    /// A text that may be empty: "-" takes the default away.
    pub fn text(&mut self, question: &str, default: &str) -> Result<String, String> {
        let line = self.line(question, default)?;
        Ok(if line == "-" { String::new() } else { line })
    }

    pub fn number(
        &mut self,
        question: &str,
        range: RangeInclusive<u32>,
        default: u32,
    ) -> Result<u32, String> {
        let question = format!("{question} ({}-{})", range.start(), range.end());
        let why = self.t("a number in this range", "eine Zahl in diesem Bereich");
        self.until(&question, &default.to_string(), |l| {
            l.parse().ok().filter(|n| range.contains(n)).ok_or(why)
        })
    }

    /// One of the letters `of`.
    pub fn letter(&mut self, question: &str, of: &str, default: char) -> Result<char, String> {
        let why = self.t("one of the letters", "einer der Buchstaben");
        self.until(question, &default.to_string(), |l| {
            let mut letters = l.chars().flat_map(char::to_lowercase);
            match (letters.next(), letters.next()) {
                (Some(c), None) if of.contains(c) => Ok(c),
                _ => Err(why),
            }
        })
    }

    pub fn yes(&mut self, question: &str, default: bool) -> Result<bool, String> {
        let (yes, of) = if self.german { ('j', "jyn") } else { ('y', "yjn") };
        let question = format!("{question} ({yes}/n)");
        Ok(self.letter(&question, of, if default { yes } else { 'n' })? != 'n')
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers() {
        let mut input = "\nx\n17\n3\n-\nJA\nJ\n".as_bytes();
        let mut out = Vec::new();
        let mut a = Ask::new(&mut input, &mut out, true);
        assert_eq!(a.line("Host", "db0abc").unwrap(), "db0abc");
        assert_eq!(a.number("SSID", 0..=15, 0).unwrap(), 3);
        assert_eq!(a.text("Gruß", "Hallo").unwrap(), "");
        assert!(a.yes("Gut?", false).unwrap());
        assert_eq!(a.line("Noch", "").unwrap_err(), ENDED);
        let out = String::from_utf8(out).unwrap();
        assert!(out.starts_with("Host [db0abc]: SSID (0-15) [0]:   eine Zahl"), "{out}");
        assert!(
            out.ends_with("Gut? (j/n) [n]:   einer der Buchstaben\nGut? (j/n) [n]: Noch: "),
            "{out}"
        );
    }
}
