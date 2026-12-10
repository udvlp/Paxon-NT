//! What happens with a completely received file: a BinSplit part
//! waits in the folder for incomplete files until all parts are there and is then combined;
//! any other file is moved into the reception folder under the name the sender gave.

use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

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

/// Execute: stores the received file `path` (closed) whose sender named it `target_name` and
/// dated it `mtime`. The date is given to the file in the reception folder only; a BinSplit
/// part that waits for the others in the folder for incomplete files keeps the time it was
/// received ([`crate::storage::tidy_incomplete`] goes by it).
pub fn execute(
    path: &Path,
    target_name: &[u8],
    ctx: &Context,
    mtime: Option<std::time::SystemTime>,
    out: &mut Output,
) {
    let mut start = [0u8; 5];
    let is_binsplit =
        File::open(path).and_then(|mut f| f.read_exact(&mut start)).is_ok() && &start == b">BS<\n";
    // A file that only starts like a part but is none is stored like any other.
    if is_binsplit && bin_split_combine(path, ctx, out) {
        return;
    }
    if std::fs::create_dir_all(&ctx.reception_dir).is_err() {
        out.prompt(Notice::CreateFolderError(ctx.reception_dir.clone()));
        return;
    }
    let target =
        ctx.reception_dir.join(receive_file_name(target_name, "empfang.bin", &ctx.reception_dir));
    match move_unique(path, &target) {
        Ok(p) => {
            if let Some(t) = mtime {
                let _ = File::options().write(true).open(&p).and_then(|f| f.set_modified(t));
            }
            out.prompt(Notice::FileSaved(p.clone()));
            out.push(Action::Saved(p));
        }
        Err(_) => out.prompt(Notice::SaveError { target, kept: path.to_path_buf() }),
    }
}

/// Combines BinSplit parts: false if the file has no valid header or a CRC error; it is then
/// untouched.
fn bin_split_combine(path: &Path, ctx: &Context, out: &mut Output) -> bool {
    let Some(mut actual) = BinSplitPart::open_unchecked(path) else {
        return false;
    };
    if !actual.read_header() {
        out.prompt(Notice::BinSplitHeaderInvalid);
        return false;
    }
    if !actual.parse() {
        out.prompt(Notice::BinSplitWrongHeaderData);
        return false;
    }
    if !actual.check_part_crc() {
        out.prompt(Notice::BinSplitPartCrcError {
            name: ansi(&actual.file_name),
            part: actual.part_number,
            count: actual.part_count,
        });
        return false;
    }
    let count = actual.part_count as usize;
    let mut prompt = vec![Notice::BinSplitPartReceived {
        part: actual.part_number,
        name: ansi(&actual.file_name),
    }];
    let dir = path.parent().unwrap_or(Path::new("."));
    // All parts of the set in the folder, by part number; the one just received first. A
    // part number can be there more than once: a part sent again, or one that somebody else
    // made up (the header of a set is on the air, and a set is not bound to a station). Which
    // of them belong together, the accumulated CRCs tell.
    let own_index = actual.part_number as usize - 1;
    let mut candidates: Vec<Vec<BinSplitPart>> = (0..count).map(|_| Vec::new()).collect();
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
            let of_number = &mut candidates[other.part_number as usize - 1];
            // A defective copy is no candidate.
            if of_number.len() < MAX_CANDIDATES - 1 && other.check_part_crc() {
                of_number.push(other);
            }
        }
    }
    candidates[own_index].insert(0, actual);
    let missing: Vec<bool> = candidates.iter().map(Vec::is_empty).collect();
    if missing.iter().any(|&m| m) {
        prompt.push(Notice::BinSplitPartsMissing(missing));
        out.prompt(Notice::Joined(prompt));
        return true;
    }
    prompt.push(Notice::BinSplitAllParts);
    let parts: Vec<&BinSplitPart> = match choose_parts(&candidates) {
        Ok(chosen) => candidates.iter().zip(chosen).map(|(c, k)| &c[k]).collect(),
        Err(part_number) => {
            prompt.push(Notice::BinSplitAccumulatedCrcError(part_number));
            out.prompt(Notice::Joined(prompt));
            return true;
        }
    };
    if std::fs::create_dir_all(&ctx.reception_dir).is_err() {
        prompt.push(Notice::BinSplitFolderError(ctx.reception_dir.clone()));
        out.prompt(Notice::Joined(prompt));
        return true;
    }
    let name = receive_file_name(&parts[0].file_name, "binsplit.bin", &ctx.reception_dir);
    let wanted = ctx.reception_dir.join(name);
    let Ok((target, mut f)) = create_unique(&wanted) else {
        prompt.push(Notice::BinSplitCannotOpenTarget(wanted));
        out.prompt(Notice::Joined(prompt));
        return true;
    };
    let written =
        parts.iter().try_for_each(|p| p.copy_data(&mut f)).and_then(|_| f.sync_all()).is_ok();
    drop(f);
    if !written {
        prompt.push(Notice::BinSplitWriteError(target.clone()));
        // only the target file created here goes; if it cannot, the user hears why
        if let Err(e) = std::fs::remove_file(&target) {
            prompt.push(Notice::BinSplitCannotDeleteFile(target, e.to_string()));
        }
        out.prompt(Notice::Joined(prompt));
        return true;
    }
    // The set is combined: its parts go, and with them the candidates that were not taken.
    // They would never be combined, and would count as parts of the set should it come again.
    for p in candidates.iter().flatten() {
        if std::fs::remove_file(&p.path).is_err() {
            prompt.push(Notice::BinSplitCannotDeletePart(p.path.clone()));
        }
    }
    prompt.push(Notice::BinSplitSaved(target.clone()));
    out.prompt(Notice::Joined(prompt));
    out.push(Action::Saved(target));
    true
}

/// Files of one part number that are looked at; more of them are left alone. (Each candidate
/// can cost a pass over its data for every candidate of the part before.)
const MAX_CANDIDATES: usize = 16;

/// One candidate per part number (its index), such that each accumulated CRC continues that of
/// the part before: these parts were split from one file. `Err`: there is no such choice, with
/// the number of the furthest part no candidate fitted for.
fn choose_parts(candidates: &[Vec<BinSplitPart>]) -> Result<Vec<usize>, i64> {
    // A search with stepping back, without recursion (a set has up to 0xFFFF parts).
    // accs[i]: the CRC over the chosen parts before part i; next[i]: the candidate to try next.
    let mut chosen: Vec<usize> = Vec::new();
    let mut accs: Vec<u32> = vec![0xFFFF_FFFF];
    let mut next: Vec<usize> = vec![0];
    // (part, CRC before it) from which there is no way to the end
    let mut dead: HashSet<(usize, u32)> = HashSet::new();
    let mut furthest = 0;
    loop {
        let i = chosen.len();
        if i == candidates.len() {
            return Ok(chosen);
        }
        let acc = accs[i];
        let found = if dead.contains(&(i, acc)) {
            None
        } else {
            (next[i]..candidates[i].len())
                .find_map(|k| candidates[i][k].accumulated_crc(acc).map(|a| (k, a)))
        };
        match found {
            Some((k, a)) => {
                next[i] = k + 1;
                chosen.push(k);
                accs.push(a);
                next.push(0);
            }
            None => {
                furthest = furthest.max(i);
                dead.insert((i, acc));
                accs.pop();
                next.pop();
                if chosen.pop().is_none() {
                    return Err(furthest as i64 + 1);
                }
            }
        }
    }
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
