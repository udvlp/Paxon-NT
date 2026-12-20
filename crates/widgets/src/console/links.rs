//! The web addresses in a console's lines.

use super::*;

/// A web address in a console line: its columns `start..end` and the address it opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub start: usize,
    pub end: usize,
    pub url: String,
}

/// The web addresses in `line`: from `http://`, `https://` or `www.` (not within a word) up to
/// a blank, `<`, `>` or `"`, without the punctuation that ends a sentence and without closing
/// brackets that have no opening one in the address. `www.` addresses open with `http://`.
pub fn links(line: &[(char, u8)]) -> Vec<Link> {
    const PREFIXES: [&str; 3] = ["https://", "http://", "www."];
    let chars: Vec<char> = line.iter().map(|&(c, _)| c).collect();
    let starts_with = |i: usize, p: &str| {
        p.chars()
            .enumerate()
            .all(|(k, pc)| chars.get(i + k).is_some_and(|c| c.eq_ignore_ascii_case(&pc)))
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let free = i == 0 || !chars[i - 1].is_alphanumeric();
        let Some(prefix) = PREFIXES.into_iter().find(|p| free && starts_with(i, p)) else {
            i += 1;
            continue;
        };
        let mut end = (i..chars.len())
            .find(|&k| {
                let c = chars[k];
                c.is_whitespace() || c.is_control() || "<>\"".contains(c)
            })
            .unwrap_or(chars.len());
        while end > i {
            let s = &chars[i..end];
            let c = s[s.len() - 1];
            let count = |b: char| s.iter().filter(|&&x| x == b).count();
            let unmatched = [('(', ')'), ('[', ']'), ('{', '}')]
                .into_iter()
                .any(|(open, close)| c == close && count(close) > count(open));
            if !(".,;:!?'".contains(c) || unmatched) {
                break;
            }
            end -= 1;
        }
        let n = prefix.len();
        if end > i + n && chars[i + n..end].iter().any(|c| c.is_alphanumeric()) {
            let rest: String = chars[i + n..end].iter().collect();
            let url = match prefix {
                "www." => format!("http://www.{rest}"),
                p => format!("{p}{rest}"),
            };
            out.push(Link { start: i, end, url });
            i = end;
        } else {
            i += n;
        }
    }
    out
}

impl Buffer {
    /// The web address under (`x`, `y`) (coordinates of `view.r`), as it is opened (see
    /// [`links`]); `None` off one.
    pub fn link_at(&self, view: &View, x: i32, y: i32) -> Option<String> {
        let (x, y) = (x - view.r.x, y - view.r.y);
        if x <= GUTTER || y < 0 || x >= view.text_width(self) {
            return None;
        }
        let col = usize::try_from((x - GUTTER) / view.cw).ok()?;
        let yt = (y + self.origin(view) as i32 * view.ch) / view.ch;
        let links = self.links_in_line(usize::try_from(yt).ok()?);
        links.into_iter().find(|l| (l.start..l.end).contains(&col)).map(|l| l.url)
    }

    /// The web addresses in line `y` (see [`links`]), as the columns of this line they cover:
    /// also those that begin in the lines before or go on in the lines after, where the text
    /// was wrapped at the line end ([`LineHeader::wrapped`]), up to `LINK_LINES` lines away.
    pub fn links_in_line(&self, y: usize) -> Vec<Link> {
        let Some((text, offset)) = self.joined(y) else { return Vec::new() };
        let end = offset + self.lines[y].len();
        links(&text)
            .into_iter()
            .filter(|l| l.start < end && l.end > offset)
            .map(|l| Link {
                start: l.start.max(offset) - offset,
                end: l.end.min(end) - offset,
                url: l.url,
            })
            .collect()
    }

    /// Line `y` with the lines it goes on from and that go on from it where the text was
    /// wrapped at the line end ([`LineHeader::wrapped`]), up to `LINK_LINES` lines away, one
    /// after the other (each but the last filled to the width), and where line `y` starts in
    /// them; None outside the buffer.
    pub(super) fn joined(&self, y: usize) -> Option<(Vec<(char, u8)>, usize)> {
        let line = self.lines.get(y)?;
        let wrapped = |k: usize| self.heads.get(k).is_some_and(|h| h.wrapped);
        let mut first = y;
        while first > 0 && y - first < LINK_LINES && wrapped(first) {
            first -= 1;
        }
        let mut last = y;
        while last + 1 < self.lines.len() && last - y < LINK_LINES && wrapped(last + 1) {
            last += 1;
        }
        if first == last {
            return Some((line.clone(), 0));
        }
        let mut text = Vec::new();
        let mut offset = 0;
        for k in first..=last {
            if k == y {
                offset = text.len();
            }
            let start = text.len();
            text.extend_from_slice(&self.lines[k]);
            if k < last {
                text.resize(start + self.cols.max(self.lines[k].len()), (' ', 0));
            }
        }
        Some((text, offset))
    }
}
