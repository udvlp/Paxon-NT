//! The mailbox of a node.

use super::*;
use crate::OwnCommand;

/// One node with a mailbox.
fn node(change: impl Fn(&mut Config)) -> Net {
    let mut c = node_config("DB0AAA", 2);
    c.mailbox = ::mailbox::Config {
        on: true,
        boards: vec![::mailbox::Board::parse(b"ALL 90 Everything for everybody").unwrap()],
        max_size: 65_536,
        unread_days: 180,
        ..::mailbox::Config::default()
    };
    change(&mut c);
    Net::new(vec![c])
}

#[test]
fn messages_between_visitors() {
    messages(false);
}

/// ... with the program starting again in the middle of every answer.
#[test]
fn messages_across_restarts() {
    messages(true);
}

fn messages(restarting: bool) {
    let mut net = node(|_| {});
    // (what the store does for the program that has ended is not heard of)
    let line = |net: &mut Net, s: usize, line: &str| {
        for at in if restarting { [300, 450, 700] } else { [0; 3] } {
            if at == 300 {
                net.line(s, line, at);
            } else if at > 0 {
                net.run(at);
            }
            if at > 0 {
                net.restart(0, &[]);
            }
        }
        if !restarting {
            return net.line(s, line, 20_000);
        }
        net.run(20_000);
        net.stations[s].text.replace('\r', "\n")
    };
    let (a, b) = (net.station(0, 1, "DL1AAA-3"), net.station(0, 2, "DL2BBB"));
    net.call(a, "DB0AAA", "");
    net.call(b, "DB0AAA", "");
    let hello = line(&mut net, a, "mail");
    assert!(hello.starts_with("\nDB0AAA Mailbox  Logins: 1\n"), "{hello}");
    assert!(hello.ends_with("Nothing new.\n\n() DL1AAA de DB0AAA>"), "{hello}");
    let users = line(&mut net, b, "u");
    assert!(users.contains(" mailbox\n") && users.contains(" prompt\n"), "{users}");
    assert!(line(&mut net, a, "s dl2bbb-7 Treffen").ends_with("***END:\n"));
    line(&mut net, a, "Freitag um acht");
    let stored = line(&mut net, a, "***end");
    assert_eq!(stored, "Message stored: DL2BBB 1, 16 bytes.\n\n() DL1AAA de DB0AAA>");
    let back = line(&mut net, a, "q");
    assert_eq!(back, "73 de DB0AAA\n\n=>");
    assert!(line(&mut net, a, "v").contains("PaxNet 4.0.1"));

    // several commands typed ahead, those behind QUIT are for the prompt
    let text = line(&mut net, b, "bbs\rc\rr 1;e 1\rq\rmy");
    let parts = [
        "1 new message for you\n",
        "> DL2BBB..1 24.12.26 DB0AAA    16 180 Treffen\n",
        "\n\nFreitag um acht\n",
        "1 message erased",
        "73 de DB0AAA\n\n=>",
        "DB0AAA",
    ];
    let mut rest = &text[..];
    for p in parts {
        let at = rest.find(p).unwrap_or_else(|| panic!("{p}: {text}"));
        rest = &rest[at + p.len()..];
    }
}

/// An empty line ends a long output, though what waits for the link is much more.
#[test]
fn a_long_message_is_given_up() {
    let mut net = node(|_| {});
    let a = net.station(0, 1, "DL1AAA");
    net.call(a, "DB0AAA", "");
    net.line(a, "mail", 5000);
    net.line(a, "s all long", 5000);
    for _ in 0..20 {
        net.line(a, &format!("{}\r", "0123456789".repeat(9)).repeat(20), 2000);
    }
    assert!(net.line(a, "***END", 5000).contains("ALL 1, 36420 bytes"));
    let whole = net.line(a, "r all 1", 60_000);
    assert!(whole.len() > 36_000 && whole.ends_with("(ALL) DL1AAA de DB0AAA>"));
    let begun = net.line(a, "r all 1", DELAY + 50);
    let rest = net.line(a, "", 60_000);
    assert!(begun.len() + rest.len() < 10_000, "{} {}", begun.len(), rest.len());
    assert!(rest.ends_with("\n(ALL) DL1AAA de DB0AAA>"), "{rest}");
    // without an output it is a line like others
    assert!(net.line(a, "", 5000).starts_with("(H)elp"));
    // idle in the middle of a message
    let mut c = net.nodes[0].config().clone();
    c.timeout = 5;
    net.nodes[0].set_config(c);
    net.line(a, "s all half", 5000);
    net.stations[a].text.clear();
    net.run(6 * 60_000);
    assert_eq!(net.stations[a].text, "\r*** the message is not stored\r*** timeout\r");
    assert_eq!(net.mail[0].mails.len(), 1);
}

#[test]
fn without_a_mailbox() {
    let mut net = node(|c| c.mailbox.on = false);
    let a = net.station(0, 1, "DL1AAA");
    net.call(a, "DB0AAA", "");
    assert!(net.line(a, "mail", 5000).starts_with("*** unknown command"));
    assert!(!net.line(a, "h", 5000).contains("MAIL"));
    // M is not MYCALL there either
    assert!(net.line(a, "m", 5000).starts_with("*** unknown command"));
    assert!(net.line(a, "my", 5000).starts_with("DB0AAA"));
    // the sysop's own command of that name goes on to another station, also with one
    let mut c = node(|_| {}).nodes[0].config().clone();
    c.commands = vec![OwnCommand::parse("BBS DB0XXX").unwrap()];
    net.nodes[0].set_config(c.clone());
    assert!(net.line(a, "bbs", 60_000).starts_with("*** can't route"));
    assert!(net.line(a, "h", 5000).contains("Mailbox "));
    assert!(net.line(a, "ma", 5000).contains(" Mailbox  Logins: 1"));
    // switched off while somebody is in there
    c.mailbox.on = false;
    net.nodes[0].set_config(c);
    net.stations[a].text.clear();
    net.due[0] = Some(net.ms);
    net.run(5000);
    assert_eq!(net.stations[a].text, "\r\r*** the mailbox has been closed\r\r=>");
}

/// The call of the mailbox leads into it, from outside and from the prompt; a station the
/// settings have under that call goes before.
#[test]
fn a_call_of_its_own() {
    let set = |c: &mut Config| {
        c.calls.push(call("DB0AAA-8"));
        c.mailbox_call = Some(call("DB0AAA-8"));
    };
    let mut net = node(set);
    let a = net.station(0, 1, "DL1AAA");
    net.stations[a].text.clear();
    net.call(a, "DB0AAA-8", "");
    let hello = net.stations[a].text.replace('\r', "\n");
    assert!(hello.starts_with("DB0AAA Mailbox  Logins: 1\n") && !hello.contains("=>"), "{hello}");
    net.restart(0, &[]);
    assert!(net.line(a, "c", 5000).ends_with("() DL1AAA de DB0AAA>"));
    assert!(net.line(a, "q", 5000).starts_with("73 de DB0AAA\n"));
    assert_eq!(net.stations[a].link, None);

    // from the prompt there is a way back to it
    net.call(a, "DB0AAA", "");
    assert!(net.line(a, "c db0aaa-8", 5000).contains(" Mailbox  Logins: 2\n"));
    assert!(net.line(a, "q", 5000).ends_with("\n=>"));

    // switched off, the call is one of the node like others
    let mut c = net.nodes[0].config().clone();
    c.mailbox.on = false;
    net.nodes[0].set_config(c.clone());
    let b = net.station(0, 2, "DL2BBB");
    net.call(b, "DB0AAA-8", "");
    assert!(net.stations[b].text.ends_with("=>"));
    // ... and somebody who is straight in it goes
    c.mailbox.on = true;
    net.nodes[0].set_config(c.clone());
    let d = net.station(0, 2, "DL3CCC");
    net.call(d, "DB0AAA-8", "");
    c.mailbox.on = false;
    net.nodes[0].set_config(c.clone());
    net.due[0] = Some(net.ms);
    net.run(5000);
    assert!(net.stations[d].text.ends_with("*** the mailbox has been closed\r"));
    assert_eq!(net.stations[d].link, None);

    // a station behind that call
    c.mailbox.on = true;
    c.links.push(LinkConfig::parse("1 DB0AAA-8 LOCAL").unwrap());
    net.nodes[0].set_config(c);
    let there = net.station(0, 1, "DB0AAA-8");
    let e = net.station(0, 2, "DL4DDD");
    net.call(e, "DB0AAA-8", "");
    assert!(net.stations[there].from.starts_with("DL4DDD "), "{}", net.stations[there].from);
}

/// Who has new messages hears of them: on the way in, and at once while they are here.
#[test]
fn new_messages_are_told_of() {
    let mut net = node(|_| {});
    let (a, b) = (net.station(0, 1, "DL1AAA"), net.station(0, 2, "DL2BBB-4"));
    net.call(a, "DB0AAA", "");
    let send = |net: &mut Net, title: &str| {
        net.line(a, &format!("s dl2bbb {title}\rtext\r***end"), 10_000);
    };
    net.line(a, "mail", 5000);
    net.line(a, "s dl1aaa mine\rtext\r***end", 5000);
    send(&mut net, "one");
    net.call(b, "DB0AAA", "");
    let hello = net.stations[b].text.replace('\r', "\n");
    assert!(
        hello.contains("\n\n*** 1 new message for you, MAIL shows it\n") && hello.ends_with("=>")
    );
    // at the prompt
    net.stations[b].text.clear();
    send(&mut net, "two");
    assert_eq!(net.stations[b].text, "\r\r*** 2 new messages for you, MAIL shows them\r\r=>");
    // in the mailbox
    net.line(b, "mail", 5000);
    net.stations[b].text.clear();
    send(&mut net, "three");
    let told = net.stations[b].text.replace('\r', "\n");
    assert_eq!(told, "\n\n*** 3 new messages for you, C shows them\n\n() DL2BBB de DB0AAA>");
    // not in the middle of a text
    net.line(b, "s dl1aaa answer", 5000);
    net.stations[b].text.clear();
    send(&mut net, "four");
    assert_eq!(net.stations[b].text, "");
    net.line(b, "text\r***end\rr 1-4\rq", 30_000);
    // all read, or a command of the sysop's own has the name
    assert!(net.line(b, "", 5000).ends_with("=>"));
    send(&mut net, "five");
    let mut c = net.nodes[0].config().clone();
    c.commands = vec![OwnCommand::parse("MAIL DB0XXX").unwrap()];
    net.nodes[0].set_config(c.clone());
    net.stations[b].text.clear();
    send(&mut net, "six");
    assert!(net.stations[b].text.contains("2 new messages for you, BBS shows them\r"));
    c.commands.push(OwnCommand::parse("BBS DB0XXX").unwrap());
    net.nodes[0].set_config(c);
    net.stations[b].text.clear();
    send(&mut net, "seven");
    assert!(net.stations[b].text.contains("*** 3 new messages for you\r"));
    assert_eq!(net.nodes[0].mail_waits_for(), ["DL1AAA", "DL2BBB"]);
}

/// SYSOP and MSG in the mailbox are the node's business.
#[test]
fn the_sysop_and_talk() {
    const PASSWORD: &str = "the quick brown fox jumps";
    let mut net = node(|c| c.sysop_password = PASSWORD.into());
    let (a, b) = (net.station(0, 1, "DL1AAA"), net.station(0, 2, "DL2BBB"));
    net.call(a, "DB0AAA", "");
    net.call(b, "DB0AAA", "");
    net.line(a, "mail", 5000);
    let answer = |q: &str| -> String {
        let places = q.lines().find_map(|l| l.strip_prefix("DB0AAA> ")).unwrap();
        let char = |p: &str| PASSWORD.as_bytes()[p.parse::<usize>().unwrap() - 1] as char;
        places.split_whitespace().map(char).collect()
    };
    assert!(net.line(a, "kill dl9xxx", 5000).starts_with("*** sysop only\n"));
    net.line(a, "priv", 5000);
    let wrong = net.line(a, "nonsense", 5000);
    assert_eq!(wrong, "\n() DL1AAA de DB0AAA>");
    // across a restart
    let q = net.line(a, "sysop", 5000);
    net.restart(0, &[]);
    assert_eq!(net.line(a, &answer(&q), 5000), "*** ok\n\n() DL1AAA de DB0AAA>");
    assert!(net.line(a, "kill dl9xxx", 5000).starts_with("*** DL9XXX has not been here\n"));
    // ... at the prompt as well
    net.line(a, "q", 5000);
    assert!(net.nodes[0].is_sysop(link_of(&net, a)));
    net.line(a, "mail", 5000);

    // to one at the prompt, to one in the mailbox, to nobody
    net.stations[b].text.clear();
    let sent = net.line(a, "msg dl2bbb hello", 5000);
    assert!(sent.starts_with("*** ") && sent.ends_with("\n() DL1AAA de DB0AAA>"), "{sent}");
    assert!(net.stations[b].text.contains("hello\r") && net.stations[b].text.ends_with("=>"));
    net.line(b, "mail", 5000);
    net.stations[b].text.clear();
    net.line(a, "msg dl2bbb again", 5000);
    let got = &net.stations[b].text;
    assert!(got.contains("again\r") && got.ends_with("() DL2BBB de DB0AAA>"), "{got}");
    assert!(net.line(a, "msg dl9xxx you", 5000).contains("DL9XXX"));
}

fn link_of(net: &Net, s: usize) -> LinkId {
    match net.stations[s].link {
        Some(End::Node(_, link)) => link,
        other => panic!("{other:?}"),
    }
}

/// A file goes through the node as it is, and what is behind it is for the prompt again.
#[test]
fn a_file() {
    let mut net = node(|_| {});
    let a = net.station(0, 1, "DL1AAA");
    net.call(a, "DB0AAA", "");
    net.line(a, "mail", 5000);
    // (the stations of these tests read text)
    let data = "\rQ\r***END\r#ABORT#\r\n\n\r".repeat(700);
    let header = format!("#BIN#{}#|{}#$0#x", data.len(), transfer::crc16(data.as_bytes(), 0));
    net.line(a, "s all file", 5000);
    assert_eq!(net.line(a, &header, 5000), "#OK#\n");
    let stored = net.line(a, &data[..data.len() - 1], 60_000);
    assert!(stored.starts_with("Message stored: ALL 1, "), "{stored}");
    let head = net.line(a, "r all 1", 10_000);
    assert!(head.ends_with(&format!("\n\n{header}\n")), "{head}");
    net.stations[a].text.clear();
    net.line(a, "#OK#", 120_000);
    let got = &net.stations[a].text;
    assert!(got.starts_with(&data) && got.ends_with("(ALL) DL1AAA de DB0AAA>"));
    // given up in the middle
    net.line(a, "r all 1", 10_000);
    net.line(a, "#OK#", DELAY + 50);
    let rest = net.line(a, "#ABORT#", 60_000);
    assert!(rest.len() < 5000 && rest.ends_with("(ALL) DL1AAA de DB0AAA>"), "{}", rest.len());
}

/// Tidied up at night, once nobody is there.
#[test]
fn old_messages_go_at_night() {
    let mut net = node(|c| {
        c.mailbox.hour = 4;
        c.mailbox.boards = vec![::mailbox::Board::parse(b"ALL 3").unwrap()];
        c.timeout = 0;
    });
    let a = net.station(0, 1, "DL1AAA");
    net.call(a, "DB0AAA", "");
    net.line(a, "mail", 5000);
    net.line(a, "s all old\rtext\r***end", 5000);
    const DAY: u64 = 24 * 3_600_000;
    net.run(4 * DAY);
    assert_eq!(net.mail[0].mails.len(), 1, "somebody is in there");
    net.line(a, "q", 5000);
    net.run(DAY);
    assert!(net.mail[0].mails.is_empty());
}
