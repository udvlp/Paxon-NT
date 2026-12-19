//! The DieBox login; the expected characters were computed independently, with 1-based
//! strings.

use super::*;
use paxcore::testing::ch;
use stationdb::{Entry, PasswordKey};

/// 1620 letters and digits.
fn table() -> String {
    const ALNUM: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    (0..1620).map(|i| ALNUM[(i * 7 + 3) % 62] as char).collect()
}

fn info() -> ConnectionInfo {
    ConnectionInfo {
        channel: ch(1),
        my_call: "DG1FAZ-2".into(),
        call: "DB0BOX-8".into(),
        outgoing: true,
        ..ConnectionInfo::default()
    }
}

fn db(user: &str, sysop: &str) -> StationDatabase {
    let mut e = Entry::new("DB0BOX");
    for (kind, pwd) in
        [(stationdb::PasswordKind::User, user), (stationdb::PasswordKind::Sysop, sysop)]
    {
        if !pwd.is_empty() {
            e.set_password(PasswordKey::new("DG1FAZ", kind, PasswordMethod::Diebox), pwd);
        }
    }
    StationDatabase::from_entries([e])
}

#[test]
fn the_login_line() {
    assert_eq!(
        parse_diebox_login(b"DB0BOX DieBox V1.9 Login: 24.12.26 18:30 \r"),
        Some([24, 12, 26, 18, 30])
    );
    // the last one counts
    assert_eq!(
        parse_diebox_login(b"Login: 01.01.00 00:00 Login: 31.12.99 23:59\r"),
        Some([31, 12, 99, 23, 59])
    );
    assert_eq!(parse_diebox_login(b"Login: 24.12.26 18:3\r"), None);
    assert_eq!(parse_diebox_login(b"Login: 24-12-26 18:30\r"), None);
    assert_eq!(parse_diebox_login(b"Login: 2a.12.26 18:30\r"), None);
    assert_eq!(parse_diebox_login(b"hallo\r"), None);
}

#[test]
fn the_characters_of_the_table() {
    let t = table();
    let p = t.as_bytes();
    assert_eq!(&diebox_characters(p, [24, 12, 26, 18, 30]), b"30Pjs");
    assert_eq!(&diebox_characters(p, [1, 1, 0, 0, 59]), b"DPQKx");
    assert_eq!(&diebox_characters(p, [31, 12, 99, 23, 0]), b"AR5M4");
}

#[test]
fn answers_to_a_login() {
    let mut zero = |_| 0;
    // only characters of the table count; random text from the first character, answer in front
    let spaced: String = table().chars().flat_map(|c| [c, ' ']).collect();
    let r = diebox_login_answer(&db(&spaced, ""), b"Login: 24.12.26 18:30\r", &info(), &mut zero);
    let noise = "3".repeat(67);
    assert_eq!(r.responses, vec![format!("PRIV 30Pjs{noise}")]);
    assert!(r.messages.is_empty());
    assert!(r.done);

    // both kinds with the same table: the same answer twice; a wrong length is reported
    let r = diebox_login_answer(
        &db(&table(), &table()),
        b"Login: 24.12.26 18:30\r",
        &info(),
        &mut zero,
    );
    assert_eq!(r.responses.len(), 2);
    assert_eq!(r.responses[0], r.responses[1]);
    let r =
        diebox_login_answer(&db(&table()[1..], ""), b"Login: 24.12.26 18:30\r", &info(), &mut zero);
    assert!(r.responses.is_empty());
    assert_eq!(r.messages.len(), 1);
    assert!(r.done);

    // other lines: go on looking only with a user table
    let other = b"Willkommen\r";
    assert!(!diebox_login_answer(&db(&table(), ""), other, &info(), &mut zero).done);
    assert!(diebox_login_answer(&db("", &table()), other, &info(), &mut zero).done);
    assert!(diebox_login_answer(&StationDatabase::new(), other, &info(), &mut zero).done);
}
