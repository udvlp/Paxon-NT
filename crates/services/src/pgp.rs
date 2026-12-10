//! OpenPGP with GnuPG: clear-signing own texts, checking clear-signed messages and importing
//! public key blocks received on a channel. Paxon starts the gpg binary for every operation and
//! reads its status lines (`--status-file`); passphrases are never handled here: gpg-agent asks
//! for them with its pinentry window.
//!
//! Received blocks are collected line by line by `PgpCollector`. Collecting public keys is off by
//! default (decision 12/2026); a block with secret key packets is refused in any case. Keys
//! collected from other stations go into a key ring of Paxon's own ([`Gpg::stations_home`]),
//! not into the user's (TR-7); a signature is checked with the user's key ring first, then
//! with that one.

use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use i18n::tr;

use crate::remote::REMOTE_PROMPT;
use crate::sounds::SoundEvent;
use crate::text::{decode_utf8_or_ansi, wrap_text};

/// Checking, listing.
pub const TIMEOUT_BATCH: Duration = Duration::from_secs(60);
/// Signing: the pinentry window waits for the user.
pub const TIMEOUT_INTERACTIVE: Duration = Duration::from_secs(600);
/// A received PGP block larger than this is dropped.
pub const MAX_BLOCK: usize = 0x100000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PgpError {
    NotFound,
    NotStarted(String),
    Timeout,
    /// Message of gpg (last lines of stderr) or of Paxon.
    Gpg(String),
}

impl std::fmt::Display for PgpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PgpError::NotFound => f.write_str(tr!(i18n::pgp::GPG_NOT_FOUND)),
            PgpError::NotStarted(e) => f.write_str(&tr!(i18n::pgp::GPG_NOT_STARTED, e)),
            PgpError::Timeout => f.write_str(tr!(i18n::pgp::GPG_TIMEOUT)),
            PgpError::Gpg(s) => f.write_str(s),
        }
    }
}

impl std::error::Error for PgpError {}

////////////////////////////////////////////////////////////////////////////////////////////////////
// Parsing gpg output

/// The lines of a gpg status file without the prefix "[GNUPG:] ".
pub fn status_lines(status: &str) -> Vec<&str> {
    status.lines().filter_map(|l| l.strip_prefix("[GNUPG:] ")).collect()
}

/// Splits a line at blanks; the last of at most `count` parts keeps the rest of the line.
pub fn split_words(s: &str, count: usize) -> Vec<&str> {
    let mut out = Vec::new();
    let mut t = s;
    while !t.is_empty() {
        if out.len() + 1 == count {
            out.push(t);
            break;
        }
        match t.find(' ') {
            Some(i) => {
                out.push(&t[..i]);
                t = &t[i + 1..];
            }
            None => {
                out.push(t);
                break;
            }
        }
    }
    out
}

/// The last lines gpg wrote to stderr, for an error message. Lines naming Paxon's temporary files
/// repeat the line before them; they are left out unless nothing else is there.
pub fn error_text(stderr: &str, code: i32) -> String {
    let stderr = stderr.replace("\\\\", "\\");
    let names_temp = |l: &str| {
        let l = l.to_lowercase();
        l.contains("pxg") && l.contains(".tmp")
    };
    for pass in 1..=2 {
        let mut lines: Vec<&str> = stderr
            .lines()
            .rev()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !(pass == 1 && names_temp(l)))
            .take(4)
            .collect();
        if !lines.is_empty() {
            lines.reverse();
            return lines.join("\r");
        }
    }
    tr!(i18n::pgp::GPG_EXIT_CODE, code)
}

/// "gpg (GnuPG) 2.4.9" -> "GnuPG 2.4.9".
pub fn version_from_output(stdout: &str) -> String {
    match stdout.lines().next().map(str::trim).and_then(|l| l.rsplit(' ').next()) {
        Some(v) if !v.is_empty() => format!("GnuPG {v}"),
        _ => "GnuPG".to_string(),
    }
}

/// A secret key that can sign.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecretKey {
    /// "Name <mail> [RSA 3072, 0123456789ABCDEF]"
    pub display: String,
    pub fingerprint: String,
}

/// `--with-colons` escapes ':' and control characters as \xHH.
fn unescape_colons(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() && b[i + 1] == b'x' {
            let hex = std::str::from_utf8(&b[i + 2..i + 4]).unwrap_or("");
            if let Ok(v) = u8::from_str_radix(hex, 16) {
                out.push(v);
                i += 4;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

fn algo_name(number: &str, bits: &str, curve: &str) -> String {
    if !curve.is_empty() {
        return curve.to_string();
    }
    let mut r = match number.parse::<u32>().unwrap_or(0) {
        1..=3 => "RSA".to_string(),
        16 | 20 => "ElGamal".to_string(),
        17 => "DSA".to_string(),
        18 => "ECDH".to_string(),
        19 => "ECDSA".to_string(),
        22 => "EdDSA".to_string(),
        _ => format!("{number}?"),
    };
    if !bits.is_empty() {
        r = format!("{r} {bits}");
    }
    r
}

/// The keys of `--with-colons --fixed-list-mode --list-secret-keys` that can sign.
pub fn parse_secret_keys(stdout: &str) -> Vec<SecretKey> {
    struct Cur {
        can_sign: bool,
        algo: String,
        key_id: String,
        fpr: String,
        name: String,
    }
    let mut out = Vec::new();
    let mut cur: Option<Cur> = None;
    let flush = |cur: &mut Option<Cur>, out: &mut Vec<SecretKey>| {
        if let Some(c) = cur.take()
            && c.can_sign
            && !c.fpr.is_empty()
        {
            out.push(SecretKey {
                display: format!("{} [{}, {}]", c.name, c.algo, c.key_id),
                fingerprint: c.fpr,
            });
        }
    };
    for line in stdout.lines() {
        // fields are 1-based in doc/DETAILS, 0-based here
        let mut f: Vec<&str> = line.split(':').collect();
        f.resize(20, "");
        match (f[0], cur.as_mut()) {
            ("sec", _) => {
                flush(&mut cur, &mut out);
                cur = Some(Cur {
                    // capital S: the key as a whole can sign (not revoked, not expired)
                    can_sign: f[11].contains('S'),
                    algo: algo_name(f[3], f[2], f[16]),
                    key_id: f[4].to_string(),
                    fpr: String::new(),
                    name: String::new(),
                });
            }
            ("fpr", Some(c)) if c.fpr.is_empty() => c.fpr = f[9].to_string(),
            ("uid", Some(c)) if c.name.is_empty() => {
                c.name = decode_utf8_or_ansi(&unescape_colons(f[9]))
            }
            _ => {}
        }
    }
    flush(&mut cur, &mut out);
    out
}

/// What gpg reports about the (last) signature of a message.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SigInfo {
    /// There was a signature.
    pub found: bool,
    /// gpg had the key and checked the signature.
    pub checked: bool,
    /// The signature is correct.
    pub verified: bool,
    pub key_revoked: bool,
    pub key_expired: bool,
    /// The signature itself has expired (EXPSIG).
    pub sig_expired: bool,
    /// 0 unknown, 1 invalid, 2 marginal, 3 complete.
    pub validity: u8,
    pub key_id: String,
    pub signer: String,
    /// Unix time, 0 = unknown.
    pub created: i64,
}

/// The status lines of `--verify`. Several signatures: the last one is reported, unless a wrong
/// or unchecked one is among them; that one decides the result and is the one reported (with
/// its own key and signer). `None` if there was no signature.
pub fn parse_verify_status(status: &str) -> Option<SigInfo> {
    let mut info = SigInfo::default();
    // the signatures before the last one
    let mut earlier: Vec<SigInfo> = Vec::new();
    for line in status_lines(status) {
        let w = split_words(line, 3);
        let Some(&kw) = w.first() else { continue };
        match kw {
            "NEWSIG" => {
                let done = std::mem::take(&mut info);
                if done.found {
                    earlier.push(done);
                }
            }
            "GOODSIG" | "EXPSIG" | "EXPKEYSIG" | "REVKEYSIG" | "BADSIG" => {
                info.found = true;
                info.checked = true;
                info.verified = kw != "BADSIG";
                info.key_expired = kw == "EXPKEYSIG";
                info.key_revoked = kw == "REVKEYSIG";
                info.sig_expired = kw == "EXPSIG";
                if let Some(k) = w.get(1) {
                    info.key_id = k.to_string();
                }
                if let Some(s) = w.get(2) {
                    info.signer = s.to_string();
                }
            }
            "ERRSIG" => {
                // ERRSIG <keyid> <pkalgo> <hashalgo> <class> <time> <rc> [<fpr>]
                info.found = true;
                info.checked = false;
                if let Some(k) = w.get(1) {
                    info.key_id = k.to_string();
                }
                if let Some(t) = split_words(line, 8).get(5) {
                    info.created = t.parse().unwrap_or(0);
                }
            }
            // VALIDSIG <fpr> <date> <timestamp> ...
            "VALIDSIG" => {
                if let Some(t) = split_words(line, 5).get(3) {
                    info.created = t.parse().unwrap_or(0);
                }
            }
            "TRUST_UNDEFINED" => info.validity = 0,
            "TRUST_NEVER" => info.validity = 1,
            "TRUST_MARGINAL" => info.validity = 2,
            "TRUST_FULLY" | "TRUST_ULTIMATE" => info.validity = 3,
            _ => {}
        }
    }
    if info.found {
        earlier.push(info);
    }
    // A message with a wrong signature is wrong, even if another one is correct; one with a
    // signature that could not be checked is not valid as a whole.
    let pos = earlier
        .iter()
        .position(|s| s.checked && !s.verified)
        .or_else(|| earlier.iter().position(|s| !s.checked))
        .or(earlier.len().checked_sub(1))?;
    Some(earlier.swap_remove(pos))
}

/// The text for the channel window (CR line ends). `details`: the English key/value form.
pub fn format_check_result(info: &SigInfo, details: bool) -> String {
    let head =
        if details { "Signer: ".to_string() } else { format!("{} ", tr!(i18n::pgp::SIGNER)) };
    let s = if !info.checked {
        if details {
            format!("Unknown, ID={}", info.key_id)
        } else {
            tr!(i18n::pgp::UNKNOWN_KEY, format!("0x{}", info.key_id))
        }
    } else {
        format!("\"{}\"", info.signer)
    };
    let indent = " ".repeat(head.chars().count() + 1);
    let max = 72usize.saturating_sub(REMOTE_PROMPT.len() + indent.len());
    let mut r = head;
    r.push_str(&wrap_text(&s, &format!("\r{indent}"), &['.', ' ', '\t', '-', '@', ','], max));
    r.push('\r');
    let yes_no = |b: bool| if b { "true" } else { "false" };
    if details || info.checked {
        if details {
            r += &format!(
                "Checked: {}.\rVerified: {}.\rKeyValidity: ",
                yes_no(info.checked),
                yes_no(info.verified)
            );
            r += match info.validity {
                1 => "invalid",
                2 => "marginal",
                3 => "complete",
                _ => "unknown",
            };
            r += ".\r";
        } else {
            // gpg reports the validity of the key only for a correct signature
            if info.verified && info.validity < 2 {
                r += &format!("{}\r", tr!(i18n::pgp::VALIDITY_UNKNOWN));
            }
            r += tr!(if info.verified {
                i18n::pgp::SIGNATURE_VERIFIED
            } else {
                i18n::pgp::SIGNATURE_NOT_VERIFIED
            });
            r.push('\r');
        }
        if info.created > 0
            && let Ok(t) = jiff::Timestamp::from_second(info.created)
        {
            let dt = t.to_zoned_datetime(jiff::tz::TimeZone::UTC).datetime();
            if details {
                r += &dt.strftime("Date/Time: %Y-%m-%d %H:%M:%S utc.\r").to_string();
            } else {
                r += &dt.strftime(tr!(i18n::pgp::CREATION_TIME)).to_string();
                r.push('\r');
            }
        }
        if details {
            r += &format!(
                "KeyRevoked: {}.\rKeyExpired: {}.\rSignatureExpired: {}.\r",
                yes_no(info.key_revoked),
                yes_no(info.key_expired),
                yes_no(info.sig_expired)
            );
        } else {
            if info.key_revoked {
                r += &format!("{}\r", tr!(i18n::pgp::KEY_REVOKED));
            }
            if info.key_expired {
                r += &format!("{}\r", tr!(i18n::pgp::KEY_EXPIRED));
            }
            if info.sig_expired {
                r += &format!("{}\r", tr!(i18n::pgp::SIGNATURE_EXPIRED));
            }
        }
    } else {
        r += &format!("{}\r", tr!(i18n::pgp::SIGNATURE_NOT_CHECKED));
    }
    r
}

/// The sound for a checked signature. Not checked (key unknown) is not "wrong"; a revoked or
/// expired key or an unknown validity does not make it valid either.
pub fn signature_sound(info: &SigInfo) -> SoundEvent {
    if !info.checked {
        SoundEvent::PgpUnknown
    } else if info.verified {
        if info.validity >= 2 && !info.key_revoked && !info.key_expired && !info.sig_expired {
            SoundEvent::PgpValid
        } else {
            SoundEvent::PgpUnknown
        }
    } else {
        SoundEvent::PgpWrong
    }
}

/// True if `--import-options show-only --import` lists secret key packets.
pub fn has_secret_keys(show_only_stdout: &str) -> bool {
    show_only_stdout.lines().any(|l| l.starts_with("sec:") || l.starts_with("ssb:"))
}

/// The status lines of `--import`: user IDs of new keys and the number of processed keys.
pub fn parse_import_status(status: &str) -> (Vec<String>, u32) {
    let mut names = Vec::new();
    let mut processed = 0;
    for line in status_lines(status) {
        let w = split_words(line, 3);
        match w.as_slice() {
            // IMPORTED <keyid> <user id>: a new key
            ["IMPORTED", _, name] => names.push(name.to_string()),
            // IMPORT_RES <count> ...
            ["IMPORT_RES", n, ..] => processed = n.parse().unwrap_or(0),
            _ => {}
        }
    }
    (names, processed)
}

/// The text for the channel window after an import.
pub fn format_import_result(
    names: &[String],
    processed: u32,
    code: i32,
    stderr: &str,
) -> Result<String, PgpError> {
    if !names.is_empty() {
        let mut r = format!("{}\r", tr!(i18n::pgp::KEYS_ADDED));
        for n in names {
            r += &format!("\"{n}\"\r");
        }
        Ok(r)
    } else if code == 0 && processed > 0 {
        Ok(format!("{}\r", tr!(i18n::pgp::KEYS_KNOWN)))
    } else {
        Err(PgpError::Gpg(error_text(stderr, code)))
    }
}

////////////////////////////////////////////////////////////////////////////////////////////////////
// Line ends and armor

/// CR (packet radio), LF and CRLF to CRLF: gpg splits lines at LF only.
pub fn to_crlf(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() + s.len() / 32);
    let mut i = 0;
    while i < s.len() {
        match s[i] {
            b'\r' => {
                out.extend_from_slice(b"\r\n");
                if s.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
            }
            b'\n' => out.extend_from_slice(b"\r\n"),
            b => out.push(b),
        }
        i += 1;
    }
    out
}

/// Any line ends to CR.
pub fn to_cr(s: &[u8]) -> Vec<u8> {
    let crlf = to_crlf(s);
    let mut out = Vec::with_capacity(crlf.len());
    let mut i = 0;
    while i < crlf.len() {
        out.push(crlf[i]);
        i += if crlf[i] == b'\r' { 2 } else { 1 };
    }
    out
}

/// gpg writes the comment header in UTF-8. Packet radio stations show Windows-1252, as the old
/// PGP wrote it; the armor headers are not part of the signature, so this does not change it.
/// `s` has CR line ends.
pub fn ansi_armor_headers(s: &[u8]) -> Vec<u8> {
    // In the signed text such a line would be dash-escaped ("- -----BEGIN ...")
    const MARKER: &[u8] = b"\r-----BEGIN PGP SIGNATURE-----\r";
    let Some(i) = s.windows(MARKER.len()).position(|w| w == MARKER) else {
        return s.to_vec();
    };
    let start = i + MARKER.len();
    // the header lines end with an empty line
    let Some(j) = s[start - 1..].windows(2).position(|w| w == b"\r\r") else {
        return s.to_vec();
    };
    if j == 0 {
        return s.to_vec();
    }
    let head = &s[start..start - 1 + j];
    let converted = match std::str::from_utf8(head) {
        Ok(h) => crate::text::to_ansi(h),
        Err(_) => head.to_vec(),
    };
    let mut out = s[..start].to_vec();
    out.extend(converted);
    out.extend_from_slice(&s[start + head.len()..]);
    out
}

////////////////////////////////////////////////////////////////////////////////////////////////////
// Running gpg

/// Finds the gpg binary. On Windows first the folder that Gpg4win and the GnuPG installer
/// write to the registry (`Software\GnuPG`, `Install Directory`; HKLM, then HKCU, each in the
/// 64- and the 32-bit view), then `%ProgramW6432%`, `%ProgramFiles%`, `%ProgramFiles(x86)%` +
/// `GnuPG\bin`; then the path.
pub fn find_gpg() -> Option<PathBuf> {
    let exe = if cfg!(windows) { "gpg.exe" } else { "gpg" };
    #[cfg(windows)]
    if let Some(p) = registry_install_dirs().iter().find_map(|d| gpg_in_install_dir(d)) {
        return Some(p);
    }
    #[cfg(windows)]
    for var in ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(dir) = std::env::var_os(var) {
            let p = PathBuf::from(dir).join("GnuPG").join("bin").join(exe);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(exe)).find(|p| p.is_file())
}

/// The `Install Directory` values under `Software\GnuPG`: HKLM, then HKCU, each in the 64- and
/// the 32-bit view. Only reads.
#[cfg(windows)]
fn registry_install_dirs() -> Vec<PathBuf> {
    use winreg::RegKey;
    use winreg::enums::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
    };

    let mut dirs = Vec::new();
    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        for view in [KEY_WOW64_64KEY, KEY_WOW64_32KEY] {
            let value = RegKey::predef(root)
                .open_subkey_with_flags(r"Software\GnuPG", KEY_READ | view)
                .and_then(|k| k.get_value::<String, _>("Install Directory"));
            if let Ok(dir) = value
                && !dir.is_empty()
            {
                dirs.push(PathBuf::from(dir));
            }
        }
    }
    dirs
}

/// `<dir>\bin\gpg.exe` or `<dir>\gpg.exe`, whichever exists first. `..` is resolved: Gpg4win
/// writes `...\Gpg4win\..\GnuPG`.
#[cfg(windows)]
fn gpg_in_install_dir(dir: &std::path::Path) -> Option<PathBuf> {
    [dir.join("bin").join("gpg.exe"), dir.join("gpg.exe")]
        .into_iter()
        .find(|p| p.is_file())
        .map(|p| std::path::absolute(&p).unwrap_or(p))
}

/// Output of one gpg run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GpgOutput {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// A temporary file that is deleted on drop.
struct TempFile(PathBuf);

static TEMP_COUNTER: AtomicU32 = AtomicU32::new(0);

impl TempFile {
    fn new() -> Result<Self, PgpError> {
        let dir = std::env::temp_dir();
        for _ in 0..100 {
            let mut r = [0u8; 4];
            let _ = getrandom::fill(&mut r);
            let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
            let p = dir.join(format!(
                "pxg{}-{n}-{:08x}.tmp",
                std::process::id(),
                u32::from_le_bytes(r)
            ));
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
                Ok(_) => return Ok(TempFile(p)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(PgpError::NotStarted(e.to_string())),
            }
        }
        Err(PgpError::NotStarted("temp file".into()))
    }

    fn read(&self) -> Vec<u8> {
        std::fs::read(&self.0).unwrap_or_default()
    }

    fn read_text(&self) -> String {
        decode_utf8_or_ansi(&self.read())
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Arguments of the operations (without the gpg path).
pub mod args {
    use std::ffi::OsString;
    use std::path::Path;

    fn v(items: &[&str]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    pub fn version() -> Vec<OsString> {
        v(&["--version"])
    }

    pub fn list_secret_keys() -> Vec<OsString> {
        v(&["--batch", "--with-colons", "--fixed-list-mode", "--list-secret-keys"])
    }

    pub fn sign(
        status: &Path,
        output: &Path,
        key: &str,
        comment: &str,
        input: &Path,
    ) -> Vec<OsString> {
        let mut a = v(&["--batch", "--yes", "--status-file"]);
        a.push(status.into());
        a.push("--output".into());
        a.push(output.into());
        a.push("--local-user".into());
        a.push(key.into());
        if !comment.trim().is_empty() {
            a.push("--comment".into());
            a.push(comment.trim().into());
        }
        a.push("--clearsign".into());
        a.push(input.into());
        a
    }

    /// No key server: checking must not wait for the network.
    pub fn verify(status: &Path, input: &Path) -> Vec<OsString> {
        let mut a = v(&["--batch", "--no-auto-key-retrieve", "--status-file"]);
        a.push(status.into());
        a.push("--verify".into());
        a.push(input.into());
        a
    }

    /// Lists the keys of a block without importing anything.
    pub fn import_show_only(input: &Path) -> Vec<OsString> {
        let mut a = v(&["--batch", "--with-colons", "--import-options", "show-only", "--import"]);
        a.push(input.into());
        a
    }

    /// Only the key material and the self-signatures: no third-party signatures, no unusable
    /// parts (as Paxon 3.10).
    pub fn import(status: &Path, input: &Path) -> Vec<OsString> {
        let mut a =
            v(&["--batch", "--import-options", "import-clean,import-minimal", "--status-file"]);
        a.push(status.into());
        a.push("--import".into());
        a.push(input.into());
        a
    }
}

/// Result of checking a signature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckResult {
    pub info: SigInfo,
    /// Text for the channel window.
    pub text: String,
    /// The sound Paxon plays for it.
    pub sound: SoundEvent,
}

/// Lets the passphrase window of gpg-agent (another process) come to the front over Paxon's
/// windows.
fn allow_foreground() {
    #[cfg(windows)]
    {
        const ASFW_ANY: u32 = 0xFFFF_FFFF;
        #[link(name = "user32")]
        unsafe extern "system" {
            fn AllowSetForegroundWindow(process_id: u32) -> i32;
        }
        // SAFETY: AllowSetForegroundWindow takes a plain process id and touches no memory of
        // ours; a failure (Paxon is not in the foreground) only means the window may not come
        // to the front.
        unsafe {
            AllowSetForegroundWindow(ASFW_ANY);
        }
    }
}

/// The gpg binary and the options for all runs.
#[derive(Clone, Debug)]
pub struct Gpg {
    pub path: PathBuf,
    /// Key ring folder (`GNUPGHOME`); `None`: the user's default.
    pub home: Option<PathBuf>,
    /// Key ring folder (`GNUPGHOME`) of the public keys collected from other stations;
    /// `None`: they go into `home`.
    pub stations_home: Option<PathBuf>,
}

impl Gpg {
    /// The installed gpg, `Err(NotFound)` without one.
    pub fn new() -> Result<Self, PgpError> {
        find_gpg()
            .map(|path| Self { path, home: None, stations_home: None })
            .ok_or(PgpError::NotFound)
    }

    /// Keys of other stations in the key ring folder `dir` (see [`Gpg::stations_home`]).
    pub fn with_stations_home(mut self, dir: impl Into<PathBuf>) -> Self {
        self.stations_home = Some(dir.into());
        self
    }

    /// The gpg of the keys of other stations: the same binary with their key ring folder.
    fn stations(&self) -> Option<Gpg> {
        let home = self.stations_home.clone()?;
        Some(Gpg { path: self.path.clone(), home: Some(home), stations_home: None })
    }

    /// Starts gpg and waits for it (stdin empty, no console window). Killed after the timeout.
    pub fn run(&self, args: &[OsString], interactive: bool) -> Result<GpgOutput, PgpError> {
        let mut cmd = Command::new(&self.path);
        cmd.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Some(h) = &self.home {
            cmd.env("GNUPGHOME", h);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        if interactive {
            allow_foreground();
        }
        let mut child = cmd.spawn().map_err(|e| PgpError::NotStarted(e.to_string()))?;
        // read both pipes in threads, so that gpg never blocks on a full pipe
        let mut out = child.stdout.take();
        let mut err = child.stderr.take();
        let t_out = std::thread::spawn(move || {
            let mut b = Vec::new();
            if let Some(o) = out.as_mut() {
                let _ = o.read_to_end(&mut b);
            }
            b
        });
        let t_err = std::thread::spawn(move || {
            let mut b = Vec::new();
            if let Some(e) = err.as_mut() {
                let _ = e.read_to_end(&mut b);
            }
            b
        });
        let timeout = if interactive { TIMEOUT_INTERACTIVE } else { TIMEOUT_BATCH };
        let start = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break s,
                Ok(None) if start.elapsed() < timeout => {
                    std::thread::sleep(Duration::from_millis(20))
                }
                Ok(None) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(PgpError::Timeout);
                }
                Err(e) => return Err(PgpError::NotStarted(e.to_string())),
            }
        };
        let stdout = t_out.join().unwrap_or_default();
        let stderr = t_err.join().unwrap_or_default();
        Ok(GpgOutput {
            code: status.code().unwrap_or(-1),
            stdout: decode_utf8_or_ansi(&stdout),
            stderr: decode_utf8_or_ansi(&stderr),
        })
    }

    /// "GnuPG 2.4.9\r<path>", for display.
    pub fn version(&self) -> String {
        let v = match self.run(&args::version(), false) {
            Ok(o) if o.code == 0 => version_from_output(&o.stdout),
            _ => "GnuPG".to_string(),
        };
        format!("{v}\r{}", self.path.display())
    }

    /// The secret keys that can sign.
    pub fn secret_keys(&self) -> Result<Vec<SecretKey>, PgpError> {
        let o = self.run(&args::list_secret_keys(), false)?;
        if o.code != 0 {
            return Err(PgpError::Gpg(error_text(&o.stderr, o.code)));
        }
        Ok(parse_secret_keys(&o.stdout))
    }

    /// Clear-signs `source` (any line ends) with `key` (fingerprint). The result has CR line ends.
    pub fn sign(&self, key: &str, comment: &str, source: &[u8]) -> Result<Vec<u8>, PgpError> {
        let input = TempFile::new()?;
        let output = TempFile::new()?;
        let status = TempFile::new()?;
        std::fs::write(&input.0, to_crlf(source))
            .map_err(|e| PgpError::NotStarted(e.to_string()))?;
        let o = self.run(&args::sign(&status.0, &output.0, key, comment, &input.0), true)?;
        if o.code != 0 || !status.read_text().contains("[GNUPG:] SIG_CREATED") {
            return Err(PgpError::Gpg(error_text(&o.stderr, o.code)));
        }
        Ok(ansi_armor_headers(&to_cr(&output.read())))
    }

    /// Checks a clear-signed message (bytes as received, trailing NULs ignored).
    pub fn check_signature(&self, data: &[u8], details: bool) -> Result<CheckResult, PgpError> {
        let input = TempFile::new()?;
        let status = TempFile::new()?;
        let end = data.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
        std::fs::write(&input.0, to_crlf(&data[..end]))
            .map_err(|e| PgpError::NotStarted(e.to_string()))?;
        let o = self.run(&args::verify(&status.0, &input.0), false)?;
        let mut info = parse_verify_status(&status.read_text())
            .ok_or_else(|| PgpError::Gpg(error_text(&o.stderr, o.code)))?;
        // a key the user's key ring lacks may be one collected from another station
        if !info.checked
            && let Some(g) = self.stations().filter(|g| g.home.as_deref().is_some_and(has_keys))
        {
            let status = TempFile::new()?;
            g.run(&args::verify(&status.0, &input.0), false)?;
            if let Some(i) = parse_verify_status(&status.read_text()).filter(|i| i.checked) {
                info = i;
            }
        }
        Ok(CheckResult {
            text: format_check_result(&info, details),
            sound: signature_sound(&info),
            info,
        })
    }

    /// Adds the keys of a public key block to the key ring. A block with secret key packets
    /// (possible under a PUBLIC KEY BLOCK header) is refused without importing anything.
    pub fn import_keys(&self, data: &[u8]) -> Result<String, PgpError> {
        let input = TempFile::new()?;
        let status = TempFile::new()?;
        let end = data.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
        std::fs::write(&input.0, to_crlf(&data[..end]))
            .map_err(|e| PgpError::NotStarted(e.to_string()))?;
        let o = self.run(&args::import_show_only(&input.0), false)?;
        if o.code != 0 {
            return Err(PgpError::Gpg(error_text(&o.stderr, o.code)));
        }
        if has_secret_keys(&o.stdout) {
            return Err(PgpError::Gpg(tr!(i18n::pgp::SECRET_KEY_REFUSED).into()));
        }
        // into the key ring of the keys of other stations (TR-7), if there is one
        let target = match self.stations() {
            Some(g) => {
                g.home.as_deref().map(create_home).transpose()?;
                g
            }
            None => self.clone(),
        };
        let o = target.run(&args::import(&status.0, &input.0), false)?;
        let (names, processed) = parse_import_status(&status.read_text());
        format_import_result(&names, processed, o.code, &o.stderr)
    }
}

/// Whether the key ring folder `dir` has a key ring (gpg makes `pubring.kbx` with the first
/// key; an older one `pubring.gpg`; one using keyboxd, as gpg 2.4.1 and later may set up,
/// `public-keys.d/pubring.db`).
fn has_keys(dir: &Path) -> bool {
    ["pubring.kbx", "pubring.gpg", "public-keys.d/pubring.db"].iter().any(|f| dir.join(f).is_file())
}

/// Creates a key ring folder that gpg accepts: elsewhere than on Windows only its owner may
/// enter it.
fn create_home(dir: &Path) -> Result<(), PgpError> {
    let mut b = std::fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(dir).map_err(|e| PgpError::NotStarted(format!("{}: {e}", dir.display())))
}

////////////////////////////////////////////////////////////////////////////////////////////////////
// Collecting received blocks

/// A complete block received on a channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PgpBlock {
    SignedMessage(Vec<u8>),
    PublicKeys(Vec<u8>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Collected {
    Block(PgpBlock),
    /// The block grew beyond `MAX_BLOCK` and was dropped.
    TooBig,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Signed,
    Keys,
}

/// Collects PGP blocks from the received lines of one connection.
#[derive(Clone, Debug, Default)]
pub struct PgpCollector {
    current: Option<(Kind, Vec<u8>)>,
}

impl PgpCollector {
    pub fn new() -> Self {
        Self::default()
    }

    /// One received line, with its CR at the end (a line without CR is a part of a line).
    pub fn receive(&mut self, line: &[u8]) -> Option<Collected> {
        match &mut self.current {
            None => {
                if line.len() >= 30 && line.starts_with(b"--") && line.ends_with(b"\r") {
                    let kind = if line.starts_with(b"-----BEGIN PGP SIGNED MESSAGE-----") {
                        Kind::Signed
                    } else if line.starts_with(b"-----BEGIN PGP PUBLIC KEY BLOCK-----") {
                        Kind::Keys
                    } else {
                        return None;
                    };
                    self.current = Some((kind, line.to_vec()));
                }
                None
            }
            Some((kind, buf)) => {
                if line.is_empty() {
                    return None;
                }
                buf.extend_from_slice(line);
                if line.ends_with(b"\r")
                    && (line.starts_with(b"-----END PGP SIGNATURE-----")
                        || line.starts_with(b"-----END PGP PUBLIC KEY BLOCK-----"))
                {
                    let kind = *kind;
                    let data = std::mem::take(buf);
                    self.current = None;
                    return Some(Collected::Block(match kind {
                        Kind::Signed => PgpBlock::SignedMessage(data),
                        Kind::Keys => PgpBlock::PublicKeys(data),
                    }));
                }
                if buf.len() > MAX_BLOCK {
                    self.current = None;
                    return Some(Collected::TooBig);
                }
                None
            }
        }
    }
}

/// What Paxon shows (and plays) for a collected block. `collect_keys`: public keys are added to
/// the key ring of the keys of other stations, if `gpg` has one, else to its key ring (off by
/// default).
pub fn handle_collected(
    gpg: &Gpg,
    c: &Collected,
    collect_keys: bool,
    details: bool,
) -> (String, Option<SoundEvent>) {
    let r = match c {
        Collected::TooBig => return (tr!(i18n::pgp_check::PGP_MESSAGE_TOO_BIG).to_string(), None),
        Collected::Block(PgpBlock::SignedMessage(d)) => {
            gpg.check_signature(d, details).map(|r| (r.text, Some(r.sound)))
        }
        Collected::Block(PgpBlock::PublicKeys(d)) => {
            if collect_keys {
                gpg.import_keys(d).map(|t| (t, None))
            } else {
                let t = tr!(i18n::pgp_check::NO_AUTO_ADD_PUBLIC_KEY);
                Ok((wrap_text(t, "\r", &[], 72 - REMOTE_PROMPT.len()), None))
            }
        }
    };
    r.unwrap_or_else(|e| (tr!(i18n::pgp_check::PGP_ERROR, e.to_string()), None))
}

#[cfg(test)]
mod tests;
