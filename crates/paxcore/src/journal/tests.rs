use super::*;
use crate::api::OutputKind::{Info, Received, Sent, Status};

fn text(l: &JournalLine) -> String {
    l.runs.iter().map(|r| r.text.as_str()).collect()
}

fn texts(j: &Journal) -> Vec<String> {
    j.lines.iter().map(text).collect()
}

#[test]
fn lines_with_their_runs_ends_and_marks() {
    let mut j = Journal::new(10);
    j.write(Received, "Hallo ", 100);
    j.write(Received, "Welt\nzwei", 100);
    j.write(Sent, "x\n", 101);
    j.write(Received, "\n", 102);
    j.mark(LineMark::Connected);
    j.write(Status, "*** Connected", 103);
    assert_eq!(texts(&j), ["Hallo Welt", "zweix", "", "*** Connected"]);
    let l = &j.lines;
    assert_eq!(l[0].runs.len(), 1, "the same kind in the same second: one run");
    assert_eq!(l[0].end, Some(100));
    assert_eq!(
        l[1].runs.iter().map(|r| (r.kind, r.time)).collect::<Vec<_>>(),
        [(Received, 100), (Sent, 101)]
    );
    assert_eq!((l[2].end, l[3].end), (Some(102), None));
    assert_eq!(l[3].mark, Some(LineMark::Connected));
    assert_eq!(l.iter().map(|l| l.no).collect::<Vec<_>>(), [0, 1, 2, 3]);
}

/// A stream without line ends is broken into lines of at most [`MAX_LINE`] bytes, at the
/// border of a character (CC-32).
#[test]
fn a_line_without_end_is_broken() {
    let mut j = Journal::new(10);
    let long = "ä".repeat(MAX_LINE);
    j.write(Received, "ab", 1);
    j.write(Received, &long, 1);
    j.write(Sent, "\nnext", 2);
    let t = texts(&j);
    assert!(j.lines.iter().all(|l| text(l).len() <= MAX_LINE), "{:?}", t.iter().map(String::len));
    assert_eq!(t.concat(), format!("ab{long}next"));
    assert_eq!(t.len(), 4, "ab + 2 bytes each, broken twice; next");
    assert!(j.lines.iter().take(3).all(|l| l.end.is_some()));
}

#[test]
fn a_list_line_is_the_one_above_the_cursor() {
    let mut j = Journal::new(10);
    j.write(Received, "12 DL1ABC Erste\n", 1);
    j.list_line();
    j.write(Received, "13 DL2XYZ Zwei", 1);
    // the open line is the cursor's: the one above it
    j.list_line();
    assert_eq!(j.lines.iter().map(|l| l.list).collect::<Vec<_>>(), [true, false]);
    j.write(Received, "te\n", 1);
    j.list_line();
    assert!(j.lines[1].list);
}

#[test]
fn the_ring_keeps_the_last_lines_and_pages_count_back() {
    let mut j = Journal::new(3);
    for i in 0..5 {
        j.write(Info, &format!("{i}\n"), i);
    }
    assert_eq!(texts(&j), ["2", "3", "4"]);
    assert_eq!(j.page(None, 2).iter().map(text).collect::<Vec<_>>(), ["3", "4"]);
    assert_eq!(j.page(Some(4), 5).iter().map(text).collect::<Vec<_>>(), ["2", "3"]);
    assert!(j.page(Some(2), 5).is_empty());
    j.clear();
    assert!(j.page(None, 5).is_empty());
    j.write(Info, "neu", 9);
    assert_eq!(j.lines[0].no, 5, "the numbers go on");
    j.resize(1);
    j.write(Info, "\nund", 9);
    assert_eq!(texts(&j), ["und"]);
}

fn folder(dir: &Path) -> JournalFolder {
    JournalFolder { dir: dir.join("Text Buffers"), legacy: None }
}

#[test]
fn the_file_keeps_the_lines_across_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let f = folder(dir.path());
    let mut j = Journal::open(1, 8, &f, true);
    j.write(Received, "eins\nzwei ", 10);
    j.save();
    j.write(Sent, "drei\n", 11);
    j.mark(LineMark::Disconnected);
    j.save();
    // a line longer than a slot, of more runs than a slot holds
    let long: String = (0..700).map(|i| char::from(b'a' + (i % 26) as u8)).collect();
    j.write(Info, &long, 12);
    for i in 0..10 {
        j.write(if i % 2 == 0 { Received } else { Sent }, "äöü", 13);
    }
    j.list_line();
    j.save();
    let want: Vec<JournalLine> = j.lines.iter().cloned().collect();
    drop(j);
    let mut again = Journal::open(1, 8, &f, false);
    assert_eq!(again.lines.iter().cloned().collect::<Vec<_>>(), want);
    again.write(Info, "\nweiter", 14);
    assert_eq!(again.lines.back().unwrap().no, 3);
    assert!(journal_file(&f.dir, 1).exists());
    again.remove();
    assert!(!journal_file(&f.dir, 1).exists());
}

/// A damaged slot loses its line, not the journal; numbers at their end do not overflow
/// (CC-33).
#[test]
fn a_damaged_slot_loses_its_line_only() {
    let dir = tempfile::tempdir().unwrap();
    let f = folder(dir.path());
    let mut j = Journal::open(3, 8, &f, true);
    j.write(Received, "eins\nzwei\ndrei\n", 1);
    j.save();
    drop(j);
    let path = journal_file(&f.dir, 3);
    let mut b = std::fs::read(&path).unwrap();
    let slot = |k: usize| 64 + k * file::SLOT;
    // a kind of run no version knows
    b[slot(1) + 24] = 200;
    // the last number there is
    b[slot(2)..slot(2) + 8].copy_from_slice(&u64::MAX.to_le_bytes());
    std::fs::write(&path, &b).unwrap();
    let mut j = Journal::open(3, 8, &f, false);
    assert_eq!(texts(&j), ["eins", "drei"]);
    j.write(Received, "vier\n", 2);
    assert_eq!(texts(&j), ["eins", "drei", "vier"]);
    // an old console buffer scrolled to the end of the numbers
    let mut old = pxm(4, &[("ab", 7, false, 0, 0), ("cd", 7, false, 0, 0)]);
    old[16..24].copy_from_slice(&u64::MAX.to_le_bytes());
    assert!(legacy::read_pxm(&old, 0).is_some());
}

#[test]
fn a_full_ring_of_slots_drops_the_oldest_lines_whole() {
    let dir = tempfile::tempdir().unwrap();
    let f = folder(dir.path());
    let mut j = Journal::open(2, 3, &f, true);
    let long = "x".repeat(600);
    j.write(Received, &format!("{long}\nkurz\n{long}"), 1);
    j.save();
    drop(j);
    // three slots: the first long line (three slots) is written over
    let again = Journal::open(2, 3, &f, false);
    assert_eq!(texts(&again), [long]);
}

#[test]
fn cleared_and_resized_journals_are_saved_as_such() {
    let dir = tempfile::tempdir().unwrap();
    let f = folder(dir.path());
    let mut j = Journal::open(0, 5, &f, true);
    j.write(Received, "a\nb\nc\n", 1);
    j.save();
    j.resize(2);
    j.save();
    drop(j);
    let mut j = Journal::open(0, 2, &f, false);
    assert_eq!(texts(&j), ["b", "c"]);
    j.clear();
    j.save();
    drop(j);
    assert!(Journal::open(0, 2, &f, false).lines.is_empty());
}

/// A `.pxm` file of earlier versions: `rows` lines of `cols` columns, each (text, colour,
/// wrapped, image, line type), the first written at slot 1 of the ring.
fn pxm(cols: usize, lines: &[(&str, u8, bool, u8, u8)]) -> Vec<u8> {
    let rows = lines.len();
    let slot = 20 + 5 * cols;
    let mut b = vec![0u8; 64 + rows * slot];
    b[..8].copy_from_slice(b"PXCM\x01\0\0\0");
    b[8..12].copy_from_slice(&(cols as u32).to_le_bytes());
    b[12..16].copy_from_slice(&(rows as u32).to_le_bytes());
    b[16..24].copy_from_slice(&1u64.to_le_bytes());
    for (y, &(t, colour, wrapped, image, line_type)) in lines.iter().enumerate() {
        let at = 64 + ((y + 1) % rows) * slot;
        let s = &mut b[at..at + slot];
        let blank = t.is_empty() && y == 0;
        if !blank {
            s[0..4].copy_from_slice(&(y as u32 + 1).to_le_bytes());
            s[8..16].copy_from_slice(&(1000 + y as i64).to_le_bytes());
        }
        s[4] = line_type;
        s[5] = image;
        s[6] = u8::from(wrapped);
        s[16..20].copy_from_slice(&(t.chars().count() as u32).to_le_bytes());
        for (i, c) in t.chars().enumerate() {
            s[20 + 4 * i..24 + 4 * i].copy_from_slice(&u32::from(c).to_le_bytes());
            s[20 + 4 * cols + i] = colour;
        }
    }
    b
}

#[test]
fn a_buffer_of_an_earlier_version_is_taken_over() {
    let dir = tempfile::tempdir().unwrap();
    let f = folder(dir.path());
    std::fs::create_dir_all(&f.dir).unwrap();
    let old = pxm(
        4,
        &[
            ("", 15, false, 0, 0),
            ("abcd", 10, false, 0, 0),
            ("ef", 10, true, 0, 0),
            ("*** ", 15, false, 5, 0),
            ("12 x", 10, false, 4, 1),
            ("ok", 1, false, 0, 0),
        ],
    );
    std::fs::write(pxm_file(&f.dir, 3), old).unwrap();
    let j = Journal::open(3, 10, &f, false);
    assert_eq!(texts(&j), ["abcdef", "*** ", "12 x", "ok"]);
    let l = &j.lines;
    // the wrapped line: its rows' times
    assert_eq!(l[0].runs.iter().map(|r| r.time).collect::<Vec<_>>(), [1001, 1002]);
    assert_eq!(l[0].runs[0].kind, Received);
    assert_eq!(l[1].mark, Some(LineMark::Connected));
    assert_eq!(l[1].runs[0].kind, Status);
    assert!(l[2].list);
    assert_eq!(l[3].runs[0].kind, Sent);
    assert_eq!(l[3].end, None, "the cursor's line stays open");
    assert_eq!(l[2].end, Some(1005));
    // taken over once: the old file is gone, the journal has it
    assert!(!pxm_file(&f.dir, 3).exists());
    assert_eq!(texts(&Journal::open(3, 10, &f, false)), texts(&j));
}

/// An open last line longer than [`MAX_LINE`] (many wrapped rows; the journals of 4.0.4035 had
/// no limit either) is ended by what is written next.
#[test]
fn an_overlong_line_taken_over_is_ended() {
    let dir = tempfile::tempdir().unwrap();
    let f = folder(dir.path());
    std::fs::create_dir_all(&f.dir).unwrap();
    let row = "x".repeat(80);
    let mut rows = vec![("", 15, false, 0, 0)];
    rows.extend((0..60).map(|i| (row.as_str(), 10, i > 0, 0, 0)));
    std::fs::write(pxm_file(&f.dir, 1), pxm(80, &rows)).unwrap();
    let mut j = Journal::open(1, 100, &f, false);
    j.write(Received, "weiter", 2000);
    assert_eq!(texts(&j), [row.repeat(60), "weiter".into()]);
    assert_eq!(j.lines[0].end, Some(2000));
}

/// A damaged header of an old buffer: a width no memory holds.
#[test]
fn an_old_buffer_with_a_damaged_header_is_none() {
    let mut old = pxm(4, &[("ab", 7, false, 0, 0)]);
    for cols in [u32::MAX, 0x4000_0000, 0x3333_3333] {
        old[8..12].copy_from_slice(&cols.to_le_bytes());
        assert!(legacy::read_pxm(&old, 0).is_none(), "{cols}");
    }
}

/// The file has its room on the disk, one made with holes by an earlier version too: a write
/// through the mapping into a hole of a full disk would end the core (SIGBUS).
#[cfg(unix)]
#[test]
fn the_file_has_no_holes() {
    use std::os::unix::fs::MetadataExt;
    let dir = tempfile::tempdir().unwrap();
    let f = folder(dir.path());
    let path = journal_file(&f.dir, 1);
    let full = || {
        let m = std::fs::metadata(&path).unwrap();
        assert!(m.blocks() * 512 >= m.len(), "{} blocks for {} bytes", m.blocks(), m.len());
    };
    let mut j = Journal::open(1, 1000, &f, true);
    full();
    j.write(Received, "eins\n", 1);
    j.save();
    j.resize(2000);
    full();
    j.save();
    drop(j);
    // as an earlier version left it: only what was written has its room
    let data = std::fs::read(&path).unwrap();
    let sparse = std::fs::File::create(&path).unwrap();
    std::os::unix::fs::FileExt::write_all_at(&sparse, &data[..1000], 0).unwrap();
    sparse.set_len(data.len() as u64).unwrap();
    drop(sparse);
    let j = Journal::open(1, 2000, &f, false);
    full();
    assert_eq!(texts(&j), ["eins"]);
}

/// A buffer file of the earlier Paxon: 3 columns, 4 lines, the ring starting at line 2.
fn pxn() -> Vec<u8> {
    let (c, rows) = (3usize, 4usize);
    let mut b = vec![0u8; 92 + (c + 20) * rows * 2];
    b[..12].copy_from_slice(b"PaxonConsole");
    b[64..68].copy_from_slice(&5u32.to_le_bytes());
    b[68..72].copy_from_slice(&3i32.to_le_bytes());
    b[72..76].copy_from_slice(&(rows as i32).to_le_bytes());
    b[76..80].copy_from_slice(&2i32.to_le_bytes());
    let stride = 2 * c + 20;
    let lines = [("ab", 8u32), ("x", 9), ("", 6), ("\u{e4}cd", 7)];
    for (idx, (t, abs)) in lines.iter().enumerate() {
        let s = &mut b[92 + idx * stride..][..stride];
        s[0..4].copy_from_slice(&abs.to_le_bytes());
        s[8] = t.chars().count() as u8;
        s[10] = if idx == 3 { 5 } else { 0 };
        for (i, ch) in t.chars().enumerate() {
            s[20 + i] = ch as u32 as u8;
            s[20 + c + i] = 10;
        }
    }
    b
}

#[test]
fn the_earlier_paxons_buffers_are_taken_over_at_the_first_start_only() {
    let dir = tempfile::tempdir().unwrap();
    let legacy = tempfile::tempdir().unwrap();
    std::fs::write(legacy.path().join("Buffer01.pxn"), pxn()).unwrap();
    let f =
        JournalFolder { dir: dir.path().join("Text Buffers"), legacy: Some(legacy.path().into()) };
    let j = Journal::open(1, 10, &f, true);
    assert_eq!(texts(&j), ["", "\u{e4}cd", "ab", "x"]);
    assert_eq!(j.lines[1].mark, Some(LineMark::Connected));
    assert_eq!(j.lines[2].runs[0].kind, Received);
    // not the first start: nothing of it
    assert!(Journal::open(2, 10, &f, false).lines.is_empty());
}

#[test]
fn the_highest_channel_with_a_journal() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(highest_channel(dir.path()), None);
    std::fs::write(journal_file(dir.path(), 0), b"").unwrap();
    assert_eq!(highest_channel(dir.path()), None, "the monitor is no channel");
    std::fs::write(journal_file(dir.path(), 5), b"").unwrap();
    std::fs::write(pxm_file(dir.path(), 9), b"").unwrap();
    assert_eq!(highest_channel(dir.path()), Some(9));
    remove_above(dir.path(), 4);
    assert_eq!(highest_channel(dir.path()), None);
}

/// A complete line keeps no room to grow, written or read from its file (they are most of the
/// memory a core without a window needs).
#[test]
fn complete_lines_keep_no_spare_room() {
    let dir = tempfile::tempdir().unwrap();
    let folder = JournalFolder { dir: dir.path().join("Text Buffers"), legacy: None };
    let check = |j: &Journal| {
        assert_eq!(j.lines.len(), 3);
        for l in &j.lines {
            assert_eq!(l.runs.capacity(), l.runs.len());
            assert!(l.runs.iter().all(|r| r.text.capacity() == r.text.len()), "{l:?}");
        }
    };
    let mut j = Journal::open(1, 10, &folder, false);
    for part in ["eine Ze", "ile\nzwei\ndr", "ei\n"] {
        j.write(OutputKind::Received, part, 5);
    }
    check(&j);
    j.flush();
    drop(j);
    check(&Journal::open(1, 10, &folder, false));
}
