//! TALK: a line from one visitor to another at the prompt, or from the sysop to all of them. Who
//! is connected onwards gets nothing: the line would stand among the data of the connection.

use ax25::Callsign;

use crate::{Link, LinkId, Node, QUEUE, Role};

/// The first word of `line` and what follows it.
fn split(line: &[u8]) -> (&[u8], &[u8]) {
    let line = line.trim_ascii();
    let end = line.iter().position(u8::is_ascii_whitespace).unwrap_or(line.len());
    let (word, rest) = line.split_at(end);
    (word, rest.trim_ascii())
}

impl Node {
    /// `TALK call text`, for the sysop also `TALK * text`; `line`: with the word, its text in
    /// the characters of the sender.
    pub(crate) fn talk(&mut self, link: LinkId, line: &[u8]) {
        let (to, text) = split(split(line).1);
        let to = String::from_utf8_lossy(to).to_ascii_uppercase();
        let all = to == "*";
        if all && !self.is_sysop(link) {
            return self.say(link, "*** sysop only\r");
        }
        let call = Callsign::parse(&to).filter(|_| !all);
        if text.is_empty() || !all && call.is_none() {
            let word = String::from_utf8_lossy(split(line).0).to_ascii_uppercase();
            let word = if word == "MSG" { "MSG" } else { "TALK" };
            return self.say(link, &airtext::usage(&format!("{word} call text")));
        }
        let Some(from) = self.links.get(&link).map(|l| l.peer) else { return };
        // a call without SSID: every SSID
        let whole = to.contains('-');
        let meant = |c: Callsign| match call {
            Some(to) if whole => c == to,
            Some(to) => c.call() == to.call(),
            None => true,
        };
        let there = |l: &Link| l.up && !l.ending && !l.ended && l.role.is_incoming();
        let others = self.links.iter().filter(|(id, l)| **id != link && there(l) && meant(l.peer));
        let others: Vec<(LinkId, bool)> = others
            .map(|(&id, l)| {
                // (one that takes nothing is not to fill the memory)
                let reads = matches!(l.role, Role::Session(_)) && l.partner.is_none();
                (id, reads && l.out.len() < QUEUE)
            })
            .collect();
        let said: Vec<u8> = text.iter().copied().filter(|b| !b.is_ascii_control()).collect();
        let mut sent = 0;
        for &(id, _) in others.iter().filter(|(_, reads)| *reads) {
            // in the characters of whoever reads it
            let to = self.links.get(&id).map_or(from, |l| l.peer);
            let said = self.chat.convers.recode(from.call(), to.call(), &said);
            let message = [format!("*** talk from {from}: ").as_bytes(), &said].concat();
            self.unasked(id, &message);
            sent += 1;
        }
        let answer = match (sent, others.is_empty()) {
            (0, true) if all => "*** nobody is here\r".into(),
            (0, true) => format!("*** {to} is not here\r"),
            (0, false) if all => "*** nobody is at the prompt\r".into(),
            (0, false) => format!("*** {to} is not at the prompt\r"),
            (1, _) => "*** sent to 1 station\r".into(),
            (n, _) => format!("*** sent to {n} stations\r"),
        };
        self.say(link, &answer);
    }
}
