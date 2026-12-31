//! The mailbox of the node ([`::mailbox::Mailbox`]): visitors enter it with MAIL at the prompt.
//! Its messages are kept by the core ([`Action::Mail`]).

use ::mailbox::{Clock as Time, Config, Done, Numbers, Want};

use crate::commands::Command;
use crate::convers::offset;
use crate::{Action, Clock, Link, LinkId, Node, QUEUE};

/// Frames put into the queue of a link ahead of what it takes: the rest can still be given up.
const AHEAD: usize = 2;

/// The channel of "CONVERS [channel]", 0 without one or with one there is not.
fn convers_channel(line: &[u8]) -> Option<i32> {
    let line = String::from_utf8_lossy(line);
    let channel = line.strip_prefix("CONVERS")?.trim().parse::<u16>().unwrap_or(0);
    Some(i32::from(channel).min(32_767))
}

fn clock(now: Clock) -> Time {
    Time { unix: now.unix, offset: offset(now) }
}

impl Node {
    /// The settings may have changed.
    pub(crate) fn configure_mailbox(&mut self) {
        let call = self.config.call().map(|c| c.call().to_string()).unwrap_or_default();
        let on = self.has_mailbox();
        self.mailbox.set_config(Config { on, call, ..self.config.mailbox.clone() });
        if !on {
            self.mailbox.take_arrived();
        }
        // (a restart may have lost links, too)
        for who in self.mailbox.visitors().collect::<Vec<_>>() {
            let link = LinkId(who);
            let Some(s) = self.links.get_mut(&link).and_then(Link::session).filter(|s| s.mail)
            else {
                self.mailbox.leave(who);
                continue;
            };
            if !on {
                s.mail = false;
                let straight = s.straight;
                self.mailbox.leave(who);
                self.empty_line(link);
                self.say(link, "*** the mailbox has been closed\r");
                if straight {
                    self.end(link, true);
                } else {
                    self.prompt(link);
                }
            }
        }
        self.run_mail();
    }

    /// Whether there is one for the visitors.
    pub(crate) fn has_mailbox(&self) -> bool {
        self.config.mailbox.on && self.config.call().is_some()
    }

    /// Hands the core what is to be kept and read.
    fn run_mail(&mut self) {
        self.actions.extend(self.mailbox.take_tasks().into_iter().map(Action::Mail));
    }

    /// Tidies up the mailbox once a day; when to look again (ms).
    pub(crate) fn tidy_mailbox(&mut self, now: Clock) -> Option<u64> {
        let next = self.mailbox.tidy(clock(now))?;
        self.run_mail();
        let wait = u64::try_from(next - now.unix).unwrap_or(0).max(1);
        Some(now.ms + wait * 1000)
    }

    /// What the mailbox has, for the operator; None: there is none, or it does not work.
    pub fn mailbox_numbers(&self) -> Option<Numbers> {
        self.mailbox.numbers().filter(|_| self.has_mailbox())
    }

    /// The stations messages wait for, for the beacons.
    pub fn mail_waits_for(&self) -> Vec<String> {
        let waiting = if self.has_mailbox() { self.mailbox.waiting() } else { Vec::new() };
        waiting.into_iter().map(String::from).collect()
    }

    /// Tells a visitor at the prompt that messages wait for the station `call`, if there are any;
    /// `apart`: with an empty line before it.
    pub(crate) fn tell_of_mail(&mut self, link: LinkId, call: &str, apart: bool) {
        let n = if self.has_mailbox() { self.mailbox.unread(call) } else { 0 };
        if n == 0 {
            return;
        }
        if apart {
            self.empty_line(link);
        }
        // (a command of the sysop's own may have the name)
        let free = |w: &&&str| self.config.command(w, false).is_none();
        let how = match ["MAIL", "BBS"].iter().find(free) {
            Some(word) => format!(", {word} shows {}", if n == 1 { "it" } else { "them" }),
            None => String::new(),
        };
        let s = if n == 1 { "" } else { "s" };
        self.say(link, &format!("*** {n} new message{s} for you{how}\r"));
    }

    /// Messages have come: who is at the prompt, or idle in the mailbox, hears of it at once.
    fn tell_of_arrivals(&mut self) {
        for call in self.mailbox.take_arrived() {
            let to = |l: &Link| l.up && !l.ending && !l.ended && l.peer.call() == call;
            let here = self.links.iter_mut().filter(|(_, l)| to(l) && l.partner.is_none());
            let reads = |l: &mut Link| {
                l.out.len() < QUEUE && l.session().is_some_and(|s| s.mail || s.takes_command())
            };
            let here: Vec<LinkId> = here.filter_map(|(&id, l)| reads(l).then_some(id)).collect();
            for id in here {
                if self.links.get(&id).is_some_and(|l| self.is_in_mailbox(l)) {
                    // (in the middle of something it is shown at the next login or CHECK)
                    if self.mailbox.takes(id.0) && !self.mailbox.is_writing(id.0) {
                        let n = self.mailbox.unread(&call);
                        let (s, it) = if n == 1 { ("", "it") } else { ("s", "them") };
                        let text = format!("*** {n} new message{s} for you, C shows {it}");
                        self.unasked(id, text.as_bytes());
                    }
                } else {
                    self.tell_of_mail(id, &call, true);
                    self.prompt(id);
                }
            }
        }
    }

    /// The visitor on `link` goes into the mailbox; `straight`: without the prompt of the node.
    pub(crate) fn enter_mailbox(&mut self, link: LinkId, straight: bool) {
        let sysop = self.is_sysop(link);
        let Some(l) = self.links.get_mut(&link) else { return };
        let peer = l.peer;
        let Some(s) = l.session() else { return };
        s.mail = true;
        s.straight = straight;
        l.touched = true;
        // its greeting stands free behind the prompt of the node
        if !straight {
            self.give_answer(link);
            self.empty_line(link);
        }
        self.mailbox.enter(link.0, peer.call(), sysop);
        self.mailbox.set_width(link.0, self.line_width(link));
        self.run_mail();
    }

    /// The visitor has gone, or starts at the prompt again.
    pub(crate) fn mail_gone(&mut self, link: LinkId) {
        self.mailbox.leave(link.0);
    }

    /// What the core has done for the mailbox.
    pub(crate) fn mail_done(&mut self, done: Done) {
        for who in self.mailbox.done(done) {
            if let Some(l) = self.links.get_mut(&LinkId(who)) {
                l.touched = true;
            }
        }
        self.tell_of_arrivals();
        self.run_mail();
    }

    /// Does for a visitor what the mailbox cannot. False: there was nothing.
    fn serve_mail(&mut self, now: Clock, link: LinkId) -> bool {
        match self.mailbox.wants(link.0) {
            Some(Want::Login) => {
                let asked = |n: &mut Node| {
                    n.links
                        .get_mut(&link)
                        .and_then(Link::session)
                        .is_some_and(|s| s.asked.is_some())
                };
                if asked(self) {
                    return false;
                }
                self.ask_password(now, link);
                if !asked(self) {
                    // (the program's operator, or nobody can)
                    self.mailbox.login(link.0, self.is_sysop(link));
                }
            }
            Some(Want::Talk(line)) => {
                // what the node does for a visitor of the mailbox, as at its prompt
                // (the line typed has ended the prompt of the mailbox)
                if let Some(l) = self.links.get_mut(&link) {
                    l.tail = l.tail.max(1);
                }
                self.answer = Some((link, Vec::new()));
                match line.split(|b| *b == b' ').next() {
                    Some(b"USERS") => self.answer(now, link, Command::Users, &[]),
                    Some(b"VERSION") => self.answer(now, link, Command::Version, &[]),
                    Some(word @ (b"WIDTH" | b"CHARSET")) => {
                        let command =
                            if word == b"WIDTH" { Command::Width } else { Command::Charset };
                        let value = String::from_utf8_lossy(&line[word.len()..]).trim().to_string();
                        self.screen(now, link, command, &[&value]);
                    }
                    _ => self.talk(link, &line),
                }
                self.give_answer(link);
                self.mailbox.answered(link.0);
            }
            None => return false,
        }
        true
    }

    /// The answer to the question for the password, from a visitor of the mailbox.
    fn mail_password(&mut self, now: Clock, link: LinkId) -> bool {
        let Some(s) = self.links.get_mut(&link).and_then(Link::session) else { return false };
        let Some(end) = s.ahead.iter().position(|&b| b == b'\r').filter(|_| s.asked.is_some())
        else {
            return false;
        };
        let line: Vec<u8> = s.ahead.drain(..=end).filter(|b| !matches!(b, b'\r' | b'\n')).collect();
        if let Some(places) = s.asked.take() {
            self.password(now, link, places, &line);
        }
        self.mailbox.login(link.0, self.is_sysop(link));
        true
    }

    /// Puts as much as the link takes soon into its queue: made when there is room, so that an
    /// empty line can end it.
    pub(crate) fn fill_from_mailbox(&mut self, now: Clock, link: LinkId) {
        loop {
            let Some(l) = self.links.get_mut(&link) else { return };
            let room = l.out.len() < l.room.min(QUEUE) + AHEAD;
            let Some(s) = l.session().filter(|s| s.mail && room) else { return };
            let Some(text) = self.mailbox.next(clock(now), link.0) else {
                if self.mailbox.has_left(link.0) {
                    let straight = s.straight;
                    s.mail = false;
                    let next = self.mailbox.leaves_for(link.0);
                    self.mailbox.leave(link.0);
                    if let Some(channel) = next.as_deref().and_then(convers_channel) {
                        if let Some(s) = self.links.get_mut(&link).and_then(Link::session) {
                            s.straight = false;
                        }
                        self.enter_convers(now, link, channel);
                    } else if straight {
                        self.end(link, true);
                    } else {
                        self.prompt(link);
                    }
                } else if self.serve_mail(now, link) {
                    continue;
                }
                return self.run_mail();
            };
            // (somebody who reads for long is not idle)
            s.active = now.ms;
            self.send_text(link, &text);
        }
    }

    /// Reads what a visitor of the mailbox has typed, a line at a time, each once the answer to
    /// the last one is out; an empty one ends that answer. Whether there was any.
    pub(crate) fn mail_lines(&mut self, now: Clock, link: LinkId) -> bool {
        let who = link.0;
        let mut any = false;
        loop {
            self.fill_from_mailbox(now, link);
            if self.mail_password(now, link) {
                any = true;
                continue;
            }
            let Some(l) = self.links.get_mut(&link).filter(|l| l.up && !l.ending && !l.ended)
            else {
                return any;
            };
            let waiting = l.out.len();
            let Some(s) = l.session().filter(|s| s.mail && !s.ahead.is_empty()) else {
                return any;
            };
            let writing = self.mailbox.is_writing(who);
            let first = s.ahead.iter().position(|&b| b != b'\n');
            let empty = first.filter(|&i| !writing && s.ahead[i] == b'\r');
            let goes_out = waiting > 0 || !self.mailbox.takes(who);
            // (who gets a file says it with a line of its own)
            const STOP: &[u8] = b"#ABORT#\r";
            let stops = self.mailbox.sends_file(who) && s.ahead.starts_with(STOP);
            let empty = if stops { Some(STOP.len() - 1) } else { empty };
            if let Some(i) = empty.filter(|_| goes_out && self.mailbox.abort(who)) {
                s.ahead.drain(..=i);
                l.out.clear();
            } else if waiting < QUEUE && self.mailbox.takes(who) {
                let n = self.mailbox.portion(who, &s.ahead);
                let part: Vec<u8> = s.ahead.drain(..n).collect();
                self.mailbox.input(clock(now), who, &part);
                self.run_mail();
            } else {
                return any;
            }
            any = true;
        }
    }
}
