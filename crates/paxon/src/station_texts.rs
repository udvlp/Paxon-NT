//! The texts of the station database's values in the language set, as its dialogs show
//! them; the database itself has no texts.

use i18n::interfaces as I;
use stationdb::{Entry, PasswordKey, PasswordKind, StationType};

/// Text of a station type.
pub fn station_type(t: StationType) -> &'static str {
    i18n::tr!(match t {
        StationType::Unknown => I::STATION_TYPE_AUTOMATIC,
        StationType::Digi => I::STATION_TYPE_NODE,
        StationType::Box => I::STATION_TYPE_MAILBOX,
        StationType::Convers => I::STATION_TYPE_CONVERS,
        StationType::Terminal => I::STATION_TYPE_TERMINAL,
        StationType::Cluster => I::STATION_TYPE_CLUSTER,
    })
}

/// Text of a password kind.
pub fn password_kind(k: PasswordKind) -> &'static str {
    i18n::tr!(match k {
        PasswordKind::User => I::PASSWORD_TYPE_USER,
        PasswordKind::Sysop => I::PASSWORD_TYPE_SYSOP,
    })
}

/// Row of the password list of the dialog: own call, kind text, method text and the key.
pub fn password_rows(entry: &Entry) -> Vec<(String, &'static str, &'static str, PasswordKey)> {
    entry
        .passwords_sorted()
        .into_iter()
        .map(|p| {
            (p.key.my_call.clone(), password_kind(p.key.kind), p.key.method.text(), p.key.clone())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use stationdb::PasswordMethod;

    #[test]
    fn password_rows_have_the_texts_in_the_order_of_the_list() {
        // "Sysop" is the same in every language (tests of other modules set the language)
        let mut e = Entry::default();
        e.set_password(PasswordKey::new("DL1ABC", PasswordKind::User, PasswordMethod::Diebox), "d");
        e.set_password(PasswordKey::new("DL1ABC", PasswordKind::Sysop, PasswordMethod::Md5), "b");
        let rows = password_rows(&e);
        let names: Vec<String> = rows.iter().map(|r| r.3.stream_name()).collect();
        assert_eq!(names, ["PSMDL1ABC", "PUDDL1ABC"]);
        assert_eq!((rows[0].0.as_str(), rows[0].1, rows[0].2), ("DL1ABC", "Sysop", "MD5"));
        assert_eq!(rows[1].2, "DieBox");
        assert_eq!(rows[1].1, password_kind(PasswordKind::User));
    }

    #[test]
    fn every_station_type_has_a_text() {
        for t in StationType::ALL {
            assert!(!station_type(t).is_empty(), "{t:?}");
        }
    }
}
