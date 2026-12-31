//! The text of a channel for scripts and agents: the lines of its journal from a place on, as
//! blocks of one kind.

use std::fmt;
use std::str::FromStr;

use paxcore::{JournalLine, OutputKind};
use serde_json::{Value, json};

/// A block takes text of the same kind that came within this time (in seconds).
const TOGETHER: i64 = 60;

/// A place in a journal: a line and the characters of it that have been read. The last line is
/// often a prompt that goes on later.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Place {
    pub(super) line: u64,
    chars: usize,
}

impl Place {
    pub(super) fn line(line: u64) -> Place {
        Place { line, chars: 0 }
    }

    /// The place after `line`, the last one there is.
    pub(super) fn after(line: &JournalLine) -> Place {
        match line.end {
            Some(_) => Place::line(line.no + 1),
            None => {
                let chars = line.runs.iter().map(|r| r.text.chars().count()).sum();
                Place { line: line.no, chars }
            }
        }
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.line, self.chars)
    }
}

impl FromStr for Place {
    type Err = String;

    fn from_str(s: &str) -> Result<Place, String> {
        let place = |s: &str| {
            let (line, chars) = s.split_once('.')?;
            Some(Place { line: line.parse().ok()?, chars: chars.parse().ok()? })
        };
        place(s.trim()).ok_or_else(|| format!("after: \"{s}\" is no next of an earlier answer"))
    }
}

/// Text of one kind.
struct Block {
    kind: &'static str,
    time: i64,
    last: i64,
    text: String,
}

/// What there is from a place on.
pub(super) struct Cut {
    pub(super) blocks: Vec<Value>,
    /// What the other station has sent, all of it.
    pub(super) received: String,
    /// Where to go on.
    pub(super) next: Place,
    /// There are more lines than were asked for.
    pub(super) more: bool,
}

/// Text without control characters: other stations do not steer whoever shows it.
pub(super) fn plain(text: &str) -> String {
    text.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect()
}

/// The kind of a text on a channel.
pub(super) fn kind(k: OutputKind) -> &'static str {
    match k {
        OutputKind::Received => "received",
        OutputKind::Sent => "sent",
        OutputKind::Status => "status",
        _ => "info",
    }
}

/// `seconds` since 1970 as "2026-12-31T14:05:33Z".
pub(super) fn time(seconds: i64) -> String {
    jiff::Timestamp::from_second(seconds).map(|t| t.to_string()).unwrap_or_default()
}

/// The text of `lines` (oldest first) from `from` on, at most `max` lines of it.
pub(super) fn cut(lines: &[JournalLine], from: Place, max: usize) -> Cut {
    let begin = lines.partition_point(|l| l.no < from.line);
    let there = &lines[begin..];
    let taken = &there[..there.len().min(max)];
    let mut blocks: Vec<Block> = Vec::new();
    let mut received = String::new();
    for l in taken {
        let mut skip = if l.no == from.line { from.chars } else { 0 };
        let mut last = None;
        for r in &l.runs {
            let n = r.text.chars().count();
            let text: String = r.text.chars().skip(skip).collect();
            skip = skip.saturating_sub(n);
            if text.is_empty() {
                continue;
            }
            last = Some((r.kind, r.time));
            if r.kind == OutputKind::Received {
                received.push_str(&text);
            }
            add(&mut blocks, kind(r.kind), r.time, &plain(&text));
        }
        // (an empty line, or the end of one read before, is the one of what stands before it)
        if let Some(end) = l.end {
            let of = last.or(l.runs.last().map(|r| (r.kind, r.time)));
            let of = of.map(|(k, _)| kind(k)).or(blocks.last().map(|b| b.kind));
            if of == Some("received") {
                received.push('\n');
            }
            add(&mut blocks, of.unwrap_or("received"), end, "\n");
        }
    }
    let block = |b: Block| json!({ "kind": b.kind, "time": time(b.time), "text": b.text });
    Cut {
        blocks: blocks.into_iter().map(block).collect(),
        received,
        next: taken.last().map_or(from, |l| Place::after(l).max(from)),
        more: taken.len() < there.len(),
    }
}

fn add(blocks: &mut Vec<Block>, kind: &'static str, time: i64, text: &str) {
    match blocks.last_mut() {
        Some(b) if b.kind == kind && time - b.last <= TOGETHER => {
            b.text.push_str(text);
            b.last = time;
        }
        _ => blocks.push(Block { kind, time, last: time, text: text.into() }),
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use paxcore::journal::Journal;

    fn text(c: &Cut) -> Vec<(String, String)> {
        let field = |b: &Value, f: &str| b[f].as_str().unwrap().to_string();
        c.blocks.iter().map(|b| (field(b, "kind"), field(b, "text"))).collect()
    }

    fn blocks(want: &[(&str, &str)]) -> Vec<(String, String)> {
        want.iter().map(|(k, t)| (k.to_string(), t.to_string())).collect()
    }

    #[test]
    fn a_dialog_at_a_prompt_is_read_piece_by_piece() {
        let mut j = Journal::new(100);
        j.write(OutputKind::Status, "*** connected\n", 10);
        j.write(OutputKind::Received, "Hello\u{1b}[2J\n\n=>", 11);
        let all = cut(&j.page(None, 100), Place::default(), 100);
        let want = [("status", "*** connected\n"), ("received", "Hello[2J\n\n=>")];
        assert_eq!(text(&all), blocks(&want));
        assert_eq!(all.next.to_string(), "3.2");

        // the own text stands behind the prompt, in its line
        j.write(OutputKind::Sent, "USERS\n", 12);
        j.write(OutputKind::Received, "nobody\n=>", 13);
        let c = cut(&j.page(None, 100), all.next, 100);
        assert_eq!(text(&c), blocks(&[("sent", "USERS\n"), ("received", "nobody\n=>")]));
        assert_eq!(c.received, "nobody\n=>");
        // nothing new
        let none = cut(&j.page(None, 100), c.next, 100);
        assert!(none.blocks.is_empty() && none.next == c.next, "{}", none.next);
        // a line has ended since
        j.write(OutputKind::Received, "\n", 14);
        let c = cut(&j.page(None, 100), c.next, 100);
        assert_eq!((c.received.as_str(), c.next.to_string().as_str()), ("\n", "6.0"));
    }

    #[test]
    fn long_text_comes_in_parts() {
        let mut j = Journal::new(100);
        for n in 0..10 {
            j.write(OutputKind::Received, &format!("line {n}\n"), 100 * n);
        }
        let c = cut(&j.page(None, 100), Place::line(4), 3);
        assert!(c.more && c.received == "line 4\nline 5\nline 6\n", "{}", c.received);
        // (each a block, as time has gone by)
        assert_eq!((c.blocks.len(), &c.blocks[0]["time"]), (3, &"1970-01-01T00:06:40Z".into()));
        let c = cut(&j.page(None, 100), c.next, 3);
        assert_eq!(c.received, "line 7\nline 8\nline 9\n");
        assert!(!c.more);
        assert_eq!(c.next, Place::line(10));
    }

    #[test]
    fn places_are_read_back() {
        for p in [Place::line(7), Place { line: 131, chars: 4 }] {
            assert_eq!(p.to_string().parse(), Ok(p));
        }
        assert!("7".parse::<Place>().is_err() && "x.y".parse::<Place>().is_err());
    }
}
