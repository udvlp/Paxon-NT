//! The screen of a visitor: its columns and its character set, set with WIDTH and CHARSET at the
//! prompt and in the mailbox, with `/width` and `/charset` in the convers. The convers keeps
//! them for each callsign ([`::convers::Convers::width`]); they hold for all three.

use crate::commands::Command;
use crate::convers::clock;
use crate::{Clock, LinkId, Node};

impl Node {
    /// `WIDTH [n]`, `CHARSET [name]`: sets it if there is a value that can be one, and says
    /// what holds.
    pub(crate) fn screen(&mut self, now: Clock, link: LinkId, command: Command, args: &[&str]) {
        let Some(call) = self.links.get(&link).map(|l| l.peer.call().to_string()) else { return };
        let value = args.first().copied().unwrap_or_default();
        let convers = &mut self.chat.convers;
        let text = match command {
            Command::Charset => convers.charset(clock(now), &call, value),
            _ => convers.width(clock(now), &call, value),
        };
        self.say(link, &text);
        let width = self.line_width(link);
        self.mailbox.set_width(link.0, width);
    }

    /// The longest line the screen of the visitor on `link` takes.
    pub(crate) fn line_width(&self, link: LinkId) -> usize {
        let columns = self.links.get(&link).map(|l| self.chat.convers.columns(l.peer.call()));
        columns.map_or(airtext::WIDTH, airtext::fit)
    }

    /// What the node says to the visitor on `link`, its lines broken for a narrow screen.
    pub(crate) fn fitted(&self, link: LinkId, text: Vec<u8>) -> Vec<u8> {
        let width = self.line_width(link);
        if width < airtext::WIDTH { airtext::wrap(&text, width) } else { text }
    }

    /// An empty line while an answer is still going out ends it, as in the mailbox. True: it
    /// was one.
    pub(crate) fn stops_output(&mut self, now: Clock, link: LinkId) -> bool {
        // (the frame that goes out next is not worth it)
        const WAITING: usize = 2;
        let Some(l) = self.links.get_mut(&link) else { return false };
        let goes_out =
            l.up && !l.ending && !l.ended && l.partner.is_none() && l.out.len() >= WAITING;
        let Some(s) = l.session().filter(|s| goes_out && s.takes_command() && s.has_no_input())
        else {
            return false;
        };
        let Some(end) = s.ahead.iter().position(|&b| b != b'\n').filter(|&i| s.ahead[i] == b'\r')
        else {
            return false;
        };
        s.ahead.drain(..=end);
        l.out.clear();
        // (the line that was going out has no end)
        l.tail = 0;
        self.answer = Some((link, Vec::new()));
        self.line(now, link, b"");
        self.give_answer(link);
        true
    }
}
