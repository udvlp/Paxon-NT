//! One station of the database and its values.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use paxtypes::{
    Announcement, IncomingConnect, Signal, SoundEvent, StationType, TextKind, strip_ssid,
};

/// Kind of a password.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PasswordKind {
    User,
    Sysop,
}

impl PasswordKind {
    pub const ALL: [PasswordKind; 2] = [PasswordKind::User, PasswordKind::Sysop];

    /// Character in the stream name.
    pub fn id(self) -> char {
        match self {
            PasswordKind::User => 'U',
            PasswordKind::Sysop => 'S',
        }
    }

    pub fn from_id(c: char) -> Option<PasswordKind> {
        PasswordKind::ALL.into_iter().find(|k| k.id() == c)
    }
}

/// How the password answers the prompt of the station.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PasswordMethod {
    /// Five positions from the password ("DB0XYZ> 3 7 1 12 5").
    Baycom,
    /// MD5 of challenge and password ("DB0XYZ> \[1234567890\]").
    Md5,
    /// DieBox: a table of 1620 characters.
    Diebox,
    /// Winlink at an RMS gateway: three positions from the password ("Login \[718\]:"). A window
    /// or core of before does not know it (`paxcore::knows::WINLINK_PASSWORDS`).
    Winlink,
}

impl PasswordMethod {
    pub const ALL: [PasswordMethod; 4] = [
        PasswordMethod::Baycom,
        PasswordMethod::Md5,
        PasswordMethod::Diebox,
        PasswordMethod::Winlink,
    ];

    /// Character in the stream name.
    pub fn id(self) -> char {
        match self {
            PasswordMethod::Baycom => 'B',
            PasswordMethod::Md5 => 'M',
            PasswordMethod::Diebox => 'D',
            PasswordMethod::Winlink => 'W',
        }
    }

    pub fn from_id(c: char) -> Option<PasswordMethod> {
        PasswordMethod::ALL.into_iter().find(|m| m.id() == c)
    }

    /// Text of the method.
    pub fn text(self) -> &'static str {
        match self {
            PasswordMethod::Baycom => "BayCom",
            PasswordMethod::Md5 => "MD5",
            PasswordMethod::Diebox => "DieBox",
            PasswordMethod::Winlink => "Winlink",
        }
    }
}

/// Key of a password: own callsign (case-insensitive, as the storage names), kind, method.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PasswordKey {
    pub my_call: String,
    pub kind: PasswordKind,
    pub method: PasswordMethod,
}

impl PasswordKey {
    pub fn new(my_call: &str, kind: PasswordKind, method: PasswordMethod) -> PasswordKey {
        PasswordKey { my_call: my_call.to_string(), kind, method }
    }

    /// Stream name in the legacy file: `P` + kind + method + own call.
    pub fn stream_name(&self) -> String {
        format!("P{}{}{}", self.kind.id(), self.method.id(), self.my_call)
    }

    /// Parses a stream name. `None` for names shorter than four characters, without `P` or with
    /// unknown kind or method characters.
    pub fn from_stream_name(name: &str) -> Option<PasswordKey> {
        let mut chars = name.chars();
        if chars.next()? != 'P' {
            return None;
        }
        let kind = PasswordKind::from_id(chars.next()?)?;
        let method = PasswordMethod::from_id(chars.next()?)?;
        let my_call: String = chars.collect();
        if my_call.is_empty() {
            return None;
        }
        Some(PasswordKey { my_call, kind, method })
    }

    /// Same password slot (stream names compared without case).
    pub fn matches(&self, other: &PasswordKey) -> bool {
        self.kind == other.kind
            && self.method == other.method
            && self.my_call.to_uppercase() == other.my_call.to_uppercase()
    }
}

/// A stored password: plain text (decided in the review 12/2026).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Password {
    #[serde(flatten)]
    pub key: PasswordKey,
    pub value: String,
}

/// Sound of one event for the station (stream `S` + two-digit event ID); undefined means
/// "global". Signal and announcement are stored as their numbers (0 to 3), as in the legacy
/// file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoundSetting {
    #[serde(with = "as_number")]
    pub signal: Signal,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub wav_file: String,
    #[serde(with = "as_number")]
    pub announcement: Announcement,
}

/// Signal and announcement as the numbers they are stored as; a number out of range is
/// undefined.
mod as_number {
    use paxtypes::{Announcement, Signal};
    use serde::{Deserialize, Deserializer, Serializer};

    pub trait Numbered: Sized {
        fn number(&self) -> u8;
        fn from_number(n: i64) -> Self;
    }

    impl Numbered for Signal {
        fn number(&self) -> u8 {
            Signal::number(*self)
        }
        fn from_number(n: i64) -> Self {
            Signal::from_number(n)
        }
    }

    impl Numbered for Announcement {
        fn number(&self) -> u8 {
            Announcement::number(*self)
        }
        fn from_number(n: i64) -> Self {
            Announcement::from_number(n)
        }
    }

    pub fn serialize<T: Numbered, S: Serializer>(v: &T, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u8(v.number())
    }

    pub fn deserialize<'de, T: Numbered, D: Deserializer<'de>>(d: D) -> Result<T, D::Error> {
        Ok(T::from_number(i64::deserialize(d)?))
    }
}

/// Text of one kind for the station (stream `X` + two-digit text ID: 0 greeting, 1 farewell,
/// 2 info, 3 news, 4..13 text blocks 1..0, 14 greeting while no window is connected).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextSetting {
    /// The global text is sent before this one.
    pub default_before: bool,
    pub text: String,
}

impl Default for TextSetting {
    /// The text setting without a stored text.
    fn default() -> TextSetting {
        TextSetting { default_before: true, text: String::new() }
    }
}

/// Maximum length of the notes as the dialog stores them.
pub const MAX_NOTES_CHARS: usize = 16384;

/// One station.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Callsign in upper case, with SSID if the entry is for one SSID only.
    pub call: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, rename = "type", skip_serializing_if = "is_default")]
    pub station_type: StationType,
    /// The station's own handling of incoming connects ("Firewall"); none: the global setting.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "own_incoming")]
    pub incoming_connect: Option<IncomingConnect>,
    /// The language of the program's texts to the station (greeting, answers of the remote
    /// commands), a code as in `general.language` ("DE"); empty: that of the program.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub language: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passwords: Vec<Password>,
    /// By event ID.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sounds: BTreeMap<u8, SoundSetting>,
    /// By text ID.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub texts: BTreeMap<u8, TextSetting>,
    /// Remote command permissions in stored order: command, allowed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remote_commands: Vec<(String, bool)>,
    /// Streams of the legacy file this version does not understand, kept byte for byte so that
    /// an export gives them back.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "hex_map")]
    pub extra: BTreeMap<String, Vec<u8>>,
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

impl Entry {
    pub fn new(call: &str) -> Entry {
        Entry { call: normalize_call(call), ..Entry::default() }
    }

    /// The revision of a station as a window has it (None: it has none): the same for the
    /// same entry everywhere (FNV-1a over its JSON, the lower 53 bits; 0 only for none). A
    /// window changes a station from a revision; the core refuses if the station has
    /// changed since.
    pub fn revision_of(entry: Option<&Entry>) -> u64 {
        let Some(e) = entry else { return 0 };
        let json = serde_json::to_string(e).unwrap_or_default();
        let h = json.bytes().fold(0xcbf2_9ce4_8422_2325, |h: u64, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
        (h & ((1 << 53) - 1)).max(1)
    }

    /// Takes from `other` (an entry of the same station) what this one does not have: the
    /// texts that are empty here, the type and the incoming connects where they are the
    /// default, and the passwords, sounds, texts, remote commands and unknown streams of
    /// slots, events, IDs, commands and names this one has none of. The callsign stays.
    pub fn fill_from(&mut self, other: Entry) {
        let Entry {
            call: _,
            name,
            station_type,
            incoming_connect,
            language,
            notes,
            passwords,
            sounds,
            texts,
            remote_commands,
            extra,
        } = other;
        if self.name.is_empty() {
            self.name = name;
        }
        if self.notes.is_empty() {
            self.notes = notes;
        }
        if self.station_type == StationType::default() {
            self.station_type = station_type;
        }
        if self.incoming_connect.is_none() {
            self.incoming_connect = incoming_connect;
        }
        if self.language.is_empty() {
            self.language = language;
        }
        for p in passwords {
            if !self.passwords.iter().any(|q| q.key.matches(&p.key)) {
                self.passwords.push(p);
            }
        }
        for (id, s) in sounds {
            self.sounds.entry(id).or_insert(s);
        }
        for (id, t) in texts {
            self.texts.entry(id).or_insert(t);
        }
        for (command, allowed) in remote_commands {
            if !self.remote_commands.iter().any(|(c, _)| c.eq_ignore_ascii_case(&command)) {
                self.remote_commands.push((command, allowed));
            }
        }
        for (name, data) in extra {
            if !self.extra.keys().any(|n| n.eq_ignore_ascii_case(&name)) {
                self.extra.insert(name, data);
            }
        }
    }

    /// Takes the passwords of Winlink out, which a window of before does not know.
    pub fn take_winlink_passwords(&mut self) -> Vec<Password> {
        let winlink = |p: &mut Password| p.key.method == PasswordMethod::Winlink;
        self.passwords.extract_if(.., winlink).collect()
    }

    /// Whether this entry is of the revision `base` for a window of before, which does not know
    /// the language, the passwords of Winlink or both; then `changed`, what that window made of
    /// it, gets back what the window does not know.
    pub fn complete_older(&self, base: u64, changed: Option<&mut Entry>) -> bool {
        for (language, winlink) in [(true, false), (false, true), (true, true)] {
            let mut plain = self.clone();
            if language {
                plain.language.clear();
            }
            let passwords = if winlink { plain.take_winlink_passwords() } else { Vec::new() };
            if Entry::revision_of(Some(&plain)) != base {
                continue;
            }
            if let Some(changed) = changed {
                if language {
                    changed.language = self.language.clone();
                }
                changed.passwords.extend(passwords);
            }
            return true;
        }
        false
    }

    /// Password for own call, kind and method; empty if none.
    pub fn password(&self, my_call: &str, kind: PasswordKind, method: PasswordMethod) -> &str {
        let key = PasswordKey::new(my_call, kind, method);
        self.passwords.iter().find(|p| p.key.matches(&key)).map_or("", |p| p.value.as_str())
    }

    /// Stores a password; an existing one of the same slot is replaced.
    pub fn set_password(&mut self, key: PasswordKey, value: &str) {
        match self.passwords.iter_mut().find(|p| p.key.matches(&key)) {
            Some(p) => {
                p.key = key;
                p.value = value.to_string();
            }
            None => self.passwords.push(Password { key, value: value.to_string() }),
        }
    }

    /// Removes a password; `true` if there was one.
    pub fn delete_password(&mut self, key: &PasswordKey) -> bool {
        let before = self.passwords.len();
        self.passwords.retain(|p| !p.key.matches(key));
        self.passwords.len() != before
    }

    /// Edit in the password dialog: the new password is stored first, the old one is removed
    /// only if it lived under another key.
    pub fn replace_password(&mut self, old: Option<&PasswordKey>, new: PasswordKey, value: &str) {
        let moved = old.filter(|o| !o.matches(&new)).cloned();
        self.set_password(new, value);
        if let Some(old) = moved {
            self.delete_password(&old);
        }
    }

    /// Passwords sorted by stream name.
    pub fn passwords_sorted(&self) -> Vec<&Password> {
        let mut list: Vec<&Password> = self.passwords.iter().collect();
        list.sort_by_key(|p| p.key.stream_name().to_uppercase());
        list
    }

    /// Sound of an event; `None` if the station has none.
    pub fn sound(&self, event: SoundEvent) -> Option<&SoundSetting> {
        self.sounds.get(&event.id())
    }

    pub fn set_sound(&mut self, event: SoundEvent, sound: SoundSetting) {
        self.sounds.insert(event.id(), sound);
    }

    pub fn delete_sound(&mut self, event: SoundEvent) {
        self.sounds.remove(&event.id());
    }

    /// Text of a kind; without a stored one the default.
    pub fn text(&self, kind: TextKind) -> TextSetting {
        self.texts.get(&kind.id()).cloned().unwrap_or_default()
    }

    pub fn set_text(&mut self, kind: TextKind, text: TextSetting) {
        self.texts.insert(kind.id(), text);
    }

    pub fn delete_text(&mut self, kind: TextKind) {
        self.texts.remove(&kind.id());
    }

    /// Permission for a remote command; `None` if the station does not set it
    /// (names compared case-insensitively).
    pub fn remote_command(&self, command: &str) -> Option<bool> {
        self.remote_command_index(command).map(|i| self.remote_commands[i].1)
    }

    pub fn set_remote_command(&mut self, command: &str, allowed: bool) {
        match self.remote_command_index(command) {
            Some(i) => self.remote_commands[i].1 = allowed,
            None => self.remote_commands.push((command.to_string(), allowed)),
        }
    }

    pub fn delete_remote_command(&mut self, command: &str) {
        if let Some(i) = self.remote_command_index(command) {
            self.remote_commands.remove(i);
        }
    }

    fn remote_command_index(&self, command: &str) -> Option<usize> {
        let command = command.to_uppercase();
        self.remote_commands.iter().position(|(c, _)| c.to_uppercase() == command)
    }
}

/// The key of a station: `call` normalized ([`normalize_call`]) if it is a valid callsign
/// ([`paxtypes::Callsign`]: 1 to 6 letters and digits, an SSID 0 to 15 if one is written);
/// None otherwise, also for an empty one.
pub fn call_key(call: &str) -> Option<String> {
    paxtypes::Callsign::parse(&normalize_call(call)).map(|c| c.to_string())
}

/// Upper case without surrounding blanks, as the storages are named. An SSID as the old program
/// took it (`-$F`, `-+3`, `--0`, `-03`) is written as Paxon NT takes it (`-15`, `-3`, `-0`).
pub fn normalize_call(call: &str) -> String {
    let c = call.trim().to_uppercase();
    legacy_ssid(&c).unwrap_or(c)
}

/// `call` with its SSID in decimal without leading zeros, if the old program took it in
/// another form; None otherwise.
fn legacy_ssid(call: &str) -> Option<String> {
    let (base, ssid) = call.split_once('-')?;
    let (neg, t) = match ssid.as_bytes().first() {
        Some(b'-') => (true, &ssid[1..]),
        Some(b'+') => (false, &ssid[1..]),
        _ => (false, ssid),
    };
    let n = match t.strip_prefix('$') {
        Some(h) if !h.is_empty() && h.bytes().all(|b| b.is_ascii_hexdigit()) => {
            u32::from_str_radix(h, 16).ok()?
        }
        None if !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()) => t.parse().ok()?,
        _ => return None,
    };
    let new = format!("{base}-{n}");
    (!base.is_empty() && n <= 15 && !(neg && n != 0) && new != call).then_some(new)
}

/// The station's own handling of incoming connects; `default`, the global setting, is none
/// (written as no value; read in either form).
mod own_incoming {
    use paxtypes::IncomingConnect;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(v: &Option<IncomingConnect>, s: S) -> Result<S::Ok, S::Error> {
        v.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<IncomingConnect>, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "lowercase")]
        enum Stored {
            Default,
            Accept,
            Ignore,
            Busy,
        }
        Ok(match Option::<Stored>::deserialize(d)? {
            None | Some(Stored::Default) => None,
            Some(Stored::Accept) => Some(IncomingConnect::Accept),
            Some(Stored::Ignore) => Some(IncomingConnect::Ignore),
            Some(Stored::Busy) => Some(IncomingConnect::Busy),
        })
    }
}

/// Serializes the raw streams as hex strings.
mod hex_map {
    use std::collections::BTreeMap;

    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(
        map: &BTreeMap<String, Vec<u8>>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.collect_map(
            map.iter().map(|(k, v)| (k, v.iter().map(|b| format!("{b:02x}")).collect::<String>())),
        )
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<BTreeMap<String, Vec<u8>>, D::Error> {
        let raw = BTreeMap::<String, String>::deserialize(d)?;
        raw.into_iter()
            .map(|(k, v)| {
                if v.len() % 2 != 0 {
                    return Err(D::Error::custom("odd hex length"));
                }
                let bytes = (0..v.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(v.get(i..i + 2).unwrap_or("x"), 16))
                    .collect::<Result<Vec<u8>, _>>()
                    .map_err(D::Error::custom)?;
                Ok((k, bytes))
            })
            .collect()
    }
}
