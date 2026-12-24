//! APRS in the monitor: the information field of an APRS UI frame as one readable line, shown
//! in place of the raw text (APRS Protocol Reference 1.0.1 and its 1.1/1.2 addenda).
//!
//! Read are positions (plain, compressed, Mic-E, with time, raw NMEA sentences) with what their
//! comments hold (altitude, `!DAO!`, transmitter and antenna, range, telemetry), objects and
//! items, messages, acknowledgements and bulletins, status, weather, telemetry and third-party
//! frames. Anything else, and anything that does not parse, is left to the monitor as it came
//! ([`decode`] gives `None`). Comments and message texts keep their bytes: the monitor shows
//! them as received text.
//!
//! The other way round, [`Report`] writes the position report of a beacon, at a [`place`] typed
//! in as locator or coordinates.

use crate::say::{Aprs, MicEStatus, Say, Symbol, Words};

/// An APRS text, worded.
fn word(say: Words, a: Aprs) -> String {
    say(&Say::Aprs(a))
}

/// Separates the description from a text of the station (comment, message, status).
const SEP: &[u8] = " \u{2013} ".as_bytes();

/// The readable line of an APRS frame to `dest` ("APRS", "APDR15-1", a Mic-E destination) with
/// the information field `info`; `None` if it is nothing Paxon reads.
pub fn decode(say: Words, dest: &str, info: &[u8]) -> Option<Vec<u8>> {
    let (&dti, rest) = info.split_first()?;
    match dti {
        b'!' | b'=' => position_line(say, None, rest),
        b'/' | b'@' => {
            let (time, rest) = timestamp(rest)?;
            position_line(say, Some(time), rest)
        }
        b'`' | b'\'' => mic_e(say, dest, rest),
        b':' => message(say, rest),
        b';' => object(say, rest),
        b')' => item(say, rest),
        b'>' => {
            // (a status has its time in UTC only)
            let time = timestamp(rest).filter(|_| rest[6] == b'z');
            let mut out = word(say, Aprs::Status).into_bytes();
            let text = match time {
                Some((time, text)) => {
                    out.extend_from_slice(format!(" ({time})").as_bytes());
                    text
                }
                None => rest,
            };
            if !text.is_empty() {
                out.extend_from_slice(SEP);
                out.extend_from_slice(text);
            }
            Some(out)
        }
        b'_' => positionless_weather(say, rest),
        b'T' => telemetry_report(say, rest),
        b'$' => nmea(say, rest),
        b'}' => third_party(say, rest),
        _ => None,
    }
}

/// A position report after its type (and time): the position, then the comment.
fn position_line(say: Words, time: Option<String>, data: &[u8]) -> Option<Vec<u8>> {
    let (pos, comment) = position(data)?;
    let mut head = word(say, Aprs::Position);
    if let Some(time) = time {
        head.push_str(&format!(" ({time})"));
    }
    Some(describe(say, head, pos, comment))
}

/// What a position report tells, with the rest of the field.
#[derive(Debug, Clone, PartialEq)]
struct Position {
    lat: f64,
    lon: f64,
    /// The decimals of its minutes: 2, more with `!DAO!`.
    decimals: usize,
    /// Told in hundredths of a minute, so that `!DAO!` adds to it.
    coarse: bool,
    table: u8,
    symbol: u8,
    /// Course in degrees (1..360) and speed in km/h.
    course_speed: Option<(u32, u32)>,
    /// Altitude in metres.
    altitude: Option<i32>,
}

/// A position, plain or compressed, at the start of `d`.
fn position(d: &[u8]) -> Option<(Position, &[u8])> {
    if d.first()?.is_ascii_digit() { plain_position(d) } else { compressed_position(d) }
}

/// "4903.50N/07201.75W-": latitude, symbol table, longitude, symbol; then course/speed.
fn plain_position(d: &[u8]) -> Option<(Position, &[u8])> {
    if d.len() < 19 {
        return None;
    }
    let lat = coordinate(&d[0..7], 2)?;
    let lat = match d[7] {
        b'N' => lat,
        b'S' => -lat,
        _ => return None,
    };
    let table = d[8];
    let lon = coordinate(&d[9..17], 3)?;
    let lon = match d[17] {
        b'E' => lon,
        b'W' => -lon,
        _ => return None,
    };
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) || !symbol_table(table) {
        return None;
    }
    let mut pos = Position {
        lat,
        lon,
        decimals: 2,
        coarse: true,
        table,
        symbol: d[18],
        course_speed: None,
        altitude: None,
    };
    let mut rest = &d[19..];
    // course/speed "088/036" (knots); 000 or ... is no course (a weather station has its wind
    // there)
    if pos.symbol != b'_' && rest.len() >= 7 && rest[3] == b'/' {
        if let (Some(c), Some(s)) = (number(&rest[0..3]), number(&rest[4..7])) {
            if (1..=360).contains(&c) || s > 0 {
                pos.course_speed = Some((c as u32, knots_to_kmh(s as f64)));
            }
            rest = &rest[7..];
        } else if rest[0..7].iter().all(|&b| b == b'.' || b == b' ' || b == b'/') {
            rest = &rest[7..];
        }
    }
    Some((pos, rest))
}

/// "DDMM.mm" or "DDDMM.mm" (`deg` digits of degrees) in degrees; spaces (position ambiguity)
/// count as 0.
fn coordinate(s: &[u8], deg: usize) -> Option<f64> {
    if s.len() != deg + 5 || s[deg + 2] != b'.' {
        return None;
    }
    let digit = |b: u8| match b {
        b'0'..=b'9' => Some((b - b'0') as f64),
        b' ' => Some(0.0),
        _ => None,
    };
    let mut d = 0.0;
    for &b in &s[..deg] {
        d = d * 10.0 + digit(b)?;
    }
    let m = digit(s[deg])? * 10.0
        + digit(s[deg + 1])?
        + digit(s[deg + 3])? / 10.0
        + digit(s[deg + 4])? / 100.0;
    if m >= 60.0 {
        return None;
    }
    Some(d + m / 60.0)
}

/// "/5L!!<*e7>7P[": symbol table, base-91 latitude and longitude, symbol, course/speed or
/// altitude, type.
fn compressed_position(d: &[u8]) -> Option<(Position, &[u8])> {
    if d.len() < 13 {
        return None;
    }
    // a digit as overlay is a letter here, as a plain position starts with a digit
    let table = match d[0] {
        b @ b'a'..=b'j' => b - b'a' + b'0',
        b if symbol_table(b) => b,
        _ => return None,
    };
    let y = base91(&d[1..5])?;
    let x = base91(&d[5..9])?;
    let lat = 90.0 - y as f64 / 380926.0;
    let lon = -180.0 + x as f64 / 190463.0;
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return None;
    }
    let (c, s, ty) = (d[10], d[11], d[12]);
    let mut pos = Position {
        lat,
        lon,
        decimals: 2,
        coarse: false,
        table,
        symbol: d[9],
        course_speed: None,
        altitude: None,
    };
    if c != b' ' && (33..=123).contains(&c) && (33..=123).contains(&s) && (33..=123).contains(&ty) {
        let (c, s) = ((c - 33) as i32, (s - 33) as i32);
        if (ty - 33) & 0x18 == 0x10 {
            // altitude in feet, 1.002^cs
            let feet = 1.002f64.powi(c * 91 + s);
            pos.altitude = Some(feet_to_m(feet));
        } else if c <= 89 {
            let knots = 1.08f64.powi(s) - 1.0;
            let course = if c == 0 { 360 } else { (c * 4) as u32 };
            pos.course_speed = Some((course, knots_to_kmh(knots)));
        }
    }
    Some((pos, &d[13..]))
}

/// A base-91 number ('!' = 0).
fn base91(s: &[u8]) -> Option<u32> {
    s.iter().try_fold(0u32, |n, &b| (33..=123).contains(&b).then(|| n * 91 + (b - 33) as u32))
}

/// The primary or alternate table, or an overlay (digit or capital letter) on the alternate.
fn symbol_table(b: u8) -> bool {
    matches!(b, b'/' | b'\\' | b'0'..=b'9' | b'A'..=b'Z')
}

/// A time "DDHHMMz", "DDHHMM/" or "HHMMSSh" at the start of `d`, shown as "14:05 UTC".
fn timestamp(d: &[u8]) -> Option<(String, &[u8])> {
    if d.len() < 7 || !d[..6].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let s = std::str::from_utf8(&d[..6]).ok()?;
    let time = match d[6] {
        b'z' => format!("{}:{} UTC", &s[2..4], &s[4..6]),
        b'/' => format!("{}:{}", &s[2..4], &s[4..6]),
        b'h' => format!("{}:{}:{} UTC", &s[0..2], &s[2..4], &s[4..6]),
        _ => return None,
    };
    Some((time, &d[7..]))
}

/// Mic-E: the latitude in the destination's six characters, the longitude, speed and course in
/// the information field.
fn mic_e(say: Words, dest: &str, d: &[u8]) -> Option<Vec<u8>> {
    let call = dest.split('-').next().unwrap_or(dest).as_bytes();
    if call.len() != 6 || d.len() < 8 {
        return None;
    }
    let mut digits = [0u8; 6];
    for (i, &b) in call.iter().enumerate() {
        digits[i] = match b {
            b'0'..=b'9' => b - b'0',
            b'A'..=b'J' => b - b'A',
            b'P'..=b'Y' => b - b'P',
            b'K' | b'L' | b'Z' => 0,
            _ => return None,
        };
    }
    let upper = |i: usize| (b'P'..=b'Z').contains(&call[i]);
    let mut lat = digits[0] as f64 * 10.0
        + digits[1] as f64
        + (digits[2] as f64 * 10.0
            + digits[3] as f64
            + digits[4] as f64 / 10.0
            + digits[5] as f64 / 100.0)
            / 60.0;
    if !upper(3) {
        lat = -lat;
    }
    let b = |i: usize| d[i].checked_sub(28).map(i32::from);
    let mut deg = b(0)?;
    if upper(4) {
        deg += 100;
    }
    if (180..=189).contains(&deg) {
        deg -= 80;
    } else if (190..=199).contains(&deg) {
        deg -= 190;
    }
    let mut min = b(1)?;
    if min >= 60 {
        min -= 60;
    }
    let hmin = b(2)?;
    if deg > 179 || min > 59 || hmin > 99 {
        return None;
    }
    let mut lon = deg as f64 + (min as f64 + hmin as f64 / 100.0) / 60.0;
    if upper(5) {
        lon = -lon;
    }
    let (sp, dc, se) = (b(3)?, b(4)?, b(5)?);
    let mut speed = sp * 10 + dc / 10;
    if speed >= 800 {
        speed -= 800;
    }
    let mut course = (dc % 10) * 100 + se;
    if course >= 400 {
        course -= 400;
    }
    let (symbol, table) = (d[6], d[7]);
    if !symbol_table(table) || !(-90.0..=90.0).contains(&lat) {
        return None;
    }
    let (radio, mut comment) = mic_e_radio(d[8..].trim_ascii_end());
    let mut altitude = None;
    if comment.len() >= 4
        && comment[3] == b'}'
        && let Some(n) = base91(&comment[..3])
    {
        altitude = Some(n as i32 - 10000);
        comment = &comment[4..];
    }
    let pos = Position {
        lat,
        lon,
        decimals: 2,
        coarse: true,
        table,
        symbol,
        course_speed: (speed > 0 || (1..=360).contains(&course))
            .then(|| (course as u32, knots_to_kmh(speed as f64))),
        altitude,
    };
    let mut more: Vec<String> =
        mic_e_status(call).map(|s| word(say, Aprs::MicE(s))).into_iter().collect();
    more.extend(radio.map(String::from));
    Some(describe_with(say, word(say, Aprs::Position), pos, more, comment))
}

/// The status a Mic-E radio is set to, from the first three characters of the destination: each
/// is a bit, set in the standard (P to Z) or the custom way (A to K). None: a mixture of both,
/// which has no meaning.
fn mic_e_status(call: &[u8]) -> Option<MicEStatus> {
    let (mut standard, mut custom) = (0u8, 0u8);
    for &b in &call[..3] {
        standard = standard << 1 | u8::from(b.is_ascii_uppercase() && b >= b'P');
        custom = custom << 1 | u8::from((b'A'..=b'K').contains(&b));
    }
    match (standard, custom) {
        (0, 0) => Some(MicEStatus::Emergency),
        (bits, 0) => Some(match bits {
            7 => MicEStatus::OffDuty,
            6 => MicEStatus::EnRoute,
            5 => MicEStatus::InService,
            4 => MicEStatus::Returning,
            3 => MicEStatus::Committed,
            2 => MicEStatus::Special,
            _ => MicEStatus::Priority,
        }),
        (0, bits) => Some(MicEStatus::Custom(7 - bits)),
        _ => None,
    }
}

/// The radios that name themselves at the end of a Mic-E text, by its first byte
/// (<http://www.aprs.org/aprs12/mic-e-types.txt>).
const MIC_E_RADIOS: [(u8, &str, &str); 24] = [
    (b'>', "=", "Kenwood TH-D72"),
    (b'>', "^", "Kenwood TH-D74"),
    (b'>', "&", "Kenwood TH-D75"),
    (b'>', "", "Kenwood TH-D7"),
    (b']', "=", "Kenwood TM-D710"),
    (b']', "", "Kenwood TM-D700"),
    (b'`', "_\"", "Yaesu FTM-350"),
    (b'`', "_#", "Yaesu VX-8G"),
    (b'`', "_$", "Yaesu FT1D"),
    (b'`', "_%", "Yaesu FTM-400DR"),
    (b'`', "_)", "Yaesu FTM-100D"),
    (b'`', "_(", "Yaesu FT2D"),
    (b'`', "_0", "Yaesu FT3D"),
    (b'`', "_3", "Yaesu FT5D"),
    (b'`', "_1", "Yaesu FTM-300D"),
    (b'`', "(5", "Anytone D578UV"),
    // ("_ ", the space at the end cut off)
    (b'`', "_", "Yaesu VX-8"),
    (b'\'', "(8", "Anytone D878UV"),
    (b'\'', "|3", "Byonics TinyTrack3"),
    (b'\'', "|4", "Byonics TinyTrack4"),
    (b'\'', ":4", "SCS DR-7400"),
    (b'\'', ":8", "SCS DR-7800"),
    // others that take messages, and trackers
    (b'`', "", ""),
    (b'\'', "", ""),
];

/// The radio that has sent a Mic-E text, if it names itself, and the text without that.
fn mic_e_radio(text: &[u8]) -> (Option<&'static str>, &[u8]) {
    let Some((&first, rest)) = text.split_first() else { return (None, text) };
    MIC_E_RADIOS
        .iter()
        .filter(|(prefix, ..)| *prefix == first)
        .find_map(|(_, suffix, name)| Some((*name, rest.strip_suffix(suffix.as_bytes())?)))
        .map_or((None, text), |(name, rest)| ((!name.is_empty()).then_some(name), rest))
}

/// ":ADDRESSEE:text{12": a message, its acknowledgement or rejection, a bulletin.
fn message(say: Words, d: &[u8]) -> Option<Vec<u8>> {
    if d.len() < 10 || d[9] != b':' {
        return None;
    }
    let to = String::from_utf8_lossy(&d[..9]).trim_end().to_string();
    if to.is_empty() {
        return None;
    }
    let body = &d[10..];
    let numbered = body
        .iter()
        .rposition(|&b| b == b'{')
        .and_then(|i| Some((&body[..i], message_number(&body[i + 1..])?)));
    let (text, number) = match numbered {
        Some((text, number)) => (text, Some(number)),
        None => (body, None),
    };
    // (what follows "}" in an acknowledgement only repeats the number it answers)
    if let Some((id, _)) = text.strip_prefix(b"ack").and_then(message_number) {
        return Some(word(say, Aprs::Ack { to, id }).into_bytes());
    }
    if let Some((id, _)) = text.strip_prefix(b"rej").and_then(message_number) {
        return Some(word(say, Aprs::Reject { to, id }).into_bytes());
    }
    // what the values of a station's telemetry mean, sent to itself
    if [&b"PARM."[..], b"UNIT.", b"EQNS.", b"BITS."].iter().any(|p| text.starts_with(p)) {
        let mut out = word(say, Aprs::TelemetrySetup(to)).into_bytes();
        out.extend_from_slice(SEP);
        out.extend_from_slice(text);
        return Some(out);
    }
    let mut head = match to.strip_prefix("BLN") {
        Some(n) => word(say, Aprs::Bulletin(n.to_string())),
        None => word(say, Aprs::Message(to.clone())),
    };
    if let Some((n, acked)) = number {
        let mut words = word(say, Aprs::MessageNumber(n));
        if let Some(acked) = acked {
            words.push_str(&format!(", {}", word(say, Aprs::ReplyAck(acked))));
        }
        head.push_str(&format!(" ({words})"));
    }
    let mut out = head.into_bytes();
    out.extend_from_slice(SEP);
    out.extend_from_slice(text);
    Some(out)
}

/// The number at the end of a message, "12" (1 to 5 letters or digits), and in the form
/// "12}34" (or "12}") the message of the other station it acknowledges. `None`: `s` is no
/// number but text. Some radios add a carriage return.
fn message_number(s: &[u8]) -> Option<(String, Option<String>)> {
    let s = std::str::from_utf8(s.trim_ascii_end()).ok()?;
    let (number, acked) = s.split_once('}').unwrap_or((s, ""));
    let alphanumeric = |s: &str| s.bytes().all(|b| b.is_ascii_alphanumeric());
    if number.is_empty() || s.len() > 5 || !alphanumeric(number) || !alphanumeric(acked) {
        return None;
    }
    Some((number.to_string(), (!acked.is_empty()).then(|| acked.to_string())))
}

/// ";NAME_____*DDHHMMzPOSITION": an object, alive (`*`) or killed (`_`).
fn object(say: Words, d: &[u8]) -> Option<Vec<u8>> {
    if d.len() < 17 {
        return None;
    }
    let name = String::from_utf8_lossy(&d[..9]).trim_end().to_string();
    let killed = match d[9] {
        b'*' => false,
        b'_' => true,
        _ => return None,
    };
    let (_, rest) = timestamp(&d[10..])?;
    named(say, &name, killed, rest)
}

/// ")NAME!POSITION": an item (3 to 9 characters), alive (`!`) or killed (`_`).
fn item(say: Words, d: &[u8]) -> Option<Vec<u8>> {
    let end = d.iter().take(10).position(|&b| b == b'!' || b == b'_')?;
    if !(3..=9).contains(&end) {
        return None;
    }
    let name = String::from_utf8_lossy(&d[..end]).to_string();
    named(say, &name, d[end] == b'_', &d[end + 1..])
}

/// An object or item with its position.
fn named(say: Words, name: &str, killed: bool, d: &[u8]) -> Option<Vec<u8>> {
    let (pos, comment) = position(d)?;
    let name = name.to_string();
    let head = word(say, if killed { Aprs::ObjectKilled(name) } else { Aprs::Object(name) });
    Some(describe(say, head, pos, comment))
}

/// "_10090556c220s004g005t077...": weather without a position (time MMDDHHMM first).
fn positionless_weather(say: Words, d: &[u8]) -> Option<Vec<u8>> {
    if d.len() < 8 || !d[..8].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let w = weather(say, &d[8..], None);
    if w.parts.is_empty() {
        return None;
    }
    let mut out = format!("{}, {}", word(say, Aprs::Weather), w.parts.join(", ")).into_bytes();
    if !w.rest.is_empty() {
        out.extend_from_slice(SEP);
        out.extend_from_slice(w.rest);
    }
    Some(out)
}

/// "T#005,199,000,255,073,123,01101001": a number, up to five values and eight bits, then a
/// comment. The values have no fixed width and may be decimal or negative; they mean what the
/// station tells in messages of its own ("PARM.", "UNIT.", "EQNS."), so they are shown as sent.
fn telemetry_report(say: Words, d: &[u8]) -> Option<Vec<u8>> {
    let d = d.strip_prefix(b"#")?;
    let (number, mut rest) = match d.strip_prefix(b"MIC") {
        // the comma may be missing there
        Some(rest) => ("MIC", rest.strip_prefix(b",").unwrap_or(rest)),
        None => {
            let end = d.iter().position(|&b| b == b',').filter(|n| (1..=5).contains(n))?;
            let number = std::str::from_utf8(&d[..end]).ok()?;
            (Some(number).filter(|n| n.bytes().all(|b| b.is_ascii_digit()))?, &d[end + 1..])
        }
    };
    let mut values = Vec::new();
    let mut bits = String::new();
    while values.len() < 5 {
        let len = rest.iter().take_while(|b| matches!(b, b'0'..=b'9' | b'.' | b'-')).count();
        let value: f64 = std::str::from_utf8(&rest[..len]).ok()?.parse().ok()?;
        values.push(value.to_string());
        rest = &rest[len..];
        match rest.strip_prefix(b",") {
            Some(next) => rest = next,
            None => break,
        }
        if values.len() == 5 {
            let len = rest.iter().take(8).take_while(|b| matches!(b, b'0' | b'1')).count();
            bits = rest[..len].iter().map(|&b| b as char).collect();
            rest = &rest[len..];
        }
    }
    let mut out = telemetry(say, number.to_string(), &values, bits).into_bytes();
    let rest = rest.trim_ascii();
    if !rest.is_empty() {
        out.extend_from_slice(SEP);
        out.extend_from_slice(rest);
    }
    Some(out)
}

/// The values of a telemetry report; `bits` may be empty.
fn telemetry(say: Words, number: String, values: &[String], bits: String) -> String {
    let mut out = word(say, Aprs::Telemetry { number, values: values.join(" ") });
    if !bits.is_empty() {
        out.push_str(&format!(", {}", word(say, Aprs::Bits(bits))));
    }
    out
}

/// "$GPRMC,063909,A,3349.4302,N,11700.3721,W,43.022,89.3,291099,13.6,E*52": a sentence of a GPS
/// receiver as it came (NMEA 0183: GGA, GLL, RMC, VTG and WPL, of any satellite system). One
/// without a valid position, or damaged, is none.
fn nmea(say: Words, d: &[u8]) -> Option<Vec<u8>> {
    let mut sentence = d.trim_ascii_end();
    let mut comment: &[u8] = b"";
    if let Some(star) = d.iter().position(|&b| b == b'*') {
        let sum = std::str::from_utf8(d.get(star + 1..star + 3)?).ok()?;
        let sum = u8::from_str_radix(sum, 16).ok()?;
        if d[..star].iter().fold(0, |x, b| x ^ b) != sum {
            return None;
        }
        (sentence, comment) = (&d[..star], d[star + 3..].trim_ascii());
    }
    let sentence = std::str::from_utf8(sentence).ok().filter(|s| s.is_ascii())?;
    let f: Vec<&str> = sentence.split(',').map(str::trim).collect();
    let field = |i: usize| f.get(i).copied().unwrap_or("");
    let value = |i: usize| field(i).parse::<f64>().ok().filter(|v| v.is_finite() && v.abs() < 1e6);
    // latitude, side, longitude, side from field `i` on, with the decimals of the minutes
    let place = |i: usize| -> Option<String> {
        let side = |s: &str, plus, minus| match s {
            s if s == plus => Some(1.0),
            s if s == minus => Some(-1.0),
            _ => None,
        };
        let lat = nmea_coordinate(field(i), 2)? * side(field(i + 1), "N", "S")?;
        let lon = nmea_coordinate(field(i + 2), 3)? * side(field(i + 3), "E", "W")?;
        let decimals = field(i).split_once('.').map_or(0, |(_, d)| d.len()).clamp(2, 4);
        let fits = lat.abs() <= 90.0 && lon.abs() <= 180.0;
        fits.then(|| place_text(lat, lon, decimals))
    };
    let position = |time: &str, i: usize| {
        let mut head = word(say, Aprs::Position);
        let digits = time.get(..6).filter(|t| t.bytes().all(|b| b.is_ascii_digit()));
        if let Some(t) = digits {
            head.push_str(&format!(" ({}:{}:{} UTC)", &t[..2], &t[2..4], &t[4..]));
        }
        Some(format!("{head} {}", place(i)?))
    };
    let mut parts = Vec::new();
    let (mut course, mut kmh) = (None, None);
    // (two letters name the receiver: GP, GN, GL ...)
    if field(0).len() != 5 {
        return None;
    }
    match &field(0)[2..] {
        "GGA" if !matches!(field(6), "" | "0") => {
            parts.push(position(field(1), 2)?);
            if let Some(m) = value(9).filter(|_| field(10) == "M") {
                parts.push(word(say, Aprs::Altitude(m.round() as i32)));
            }
        }
        "GLL" if field(6) != "V" => parts.push(position(field(5), 1)?),
        "RMC" if field(2) == "A" => {
            parts.push(position(field(1), 3)?);
            (course, kmh) = (value(8), value(7).map(knots_to_kmh));
        }
        "VTG" => {
            (course, kmh) = (value(1), value(5).map(knots_to_kmh));
            kmh?;
            parts.push("GPS".to_string());
        }
        "WPL" => {
            let name = word(say, Aprs::Waypoint(field(5).to_string()));
            parts.push(format!("{} {}", name.trim_end(), place(1)?));
        }
        _ => return None,
    }
    // (a receiver at rest knows no course)
    if let Some(kmh) = kmh {
        if let Some(c) = course.filter(|c| kmh > 0 && (0.0..=360.0).contains(c)) {
            parts.push(word(say, Aprs::Course(c.round() as u32)));
        }
        parts.push(word(say, Aprs::Speed(kmh)));
    }
    let mut out = parts.join(", ").into_bytes();
    if !comment.is_empty() {
        out.extend_from_slice(SEP);
        out.extend_from_slice(comment);
    }
    Some(out)
}

/// "DDMM.mmmm" or "DDDMM.mmmm" (`deg` digits of degrees) in degrees, with any number of
/// decimals.
fn nmea_coordinate(s: &str, deg: usize) -> Option<f64> {
    let whole = s.split_once('.').map_or(s, |(whole, _)| whole);
    if whole.len() != deg + 2 || !s.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    let minutes: f64 = s[deg..].parse().ok().filter(|m| *m < 60.0)?;
    Some(s[..deg].parse::<f64>().ok()? + minutes / 60.0)
}

/// "}DB0ABC>APRS,TCPIP*:!4903.50N/...": a frame from another network, read in turn.
fn third_party(say: Words, d: &[u8]) -> Option<Vec<u8>> {
    let colon = d.iter().position(|&b| b == b':')?;
    let header = std::str::from_utf8(&d[..colon]).ok()?;
    let (src, path) = header.split_once('>')?;
    let dest = path.split(',').next().unwrap_or(path);
    let inner = &d[colon + 1..];
    let mut out = word(say, Aprs::ThirdParty(src.to_string())).into_bytes();
    out.extend_from_slice(SEP);
    match decode(say, dest, inner) {
        Some(line) => out.extend_from_slice(&line),
        None => out.extend_from_slice(inner),
    }
    Some(out)
}

/// Weather values in the text after a position or a positionless report, and the rest.
struct Weather<'a> {
    parts: Vec<String>,
    rest: &'a [u8],
}

/// Reads "ddd/sss" (wind direction/speed, if `wind` is not given otherwise) and the fields g, t,
/// r, p, P, h, b of the APRS weather report. `s` is the wind speed after the wind direction
/// `c` (the positionless report), else the snowfall.
fn weather<'a>(
    say: Words,
    d: &'a [u8],
    mut wind: Option<(Option<i64>, Option<i64>)>,
) -> Weather<'a> {
    let mut parts = Vec::new();
    let mut d = d;
    let field = |s: &[u8]| -> Option<i64> {
        let s = std::str::from_utf8(s).ok()?;
        s.trim().parse().ok()
    };
    let inches = |s: &[u8]| -> Option<f64> {
        let s = std::str::from_utf8(s).ok()?.trim();
        s.bytes().all(|b| b.is_ascii_digit() || b == b'.').then(|| s.parse().ok())?
    };
    let mut snow = None;
    let mut wind_speed_next = false;
    let (mut gust, mut temp, mut rain, mut hum, mut press) = (None, None, None, None, None);
    let (mut dir, mut speed) = wind.take().unwrap_or((None, None));
    while let Some(&c) = d.first() {
        let len = match c {
            b'c' | b's' | b'g' | b't' | b'r' | b'p' | b'P' | b'L' | b'l' | b'#' => 3,
            b'h' => 2,
            b'b' => 5,
            _ => break,
        };
        if d.len() < len + 1 {
            break;
        }
        let v = field(&d[1..=len]);
        if c == b's' && !wind_speed_next && inches(&d[1..=len]).is_some() {
            snow = inches(&d[1..=len]);
            d = &d[len + 1..];
            continue;
        }
        if v.is_none() && !d[1..=len].iter().all(|&b| b == b'.' || b == b' ') {
            break;
        }
        match c {
            b'c' => {
                dir = v;
                wind_speed_next = true;
            }
            b's' => {
                speed = if wind_speed_next { v } else { speed };
                wind_speed_next = false;
            }
            b'g' => gust = v,
            b't' => temp = v,
            b'r' => rain = v,
            b'h' => hum = v,
            b'b' => press = v,
            _ => {}
        }
        d = &d[len + 1..];
    }
    if let Some(s) = speed {
        let kmh = knots_to_kmh(s as f64 / 1.150779);
        parts.push(match dir {
            Some(direction) => word(say, Aprs::Wind { direction, kmh }),
            None => word(say, Aprs::WindSpeed(kmh)),
        });
    }
    if let Some(g) = gust {
        parts.push(word(say, Aprs::Gust(knots_to_kmh(g as f64 / 1.150779))));
    }
    if let Some(f) = temp {
        let c = ((f as f64 - 32.0) * 5.0 / 9.0).round() as i64;
        parts.push(word(say, Aprs::Temperature(c)));
    }
    if let Some(r) = rain {
        parts.push(word(say, Aprs::Rain(r as f64 * 0.254)));
    }
    if let Some(s) = snow {
        parts.push(word(say, Aprs::Snow(s * 2.54)));
    }
    if let Some(h) = hum {
        let h = format!("{} %", if h == 0 { 100 } else { h });
        parts.push(word(say, Aprs::Humidity(h)));
    }
    if let Some(b) = press {
        parts.push(word(say, Aprs::Pressure(b as f64 / 10.0)));
    }
    Weather { parts, rest: d }
}

/// "!W23!" or "!wAb!" anywhere in a comment: more decimals of latitude and longitude, as a
/// digit each (upper case) or in base 91 (lower case), in WGS84. Takes it out of the comment
/// and gives the minutes to add, with the decimals they then have; no digits: none. Other
/// datums stay in the comment, as Paxon does not convert them.
fn precision(comment: &mut Vec<u8>) -> Option<(f64, f64, usize)> {
    let read = |w: &[u8]| -> Option<(f64, f64, usize)> {
        let &[b'!', datum, a, o, b'!'] = w else { return None };
        if (a, o) == (b' ', b' ') && matches!(datum, b'W' | b'w') {
            return Some((0.0, 0.0, 2));
        }
        match datum {
            b'W' if a.is_ascii_digit() && o.is_ascii_digit() => {
                Some((f64::from(a - b'0') / 1000.0, f64::from(o - b'0') / 1000.0, 3))
            }
            b'w' => {
                let part = |b: u8| Some(f64::from(base91(&[b])?) / 9100.0);
                Some((part(a)?, part(o)?, 4))
            }
            _ => None,
        }
    };
    let (i, found) = comment.windows(5).enumerate().rev().find_map(|(i, w)| Some((i, read(w)?)))?;
    comment.drain(i..i + 5);
    Some(found)
}

/// "|ss1122|" at the end of a comment: the number of a telemetry report, up to five values and
/// eight bits, two base-91 digits each. Takes it out of the comment.
fn comment_telemetry(say: Words, comment: &mut Vec<u8>) -> Option<String> {
    let inner = comment.trim_ascii_end().strip_suffix(b"|")?;
    let start = inner.iter().rposition(|&b| b == b'|')?;
    let digits = &inner[start + 1..];
    if !(4..=14).contains(&digits.len()) || digits.len() % 2 != 0 {
        return None;
    }
    let numbers: Vec<u32> = digits.chunks(2).map(base91).collect::<Option<_>>()?;
    comment.truncate(start);
    let values: Vec<String> = numbers[1..].iter().take(5).map(u32::to_string).collect();
    // (B1 is the lowest bit and stands first)
    let bits = numbers.get(6).map(|n| (0..8).map(move |i| if n >> i & 1 == 1 { '1' } else { '0' }));
    let bits = bits.map(|b| b.collect()).unwrap_or_default();
    Some(telemetry(say, numbers[0].to_string(), &values, bits))
}

/// "PHG5132" (power, height above the terrain, gain and direction of the antenna) or "RNG0050"
/// (range in miles) at the start of a comment, and the rest of it.
fn station_range<'a>(say: Words, comment: &'a [u8]) -> Option<(Vec<String>, &'a [u8])> {
    let km = |miles: f64| word(say, Aprs::Range((miles * 1.609344).round() as u32));
    if let Some(d) = comment.strip_prefix(b"RNG") {
        let miles = number(d.get(..4)?)?;
        return Some((vec![km(miles as f64)], &d[4..]));
    }
    let d = comment.strip_prefix(b"PHG")?;
    let &[p, h, g, dir, ..] = d else { return None };
    // (the height goes on behind 9 for balloons and satellites)
    if !p.is_ascii_digit() || !(b'0'..=b'F').contains(&h) || !g.is_ascii_digit() {
        return None;
    }
    if !(b'0'..=b'8').contains(&dir) {
        return None;
    }
    let watts = u32::from(p - b'0').pow(2);
    let feet = 10.0 * 2f64.powi(i32::from(h - b'0'));
    let gain = u32::from(g - b'0');
    let mut parts = vec![word(say, Aprs::Antenna { watts, height: feet_to_m(feet), gain })];
    if dir != b'0' {
        parts.push(word(say, Aprs::Beam(u32::from(dir - b'0') * 45)));
    }
    if watts > 0 {
        // the formula of the specification
        let gain = 10f64.powf(f64::from(gain) / 10.0);
        let miles = (2.0 * feet * (f64::from(watts) / 10.0 * (gain / 2.0)).sqrt()).sqrt();
        parts.push(km(miles));
    }
    // "PHG72604/": how often it is sent in an hour
    let rate = d.len() > 5 && (d[4].is_ascii_digit() || d[4].is_ascii_uppercase()) && d[5] == b'/';
    Some((parts, &d[if rate { 6 } else { 4 }..]))
}

/// "50°06.12'N 8°40.50'E (JO40IC)".
fn place_text(lat: f64, lon: f64, decimals: usize) -> String {
    format!(
        "{} {} ({})",
        degrees(lat, decimals, 'N', 'S'),
        degrees(lon, decimals, 'E', 'W'),
        locator(lat, lon)
    )
}

/// "Position 50°06.12'N 8°40.50'E (JO40HC), car, course 90°, 45 km/h, altitude 120 m – comment".
fn describe(say: Words, head: String, pos: Position, comment: &[u8]) -> Vec<u8> {
    describe_with(say, head, pos, Vec::new(), comment)
}

/// [`describe`] with `more` behind the symbol.
fn describe_with(
    say: Words,
    head: String,
    mut pos: Position,
    more: Vec<String>,
    comment: &[u8],
) -> Vec<u8> {
    let mut text = comment.to_vec();
    if let Some((lat, lon, decimals)) = precision(&mut text)
        && pos.coarse
    {
        pos.lat += (lat / 60.0).copysign(pos.lat);
        pos.lon += (lon / 60.0).copysign(pos.lon);
        pos.decimals = decimals;
    }
    let telemetry = comment_telemetry(say, &mut text);
    let mut parts = vec![format!("{head} {}", place_text(pos.lat, pos.lon, pos.decimals))];
    parts.push(symbol_name(say, pos.table, pos.symbol));
    parts.extend(more);
    let mut comment = &text[..];
    if let Some((range, rest)) = station_range(say, comment) {
        parts.extend(range);
        comment = rest;
    }
    if pos.symbol == b'_' {
        // a weather station: wind "ddd/sss" (mph) then the fields
        let mut wind = None;
        if comment.len() >= 7 && comment[3] == b'/' {
            let n = |s: &[u8]| std::str::from_utf8(s).ok()?.trim().parse::<i64>().ok();
            wind = Some((n(&comment[0..3]), n(&comment[4..7])));
            comment = &comment[7..];
        } else if let Some((course, kmh)) = pos.course_speed {
            // a compressed position has the wind in its course and speed
            parts.push(word(say, Aprs::Wind { direction: course.into(), kmh }));
        }
        let w = weather(say, comment, wind);
        parts.extend(w.parts);
        comment = w.rest;
    } else if let Some((course, speed)) = pos.course_speed {
        parts.push(word(say, Aprs::Course(course)));
        parts.push(word(say, Aprs::Speed(speed)));
    }
    // "/A=001234" anywhere in the comment: the altitude in feet
    let mut altitude = pos.altitude;
    let mut rest: Vec<u8> = comment.to_vec();
    if let Some(i) = rest.windows(3).position(|w| w == b"/A=")
        && rest.len() >= i + 9
        && let Some(feet) =
            std::str::from_utf8(&rest[i + 3..i + 9]).ok().and_then(|s| s.parse::<i64>().ok())
    {
        altitude.get_or_insert(feet_to_m(feet as f64));
        rest.drain(i..i + 9);
    }
    if let Some(m) = altitude {
        parts.push(word(say, Aprs::Altitude(m)));
    }
    parts.extend(telemetry);
    let mut out = parts.join(", ").into_bytes();
    let rest = rest.trim_ascii();
    if !rest.is_empty() {
        out.extend_from_slice(SEP);
        out.extend_from_slice(rest);
    }
    out
}

/// 50.102 with 2 decimals of the minutes → "50°06.12'N".
fn degrees(v: f64, decimals: usize, plus: char, minus: char) -> String {
    let scale = 10i64.pow(decimals as u32);
    let units = (v.abs() * 60.0 * scale as f64).round() as i64;
    let (d, m) = (units / (60 * scale), units % (60 * scale));
    let side = if v < 0.0 { minus } else { plus };
    format!("{d}°{:02}.{:0decimals$}'{side}", m / scale, m % scale)
}

/// The Maidenhead locator (six characters) of a position.
pub fn locator(lat: f64, lon: f64) -> String {
    let lon = (lon + 180.0).clamp(0.0, 359.9999);
    let lat = (lat + 90.0).clamp(0.0, 179.9999);
    let field = |v: f64, size: f64| (v / size) as u8;
    let (a, b) = (field(lon, 20.0), field(lat, 10.0));
    let (c, d) = (field(lon % 20.0, 2.0), field(lat % 10.0, 1.0));
    let (e, f) = (field(lon % 2.0, 2.0 / 24.0), field(lat % 1.0, 1.0 / 24.0));
    [b'A' + a, b'A' + b, b'0' + c, b'0' + d, b'A' + e, b'A' + f]
        .iter()
        .map(|&b| b as char)
        .collect()
}

/// The name of a common symbol, else "symbol /x".
fn symbol_name(say: Words, table: u8, symbol: u8) -> String {
    let named = match (table == b'/', symbol) {
        (_, b'>') => Some(Symbol::Car),
        (_, b'-') => Some(Symbol::House),
        (_, b'#') => Some(Symbol::Digi),
        (_, b'&') => Some(Symbol::Gateway),
        (_, b'_') => Some(Symbol::WeatherStation),
        (true, b'[') => Some(Symbol::Person),
        (true, b'b') => Some(Symbol::Bicycle),
        (true, b'<') => Some(Symbol::Motorcycle),
        (true, b'k' | b'u') => Some(Symbol::Truck),
        (true, b'v') => Some(Symbol::Van),
        (true, b'R') => Some(Symbol::Camper),
        (true, b'U') => Some(Symbol::Bus),
        (true, b's') => Some(Symbol::Ship),
        (true, b'\'') => Some(Symbol::Aircraft),
        (true, b'X') => Some(Symbol::Helicopter),
        (true, b'O') => Some(Symbol::Balloon),
        (true, b'r') => Some(Symbol::Repeater),
        _ => None,
    };
    match named {
        Some(s) => word(say, Aprs::Named(s)),
        None => word(say, Aprs::Symbol(format!("{}{}", table as char, symbol as char))),
    }
}

fn knots_to_kmh(knots: f64) -> u32 {
    (knots * 1.852).round().max(0.0) as u32
}

fn feet_to_m(feet: f64) -> i32 {
    (feet * 0.3048).round() as i32
}

/// A number of ASCII digits.
fn number(s: &[u8]) -> Option<i64> {
    std::str::from_utf8(s).ok().filter(|s| s.bytes().all(|b| b.is_ascii_digit()))?.parse().ok()
}

////////////////////////////////////////////////////////////////////////////////////////////////////

/// The longest comment of a position report.
pub const MAX_COMMENT: usize = 43;

/// The position report of a station that takes no APRS messages: "!4903.50N/00812.10E-Paxon".
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub lat: f64,
    pub lon: f64,
    /// Table (or overlay) and symbol: "/-" is the house.
    pub symbol: String,
    /// ASCII ([`ascii`]).
    pub comment: String,
}

impl Report {
    /// The information field; None if the symbol is none or the comment does not fit.
    pub fn text(&self) -> Option<String> {
        let &[table, symbol] = self.symbol.as_bytes() else { return None };
        let fits = self.comment.len() <= MAX_COMMENT
            && self.comment.bytes().all(|b| matches!(b, b' '..=b'{' | b'}'));
        if !symbol_table(table) || !symbol.is_ascii_graphic() || !fits {
            return None;
        }
        let part = |v: f64, digits: usize, plus: char, minus: char| {
            let hundredths = (v.abs() * 6000.0).round() as i64;
            let (d, m) = (hundredths / 6000, hundredths % 6000);
            let side = if v < 0.0 { minus } else { plus };
            format!("{d:0digits$}{:02}.{:02}{side}", m / 100, m % 100)
        };
        let (lat, lon) = (part(self.lat, 2, 'N', 'S'), part(self.lon, 3, 'E', 'W'));
        let (table, symbol) = (table as char, symbol as char);
        Some(format!("!{lat}{table}{lon}{symbol}{}", self.comment))
    }

    /// Reads what [`Report::text`] has written.
    pub fn read(text: &str) -> Option<Report> {
        let data = text.strip_prefix('!').filter(|d| d.is_ascii())?;
        let (p, _) = plain_position(data.as_bytes())?;
        let symbol = [p.table, p.symbol].map(char::from).iter().collect();
        Some(Report { lat: p.lat, lon: p.lon, symbol, comment: data[19..].to_string() })
    }

    /// The position as it can be typed in again: "49°03.50'N 8°12.10'E".
    pub fn place(&self) -> String {
        format!("{} {}", degrees(self.lat, 2, 'N', 'S'), degrees(self.lon, 2, 'E', 'W'))
    }
}

/// `s` in ASCII, as APRS programs read comments: umlauts written out, accents left out, "?"
/// for the rest.
pub fn ascii(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let text = match c {
            'ä' => "ae",
            'ö' => "oe",
            'ü' => "ue",
            'Ä' => "Ae",
            'Ö' => "Oe",
            'Ü' => "Ue",
            'ß' => "ss",
            'à' | 'á' | 'â' | 'ã' | 'å' => "a",
            'è' | 'é' | 'ê' | 'ë' => "e",
            'ì' | 'í' | 'î' | 'ï' => "i",
            'ò' | 'ó' | 'ô' | 'õ' | 'ø' => "o",
            'ù' | 'ú' | 'û' => "u",
            'À' | 'Á' | 'Â' | 'Ã' | 'Å' => "A",
            'È' | 'É' | 'Ê' | 'Ë' => "E",
            'Ì' | 'Í' | 'Î' | 'Ï' => "I",
            'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ø' => "O",
            'Ù' | 'Ú' | 'Û' => "U",
            'ç' => "c",
            'Ç' => "C",
            'ñ' => "n",
            'Ñ' => "N",
            '’' | '‘' => "'",
            // ("|" and "~" have a meaning of their own to some TNCs)
            ' '..='{' | '}' => {
                out.push(c);
                continue;
            }
            _ => "?",
        };
        out.push_str(text);
    }
    out
}

/// The latitude and longitude of a place typed in: a locator of 4 to 10 characters (the middle
/// of its square), or coordinates ("49.0583 8.2017", "49,0583, 8,2017", "49°03.50'N 8°12.10'E",
/// "N 49 3 30 E 8 12 6").
pub fn place(text: &str) -> Option<(f64, f64)> {
    let text = text.trim();
    let (lat, lon) = square(text).or_else(|| coordinates(text))?;
    ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)).then_some((lat, lon))
}

/// The middle of the square of a locator.
fn square(text: &str) -> Option<(f64, f64)> {
    let b = text.to_ascii_uppercase().into_bytes();
    if !matches!(b.len(), 4 | 6 | 8 | 10) {
        return None;
    }
    // the first of each pair counts in longitude, twice as wide as the second in latitude
    let (mut lat, mut lon, mut size) = (-90.0, -180.0, 180.0);
    for (i, pair) in b.chunks(2).enumerate() {
        let (first, count) = match i {
            0 => (b'A', 18),
            1 | 3 => (b'0', 10),
            _ => (b'A', 24),
        };
        size /= f64::from(count);
        let step = |c: u8| c.checked_sub(first).filter(|&n| n < count).map(f64::from);
        lon += step(pair[0])? * size * 2.0;
        lat += step(pair[1])? * size;
    }
    Some((lat + size / 2.0, lon + size))
}

/// Two decimal numbers, or two groups of degrees, minutes and seconds with N or S and E or W
/// before or behind them.
fn coordinates(text: &str) -> Option<(f64, f64)> {
    let chars: Vec<char> = text.to_uppercase().chars().collect();
    let digit = |i: usize| chars.get(i).is_some_and(char::is_ascii_digit);
    // a comma is a decimal one between digits, unless there are points
    let comma = !chars.contains(&'.');
    let (mut numbers, mut sides) = (Vec::<f64>::new(), Vec::new());
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            c if c.is_ascii_digit() || (c == '-' && digit(i + 1)) => {
                let mut n = String::from(c);
                i += 1;
                while digit(i) || (digit(i + 1) && (chars[i] == '.' || (comma && chars[i] == ',')))
                {
                    n.push(if chars[i] == ',' { '.' } else { chars[i] });
                    i += 1;
                }
                numbers.push(n.parse().ok()?);
                continue;
            }
            c @ ('N' | 'S' | 'E' | 'W') => sides.push((c, numbers.len())),
            ' ' | ',' | ';' | '/' | '°' | 'º' | '\'' | '′' | '’' | '"' | '″' | '”' => {}
            _ => return None,
        }
        i += 1;
    }
    let &[(first, at), (second, to)] = sides.as_slice() else {
        return match numbers.as_slice() {
            &[lat, lon] if sides.is_empty() => Some((lat, lon)),
            _ => None,
        };
    };
    // the letters stand all before their numbers or all behind them
    let (a, b) = if at == 0 { numbers.split_at(to) } else { numbers.split_at(at) };
    if at != 0 && to != numbers.len() {
        return None;
    }
    let value = |n: &[f64]| {
        let small = n.iter().skip(1).all(|m| (0.0..60.0).contains(m));
        if n.is_empty() || n.len() > 3 || n[0] < 0.0 || !small {
            return None;
        }
        Some(n.iter().rev().fold(0.0, |v, n| v / 60.0 + n))
    };
    let (a, b) = (value(a)?, value(b)?);
    let (a, b) = (
        if first == 'S' || first == 'W' { -a } else { a },
        if second == 'S' || second == 'W' { -b } else { b },
    );
    match (matches!(first, 'N' | 'S'), matches!(second, 'N' | 'S')) {
        (true, false) => Some((a, b)),
        (false, true) => Some((b, a)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(dest: &str, info: &str) -> Option<String> {
        decode(&crate::say::german, dest, info.as_bytes()).map(|b| String::from_utf8(b).unwrap())
    }

    #[test]
    fn places_typed_in() {
        let near = |text: &str, lat: f64, lon: f64| {
            let (a, b) = place(text).unwrap_or_else(|| panic!("{text}"));
            assert!((a - lat).abs() < 1e-3 && (b - lon).abs() < 1e-3, "{text}: {a} {b}");
        };
        near("JN49", 49.5, 9.0);
        near("jn49cb", 49.0625, 8.2083);
        near(" JN49CB14 ", 49.0604, 8.1792);
        near("FE30XW", -49.0625, -72.0417);
        for text in [
            "49.0583 8.2017",
            "49.0583, 8.2017",
            "49.0583,8.2017",
            "49,0583 8,2017",
            "49,0583, 8,2017",
            "49°03.50'N 8°12.10'E",
            "49° 3,498' N; 8° 12,102' E",
            "N 49 3 30 E 8 12 6",
            "8.2017 E 49.0583 N",
        ] {
            near(text, 49.0583, 8.2017);
        }
        near("-49.0583 -72.0292", -49.0583, -72.0292);
        near("49.0583S 72.0292W", -49.0583, -72.0292);
        for text in [
            "",
            "JN",
            "JN4",
            "SN49",
            "JN49CZ",
            "JN49C",
            "49",
            "49,8",
            "91 8",
            "49 181",
            "49 N 8",
            "49 60 N 8 E",
            "49 N 8 N",
            "49 N 8 E 7",
            "49.1.2 8",
            "Berlin",
            "49 8 O",
            "- -",
            "N E",
        ] {
            assert_eq!(place(text), None, "{text}");
        }
    }

    /// What Paxon writes it reads again, and shows in the monitor.
    #[test]
    fn position_report_there_and_back() {
        let report = |lat, lon, symbol: &str, comment: &str| Report {
            lat,
            lon,
            symbol: symbol.into(),
            comment: comment.into(),
        };
        let r = report(49.0583333, 8.2016667, "/-", "Paxon NT");
        let text = r.text().unwrap();
        assert_eq!(text, "!4903.50N/00812.10E-Paxon NT");
        assert_eq!(r.place(), "49°03.50'N 8°12.10'E");
        let back = Report::read(&text).unwrap();
        assert_eq!(back.text().unwrap(), text);
        assert_eq!(
            place(&back.place()).map(|(a, b)| (a as f32, b as f32)),
            Some((49.058334, 8.201667))
        );
        let shown = line("APRS", &text).unwrap();
        assert!(shown.starts_with("Position 49°03.50'N 8°12.10'E (JN49CB), Haus"), "{shown}");
        // minutes that round up to a whole degree; a comment like a course stays
        let r = report(-0.99999, -179.99999, "I&", "088/036");
        assert_eq!(r.text().unwrap(), "!0100.00SI18000.00W&088/036");
        assert_eq!(Report::read("!0100.00SI18000.00W&088/036").unwrap().comment, "088/036");
        // no symbol, too long, not ASCII
        assert_eq!(report(0.0, 0.0, "/", "").text(), None);
        assert_eq!(report(0.0, 0.0, "x-", "").text(), None);
        assert!(report(0.0, 0.0, "/-", &"x".repeat(43)).text().is_some());
        assert_eq!(report(0.0, 0.0, "/-", &"x".repeat(44)).text(), None);
        assert_eq!(report(0.0, 0.0, "/-", "Grüße").text(), None);
        assert_eq!(ascii("Grüße aus Köln, Orléans, 5 €|~"), "Gruesse aus Koeln, Orleans, 5 ???");
        assert_eq!(Report::read("Hallo"), None);
        assert_eq!(Report::read("!"), None);
    }

    #[test]
    fn plain_position_with_course_speed_altitude_and_comment() {
        assert_eq!(
            line("APDR15", "!5006.12N/00840.50E>088/036/A=000394Paxon").as_deref(),
            Some(
                "Position 50°06.12'N 8°40.50'E (JO40IC), Auto, Kurs 88°, 67 km/h, Höhe 120 m \
                 \u{2013} Paxon"
            )
        );
        // with a time, south and west, an unnamed symbol
        assert_eq!(
            line("APRS", "@092345z4903.50S\\07201.75Wx").as_deref(),
            Some("Position (23:45 UTC) 49°03.50'S 72°01.75'W (FE30XW), Symbol \\x")
        );
    }

    #[test]
    fn compressed_position() {
        // the example of the specification: 49°30'N 72°45'W, course 88°, 36.2 knots
        let l = line("APRS", "=/5L!!<*e7>7P[").unwrap();
        assert!(l.starts_with("Position 49°30.00'N 72°45.00'W (FN"), "{l}");
        assert!(l.contains("Kurs 88°, 67 km/h"), "{l}");
        // a digit as overlay is a letter there, and only there
        let l = line("APRS", "=d5L!!<*e7{7P[").unwrap();
        assert!(l.contains("Symbol 3{"), "{l}");
        assert_eq!(line("APRS", "=k5L!!<*e7>7P["), None);
        // a weather station has its wind there
        let l = line("APRS", "=/5L!!<*e7_7P[g005t077").unwrap();
        assert!(l.contains("Wetterstation, Wind 88° 67 km/h, Böen 8 km/h, 25 °C"), "{l}");
        assert_eq!(line("APRS", "!4903.50Nd07201.75W-"), None);
    }

    #[test]
    fn mic_e() {
        // S32UVT: 33°25.64'N, longitude offset 100, west; "(_f": 112°07.74'
        let l = line("S32UVT", "`(_fn\"Oj/]Kenwood").unwrap();
        assert!(l.starts_with("Position 33°25.64'N 112°07.74'W (DM33"), "{l}");
        assert!(l.contains("Kurs 251°, 37 km/h"), "{l}");
        assert!(l.ends_with("\u{2013} Kenwood"), "{l}");
        assert_eq!(line("APRS", "`(_fn\"Oj/"), None);
    }

    #[test]
    fn messages_acks_and_bulletins() {
        assert_eq!(
            line("APRS", ":DG1FAZ   :Hallo Ulf{12").as_deref(),
            Some("Nachricht an DG1FAZ (Nr. 12) \u{2013} Hallo Ulf")
        );
        assert_eq!(
            line("APRS", ":DG1FAZ-3 :ack12").as_deref(),
            Some("Bestätigung an DG1FAZ-3 für Nr. 12")
        );
        assert_eq!(
            line("APRS", ":BLN1     :Treffen am Samstag").as_deref(),
            Some("Rundspruch 1 \u{2013} Treffen am Samstag")
        );
        assert_eq!(line("APRS", ":kurz:x"), None);
        // with an acknowledgement of the other station's message, and the answer to that
        for (info, shown) in [
            ("Hallo{12}34", "Nachricht an DG1FAZ (Nr. 12, bestätigt Nr. 34) \u{2013} Hallo"),
            ("Hallo{12}", "Nachricht an DG1FAZ (Nr. 12) \u{2013} Hallo"),
            ("Hallo{84\r", "Nachricht an DG1FAZ (Nr. 84) \u{2013} Hallo"),
            ("ack12}34", "Bestätigung an DG1FAZ für Nr. 12"),
            ("rej12", "Ablehnung an DG1FAZ für Nr. 12"),
            // text that only looks like it
            ("rejected your idea", "Nachricht an DG1FAZ \u{2013} rejected your idea"),
            ("ack", "Nachricht an DG1FAZ \u{2013} ack"),
            ("siehe {xyz} oben", "Nachricht an DG1FAZ \u{2013} siehe {xyz} oben"),
            ("a{123456", "Nachricht an DG1FAZ \u{2013} a{123456"),
        ] {
            assert_eq!(line("APRS", &format!(":DG1FAZ   :{info}")).as_deref(), Some(shown));
        }
    }

    #[test]
    fn objects_items_status_weather_third_party() {
        let o = line("APRS", ";LEADER   *092345z4903.50N/07201.75W>Rally").unwrap();
        assert!(o.starts_with("Objekt LEADER 49°03.50'N"), "{o}");
        let k = line("APRS", ";LEADER   _092345z4903.50N/07201.75W>").unwrap();
        assert!(k.starts_with("Objekt LEADER gelöscht"), "{k}");
        let i = line("APRS", ")AID#2!4903.50N/07201.75WA").unwrap();
        assert!(i.starts_with("Objekt AID#2 "), "{i}");
        assert_eq!(line("APRS", ">Net Control").as_deref(), Some("Status \u{2013} Net Control"));
        let w = line("APRS", "!4903.50N/07201.75W_220/004g005t077r001h50b10132").unwrap();
        assert!(w.contains("Wetterstation, Wind 220° 6 km/h, Böen 8 km/h, 25 °C"), "{w}");
        assert!(w.contains("Luftfeuchte 50 %, Luftdruck 1013,2 hPa"), "{w}");
        let p = line("APRS", "_10090556c220s004g005t077").unwrap();
        assert!(p.starts_with("Wetter, Wind 220° 6 km/h"), "{p}");
        // `s` after the wind is the snowfall in inches
        let w = line("APRS", "!4903.50N/07201.75W_220/004g005t030s012").unwrap();
        assert!(w.contains("Wind 220° 6 km/h"), "{w}");
        assert!(w.ends_with("Schnee 30,5 cm in 24 h"), "{w}");
        let p = line("APRS", "_10090556c220s004g005t030s1.5").unwrap();
        assert!(p.contains("Wind 220° 6 km/h"), "{p}");
        assert!(p.ends_with("Schnee 3,8 cm in 24 h"), "{p}");
        let p = line("APRS", "_10090556c...s...g005t030s...").unwrap();
        assert_eq!(p, "Wetter, Böen 8 km/h, -1 °C");
        let t = line("APRS", "}DB0ABC>APRS,TCPIP*:>Gateway").unwrap();
        assert_eq!(t, "weitergeleitet von DB0ABC \u{2013} Status \u{2013} Gateway");
    }

    #[test]
    fn dao_adds_decimals() {
        let at = |info: &str| line("APRS", info).unwrap();
        let l = at("!5006.12N/00840.50E>Hallo !W23!");
        assert_eq!(l, "Position 50°06.122'N 8°40.503'E (JO40IC), Auto \u{2013} Hallo");
        let l = at("!5006.12S/00840.50W>!wAb!Hallo");
        assert!(l.starts_with("Position 50°06.1235'S 8°40.5071'W"), "{l}");
        assert!(l.ends_with("Auto \u{2013} Hallo"), "{l}");
        // on the equator the side still counts
        assert!(at("!0000.00S/00000.00W>!W55!").starts_with("Position 0°00.005'S 0°00.005'W"));
        // only the datum; another datum is not converted and stays to read
        assert!(at("!5006.12N/00840.50E>!W  !").ends_with("8°40.50'E (JO40IC), Auto"));
        assert!(at("!5006.12N/00840.50E>!N23!").ends_with("(JO40IC), Auto \u{2013} !N23!"));
        assert!(at("!5006.12N/00840.50E>ab!cde!").ends_with("\u{2013} ab!cde!"));
        // a compressed position is as exact already
        assert!(at("=/5L!!<*e7>7P[!w!!!").starts_with("Position 49°30.00'N 72°45.00'W"));
        // behind weather
        let l = at("!4903.50N/07201.75W_220/004g005t077!W12!");
        assert!(l.contains("49°03.501'N 72°01.752'W") && l.ends_with("25 °C"), "{l}");
    }

    #[test]
    fn mic_e_status_and_radio() {
        let at = |dest: &str, text: &str| line(dest, &format!("`(_fn\"Oj/{text}")).unwrap();
        for (dest, status) in [
            // the examples of the specification: standard, custom, emergency
            ("S32UVT", ", auf dem Rückweg, "),
            ("F2DUVT", ", eigener Status 2, "),
            ("234UVT", ", NOTFALL, "),
            ("SSSUVT", ", außer Dienst, "),
            ("SS2UVT", ", unterwegs, "),
            ("S3SUVT", ", im Dienst, "),
            ("3SSUVT", ", im Einsatz, "),
            ("3S2UVT", ", Sonderfall, "),
            ("33RUVT", ", dringend, "),
            ("KAAUVT", ", eigener Status 0, "),
        ] {
            let l = at(dest, "");
            assert!(l.contains(status), "{dest}: {l}");
        }
        // standard and custom mixed
        assert!(at("SA2UVT", "").contains(", Symbol /j, Kurs"));
        for (text, radio, shown) in [
            ("`Hallo_3", "Yaesu FT5D", "Hallo"),
            ("`Hallo_ ", "Yaesu VX-8", "Hallo"),
            ("`Hallo_%\r", "Yaesu FTM-400DR", "Hallo"),
            (">Hallo^", "Kenwood TH-D74", "Hallo"),
            ("]Hallo", "Kenwood TM-D700", "Hallo"),
            ("'Hallo|3", "Byonics TinyTrack3", "Hallo"),
        ] {
            let l = at("S32UVT", text);
            assert!(l.contains(radio) && l.ends_with(&format!("\u{2013} {shown}")), "{l}");
        }
        assert!(at("S32UVT", "`Bis bald :)").ends_with("\u{2013} Bis bald :)"));
        // altitude (61 m), telemetry and decimals before the name of the radio
        let l = at("S32UVT", "`\"4T}Hallo|!!!\"|!W12!_3");
        assert!(l.starts_with("Position 33°25.641'N 112°07.742'W"), "{l}");
        assert!(
            l.ends_with(
                "Yaesu FT5D, Kurs 251°, 37 km/h, Höhe 61 m, Telemetrie 0: 1 \u{2013} Hallo"
            ),
            "{l}"
        );
    }

    #[test]
    fn power_antenna_and_range() {
        let at = |text: &str| {
            let l = line("APRS", &format!("!5006.12N/00840.50E#{text}")).unwrap();
            l.split_once("Digipeater").unwrap().1.to_string()
        };
        // the example of the specification: 7.9 miles
        assert_eq!(at("PHG5132"), ", 25 W, Antenne 6 m, 3 dBi, Richtung 90°, Reichweite 13 km");
        assert_eq!(
            at("PHG5130/A=000394 DB0ABC"),
            ", 25 W, Antenne 6 m, 3 dBi, Reichweite 13 km, Höhe 120 m \u{2013} DB0ABC"
        );
        // with the beacons per hour
        assert!(at("PHG72604/Hallo").ends_with("Reichweite 25 km \u{2013} Hallo"));
        assert_eq!(at("PHG0000"), ", 0 W, Antenne 3 m, 0 dBi");
        assert_eq!(at("RNG0050 Hallo"), ", Reichweite 80 km \u{2013} Hallo");
        for text in ["PHG51", "PHGabcd", "PHG5139", "RNG00", "RNG005x"] {
            assert_eq!(at(text), format!(" \u{2013} {text}"));
        }
    }

    #[test]
    fn telemetry_in_reports_and_comments() {
        let at = |info: &str| line("APRS", info).unwrap();
        assert_eq!(
            at("T#005,199,000,255,073,123,01101001Hallo"),
            "Telemetrie 005: 199 0 255 73 123, Bits 01101001 \u{2013} Hallo"
        );
        assert_eq!(
            at("T#MIC199,000,255,073,123,01101001").split(',').next().unwrap(),
            "Telemetrie MIC: 199 0 255 73 123"
        );
        assert_eq!(
            at("T#151,45.7,2.3,190.0,91.0,-7.3,00001100"),
            "Telemetrie 151: 45.7 2.3 190 91 -7.3, Bits 00001100"
        );
        assert_eq!(at("T#1,12"), "Telemetrie 1: 12");
        for info in ["Test", "T#", "T#1", "T#1,", "T#abc,1", "T#1,x", "T#1,1.2.3"] {
            assert_eq!(line("APRS", info), None, "{info}");
        }
        // the examples of the specification
        let l = at("!5006.12N/00840.50E>Hallo|ss1122334455!\"|");
        assert!(
            l.ends_with(
                "Auto, Telemetrie 7544: 1472 1564 1656 1748 1840, Bits 10000000 \u{2013} Hallo"
            ),
            "{l}"
        );
        assert!(at("!5006.12N/00840.50E>|!!!!|").ends_with("Auto, Telemetrie 0: 0"));
        for text in ["|ss|", "|ss1|", "a|b", "|ss11| Hallo", "|s s1|"] {
            assert!(at(&format!("!5006.12N/00840.50E>{text}")).ends_with(text), "{text}");
        }
        assert_eq!(
            at(":N0QBF-11 :UNIT.v/100,deg.F"),
            "Telemetrie-Angaben von N0QBF-11 \u{2013} UNIT.v/100,deg.F"
        );
    }

    #[test]
    fn nmea_sentences() {
        let at = |info: &str| line("GPSLK", info);
        assert_eq!(
            at("$GPGGA,102705,5157.9762,N,00029.3256,W,1,04,2.0,75.7,M,47.6,M,,*62").as_deref(),
            Some("Position (10:27:05 UTC) 51°57.9762'N 0°29.3256'W (IO91SX), Höhe 76 m")
        );
        assert_eq!(
            at("$GPGLL,2554.459,N,08020.187,W,154027.281,A").as_deref(),
            Some("Position (15:40:27 UTC) 25°54.459'N 80°20.187'W (EL95TV)")
        );
        // (the checksum of the example in the specification is not that of the sentence)
        assert_eq!(
            at("$GPRMC,063909,A,3349.4302,N,11700.3721,W,43.022,89.3,291099,13.6,E\r").as_deref(),
            Some("Position (06:39:09 UTC) 33°49.4302'N 117°00.3721'W (DM13LT), Kurs 89°, 80 km/h")
        );
        assert_eq!(
            at("$GNVTG,318.7,T,,M,35.1,N,65.0,K").as_deref(),
            Some("GPS, Kurs 319°, 65 km/h")
        );
        assert_eq!(
            at("$GPWPL,4917.16,N,12310.64,W,ZIEL").as_deref(),
            Some("Wegpunkt ZIEL 49°17.16'N 123°10.64'W (CN89JG)")
        );
        for info in [
            // no fix, damaged, no sentence
            "$GPGGA,102705,,,,,0,00,,,M,,M,,",
            "$GPRMC,063909,V,3349.4302,N,11700.3721,W,,,291099,,",
            "$GPGGA,102705,5157.9762,N,00029.3256,W,1,04,2.0,75.7,M,47.6,M,,*63",
            "$GPGGA,102705,5157.9762,N,00029.3256,W,1*6",
            "$GPRMC,063909,A,9949.4302,N,11700.3721,W,43.022,89.3,291099,13.6,E",
            "$GPRMC,063909,A,3369.4302,N,11700.3721,W,43.022,89.3,291099,13.6,E",
            "$GPXYZ,1",
            "$ULTW0000",
            "$",
            "$5 bitte",
        ] {
            assert_eq!(at(info), None, "{info}");
        }
    }

    #[test]
    fn status_with_a_time() {
        let at = |info: &str| line("APRS", info).unwrap();
        assert_eq!(at(">092345zNet Control"), "Status (23:45 UTC) \u{2013} Net Control");
        assert_eq!(at(">092345z"), "Status (23:45 UTC)");
        // another time does not belong here: text
        assert_eq!(at(">123456/A"), "Status \u{2013} 123456/A");
    }

    /// Damaged and random fields never panic.
    #[test]
    fn random_fields() {
        let samples: [&[u8]; 9] = [
            b"!5006.12N/00840.50E>PHG72604/Hallo|ss1122334455!\"|!wAb!",
            b"=/5L!!<*e7>7P[RNG0050!W12!",
            b"`(_fn\"Oj/`\"4T}Hallo|!!!!|!W12!_3",
            b"T#005,199,000,255,073,123,01101001Hallo",
            b"$GPGGA,102705,5157.9762,N,00029.3256,W,1,04,2.0,75.7,M,47.6,M,,*62",
            b"$GPVTG,318.7,T,,M,35.1,N,65.0,K*69",
            b"$GPWPL,4917.16,N,12310.64,W,ZIEL",
            b">092345zNet",
            b":N0QBF-11 :PARM.a,b",
        ];
        let mut n = 1u32;
        let mut random = |below: usize| {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (n >> 8) as usize % below
        };
        for round in 0..20_000 {
            let mut info = samples[round % samples.len()].to_vec();
            for _ in 0..random(4) {
                let i = random(info.len());
                info[i] = random(256) as u8;
            }
            if random(3) == 0 {
                info.truncate(random(info.len() + 1));
            }
            for dest in ["APRS", "S32UVT", "\u{e9}23456"] {
                decode(&crate::say::german, dest, &info);
            }
        }
    }

    #[test]
    fn what_is_not_aprs_stays_as_it_came() {
        for info in ["Hallo", "!Hallo", "=", "@0923", "!4903.50X/07201.75W-", "`", ";kurz", ""] {
            assert_eq!(line("APRS", info), None, "{info:?}");
        }
    }

    #[test]
    fn locators() {
        assert_eq!(locator(50.102, 8.675), "JO40IC");
        assert_eq!(locator(-34.9, 138.6), "PF95HC");
    }
}
