//! A registry branch in memory: the source of an import, read either from the Windows
//! registry or from a .reg export file.

/// A registry value. The earlier Paxon (Delphi) wrote REG_SZ, REG_DWORD and REG_BINARY; the
/// other types are kept for completeness.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegValue {
    Sz(String),
    ExpandSz(String),
    MultiSz(Vec<String>),
    Dword(u32),
    Qword(u64),
    Binary(Vec<u8>),
    /// Any other type: the type number and the raw bytes.
    Other(u32, Vec<u8>),
}

impl RegValue {
    /// A value from its type number and raw bytes, as the registry and .reg files store it.
    /// Strings are UTF-16LE, or Windows-1252 with `ansi` (REGEDIT4 files); their closing NULs
    /// are dropped. A DWORD or QWORD of the wrong length stays [`RegValue::Other`].
    pub fn from_raw(vtype: u32, bytes: Vec<u8>, ansi: bool) -> RegValue {
        let text = |bytes: &[u8]| {
            let mut s = if ansi { cp1252::decode(bytes) } else { utf16_le(bytes) };
            while s.ends_with('\0') {
                s.pop();
            }
            s
        };
        match vtype {
            1 => RegValue::Sz(text(&bytes)),
            2 => RegValue::ExpandSz(text(&bytes)),
            3 => RegValue::Binary(bytes),
            4 if bytes.len() == 4 => {
                RegValue::Dword(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
            }
            7 => {
                let s = text(&bytes);
                RegValue::MultiSz(if s.is_empty() {
                    Vec::new()
                } else {
                    s.split('\0').map(String::from).collect()
                })
            }
            0xB if bytes.len() == 8 => {
                let mut b = [0u8; 8];
                b.copy_from_slice(&bytes);
                RegValue::Qword(u64::from_le_bytes(b))
            }
            _ => RegValue::Other(vtype, bytes),
        }
    }
}

/// UTF-16LE bytes as text (registry strings, .reg files); an odd last byte is dropped.
pub fn utf16_le(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|&c| u16::from_le_bytes(c)).collect();
    String::from_utf16_lossy(&units)
}

/// A key with its values and subkeys. Names compare case-insensitively, as in the registry.
/// The default value of a key has the empty name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegKey {
    pub values: Vec<(String, RegValue)>,
    pub subkeys: Vec<(String, RegKey)>,
}

impl RegKey {
    pub fn value(&self, name: &str) -> Option<&RegValue> {
        self.values.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v)
    }

    pub fn has_value(&self, name: &str) -> bool {
        self.value(name).is_some()
    }

    /// Sets a value, replacing one of the same name.
    pub fn set_value(&mut self, name: &str, value: RegValue) {
        match self.values.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
            Some(slot) => slot.1 = value,
            None => self.values.push((name.to_string(), value)),
        }
    }

    pub fn remove_value(&mut self, name: &str) {
        self.values.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
    }

    /// The subkey at a path relative to this key ("Windows\Main").
    pub fn key(&self, path: &str) -> Option<&RegKey> {
        let mut k = self;
        for part in path.split('\\').filter(|p| !p.is_empty()) {
            k = k.subkeys.iter().find(|(n, _)| n.eq_ignore_ascii_case(part)).map(|(_, s)| s)?;
        }
        Some(k)
    }

    /// The subkey at a path, created with all keys on the way if missing.
    pub fn key_mut(&mut self, path: &str) -> &mut RegKey {
        let mut k = self;
        for part in path.split('\\').filter(|p| !p.is_empty()) {
            let i = match k.subkeys.iter().position(|(n, _)| n.eq_ignore_ascii_case(part)) {
                Some(i) => i,
                None => {
                    k.subkeys.push((part.to_string(), RegKey::default()));
                    k.subkeys.len() - 1
                }
            };
            k = &mut k.subkeys[i].1;
        }
        k
    }

    /// A string: only REG_SZ and REG_EXPAND_SZ; None if missing or of another type (the
    /// default applies then).
    pub fn string(&self, name: &str) -> Option<&str> {
        match self.value(name)? {
            RegValue::Sz(s) | RegValue::ExpandSz(s) => Some(s),
            _ => None,
        }
    }

    /// A string with the usual fallback: "" when missing or not a string.
    pub fn string_or_empty(&self, name: &str) -> String {
        self.string(name).unwrap_or_default().to_string()
    }

    /// An integer: only REG_DWORD.
    pub fn dword(&self, name: &str) -> Option<u32> {
        match self.value(name)? {
            RegValue::Dword(d) => Some(*d),
            _ => None,
        }
    }

    /// A REG_DWORD written from a signed 32-bit integer.
    pub fn int(&self, name: &str) -> Option<i32> {
        self.dword(name).map(|d| d as i32)
    }

    /// A boolean: a REG_DWORD, true unless 0.
    pub fn bool(&self, name: &str) -> Option<bool> {
        self.dword(name).map(|d| d != 0)
    }

    /// A boolean stored as a string: "1" is true, empty or missing gives the default.
    pub fn string_bool(&self, name: &str, default: bool) -> bool {
        match self.string(name) {
            None | Some("") => default,
            Some(s) => s == "1",
        }
    }

    /// Binary data.
    pub fn binary(&self, name: &str) -> Option<&[u8]> {
        match self.value(name)? {
            RegValue::Binary(b) | RegValue::Other(_, b) => Some(b),
            _ => None,
        }
    }

    /// Copies a branch: values missing here are added, subkeys merged in the same way.
    pub fn merge_missing(&mut self, source: &RegKey) {
        for (name, value) in &source.values {
            if !self.has_value(name) {
                self.values.push((name.clone(), value.clone()));
            }
        }
        for (name, sub) in &source.subkeys {
            self.key_mut(name).merge_missing(sub);
        }
    }

    /// Unless already done (marker HKLMImported, before 3.0
    /// HKLMUebernommen), the branches of older versions under HKEY_LOCAL_MACHINE and in the
    /// VirtualStore add what is missing here, the one written last first. `sources`: each
    /// branch with its newest write time.
    pub fn merge_old_branches(&mut self, mut sources: Vec<(u64, RegKey)>) {
        if self.has_value("HKLMImported") || self.has_value("HKLMUebernommen") {
            return;
        }
        // stable: of equal times the first source wins
        sources.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
        for (_, s) in &sources {
            self.merge_missing(s);
        }
    }

    /// The text values of this key and all its subkeys, for changing them in place.
    pub fn strings_mut(&mut self, name: &str) -> Vec<&mut String> {
        let mut out = Vec::new();
        for (n, v) in &mut self.values {
            if n.eq_ignore_ascii_case(name)
                && let RegValue::Sz(s) | RegValue::ExpandSz(s) = v
            {
                out.push(s);
            }
        }
        for (_, k) in &mut self.subkeys {
            out.extend(k.strings_mut(name));
        }
        out
    }

    /// Copies a value to a new name unless that exists.
    pub fn copy_value(&mut self, old: &str, new: &str, delete_old: bool) {
        let Some(v) = self.value(old).cloned() else {
            return;
        };
        if !self.has_value(new) {
            self.values.push((new.to_string(), v));
        }
        if delete_old {
            self.remove_value(old);
        }
    }
}
