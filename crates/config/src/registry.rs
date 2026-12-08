//! Reads the branch of the earlier Paxon (Delphi) from the Windows registry.

use std::io;

use std::path::{Path, PathBuf};

use winreg::RegKey as WinKey;
use winreg::enums::{
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY, RegType,
};

use crate::reg::{RegKey, RegValue, utf16_le};
use crate::reg_file::PAXON_KEY;

/// Where older versions without administrator rights had their HKLM branch redirected to.
const VIRTUAL_STORE: &str = r"Software\Classes\VirtualStore\MACHINE\SOFTWARE";

/// The App Paths entry of the program under HKEY_CURRENT_USER (since
/// Windows 7; no administrator rights needed), so that "Ausführen" finds it by name. Written
/// only when it names another file. True when it was written.
pub fn register_app_path(exe: &Path) -> io::Result<bool> {
    let Some(name) = exe.file_name() else { return Ok(false) };
    let key = Path::new(APP_PATHS).join(name);
    let (k, _) = WinKey::predef(HKEY_CURRENT_USER).create_subkey(&key)?;
    let current: Option<String> = k.get_value("").ok();
    let exe = exe.to_string_lossy();
    if !crate::reg::app_path_differs(current.as_deref(), &exe) {
        return Ok(false);
    }
    k.set_value("", &exe.as_ref())?;
    Ok(true)
}

/// Where Windows looks for programs started by name.
const APP_PATHS: &str = r"Software\Microsoft\Windows\CurrentVersion\App Paths";

/// HKCU\Software\Ulf Haueisen\Paxon with all values and subkeys; branches of older versions
/// (HKEY_LOCAL_MACHINE, VirtualStore) add what is missing, sound files
/// redirected to the VirtualStore are taken from there. Nothing is
/// written to the registry.
pub fn read_paxon_branch() -> io::Result<RegKey> {
    let current = WinKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(PAXON_KEY, KEY_READ);
    let old = old_branches();
    let mut tree = match current {
        Ok(k) => read_key(&k)?,
        Err(e) if old.is_empty() => return Err(e),
        Err(_) => RegKey::default(),
    };
    tree.merge_old_branches(old);
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        for f in tree.strings_mut("SignalWavFile") {
            if let Some(p) = virtual_store_file(Path::new(&local), Path::new(f.as_str())) {
                *f = p.to_string_lossy().into_owned();
            }
        }
    }
    Ok(tree)
}

/// The branches of older versions with their newest write time: in the VirtualStore (64-bit
/// view, also of a 32-bit program's Wow6432Node) and under HKEY_LOCAL_MACHINE (32-bit view).
fn old_branches() -> Vec<(u64, RegKey)> {
    let tail = PAXON_KEY.trim_start_matches(r"Software\");
    let sources = [
        (HKEY_CURRENT_USER, format!(r"{VIRTUAL_STORE}\Wow6432Node\{tail}"), KEY_WOW64_64KEY),
        (HKEY_CURRENT_USER, format!(r"{VIRTUAL_STORE}\{tail}"), KEY_WOW64_64KEY),
        (HKEY_LOCAL_MACHINE, PAXON_KEY.to_string(), KEY_WOW64_32KEY),
    ];
    let mut out = Vec::new();
    for (root, path, view) in sources {
        let Ok(k) = WinKey::predef(root).open_subkey_with_flags(&path, KEY_READ | view) else {
            continue;
        };
        if let (Ok(tree), Ok(time)) = (read_key(&k), newest_write_time(&k)) {
            out.push((time, tree));
        }
    }
    out
}

/// The latest write time of the key and its subkeys (FILETIME).
fn newest_write_time(key: &WinKey) -> io::Result<u64> {
    let t = key.query_info()?.last_write_time;
    let mut newest = (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
    for name in key.enum_keys() {
        let sub = key.open_subkey_with_flags(name?, KEY_READ)?;
        newest = newest.max(newest_write_time(&sub)?);
    }
    Ok(newest)
}

/// A sound file that is missing but was redirected to `local`\VirtualStore (older versions
/// without administrator rights wrote into the program folder).
fn virtual_store_file(local: &Path, file: &Path) -> Option<PathBuf> {
    if !file.is_absolute() || file.exists() {
        return None;
    }
    let rest: PathBuf = file
        .components()
        .filter(|c| !matches!(c, std::path::Component::Prefix(_) | std::path::Component::RootDir))
        .collect();
    let v = local.join("VirtualStore").join(rest);
    v.is_file().then_some(v)
}

fn read_key(key: &WinKey) -> io::Result<RegKey> {
    let mut out = RegKey::default();
    for v in key.enum_values() {
        let (name, value) = v?;
        out.values.push((name, convert(value.vtype, &value.bytes)));
    }
    for name in key.enum_keys() {
        let name = name?;
        let sub = key.open_subkey_with_flags(&name, KEY_READ)?;
        out.subkeys.push((name, read_key(&sub)?));
    }
    Ok(out)
}

fn utf16(bytes: &[u8]) -> String {
    let mut s = utf16_le(bytes);
    while s.ends_with('\0') {
        s.pop();
    }
    s
}

fn convert(vtype: RegType, bytes: &[u8]) -> RegValue {
    match vtype {
        RegType::REG_SZ => RegValue::Sz(utf16(bytes)),
        RegType::REG_EXPAND_SZ => RegValue::ExpandSz(utf16(bytes)),
        RegType::REG_MULTI_SZ => {
            let s = utf16(bytes);
            RegValue::MultiSz(if s.is_empty() {
                Vec::new()
            } else {
                s.split('\0').map(String::from).collect()
            })
        }
        RegType::REG_DWORD if bytes.len() == 4 => {
            RegValue::Dword(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        }
        RegType::REG_QWORD if bytes.len() == 8 => {
            let mut b = [0u8; 8];
            b.copy_from_slice(bytes);
            RegValue::Qword(u64::from_le_bytes(b))
        }
        RegType::REG_BINARY => RegValue::Binary(bytes.to_vec()),
        other => RegValue::Other(other as u32, bytes.to_vec()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_files_from_the_virtual_store() {
        let local = std::env::temp_dir().join(format!("paxon-vs-{}", std::process::id()));
        let redirected = local.join(r"VirtualStore\Program Files\Paxon\Sound\Mein.wav");
        std::fs::create_dir_all(redirected.parent().unwrap()).unwrap();
        std::fs::write(&redirected, b"RIFF").unwrap();
        let file = Path::new(r"C:\Program Files\Paxon\Sound\Mein.wav");
        assert_eq!(virtual_store_file(&local, file), Some(redirected.clone()));
        // nothing there, or a relative name
        assert_eq!(virtual_store_file(&local, Path::new(r"C:\Program Files\Paxon\x.wav")), None);
        assert_eq!(virtual_store_file(&local, Path::new("Mein.wav")), None);
        // a file that exists stays
        assert_eq!(virtual_store_file(&local, &redirected), None);
        std::fs::remove_dir_all(&local).unwrap();
    }
}
