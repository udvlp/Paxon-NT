//! The answers to the password prompts of BayCom, DieBox, Winlink and the other mailboxes.

use super::*;

/// Length of the random string the BayCom answer hides in.
const BAYCOM_NOISE: usize = 67;

/// The characters of `password` at the 1-based `positions` (up to five, a 0
/// ends them), hidden at a random place in a random string of characters of the password and a
/// few others. Err if a position lies beyond the password. `random(n)` gives 0..n.
pub fn baycom_answer(
    positions: &[usize],
    password: &str,
    random: &mut dyn FnMut(usize) -> usize,
) -> Result<String, PasswordError> {
    // five positions at most (ZI: array[0..4])
    if positions.len() > 5 {
        return Err(PasswordError::TooManyPositions);
    }
    let pwd: Vec<char> = password.chars().collect();
    let mut answer = String::new();
    for &p in positions {
        if p == 0 {
            break;
        }
        let Some(&c) = pwd.get(p - 1) else {
            return Err(PasswordError::TooShort);
        };
        answer.push(c);
    }
    // the characters of the password and a few others, in a random order
    let mut charset: Vec<char> = Vec::new();
    for &c in &pwd {
        if !charset.contains(&c) {
            charset.push(c);
        }
    }
    let mut others: Vec<char> =
        (33u8..=126).map(char::from).filter(|c| !charset.contains(c)).collect();
    let keep = charset.len() / 3 + 2;
    while others.len() > keep {
        let i = random(others.len());
        others.remove(i);
    }
    charset.extend(others);
    let noise: Vec<char> = (0..BAYCOM_NOISE).map(|_| charset[random(charset.len())]).collect();
    let at = random(BAYCOM_NOISE) + 1;
    let mut out: String = noise[..at].iter().collect();
    out.push_str(&answer);
    out.extend(&noise[at..]);
    Ok(out)
}

/// The characters of `password` at the 1-based `positions` and as many random letters and digits,
/// all in a random order, as Winlink takes them. Err if a position lies beyond the password.
/// `random(n)` gives 0..n.
pub fn winlink_answer(
    positions: [usize; 3],
    password: &str,
    random: &mut dyn FnMut(usize) -> usize,
) -> Result<String, PasswordError> {
    let pwd: Vec<char> = password.chars().collect();
    let mut answer = Vec::new();
    for p in positions {
        let c = p.checked_sub(1).and_then(|i| pwd.get(i));
        answer.push(*c.ok_or(PasswordError::TooShort)?);
    }
    // only letters of a case the password has: others would show that they are not of it
    let upper = pwd.iter().any(char::is_ascii_uppercase);
    let lower = pwd.iter().any(char::is_ascii_lowercase);
    let noise: Vec<char> = ('0'..='9')
        .chain(('A'..='Z').filter(|_| upper || !lower))
        .chain(('a'..='z').filter(|_| lower))
        .collect();
    for _ in positions {
        answer.push(noise[random(noise.len())]);
    }
    for i in (1..answer.len()).rev() {
        answer.swap(i, random(i + 1));
    }
    Ok(answer.into_iter().collect())
}

/// 0..n from the system's random source.
pub fn os_random(n: usize) -> usize {
    let mut b = [0u8; 8];
    if getrandom::fill(&mut b).is_err() {
        // no random source: the answer is still right, only less hidden
        let t = portable::time::SystemTime::now()
            .duration_since(portable::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        b[..4].copy_from_slice(&t.to_le_bytes());
    }
    (u64::from_le_bytes(b) % n.max(1) as u64) as usize
}

/// The answer to a password prompt: the password stored for the station and
/// the own call (its SSID dropped), of the kind asked for, else of the other kind; BayCom, MD5
/// or Winlink as the prompt says. None without password; Err: the prompt does not fit the
/// password.
pub fn password_answer(
    db: &StationDatabase,
    prompt: &PasswordPrompt,
    kind: PasswordKind,
    info: &ConnectionInfo,
    random: &mut dyn FnMut(usize) -> usize,
) -> Result<Option<String>, PasswordError> {
    let method = match prompt {
        PasswordPrompt::Baycom(_) => PasswordMethod::Baycom,
        PasswordPrompt::Md5(_) => PasswordMethod::Md5,
        PasswordPrompt::Winlink(_) => PasswordMethod::Winlink,
    };
    let kinds = match kind {
        PasswordKind::User => [stationdb::PasswordKind::User, stationdb::PasswordKind::Sysop],
        PasswordKind::Sysop => [stationdb::PasswordKind::Sysop, stationdb::PasswordKind::User],
    };
    let pwd = kinds
        .iter()
        .map(|&k| {
            db.password(&info.call, &info.my_call, k, method)
                .chars()
                .filter(|&c| c != '\r' && c != '\n')
                .collect::<String>()
        })
        .find(|p| !p.is_empty());
    let Some(pwd) = pwd else { return Ok(None) };
    match prompt {
        PasswordPrompt::Baycom(pos) => baycom_answer(pos, &pwd, random).map(Some),
        PasswordPrompt::Md5(challenge) => {
            Ok(Some(services::remote::md5_hex(&format!("{challenge}{pwd}"))))
        }
        PasswordPrompt::Winlink(pos) => winlink_answer(*pos, &pwd, random).map(Some),
    }
}

/// The length of a DieBox password table.
const DIEBOX_TABLE: usize = 1620;

/// "Login: DD.MM.YY HH:MM" in a line of a DieBox: day, month, year, hour, minute of its last
/// occurrence.
pub fn parse_diebox_login(line: &[u8]) -> Option<[i64; 5]> {
    const KEY: &[u8] = b"Login: ";
    let num = |d: &[u8]| -> Option<i64> {
        d.iter().all(u8::is_ascii_digit).then(|| i64::from((d[0] - b'0') * 10 + (d[1] - b'0')))
    };
    (0..line.len()).rev().filter(|&i| line[i..].starts_with(KEY)).find_map(|i| {
        let t = line.get(i + KEY.len()..i + KEY.len() + 14)?;
        if t[2] != b'.' || t[5] != b'.' || t[8] != b' ' || t[11] != b':' {
            return None;
        }
        Some([num(&t[0..2])?, num(&t[3..5])?, num(&t[6..8])?, num(&t[9..11])?, num(&t[12..14])?])
    })
}

/// The five characters of the DieBox answer for a login at `time` (day, month, year, hour,
/// minute) from the password table `pwd` (1620 letters and digits).
pub fn diebox_characters(pwd: &[u8], time: [i64; 5]) -> [u8; 5] {
    let n = DIEBOX_TABLE as i64;
    let [day, month, year, hour, minute] = time;
    let year = year % 100;
    // five factors: the first digits 1..9 of the table from a place given by the minute
    let mut mul = [3i64, 5, 7, 9, 11];
    let start = (minute + 1) * n / 60;
    let mut i = 0;
    for j in start - 1..=n * 5 - 2 + start {
        let c = pwd[j.rem_euclid(n) as usize];
        if (b'1'..=b'9').contains(&c) {
            mul[i] = i64::from(c - b'0');
            i += 1;
            if i > 4 {
                break;
            }
        }
    }
    let y2 = year * year;
    let pos = [
        hour * mul[0]
            + minute * mul[1]
            + day * mul[2]
            + month * mul[3]
            + y2 * mul[4]
            + mul[2] * mul[3],
        hour * mul[1]
            + minute * mul[3]
            + day * mul[0]
            + month * mul[4]
            + y2 * mul[2]
            + mul[0] * mul[4],
        hour * mul[2]
            + minute * mul[0]
            + day * mul[4]
            + month * mul[1]
            + y2 * mul[3]
            + mul[1] * mul[2],
        hour * mul[3]
            + minute * mul[4]
            + day * mul[1]
            + month * mul[2]
            + y2 * mul[0]
            + mul[3] * mul[4],
        hour * mul[4]
            + minute * mul[2]
            + day * mul[3]
            + month * mul[0]
            + y2 * mul[1]
            + mul[0] * mul[2],
    ];
    pos.map(|p| {
        let p = if p > n { p % n + 1 } else { p };
        pwd[(p - 1) as usize]
    })
}

/// PasswordDieBox: a login line of a DieBox is answered with "PRIV" and the characters of the
/// password table stored for the station and the own call, hidden in 67 characters of the
/// table, for each kind of password that has one. Without a login line, the next lines are
/// looked at as long as the station has a user password of this kind.
pub fn diebox_login_answer(
    db: &StationDatabase,
    line: &[u8],
    info: &ConnectionInfo,
    random: &mut dyn FnMut(usize) -> usize,
) -> paxcore::DieboxLogin {
    let mut r = paxcore::DieboxLogin::default();
    let password = |kind| db.password(&info.call, &info.my_call, kind, PasswordMethod::Diebox);
    let Some(time) = parse_diebox_login(line) else {
        r.done = password(stationdb::PasswordKind::User).is_empty();
        return r;
    };
    r.done = true;
    let mut last: Option<(Vec<u8>, Vec<u8>, usize)> = None;
    for kind in stationdb::PasswordKind::ALL {
        let table = password(kind);
        if table.is_empty() {
            continue;
        }
        let pwd: Vec<u8> = table.bytes().filter(u8::is_ascii_alphanumeric).collect();
        if pwd.len() != DIEBOX_TABLE {
            r.messages.push(i18n::tr!(i18n::connection::NOT_LENGTH1620).to_string());
            continue;
        }
        // the same table again keeps the random text and its place
        let (noise, at) = match last.take() {
            Some((p, noise, at)) if p == pwd => (noise, at),
            _ => {
                let noise: Vec<u8> = (0..BAYCOM_NOISE).map(|_| pwd[random(DIEBOX_TABLE)]).collect();
                (noise, random(BAYCOM_NOISE))
            }
        };
        let mut t = noise[..at].to_vec();
        t.extend_from_slice(&diebox_characters(&pwd, time));
        t.extend_from_slice(&noise[at..]);
        r.responses.push(format!("PRIV {}", String::from_utf8_lossy(&t)));
        last = Some((pwd, noise, at));
    }
    r
}
