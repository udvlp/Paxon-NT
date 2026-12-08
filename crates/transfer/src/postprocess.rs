//! What happens with a completely received file: a BinSplit part
//! waits in the folder for incomplete files until all parts are there and is then combined;
//! any other file is moved into the reception folder under the name the sender gave.

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use i18n::{received_files as R, tr};

use crate::binsplit::BinSplitPart;
use crate::common::*;

/// A new empty file with a random name in `dir`.
pub fn create_incomplete_file(dir: &Path) -> std::io::Result<(PathBuf, File)> {
    std::fs::create_dir_all(dir)?;
    let mut last = None;
    for _ in 0..10 {
        let name = random_name();
        let p = dir.join(format!("{name}.pxf"));
        match std::fs::OpenOptions::new().read(true).write(true).create_new(true).open(&p) {
            Ok(f) => return Ok((p, f)),
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("no file name")))
}

/// 32 hex digits from time, process and a counter.
fn random_name() -> String {
    use md5::{Digest, Md5};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut h = Md5::new();
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    h.update(t.as_nanos().to_le_bytes());
    h.update(std::process::id().to_le_bytes());
    h.update(COUNTER.fetch_add(1, Ordering::Relaxed).to_le_bytes());
    let d: [u8; 16] = h.finalize().into();
    d.iter().map(|b| format!("{b:02X}")).collect()
}

/// Execute: stores the received file `path` (closed) whose sender named it `target_name`.
pub fn execute(path: &Path, target_name: &[u8], ctx: &Context, out: &mut Output) {
    let mut start = [0u8; 5];
    let is_binsplit =
        File::open(path).and_then(|mut f| f.read_exact(&mut start)).is_ok() && &start == b">BS<\n";
    // A file that only starts like a part but is none is stored like any other.
    if is_binsplit && bin_split_combine(path, ctx, out) {
        return;
    }
    if std::fs::create_dir_all(&ctx.reception_dir).is_err() {
        out.prompt(tr!(R::ERROR_CREATING_FOLDER, ctx.reception_dir.display().to_string()));
        return;
    }
    let target =
        ctx.reception_dir.join(receive_file_name(target_name, "empfang.bin", &ctx.reception_dir));
    match move_unique(path, &target) {
        Ok(p) => {
            out.prompt(tr!(R::FILE_SAVED, p.display().to_string()));
            out.push(Action::Saved(p));
        }
        Err(_) => out.prompt(tr!(
            R::ERROR_SAVING_FILE,
            target.display().to_string(),
            path.display().to_string()
        )),
    }
}

/// Combines BinSplit parts: false if the file has no valid header or a CRC error; it is then
/// untouched.
fn bin_split_combine(path: &Path, ctx: &Context, out: &mut Output) -> bool {
    let Some(mut actual) = BinSplitPart::open_unchecked(path) else {
        return false;
    };
    if !actual.read_header() {
        out.prompt(format!("{}\r", tr!(R::HEADER_INVALID_OR_TOO_SHORT)));
        return false;
    }
    if !actual.parse() {
        out.prompt(format!("{}\r", tr!(R::WRONG_DATA_IN_HEADER)));
        return false;
    }
    if !actual.check_part_crc() {
        out.prompt(format!(
            "{}\r",
            tr!(R::CRC_ERROR, ansi(&actual.file_name), actual.part_number, actual.part_count)
        ));
        return false;
    }
    let count = actual.part_count as usize;
    let mut prompt =
        format!("{}\r", tr!(R::PART_RECEIVED, actual.part_number, ansi(&actual.file_name)));
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut others: Vec<Option<BinSplitPart>> = (0..count).map(|_| None).collect();
    let own_index = actual.part_number as usize - 1;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_file() || p.file_name() == path.file_name() {
                continue;
            }
            let Some(mut other) = BinSplitPart::open(&p) else {
                continue;
            };
            if !other.same_set(&actual) {
                continue;
            }
            let i = other.part_number as usize - 1;
            // A defective copy must not take the place of a good one.
            if i != own_index && others[i].is_none() && other.check_part_crc() {
                others[i] = Some(other);
            }
        }
    }
    let missing: Vec<bool> = (0..count).map(|i| i != own_index && others[i].is_none()).collect();
    if missing.iter().any(|&m| m) {
        prompt.push_str(&format!("{}\r", tr!(R::PARTS_MISSING)));
        prompt.push_str(&format!("{} {}\r", tr!(R::DEC), parts_as_string(&missing, false)));
        prompt.push_str(&format!("{} {}\r", tr!(R::HEX), parts_as_string(&missing, true)));
        out.prompt(prompt);
        return true;
    }
    prompt.push_str(&format!("{}\r\r", tr!(R::ALL_PARTS_AVAILABLE)));
    let mut parts: Vec<&mut BinSplitPart> = Vec::with_capacity(count);
    {
        let mut own = Some(&mut actual);
        for (i, o) in others.iter_mut().enumerate() {
            if i == own_index {
                parts.push(own.take().expect("own part"));
            } else {
                parts.push(o.as_mut().expect("all parts present"));
            }
        }
    }
    let mut has_error = false;
    let mut acc: u32 = 0xFFFF_FFFF;
    for p in parts.iter_mut() {
        if !p.check_accumulated_crc(&mut acc) {
            prompt.push_str(&tr!(R::ERROR_IN_ACCUMULATED_CRC, p.part_number));
            has_error = true;
            break;
        }
    }
    if !has_error && std::fs::create_dir_all(&ctx.reception_dir).is_err() {
        prompt.push_str(&tr!(
            R::RECEIVED_FILE_NOT_SAVED_FOLDER_COULD_NOT_CREATE_FOLDER,
            ctx.reception_dir.display().to_string()
        ));
        has_error = true;
    }
    if !has_error {
        let name = receive_file_name(&parts[0].file_name, "binsplit.bin", &ctx.reception_dir);
        let target = unique_path(&ctx.reception_dir.join(name));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&target) {
            Err(_) => {
                prompt
                    .push_str(&tr!(R::CANNOT_OPEN_DESTINATION_FILE, target.display().to_string()));
            }
            Ok(mut f) => {
                let mut ok = true;
                for p in parts.iter_mut() {
                    if p.data().and_then(|d| f.write_all(&d)).is_err() {
                        prompt.push_str(&tr!(
                            R::ERROR_WRITING_DESTINATION_FILE,
                            target.display().to_string()
                        ));
                        ok = false;
                        break;
                    }
                }
                if ok && f.sync_all().is_err() {
                    prompt.push_str(&tr!(
                        R::ERROR_WRITING_DESTINATION_FILE,
                        target.display().to_string()
                    ));
                    ok = false;
                }
                drop(f);
                if !ok {
                    // only the target file created here goes; if it cannot, the user hears why
                    if let Err(e) = std::fs::remove_file(&target) {
                        prompt.push_str(&tr!(
                            R::CANNOT_DELETE_FILE,
                            target.display().to_string(),
                            e.to_string()
                        ));
                    }
                } else {
                    let paths: Vec<PathBuf> = parts.iter().map(|p| p.path.clone()).collect();
                    drop(parts);
                    drop(others);
                    drop(actual);
                    for p in paths {
                        if std::fs::remove_file(&p).is_err() {
                            prompt.push_str(&tr!(R::CANNOT_DELETE_PART, p.display().to_string()));
                        }
                    }
                    prompt.push_str(&tr!(R::RECEIVED_FILE_SAVED, target.display().to_string()));
                    out.prompt(prompt);
                    out.push(Action::Saved(target));
                    return true;
                }
            }
        }
    }
    out.prompt(prompt);
    true
}

/// The missing parts as "1, 3..5, 8" (decimal or two-digit hex).
pub fn parts_as_string(missing: &[bool], hex: bool) -> String {
    let as_str = |i: usize| {
        if hex { format!("{:02X}", i + 1) } else { (i + 1).to_string() }
    };
    let Some(h) = missing.iter().rposition(|&m| m) else {
        return String::new();
    };
    let mut s = String::new();
    let mut in_range = false;
    for n in 0..=h {
        if missing[n] {
            if n < h && missing[n + 1] {
                if !in_range {
                    in_range = true;
                    s.push_str(&as_str(n));
                    s.push_str("..");
                }
            } else {
                in_range = false;
                s.push_str(&as_str(n));
                if n < h {
                    s.push_str(", ");
                }
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_parts_text() {
        let m = [true, false, true, true, true, false, false, true, false];
        assert_eq!(parts_as_string(&m, false), "1, 3..5, 8");
        assert_eq!(parts_as_string(&m, true), "01, 03..05, 08");
        assert_eq!(parts_as_string(&[false, false], false), "");
    }
}
