use super::*;
use crate::commands::{Command, WORDS};
use crate::help::{WIDTH, list};

/// 30 December 2026, 08:02 in Germany.
const UNIX: i64 = 1_798_614_120;

struct Bed {
    mailbox: Mailbox,
    store: Memory,
    now: Clock,
    /// The disk is full.
    full: bool,
}

fn config() -> Config {
    let boards = ["ALL 90 Everything for everybody", "NEWS 0 S From the sysop", "7PLUS 14"];
    Config {
        on: true,
        call: "DB0XYZ".into(),
        boards: boards.iter().filter_map(|l| Board::parse(l.as_bytes())).collect(),
        max_size: 5000,
        read_days: 30,
        unread_days: 180,
        hour: 4,
        ..Config::default()
    }
}

impl Bed {
    fn new() -> Bed {
        let mut mailbox = Mailbox::default();
        mailbox.set_config(config());
        let now = Clock { unix: UNIX, offset: 3600 };
        Bed { mailbox, store: Memory::default(), now, full: false }
    }

    /// What the visitor gets until there is nothing more.
    fn text(&mut self, who: u64) -> String {
        let mut text = String::new();
        loop {
            while let Some(t) = self.mailbox.next(self.now, who) {
                assert!(!t.is_empty() && t.len() <= 2 * PIECE);
                text += &text::from_bytes(&t);
            }
            let tasks = self.mailbox.take_tasks();
            if tasks.is_empty() {
                return text.replace('\r', "\n");
            }
            for t in tasks {
                let done = match t {
                    Task::Store { head, .. } if self.full => {
                        Some(Done::Stored { id: head.id, stored: false })
                    }
                    t => self.store.perform(t),
                };
                done.into_iter().for_each(|d| drop(self.mailbox.done(d)));
            }
        }
    }

    fn enter_as_sysop(&mut self, who: u64, call: &str) {
        self.mailbox.enter(who, call, true);
        self.text(who);
    }

    /// Tidies up as the node has it done; when it wants to again.
    fn tidy(&mut self) -> Option<i64> {
        let next = self.mailbox.tidy(self.now);
        for t in self.mailbox.take_tasks() {
            assert_eq!(self.store.perform(t), None);
        }
        next
    }

    fn enter(&mut self, who: u64, call: &str) -> String {
        self.mailbox.enter(who, call, false);
        self.text(who)
    }

    /// Lines as they come, and what is answered.
    fn say(&mut self, who: u64, lines: &str) -> String {
        let mut ahead = lines.as_bytes().to_vec();
        ahead.push(b'\r');
        let mut text = String::new();
        while !ahead.is_empty() {
            assert!(self.mailbox.takes(who), "{lines}: {text}");
            let n = self.mailbox.portion(who, &ahead);
            let part: Vec<u8> = ahead.drain(..n).collect();
            self.mailbox.input(self.now, who, &part);
            text += &self.text(who);
        }
        text
    }

    /// Somebody writes a message, and it is there.
    fn send(&mut self, who: u64, to_and_title: &str, text: &str) {
        let t = self.say(who, &format!("S {to_and_title}\r{text}\r***end"));
        assert!(t.contains("Message stored: "), "{t}");
        self.now.unix += 60;
    }
}

#[test]
fn two_stations_write_to_each_other() {
    let mut b = Bed::new();
    let hello = b.enter(1, "DL2XYZ");
    let expected = "DB0XYZ Mailbox  Logins: 1\n\
                    Hello, you are new here: N sets your name, H is help.\n\
                    Nothing new.\n\n\
                    () DL2XYZ de DB0XYZ>";
    assert_eq!(hello, expected);
    assert_eq!(b.say(1, "s dl1abc-3"), "Title:\n");
    assert_eq!(b.say(1, "Treffen am Freitag"), "Text, end it with Ctrl-Z or ***END:\n");
    assert_eq!(b.say(1, "Hallo Tom,\r\rum acht."), "");
    let stored = b.say(1, "***END");
    assert_eq!(stored, "Message stored: DL1ABC 1, 21 bytes.\n\n() DL2XYZ de DB0XYZ>");
    b.send(1, "all Neue Antenne", "steht");

    b.now.unix += DAY;
    b.enter(2, "DL1ABC");
    assert_eq!(b.say(2, "n Tom"), "Hello Tom.\n\n() DL1ABC de DB0XYZ>");
    assert_eq!(b.say(2, "b"), "73 de DB0XYZ, what is new stays new.\n");
    assert!(b.mailbox.has_left(2));
    let hello = b.enter(2, "DL1ABC");
    let expected = "DB0XYZ Mailbox  Logins: 2\n\
                    Hello Tom, last login 31.12.26 08:03\n\
                    1 new message for you, 1 on boards\n\n\
                    () DL1ABC de DB0XYZ>";
    assert_eq!(hello, expected);
    let new = "\n    #  Call   File    Nr. Date     @MBX   Bytes #LT Title\n    \
               1  DL2XYZ > ALL.....1 30.12.26 DB0XYZ     6 090 Neue Antenne\n    \
               2  DL2XYZ > DL1ABC..1 30.12.26 DB0XYZ    21 180 Treffen am Freitag\n\n\
               () DL1ABC de DB0XYZ>";
    assert_eq!(b.say(2, "c"), new);
    let list = "\nMessages for DL1ABC\n Nr Call   Date     Time   Bytes  Title\n  \
                1 DL2XYZ 30.12.26 08:02     21  Treffen am Freitag\n\n(DL1ABC) DL1ABC de DB0XYZ>";
    assert_eq!(b.say(2, "l"), list);
    let mail = "\nDL2XYZ > DL1ABC 1   30.12.26 08:02   21 bytes\nTitle: Treffen am Freitag\n\n\
                Hallo Tom,\n\num acht.\n\n(DL1ABC) DL1ABC de DB0XYZ>";
    assert_eq!(b.say(2, "r 1"), mail);
    // the receiver has read it: it lives shorter now
    assert!(b.say(2, "c 2 < treffen").contains(" 030 Treffen"));
    let reply = b.say(2, "rep\rGern.\r***end\rq");
    assert!(reply.starts_with("\nTo DL2XYZ: RE: Treffen am Freitag\nText, "), "{reply}");
    assert!(
        reply.ends_with("Message stored: DL2XYZ 1, 6 bytes.\n\n() DL1ABC de DB0XYZ>73 de DB0XYZ\n")
    );
    b.enter(2, "DL1ABC");
    // what stands behind it in the line follows once the message is written
    assert!(b.say(2, "rep dl1abc 1;d").ends_with("***END:\n"));
    let both = b.say(2, "Danke.\r***end\rq");
    assert!(both.contains("DL2XYZ 2, 7 bytes.\n\nBoards with "), "{both}");
    assert!(b.say(1, "e dl2xyz 2").contains("1 message erased"));
    // seen is seen; the last one is shown all the same
    assert!(b.enter(2, "DL1ABC").contains("\nNothing new.\n"));
    let last = b.say(2, "c");
    assert!(last.contains("    1  DL1ABC > DL2XYZ..1 ") && last.lines().count() == 5, "{last}");
    assert!(b.say(1, "r").contains("Gern."));
}

/// Nothing a stranger types tells of a personal message.
#[test]
fn personal_messages_are_for_those_two() {
    let mut b = Bed::new();
    b.enter(1, "DL2XYZ");
    b.send(1, "DL1ABC Geheim", "nur an dich");
    b.enter(2, "DK9ZZZ");
    let all = [
        "c",
        "c 1-",
        "c < geheim",
        "c < dl2",
        "l dl1abc",
        "l dl1abc 1",
        "r dl1abc",
        "r dl1abc 1 +",
        "e dl1abc 1",
        "rep dl1abc 1",
        "d",
        "d all",
        "d user",
        "l dl2xyz",
        "r dl2xyz",
        "un",
        "u dl1abc",
    ];
    for line in all {
        let t = b.say(2, line);
        assert!(!["eheim", "DL2XYZ >", "DL1ABC.", "dich"].iter().any(|w| t.contains(w)), "{t}");
        assert!(
            line.starts_with('c') || line == "d" || line == "d all" || t.contains("***"),
            "{t}"
        );
    }
    let foreign = b.say(2, "r dl1abc 1");
    assert_eq!(foreign, b.say(2, "r dl1abc 2"));
    // the sender and the sysop may
    assert!(b.say(1, "r dl1abc 1").contains("nur an dich"));
    b.mailbox.enter(3, "DB0XYZ", true);
    assert!(b.text(3).contains("\n1 new message\n"));
    assert!(b.say(3, "r dl1abc 1").contains("nur an dich"));
    // (whom it is not for has not read it)
    assert_eq!(b.store.mails[&1].0.read, None);
}

#[test]
fn numbers_stay() {
    let mut b = Bed::new();
    b.enter(1, "DL2XYZ");
    b.enter(2, "DK9ZZZ");
    b.send(1, "ALL one", "1");
    b.send(2, "ALL two", "2");
    b.send(1, "ALL three", "3");
    assert!(b.say(1, "e all").starts_with("2 messages erased, UN brings them back.\n\n(ALL) "));
    let list = b.say(1, "l");
    assert!(list.contains("\n  2 DK9ZZZ ") && list.lines().count() == 6, "{list}");
    assert!(b.say(1, "e 2").starts_with("*** nothing there that is from or to you\n"));
    assert!(b.say(2, "un").starts_with("*** you have erased nothing"));
    b.send(2, "ALL four", "4");
    assert!(b.say(2, "l all 4-").contains("\n  4 DK9ZZZ "));
    assert!(b.say(1, "un").starts_with("2 messages back again.\n"));
    let list = b.say(1, "l all -3;r all 1;e all 3");
    let at = |s: &str| list.find(s).unwrap_or_else(|| panic!("{s}: {list}"));
    assert!(at("  3 DL2XYZ") < at("Title: one") && at("Title: one") < at("1 message erased"));
    assert!(!list.contains("four"));
}

#[test]
fn what_cannot_be_sent() {
    let mut b = Bed::new();
    b.enter(1, "DL2XYZ");
    for (line, answer) in [
        ("s", "*** usage: SEND call|board"),
        ("s nowhere hello", "*** no such board NOWHERE, D shows them"),
        ("s ../x hello", "*** no such board ../X, D"),
        ("s con hello", "*** no such board CON"),
        ("s dl1abc@db0zzz hello", "*** a local mailbox: nothing goes on to db0zzz"),
        ("s dl1abc @ db0zzz.#bay.deu.eu hello", "*** a local mailbox"),
        ("s news hello", "*** only the sysop writes to NEWS"),
        ("s all #x hello", "*** # and the days"),
        ("f", "*** this is a local mailbox"),
        ("mybbs db0zzz", "*** this is a local mailbox"),
        ("xyz", "*** unknown command"),
    ] {
        let t = b.say(1, line);
        assert!(t.starts_with(answer) && t.ends_with(">"), "{line}: {t}");
    }
    assert!(b.say(1, "s all\r").contains("*** no title"));
    assert!(b.say(1, "s all x\r\r***end").contains("*** no text"));
    assert!(b.say(1, "s all @ db0xyz #7 fine\rtext\r***end").contains("stored: ALL 1"));
    assert!(b.say(1, "c").contains(" 007 fine\n"));
    // too long: the end is found all the same, and nothing of it kept
    let long = format!("{}\r", "x".repeat(400)).repeat(20);
    assert!(b.say(1, &format!("s all x\r{long}***end")).contains("*** more than 5000 bytes"));
    let line = "y".repeat(70_000);
    assert!(b.say(1, &format!("s all x\r{line}\r***end")).contains("*** more than 5000 bytes"));
    b.full = true;
    assert!(b.say(1, "s all x\rtext\r***end").contains("*** the message could not be stored"));
    b.full = false;
    b.send(1, "ALL after", "that");
    assert_eq!(b.store.mails.len(), 2);

    let limits = Config { max_day: 3, max_total: 12, ..config() };
    b.mailbox.set_config(limits.clone());
    b.send(1, "ALL third", "that");
    assert!(b.say(1, "s all fourth").contains("*** no more than 3 messages in 24 hours"));
    b.enter(2, "DK9ZZZ");
    assert!(b.say(2, "s all fourth").contains("*** the mailbox is full"));
}

/// A text stays as it has come, whatever is in it.
#[test]
fn every_byte_of_a_text() {
    let mut b = Bed::new();
    b.enter(1, "DL2XYZ");
    b.say(1, "s all \u{7}bin\u{1B}[2J");
    let data: Vec<u8> = (0..=255).filter(|b| *b != 0x1A).cycle().take(3000).collect();
    let mut ahead = [&data[..], b"\x1A\rc\r"].concat();
    let mut text = String::new();
    while !ahead.is_empty() {
        let n = b.mailbox.portion(1, &ahead);
        let part: Vec<u8> = ahead.drain(..n).collect();
        b.mailbox.input(b.now, 1, &part);
        text += &b.text(1);
    }
    let (head, kept) = &b.store.mails[&1].clone();
    assert!(*kept == data && head.title == "bin[2J" && head.size == 3000);
    // (the CR behind Ctrl-Z was no empty line)
    assert!(!text.contains("(H)elp") && text.contains("    1  DL2XYZ > ALL.....1 "), "{text}");
    let read = b.say(1, "r all 1 &2990");
    let end = text::from_bytes(&data[2990..]).replace('\r', "\n");
    assert!(read.contains(&format!("\n\n{end}\n\n(ALL)")), "{read}");
    let file = head.file(kept);
    let (again, at) = Head::read_file(1, &file).unwrap();
    assert!(again == *head && file[at..] == data[..]);
    assert!(Head::read_file(1, &file[..file.len() - 1]).is_none());
}

/// Every command stands in the list of HELP, or on the page of SYSOP.
#[test]
fn the_help_has_every_command() {
    let all = format!("{}{}", list(), Command::Sysop.detail());
    assert_eq!(airtext::faults(&WORDS), Vec::<String>::new());
    for airtext::Word { word, command, .. } in WORDS {
        let named =
            all.split(['\r', ' ', ',']).any(|w| Command::find(w) == Some(command) && w.len() > 2);
        assert!(named || command == Command::Elsewhere, "{word}");
    }
}

#[test]
fn an_empty_line_ends_the_output() {
    let mut b = Bed::new();
    b.enter(1, "DL2XYZ");
    assert!(b.say(1, "").starts_with("(H)elp (C)heck"));
    b.send(1, "ALL long", &"0123456789\r".repeat(300));
    b.mailbox.input(b.now, 1, b"r all 1;c\r");
    assert!(b.mailbox.next(b.now, 1).is_none() && !b.mailbox.takes(1));
    // (the empty line before the message is its own)
    for t in b.mailbox.take_tasks() {
        b.store.perform(t).into_iter().for_each(|d| drop(b.mailbox.done(d)));
    }
    assert!(b.mailbox.next(b.now, 1).is_some() && b.mailbox.next(b.now, 1).is_some());
    assert!(b.mailbox.abort(1));
    assert_eq!(b.text(1), "\n\n(ALL) DL2XYZ de DB0XYZ>");
    // while a message is written it belongs to that
    b.say(1, "s all x");
    assert!(!b.mailbox.abort(1) && b.mailbox.is_writing(1));
}

#[test]
fn check_counts_from_the_newest() {
    let mut b = Bed::new();
    b.enter(1, "DL2XYZ");
    for i in 1..=60 {
        b.now.unix += 1;
        b.send(1, &format!("ALL number {i}"), "x");
    }
    b.enter(2, "DK9ZZZ");
    let rows = |t: &str| t.lines().filter(|l| l.contains(" > ALL")).count();
    let t = b.say(2, "c");
    assert!(rows(&t) == 50 && t.contains("\nMore with C 51-\n"), "{t}");
    assert!(t.contains("    1  DL2XYZ > ALL....60 "), "{t}");
    assert_eq!(rows(&b.say(2, "c 51-")), 10);
    assert_eq!([rows(&b.say(2, "c 5")), rows(&b.say(2, "c -5")), rows(&b.say(2, "c 3-7"))], [5; 3]);
    assert_eq!(rows(&b.say(2, "c 1-20 < NUMBER 5")), 10);
    // (two letters: of the sender)
    assert!(rows(&b.say(2, "c < 60")) == 0 && rows(&b.say(2, "c 9 < l2")) == 9);
    assert!(b.say(2, "c x").starts_with("*** usage: CHECK ["));
}

/// A restart keeps the visitors, also in the middle of a message; one that was being written is
/// stored once.
#[test]
fn across_a_restart() {
    // (it is serializable, which the node's tests carry out)
    fn kept<T: serde::Serialize + serde::de::DeserializeOwned>(_: &T) {}
    let mut b = Bed::new();
    kept(&b.mailbox);
    b.enter(1, "DL2XYZ");
    b.say(1, "s dl1abc hello\rfirst line");
    let again = |b: &mut Bed| {
        let sessions = std::mem::take(&mut b.mailbox.sessions);
        b.mailbox = Mailbox { sessions, ..Mailbox::default() };
        b.mailbox.set_config(config());
        assert!(!b.mailbox.takes(1));
        b.text(1)
    };
    assert_eq!(again(&mut b), "");
    b.mailbox.input(b.now, 1, b"second\x1A");
    // written, but not heard of any more
    for t in b.mailbox.take_tasks() {
        b.store.perform(t);
    }
    assert_eq!(again(&mut b), "Message stored: DL1ABC 1, 17 bytes.\n\n() DL2XYZ de DB0XYZ>");
    b.say(1, "s dl1abc hello");
    b.mailbox.input(b.now, 1, b"again\x1A");
    b.mailbox.take_tasks();
    assert_eq!(again(&mut b), "Message stored: DL1ABC 2, 5 bytes.\n\n() DL2XYZ de DB0XYZ>");
    assert_eq!(b.store.mails.len(), 2);
}

#[test]
fn messages_that_cannot_be_loaded() {
    let mut b = Bed::new();
    b.mailbox.enter(1, "DL2XYZ", false);
    b.mailbox.take_tasks();
    b.mailbox.done(Done::NotLoaded);
    assert_eq!(b.text(1), "*** the mailbox does not work now\n");
    assert!(b.mailbox.has_left(1));
    // the next one tries again
    assert!(b.enter(2, "DL2XYZ").contains("Logins: 1"));
}

#[test]
fn names() {
    for call in ["DL1ABC", "DB0XYZ", "4X1AB", "9A1B", "R1A", "DL75A", "OE9XXX"] {
        assert!(is_call(call) && !is_board(call), "{call}");
    }
    for board in ["ALL", "7PLUS", "TNC2", "IBM-PC", "EVERYONE", "LINUX", "COMPUTER", "A"] {
        assert!(!is_call(board) && is_board(board), "{board}");
    }
    for none in [
        "",
        "CON",
        "COM1",
        "LPT9",
        "NUL",
        "..",
        "A/B",
        "A.B",
        "12",
        "3-7",
        "-A",
        "TOOLONGER",
        "all",
    ] {
        assert!(!is_place(none), "{none}");
    }
    assert_eq!(
        Board::parse(b"news 0 S From the sysop"),
        Some(Board { name: "NEWS".into(), days: 0, locked: true, about: "From the sysop".into() })
    );
    let plain = Board { name: "ALL".into(), days: 90, ..Board::default() };
    assert_eq!(Board::parse(b"ALL"), Some(plain.clone()));
    let about = "Everything".into();
    assert_eq!(Board::parse(b"all Everything"), Some(Board { about, ..plain }));
    for bad in ["DL1ABC 30 mine", "CON 3", "", "ALL -1 x", "ALL 10000", "ALL 3x"] {
        assert_eq!(Board::parse(bad.as_bytes()), None, "{bad}");
    }
}

/// The handbook has every command, in every language.
#[test]
fn the_handbook_has_the_commands() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../handbook");
    for lang in ["de", "en", "fr", "es", "it", "pt", "nl"] {
        let page = std::fs::read_to_string(root.join(lang).join("paxnet-mailbox.md")).unwrap();
        for airtext::Word { word, command, .. } in WORDS {
            // (PRIV is SYSOP; the last ones say that this mailbox is local)
            if word != "PRIV" && command != Command::Elsewhere {
                assert!(page.contains(&format!("`{word}")), "{lang}: no {word}");
            }
        }
    }
}

#[test]
fn the_help() {
    let letters = "B C D E H I L N Q R S U";
    let short: Vec<String> = WORDS.iter().map(|w| w.word[..1].to_string()).collect();
    assert!(letters.split(' ').all(|l| short.iter().any(|s| s == l)));
    for (word, command) in [
        ("un", Command::Unerase),
        ("rep", Command::Reply),
        ("r", Command::Read),
        ("s", Command::Send),
        ("setl", Command::Lifetime),
        ("sys", Command::Sysop),
        ("t", Command::Transfer),
        ("m", Command::Msg),
    ] {
        assert_eq!(Command::find(word), Some(command));
    }
    let details = WORDS.iter().map(|w| w.command.detail().to_string());
    for text in details.chain([list()]) {
        assert!(text.ends_with('\r'));
        for line in text.split_terminator('\r') {
            assert!(line.len() <= WIDTH && !line.starts_with("***"), "{line}");
            assert!(line.bytes().all(|b| matches!(b, b' '..=b'~')), "{line}");
        }
    }
    let mut b = Bed::new();
    b.enter(1, "DL2XYZ");
    assert!(b.say(1, "h un").starts_with("UNerase "));
    assert!(b.say(1, "d").contains("ALL        90  NEWS        0  7PLUS      14\n"));
    assert!(b.say(1, "d info").contains("NEWS        0  From the sysop (written by the sysop)\n"));
    assert!(b.say(1, "d all").contains("ALL        90         0\n"));
    assert!(b.say(1, "u").contains("\nDL2XYZ 30.12.26 08:02       1  \n"));
}

/// The sysop logs in with the node, and does what others may not.
#[test]
fn the_sysop() {
    let mut b = Bed::new();
    b.enter(1, "DL2XYZ");
    b.send(1, "ALL one", "1");
    b.send(1, "DL1ABC two", "2");
    for line in ["setl all 1 #3", "kill dl2xyz", "d user"] {
        assert!(b.say(1, line).starts_with("*** sysop only\n"), "{line}");
    }
    b.enter(2, "DK9ZZZ");
    assert_eq!(b.say(2, "priv;u"), "");
    assert_eq!((b.mailbox.wants(2), b.mailbox.takes(2)), (Some(Want::Login), false));
    b.mailbox.login(2, true);
    let text = b.text(2);
    assert!(b.mailbox.wants(2).is_none() && text.contains("\nDK9ZZZ 30.12.26 "), "{text}");
    for (line, answer) in [
        ("setl all 1", "*** usage: SETLIFETIME [board] range #days"),
        ("setl all #3", "*** usage: SETLIFETIME [board] range #days"),
        ("setl all 1 #x", "*** usage: SETLIFETIME [board] range #days"),
        ("setl all 5 #3", "*** no such message for ALL"),
        ("setl all 1 #300", "1 message lives 300 days."),
        ("s news hello\rtext\r***end", "Text, end"),
        ("kill", "*** usage: KILL call"),
        ("kill dl9xxx", "*** DL9XXX has not been here"),
    ] {
        let t = b.say(2, line);
        assert!(t.starts_with(answer), "{line}: {t}");
    }
    // longer than the board has it, which a sender cannot
    assert!(b.say(2, "c").contains(" 300 one\n"));
    let (head, text) = &b.store.mails[&1];
    let read = Head::read_file(1, &head.file(text)).unwrap().0;
    assert!(read.fixed && read.days == Some(300) && read == *head);
    assert!(b.say(2, "setl all 1 #0").starts_with("1 message lives for ever.\n"));
    assert!(b.say(2, "kill dl2xyz-7").starts_with("DL2XYZ is gone, 2 messages erased.\n"));
    assert!(!b.store.users.contains_key("DL2XYZ"));
    assert!(b.say(1, "l all").starts_with("*** no messages for ALL"));
    assert!(b.say(2, "un").starts_with("2 messages back again."));
}

#[test]
fn a_message_goes_to_another_board() {
    let mut b = Bed::new();
    b.enter(1, "DL2XYZ");
    b.enter(2, "DK9ZZZ");
    b.enter_as_sysop(3, "DB0XYZ");
    b.send(1, "ALL one", "first");
    b.send(1, "DK9ZZZ two", "second");
    b.send(3, "7PLUS there", "x");
    for (who, line, answer) in [
        (1, "t all 1", "*** usage: TRANSFER [board] number > board|call"),
        (1, "t all > 7plus", "*** usage: TRANSFER [board] number"),
        (1, "t all 1-2 > 7plus", "*** usage: TRANSFER [board] number"),
        (1, "t all 1 > nowhere", "*** no such board NOWHERE"),
        (1, "t all 2 > 7plus", "*** no such message for ALL"),
        (1, "t all 1 > all", "*** it is there already: ALL"),
        (1, "t all 1 > news", "*** only the sysop writes to NEWS"),
        (2, "t all 1 > 7plus", "*** it is neither from nor to you"),
        (2, "t dk9zzz 1 > all", "*** a personal message does not go to a board"),
        (3, "t dk9zzz 1 > all", "*** a personal message does not go to a board"),
    ] {
        let t = b.say(who, line);
        assert!(t.starts_with(answer), "{line}: {t}");
    }
    assert!(b.say(1, "t all 1 > 7plus").starts_with("Message is 7PLUS 2 now.\n\n(ALL) "));
    assert!(b.say(1, "l all").starts_with("*** no messages for ALL"));
    assert!(b.say(1, "un").starts_with("*** you have erased nothing"));
    assert!(b.say(2, "r 7plus 2").contains("DL2XYZ > 7PLUS 2   30.12.26 08:02   6 bytes\n"));
    b.mailbox.take_arrived();
    assert!(b.say(2, "t dk9zzz 1 > dl1abc").starts_with("Message is DL1ABC 1 now."));
    assert_eq!((b.mailbox.take_arrived(), b.mailbox.unread("DL1ABC")), (vec!["DL1ABC".into()], 1));
    // the disk is full: it stays where it is
    b.mailbox.input(b.now, 3, b"t 7plus 1 > news\r");
    let tasks = |b: &mut Bed| {
        while b.mailbox.next(b.now, 3).is_some() {}
        b.mailbox.take_tasks()
    };
    let task = tasks(&mut b).remove(0);
    b.mailbox.done(task.failed().unwrap());
    assert!(b.text(3).starts_with("*** the message could not be stored\n"));
    assert!(b.say(3, "l 7plus").contains(" there\n"));
    // across a restart, which has lost the answer
    b.mailbox.input(b.now, 3, b"t 7plus 1 > news\r");
    let task = tasks(&mut b).remove(0);
    b.store.perform(task);
    let sessions = std::mem::take(&mut b.mailbox.sessions);
    b.mailbox = Mailbox { sessions, ..Mailbox::default() };
    b.mailbox.set_config(config());
    assert!(b.text(3).starts_with("Message is NEWS 1 now.\n"));
    assert!(b.say(3, "r news 1").contains("Title: there\n\nx\n"));
}

#[test]
fn a_line_to_somebody() {
    let mut b = Bed::new();
    b.enter(1, "DL2XYZ");
    assert!(b.say(1, "msg dl1abc").starts_with("*** usage: MSG call text\n"));
    assert_eq!(b.say(1, "m dl1abc hello; you"), "");
    assert_eq!(b.mailbox.wants(1), Some(Want::Talk(b"MSG dl1abc hello; you".to_vec())));
    b.mailbox.answered(1);
    assert_eq!(b.text(1), "\n() DL2XYZ de DB0XYZ>");
    // one who reads the prompt gets it again behind what the node says, others do not
    b.mailbox.again(1);
    assert_eq!(b.text(1), "\n() DL2XYZ de DB0XYZ>");
    b.say(1, "s all x");
    b.mailbox.again(1);
    assert_eq!(b.text(1), "");
}

/// What is erased and what has lived long enough goes at four in the morning, nothing else ever.
#[test]
fn two_hundred_days() {
    let mut b = Bed::new();
    b.enter(1, "DL2XYZ");
    b.enter_as_sysop(3, "DB0XYZ");
    // (title, the days it is there)
    for (to, days) in [
        ("ALL ninety", Some(90)),
        ("ALL #7 seven", Some(7)),
        ("ALL #120 ninety, too", Some(90)),
        ("7PLUS fourteen", Some(14)),
        ("7PLUS #0for ever", None),
        ("DL1ABC unread", Some(180)),
        ("DL1ABC read after ten", Some(40)),
        ("DL1ABC #20 read, but short", Some(20)),
        ("NEWS kept", None),
        ("ALL erased", Some(0)),
    ] {
        let who = if to.starts_with("NEWS") { 3 } else { 1 };
        if to.contains("#0") {
            b.send(who, "7PLUS for ever", "x");
            b.say(3, "setl 7plus 2 #0");
        } else {
            b.send(who, to, "x");
        }
        assert!(days.is_none_or(|d| d < 200));
    }
    b.say(1, "e all 4");
    let titles = |b: &Bed| b.store.mails.values().map(|(h, _)| h.title.clone()).collect::<Vec<_>>();
    let there = |b: &Bed, t: &str| titles(b).iter().any(|x| x == t);
    // nobody's numbers change while somebody is here
    b.now.unix += DAY;
    assert_eq!(b.tidy(), Some(b.now.unix + 60));
    assert!(there(&b, "erased") && b.say(1, "un").starts_with("1 message back again."));
    b.say(1, "e all 4;q");
    b.mailbox.leave(1);
    b.mailbox.leave(3);
    let start = b.now.unix - DAY;
    for day in 1..=200 {
        b.now.unix = start + day * DAY;
        let next = b.tidy().unwrap();
        // 03:00 UTC is four o'clock
        assert!(next > b.now.unix && next - b.now.unix <= DAY && next % DAY == 3 * 3600);
        if day == 10 {
            b.enter(2, "DL1ABC");
            b.say(2, "r 2-3;q");
            b.mailbox.leave(2);
        }
        assert_eq!(b.mailbox.tidy(b.now), Some(next));
        for (title, days) in [
            ("ninety", 90),
            ("seven", 7),
            ("ninety, too", 90),
            ("fourteen", 14),
            ("for ever", i64::MAX),
            ("unread", 180),
            ("read after ten", 40),
            ("read, but short", 20),
            ("kept", i64::MAX),
            ("erased", 0),
        ] {
            // (they have been written some minutes before the start of the first day)
            assert_eq!(there(&b, title), day < days, "{title}, day {day}");
        }
    }
    assert_eq!(titles(&b), ["for ever", "kept"]);
    assert_eq!(b.mailbox.numbers().map(|n| (n.messages, n.unread, n.bytes)), Some((2, 0, 4)));
    // the numbers count anew, those for good do not
    b.enter(1, "DL2XYZ");
    assert!(b.say(1, "l 7plus").contains("\n  1 DL2XYZ "));
    b.send(1, "ALL next", "x");
    assert!(b.store.mails.contains_key(&11));
}

/// Every number stays while somebody is in the mailbox, whatever the others do.
#[test]
fn numbers_stay_while_somebody_is_here() {
    let mut b = Bed::new();
    b.enter(1, "DL2XYZ");
    b.enter(2, "DK9ZZZ");
    for i in 0..5 {
        b.send(1, &format!("7PLUS #1 number {i}"), "x");
    }
    let before = b.say(2, "l 7plus");
    b.say(1, "e 7plus 2;t 7plus 3 > all;q");
    b.mailbox.leave(1);
    for _ in 0..30 {
        b.now.unix += DAY / 3;
        b.tidy();
    }
    let after = b.say(2, "l 7plus");
    for line in after.lines().filter(|l| l.contains("number")) {
        assert!(before.lines().any(|l| l == line), "{line}");
    }
    assert!(after.contains("  5 DL2XYZ ") && after.contains(" number 4\n"));
    b.mailbox.leave(2);
    b.tidy();
    assert!(b.store.mails.is_empty());
}

#[test]
fn limits_of_the_settings() {
    let mut b = Bed::new();
    b.enter(1, "DL2XYZ");
    let set = |b: &mut Bed, c: Config| b.mailbox.set_config(c);
    set(&mut b, Config { max_size: 100, ..config() });
    b.send(1, "ALL fits", &"x".repeat(99));
    assert!(
        b.say(1, &format!("s all more\r{}\r***end", "x".repeat(100))).contains("more than 100")
    );
    set(&mut b, Config { max_day: 3, ..config() });
    b.send(1, "ALL", "Title\rx");
    b.send(1, "DL1ABC hello", "x");
    assert!(b.say(1, "s dl1abc x").contains("*** no more than 3 messages in 24 hours"));
    b.now.unix += DAY;
    b.send(1, "ALL a day later", "x");
    // full: nobody's message goes for that, and there is room again once one has gone
    let size = b.mailbox.numbers().unwrap().bytes;
    set(&mut b, Config { max_total: size, ..config() });
    assert!(b.say(1, "s all x").contains("*** the mailbox is full"));
    assert_eq!(b.store.mails.len(), 4);
    b.say(1, "e all 1;q");
    b.mailbox.leave(1);
    b.tidy();
    b.enter(1, "DL2XYZ");
    b.send(1, "ALL again", "x");
}

fn header(data: &[u8]) -> String {
    let crc = transfer::crc16(data, 0);
    text::from_bytes(&transfer::autobin_header(data.len() as u32, crc, 0, b"photo.jpg", 78))
}

impl Bed {
    /// Bytes as they come, in packets.
    fn bytes(&mut self, who: u64, data: &[u8]) -> String {
        let mut text = String::new();
        for packet in data.chunks(256) {
            let mut ahead = packet.to_vec();
            while !ahead.is_empty() {
                assert!(self.mailbox.takes(who), "{text}");
                let n = self.mailbox.portion(who, &ahead);
                let part: Vec<u8> = ahead.drain(..n).collect();
                self.mailbox.input(self.now, who, &part);
                text += &self.text(who);
            }
        }
        text
    }

    /// What the visitor gets, byte by byte.
    fn raw(&mut self, who: u64) -> Vec<u8> {
        let mut all = Vec::new();
        loop {
            while let Some(t) = self.mailbox.next(self.now, who) {
                all.extend(t);
            }
            let tasks = self.mailbox.take_tasks();
            if tasks.is_empty() {
                return all;
            }
            for d in tasks.into_iter().filter_map(|t| self.store.perform(t)) {
                self.mailbox.done(d);
            }
        }
    }
}

/// A file goes in and out as it is, whatever is in it.
#[test]
fn a_file_with_autobin() {
    let mut b = Bed::new();
    b.enter(1, "DL2XYZ");
    // (the end of a text, the sign for the end and one of AutoBIN are bytes like others)
    let mut data: Vec<u8> = (0..=255).cycle().take(3000).collect();
    data.extend(b"\r***END\r\x1A#ABORT#\r#BIN#5#\rabcde\r");
    let header = header(&data);
    assert!(b.say(1, "s dl1abc A photo").ends_with("***END:\n"));
    b.say(1, "Here it is:");
    assert_eq!(b.bytes(1, header.as_bytes()), "#OK#\n");
    assert!(b.mailbox.is_writing(1));
    let (first, rest) = data.split_at(1000);
    assert_eq!(b.bytes(1, first), "");
    // a restart in the middle of it
    let sessions = std::mem::take(&mut b.mailbox.sessions);
    b.mailbox = Mailbox { sessions, ..Mailbox::default() };
    b.mailbox.set_config(config());
    b.text(1);
    let stored = b.bytes(1, rest);
    assert!(stored.starts_with("Message stored: DL1ABC 1, "), "{stored}");
    // (what some programs send behind it)
    assert!(!b.say(1, "***END").contains("***"));

    b.enter(2, "DL1ABC");
    let before = b.say(2, "r 1");
    let expected = format!("\nTitle: A photo\n\nHere it is:\n{}", header.replace('\r', "\n"));
    assert!(before.ends_with(&expected), "{before}");
    assert!(b.mailbox.sends_file(2) && b.mailbox.takes(2));
    b.mailbox.input(b.now, 2, b"#OK#\r");
    let out = b.raw(2);
    assert!(out.starts_with(&data));
    assert_eq!(&out[data.len()..], b"\r(DL1ABC) DL1ABC de DB0XYZ>");
    assert!(b.store.mails[&1].0.read.is_some());

    // one who does not take it goes on with the next, any other line ends it all
    b.send(1, "DL1ABC text", "only a text");
    b.say(2, "r 1-2");
    assert!(b.say(2, "#NO#").contains("only a text"));
    b.say(2, "r 1-2");
    assert_eq!(b.say(2, ""), "\n(DL1ABC) DL1ABC de DB0XYZ>");
}

#[test]
fn files_that_are_not_taken() {
    let mut b = Bed::new();
    b.enter(1, "DL2XYZ");
    for (header, answer) in [
        ("#BIN#6000#|1#$0#x", "#NO#\n*** more than 5000 bytes, not stored\n"),
        ("#BIN#0#|0#$0#x", "#NO#\n*** no file, nothing stored\n"),
        ("#BIN#", "#NO#\n*** no file, nothing stored\n"),
        ("#BIN#-5#", "#NO#\n*** no file"),
        ("#BIN#99999999999#", "#NO#\n*** no file"),
    ] {
        b.say(1, "s all file");
        let t = b.say(1, header);
        assert!(t.starts_with(answer) && t.ends_with(">"), "{header}: {t}");
    }
    b.say(1, "s all file");
    b.bytes(1, header(b"hello").as_bytes());
    assert!(b.bytes(1, b"hallo").starts_with("*** wrong checksum, nothing stored\n"));
    b.say(1, "s all file");
    b.bytes(1, header(&[7; 900]).as_bytes());
    b.bytes(1, &[7; 256]);
    assert!(b.bytes(1, b"#ABORT#\r").starts_with("*** nothing stored\n"));
    assert!(b.store.mails.is_empty());
}

#[test]
fn texts_are_looked_through() {
    let mut b = Bed::new();
    b.enter(1, "DL2XYZ");
    b.send(1, "ALL one", "The antenna is up");
    b.send(1, "ALL two antennas", "nothing");
    b.send(1, "DL1ABC antenna", "The Antenna is up");
    b.enter(2, "DK9ZZZ");
    let rows = |t: &str| t.lines().filter(|l| l.contains(" DL2XYZ ")).count();
    let (title, text) = (b.say(2, "l all < ANTENNA"), b.say(2, "l all + < ANTENNA"));
    assert!(rows(&title) == 1 && title.contains(" two antennas\n"), "{title}");
    assert!(
        rows(&text) == 1 && text.contains(" one\n") && text.ends_with("\n(ALL) DK9ZZZ de DB0XYZ>")
    );
    assert!(b.say(2, "l all + < nowhere").starts_with("*** no such message for ALL\n"));
    assert!(b.say(2, "l dl1abc + < antenna").starts_with("*** no messages for DL1ABC\n"));
    assert!(b.say(2, "l all <").starts_with("*** usage: LIST [board] [range] [+] < text\n"));
    // a restart forgets the question, not the visitor
    b.mailbox.input(b.now, 2, b"l all + < antenna\r");
    b.mailbox.next(b.now, 2);
    let sessions = std::mem::take(&mut b.mailbox.sessions);
    b.mailbox = Mailbox { sessions, ..Mailbox::default() };
    b.mailbox.set_config(config());
    assert_eq!(rows(&b.text(2)), 1);
}

#[test]
fn whom_messages_wait_for() {
    let mut b = Bed::new();
    b.enter(1, "DL2XYZ");
    b.send(1, "DL1ABC one", "x");
    b.send(1, "ALL two", "x");
    b.send(1, "DL2XYZ to me", "x");
    b.send(1, "DK9ZZZ three", "x");
    assert_eq!(b.mailbox.take_arrived(), ["DL1ABC", "DK9ZZZ"]);
    assert_eq!(b.mailbox.waiting(), ["DK9ZZZ", "DL1ABC"]);
    b.enter(2, "DL1ABC");
    b.say(2, "r 1");
    assert_eq!((b.mailbox.waiting(), b.mailbox.unread("DL1ABC")), (vec!["DK9ZZZ"], 0));
    b.say(1, "e dk9zzz 1");
    assert!(b.mailbox.waiting().is_empty());
}
