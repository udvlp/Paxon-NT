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
