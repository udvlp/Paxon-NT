//! Looking for text in a console: the matches and moving to the next one.

use super::*;

impl Buffer {
    /// What the console looks for: its matches get a background; None: nothing. Returns
    /// whether it changed.
    pub fn set_search(&mut self, search: Option<Search>) -> bool {
        let search = search.filter(|s| !s.text.is_empty());
        let changed = self.sight.search != search;
        self.sight.search = search;
        changed
    }

    pub fn search(&self) -> Option<&Search> {
        self.sight.search.as_ref()
    }

    /// The matches of the search in line `y`, as the columns `start..end` of this line they
    /// cover (also those going on over lines wrapped at the line end).
    pub fn matches_in_line(&self, y: usize) -> Vec<(usize, usize)> {
        let Some(search) = &self.sight.search else { return Vec::new() };
        let Some((text, offset)) = self.joined(y) else { return Vec::new() };
        let hay: Vec<char> = text.iter().map(|&(c, _)| fold(c, search.match_case)).collect();
        let needle = search.needle();
        let end = offset + self.lines[y].len();
        occurrences(&hay, &needle)
            .into_iter()
            .map(|i| (i, i + needle.len()))
            .filter(|&(a, b)| a < end && b > offset)
            .map(|(a, b)| (a.max(offset) - offset, b.min(end) - offset))
            .collect()
    }

    /// The whole text for a search: the lines one after the other, a line wrapped at the end
    /// filled to the width and going on without a line break, others ending in `'\n'`; and
    /// where each line starts in it.
    fn flat_text(&self, match_case: bool) -> (Vec<char>, Vec<usize>) {
        let mut text = Vec::new();
        let mut starts = Vec::with_capacity(self.lines.len());
        for (y, line) in self.lines.iter().enumerate() {
            starts.push(text.len());
            text.extend(line.iter().map(|&(c, _)| fold(c, match_case)));
            if self.heads.get(y + 1).is_some_and(|h| h.wrapped) {
                text.resize(starts[y] + self.cols.max(line.len()), ' ');
            } else {
                text.push('\n');
            }
        }
        (text, starts)
    }

    /// How many matches the search has in the whole text.
    pub fn match_count(&self) -> usize {
        let Some(search) = &self.sight.search else { return 0 };
        let (text, _) = self.flat_text(search.match_case);
        occurrences(&text, &search.needle()).len()
    }

    /// Selects the next match of the search upwards (`up`) or downwards: from the selection,
    /// else from the first visible line (downwards) or the last one (upwards); past the end of
    /// the text it goes on at the other end. Scrolls the match into view and puts the caret at
    /// its start. False if there is none.
    pub fn find_next(&mut self, view: &View, up: bool) -> bool {
        let Some(search) = &self.sight.search else { return false };
        let (text, starts) = self.flat_text(search.match_case);
        let needle = search.needle();
        let found = occurrences(&text, &needle);
        if found.is_empty() {
            return false;
        }
        let at = |x: i32, y: i32| -> usize {
            let y = y.clamp(0, self.rows as i32 - 1) as usize;
            starts.get(y).map_or(text.len(), |&s| s + x.max(0) as usize)
        };
        let pos = |p: usize| -> (i32, i32) {
            let y = starts.partition_point(|&s| s <= p).saturating_sub(1);
            ((p - starts[y]) as i32, y as i32)
        };
        let origin = self.origin(view);
        let i = match (self.sight.selection, up) {
            (Some(s), false) => {
                let from = at(s.left, s.top) + 1;
                found.iter().find(|&&i| i >= from).or(found.first())
            }
            (Some(s), true) => {
                let before = at(s.left, s.top);
                found.iter().rev().find(|&&i| i < before).or(found.last())
            }
            (None, false) => {
                let from = at(0, origin as i32);
                found.iter().find(|&&i| i >= from).or(found.first())
            }
            (None, true) => {
                let last = (origin + view.client_rows()).min(self.rows);
                let before = starts.get(last).copied().unwrap_or(text.len());
                found.iter().rev().find(|&&i| i < before).or(found.last())
            }
        };
        let Some(&i) = i else { return false };
        let (x0, y0) = pos(i);
        let (x1, y1) = pos(i + needle.len() - 1);
        self.sight.selection = Some(Selection { left: x0, top: y0, right: x1, bottom: y1 });
        self.sight.anchor = Some((x0, y0));
        self.sight.caret = Some((x0, y0));
        let rows = view.client_rows() as i32;
        let origin = origin as i32;
        if y0 < origin || y1 >= origin + rows {
            self.scroll_to(view, y0 - rows / 2);
        }
        true
    }
}
