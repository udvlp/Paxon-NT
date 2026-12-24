use super::*;

fn json<T: serde::Serialize>(v: T) -> String {
    serde_json::to_string(&v).unwrap()
}

#[test]
fn station_types_keep_their_numbers_and_names() {
    for (i, t) in StationType::ALL.into_iter().enumerate() {
        assert_eq!(usize::from(t.number()), i + 1);
        assert_eq!(StationType::from_number(t.number().into()), t);
    }
    assert_eq!(StationType::from_number(0), StationType::Unknown);
    assert_eq!(StationType::from_number(7), StationType::Unknown);
    let names: Vec<String> = StationType::ALL.into_iter().map(json).collect();
    assert_eq!(
        names,
        [r#""unknown""#, r#""digi""#, r#""box""#, r#""convers""#, r#""terminal""#, r#""cluster""#]
    );
    assert_eq!(StationType::Unknown.known(), None);
    assert_eq!(StationType::Box.known(), Some(StationType::Box));
}

#[test]
fn incoming_connects_keep_their_numbers_and_names() {
    for c in IncomingConnect::ALL {
        assert_eq!(IncomingConnect::from_number(c.number().into()), Some(c));
    }
    assert_eq!(IncomingConnect::from_number(0), None);
    assert_eq!(IncomingConnect::from_number(4), None);
    assert_eq!(json(IncomingConnect::Busy), r#""busy""#);
    assert_eq!(IncomingConnect::default(), IncomingConnect::Accept);
}

#[test]
fn binary_protocols_keep_their_numbers_and_names() {
    for p in [BinaryProtocol::Text, BinaryProtocol::AutoBin, BinaryProtocol::Didadit] {
        assert_eq!(BinaryProtocol::from_number(p.number().into()), Some(p));
    }
    assert_eq!(BinaryProtocol::from_number(0), None);
    assert_eq!(BinaryProtocol::from_number(3), None);
    assert_eq!(json(BinaryProtocol::AutoBin), r#""autobin""#);
    assert_eq!(json(BinaryProtocol::Didadit), r#""didadit""#);
}

#[test]
fn sound_events_are_numbered_in_order_and_named_as_serialized() {
    for (i, e) in SoundEvent::ALL.into_iter().enumerate() {
        assert_eq!(usize::from(e.id()), i);
        assert_eq!(SoundEvent::from_id(e.id()), Some(e));
        assert_eq!(json(e), format!("\"{}\"", e.name()));
        assert_eq!(SoundEvent::from_name(e.name()), Some(e));
    }
    assert_eq!(SoundEvent::from_id(20), None);
    assert_eq!(SoundEvent::from_name("Ring"), None);
}

#[test]
fn signals_and_announcements_keep_their_numbers_and_names() {
    for n in 0..4 {
        assert_eq!(i64::from(Signal::from_number(n).number()), n);
        assert_eq!(i64::from(Announcement::from_number(n).number()), n);
    }
    assert_eq!(Signal::from_number(7), Signal::Undefined);
    assert_eq!(Announcement::from_number(-1), Announcement::Undefined);
    assert_eq!(json(Signal::PcSpeaker), r#""pc_speaker""#);
    assert_eq!(json(Announcement::Cw), r#""cw""#);
    assert!(Signal::Wave > Signal::Silence && Announcement::Voice > Announcement::Silence);
}

#[test]
fn text_kinds_keep_their_numbers() {
    let ids: Vec<u8> = TextKind::ALL.into_iter().map(TextKind::id).collect();
    assert_eq!(ids, [0, 14, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]);
    for k in TextKind::ALL {
        assert_eq!(TextKind::from_id(k.id()), Some(k));
    }
    assert_eq!(TextKind::from_id(15), None);
    let keys: Vec<Option<u8>> = TextKind::ALL.into_iter().map(TextKind::key).collect();
    assert_eq!(&keys[..6], [None, None, None, None, None, Some(1)]);
    assert_eq!(&keys[13..], [Some(9), Some(0)]);
}

#[test]
fn strips_ssid() {
    assert_eq!(strip_ssid("DL1ABC-7"), "DL1ABC");
    assert_eq!(strip_ssid("DL1ABC"), "DL1ABC");
    assert_eq!(strip_ssid("DB0XYZ-1-2"), "DB0XYZ");
}

#[test]
fn callsigns() {
    let c = Callsign::parse(" dg1faz-3 ").unwrap();
    assert_eq!((c.base(), c.ssid(), c.to_string().as_str()), ("DG1FAZ", Some(3), "DG1FAZ-3"));
    assert_eq!(Callsign::parse("DB0ABC-0").unwrap().to_string(), "DB0ABC-0");
    assert_eq!(Callsign::parse("DB0ABC").unwrap().ssid(), None);
    assert_eq!(Callsign::parse("CQ").unwrap().to_string(), "CQ");
    for bad in [
        "",
        "-1",
        "DB0ABCD",
        "DL1ABC/P",
        "DOR:OE9XVF",
        "DB0ABC-16",
        "DB0ABC-03",
        "DB0ABC-",
        "DB0ABC-1-2",
        "DB 0AB",
        "DÜ1ABC",
        "DB0ABC-$F",
    ] {
        assert!(Callsign::parse(bad).is_none(), "{bad}");
    }
    assert_eq!("DG1FAZ-15".parse::<Callsign>().map(|c| c.ssid()), Ok(Some(15)));
    assert_eq!("x/y".parse::<Callsign>(), Err(NoCallsign));
}
