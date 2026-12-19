//! The hints over the console: the station a word names, when a line was written.

use super::*;

thread_local! {
    /// The program's copy of the station database for the hints over the console text. The
    /// consoles take a plain function for the hint (`Buffer::text_hint`), which cannot carry
    /// the database; they ask in the thread of the windows, where the program has put it
    /// ([`set_hint_db`]). One per thread and not per process: every program (every test) has
    /// its own.
    static HINT_DB: std::cell::RefCell<Option<crate::app::stations::StationCopy>> =
        const { std::cell::RefCell::new(None) };
}

/// From now on the hints over the console text in this thread look up `stations` (the
/// program started last).
pub(in crate::app) fn set_hint_db(stations: crate::app::stations::StationCopy) {
    HINT_DB.with(|db| *db.borrow_mut() = Some(stations));
}

/// The hint over console text: callsign and name of the station the word under the mouse
/// names, if it is in the database.
pub(in crate::app) fn text_hint(word: &str) -> Option<String> {
    let stations = HINT_DB.with(|db| db.borrow().clone())?;
    let db = stations.try_borrow().ok()?;
    db.lookup(word, true).map(|e| format!("{}\r{}", e.call, e.name))
}

/// The hint over the gutter: when the line under the mouse was written and how long
/// ago (`Buffer::gutter_hint` of the consoles).
pub(in crate::app) fn gutter_hint(time: i64) -> String {
    gutter_hint_at(time, &jiff::ZonedDateTime::now(), &services::locale::current())
}

/// `time` in the time zone of `now`, the date and time in the regional format of `locale`.
fn gutter_hint_at(
    time: i64,
    now: &jiff::ZonedDateTime,
    locale: &services::locale::Locale,
) -> String {
    let Ok(dt) = jiff::Timestamp::from_second(time) else { return String::new() };
    let dt = dt.to_zoned_datetime(now.time_zone().clone());
    let today = match now.date().since(dt.date()).map(|span| span.get_days()) {
        Ok(0) => format!("{}, ", tr!(i18n::channel::TODAY)),
        Ok(1) => format!("{}, ", tr!(i18n::channel::YESTERDAY)),
        _ => String::new(),
    };
    let secs = (now.timestamp().as_second() - time).max(0);
    let (days, hours, minutes, seconds) =
        (secs / 86400, secs / 3600 % 24, secs / 60 % 60, secs % 60);
    let unit = |n: i64, one: i18n::Id, more: i18n::Id| {
        format!("{n} {}", if n == 1 { one.text() } else { more.text() })
    };
    let mut ago = String::new();
    if days > 0 {
        ago += &unit(days, i18n::channel::DAY, i18n::channel::DAYS);
        ago += ", ";
    }
    if days > 0 || hours > 0 {
        ago += &unit(hours, i18n::channel::HOUR, i18n::channel::HOURS);
        ago += ", ";
    }
    if days > 0 || hours > 0 || minutes > 0 {
        ago += &unit(minutes, i18n::channel::MINUTE, i18n::channel::MINUTES);
        ago += ", ";
    }
    ago += &unit(seconds, i18n::channel::SECOND, i18n::channel::SECONDS);
    // short date and long time of the regional settings (Paxon: 'ddddd, tt' in every language)
    let when = locale.format("ddddd, tt", dt.datetime());
    tr!(i18n::channel::DATE_TIME_HINT_FORMAT, today.as_str(), when.as_str(), ago.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gutter_hint_says_when_and_how_long_ago() {
        use jiff::civil::date;
        let local = |d: jiff::civil::Date, h, m, s| {
            d.at(h, m, s, 0).to_zoned_datetime(jiff::tz::TimeZone::system()).unwrap()
        };
        let de = services::locale::Locale::fixed();
        let now = local(date(2026, 12, 8), 14, 30, 0);
        let t = local(date(2026, 12, 8), 14, 29, 59).timestamp().as_second();
        assert_eq!(gutter_hint_at(t, &now, &de), "Heute, 08.12.2026, 14:29:59\r\n(vor 1 Sekunde)");
        let t = local(date(2026, 12, 7), 13, 28, 0).timestamp().as_second();
        assert_eq!(
            gutter_hint_at(t, &now, &de),
            "Gestern, 07.12.2026, 13:28:00\r\n(vor 1 Tag, 1 Stunde, 2 Minuten, 0 Sekunden)"
        );
        let t = local(date(2026, 12, 1), 14, 30, 0).timestamp().as_second();
        assert_eq!(
            gutter_hint_at(t, &now, &de),
            "01.12.2026, 14:30:00\r\n(vor 7 Tagen, 0 Stunden, 0 Minuten, 0 Sekunden)"
        );
        // the regional settings decide the format of date and time
        let mut us = de;
        us.short_date_format = "M/d/yyyy".into();
        us.long_time_format = "h:mm:ss AMPM".into();
        us.date_separator = '/';
        us.time_pm = "PM".into();
        let t = local(date(2026, 12, 7), 13, 28, 0).timestamp().as_second();
        assert_eq!(
            gutter_hint_at(t, &now, &us),
            "Gestern, 12/7/2026, 1:28:00 PM\r\n(vor 1 Tag, 1 Stunde, 2 Minuten, 0 Sekunden)"
        );
    }
}
