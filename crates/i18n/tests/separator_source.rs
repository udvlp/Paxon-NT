//! The separators from a source of the program (the regional settings): a process of its own,
//! as the source holds for the whole program.

use i18n::{Language, format, set_language, set_separator_source, thousands};

#[test]
fn numbers_take_the_separators_of_the_source() {
    set_language(Language::English);
    assert_eq!(thousands(1234567), "1,234,567");
    // German regional settings in an English program
    set_separator_source(|| (Some('.'), ','));
    assert_eq!(thousands(1234567), "1.234.567");
    assert_eq!(format("{:.0n} Bytes", &[1234567u64.into()]), "1.234.567 Bytes");
    assert_eq!(format("{:.1}", &[1.26.into()]), "1,3");
    // no thousands separator: no grouping
    set_separator_source(|| (None, '.'));
    assert_eq!(thousands(1234567), "1234567");
    assert_eq!(format("{:.2n}", &[1234.5.into()]), "1234.50");
}
