//! Comparison of a rendered form with its reference image (taken with `Tools/FormShot` of the
//! Delphi version).

use widgets::{Bitmap, Rgb};

pub struct Diff {
    /// Pixels that differ at all.
    pub differing: usize,
    /// Pixels that differ by more than 48 in a channel: visible differences, not text fringes.
    pub strong: usize,
    pub total: usize,
    /// Bounding box of the strong differences.
    pub bounds: Option<(i32, i32, i32, i32)>,
    /// The reference, faded, with differing pixels red (strong) and orange (weak).
    pub image: Bitmap,
}

impl Diff {
    pub fn equal_percent(&self) -> f64 {
        100.0 * (self.total - self.differing) as f64 / self.total.max(1) as f64
    }

    pub fn strong_percent(&self) -> f64 {
        100.0 * self.strong as f64 / self.total.max(1) as f64
    }
}

pub fn compare(reference: &Bitmap, rendered: &Bitmap) -> Diff {
    let (w, h) =
        (reference.width().max(rendered.width()), reference.height().max(rendered.height()));
    let mut image = Bitmap::new(w, h, Rgb(0xFF00FF));
    let (mut differing, mut strong) = (0, 0);
    let mut bounds: Option<(i32, i32, i32, i32)> = None;
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let (a, b) = (reference.get_px(x, y), rendered.get_px(x, y));
            let delta = match (a, b) {
                (Some(a), Some(b)) => {
                    [a.r().abs_diff(b.r()), a.g().abs_diff(b.g()), a.b().abs_diff(b.b())]
                        .into_iter()
                        .max()
                        .unwrap()
                }
                _ => 255,
            };
            let base = a.unwrap_or(Rgb(0));
            let grey = ((base.r() as u32 + base.g() as u32 + base.b() as u32) / 3) as u8;
            let faded = 160 + (grey / 3);
            let c = if delta > 48 {
                strong += 1;
                bounds = Some(match bounds {
                    None => (x, y, x, y),
                    Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
                });
                Rgb::hex(0xFF0000)
            } else if delta > 0 {
                Rgb::hex(0xFFA000)
            } else {
                Rgb::new(faded, faded, faded)
            };
            if delta > 0 {
                differing += 1;
            }
            image.set(x, y, c);
        }
    }
    Diff { differing, strong, total: (w * h) as usize, bounds, image }
}

/// What a form differs from its reference image by, as a baseline records it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// Pixels that differ at all.
    pub differing: usize,
    /// Pixels that differ visibly (see [`Diff::strong`]).
    pub strong: usize,
    /// The form is drawn at the size of its reference image.
    pub size_ok: bool,
}

/// The counts of every reference image by its name.
pub type Baseline = std::collections::BTreeMap<String, Counts>;

const BASELINE_HEADER: &str = "\
# Differences between the forms as drawn and the reference images of this folder's scale,
# recorded with Microsoft's Tahoma (another Tahoma gives other counts).
# Compared by: paxon-dev --check <reference dir> [--scale 2] --baseline <this file>
# Rewritten with --bless added. No count may rise.
# name\tdiffering\tstrong\tsize_ok
";

/// The baseline as the text of its file: a line `name differing strong size_ok` per image,
/// tab separated, sorted by name.
pub fn format_baseline(baseline: &Baseline) -> String {
    let mut out = BASELINE_HEADER.to_string();
    for (name, c) in baseline {
        let size = if c.size_ok { "ok" } else { "wrong" };
        out.push_str(&format!("{name}\t{}\t{}\t{size}\n", c.differing, c.strong));
    }
    out
}

/// Reads the text of a baseline file; lines with `#` are comments.
pub fn parse_baseline(text: &str) -> Result<Baseline, String> {
    let mut out = Baseline::new();
    for (no, line) in text.lines().enumerate() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let wrong = || format!("line {}: `name differing strong ok|wrong` expected", no + 1);
        let parts: Vec<&str> = line.split_whitespace().collect();
        let &[name, differing, strong, size] = parts.as_slice() else { return Err(wrong()) };
        let size_ok = match size {
            "ok" => true,
            "wrong" => false,
            _ => return Err(wrong()),
        };
        let counts = Counts {
            differing: differing.parse().map_err(|_| wrong())?,
            strong: strong.parse().map_err(|_| wrong())?,
            size_ok,
        };
        if out.insert(name.to_string(), counts).is_some() {
            return Err(format!("line {}: {name} twice", no + 1));
        }
    }
    Ok(out)
}

/// The check held against its baseline.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Verdict {
    /// What got worse or cannot be compared, a line each: the check fails.
    pub worse: Vec<String>,
    /// What got better, a line each: the baseline is to be written again.
    pub better: Vec<String>,
}

/// Compares the counts of now with the recorded ones. Worse: a count that rose, a size that
/// was right, an image the baseline does not know, an image of the baseline that is gone.
pub fn judge(recorded: &Baseline, now: &Baseline) -> Verdict {
    let mut v = Verdict::default();
    for (name, n) in now {
        let Some(r) = recorded.get(name) else {
            v.worse.push(format!("{name}: not in the baseline"));
            continue;
        };
        let mut worse = Vec::new();
        let mut better = Vec::new();
        for (what, was, is) in
            [("differing", r.differing, n.differing), ("strong", r.strong, n.strong)]
        {
            if is > was {
                worse.push(format!("{what} {was} -> {is}"));
            } else if is < was {
                better.push(format!("{what} {was} -> {is}"));
            }
        }
        match (r.size_ok, n.size_ok) {
            (true, false) => worse.push("size wrong".to_string()),
            (false, true) => better.push("size ok".to_string()),
            _ => {}
        }
        if !worse.is_empty() {
            v.worse.push(format!("{name}: {}", worse.join(", ")));
        }
        if !better.is_empty() {
            v.better.push(format!("{name}: {}", better.join(", ")));
        }
    }
    for name in recorded.keys().filter(|k| !now.contains_key(*k)) {
        v.worse.push(format!("{name}: in the baseline, but no reference image"));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(differing: usize, strong: usize, size_ok: bool) -> Counts {
        Counts { differing, strong, size_ok }
    }

    fn baseline(entries: &[(&str, Counts)]) -> Baseline {
        entries.iter().map(|&(n, c)| (n.to_string(), c)).collect()
    }

    #[test]
    fn compare_counts_differing_and_strong_pixels() {
        let grey = Rgb::new(100, 100, 100);
        let reference = Bitmap::new(4, 3, grey);
        let mut rendered = Bitmap::new(4, 3, grey);
        let d = compare(&reference, &rendered);
        assert_eq!((d.differing, d.strong, d.total, d.bounds), (0, 0, 12, None));
        assert_eq!(d.equal_percent(), 100.0);
        // a weak difference (48 in a channel), a strong one (49)
        rendered.set(1, 1, Rgb::new(100, 148, 100));
        rendered.set(2, 2, Rgb::new(51, 100, 100));
        let d = compare(&reference, &rendered);
        assert_eq!((d.differing, d.strong, d.bounds), (2, 1, Some((2, 2, 2, 2))));
        // another size: what one image lacks differs strongly
        let wider = Bitmap::new(5, 3, grey);
        let d = compare(&reference, &wider);
        assert_eq!((d.differing, d.strong, d.total), (3, 3, 15));
        assert_eq!(d.bounds, Some((4, 0, 4, 2)));
    }

    #[test]
    fn a_baseline_is_read_as_written() {
        let b = baseline(&[
            ("settings-3", counts(120, 7, true)),
            ("main", counts(0, 0, true)),
            ("splash", counts(5000, 4000, false)),
        ]);
        let text = format_baseline(&b);
        assert!(
            text.contains("\nmain\t0\t0\tok\nsettings-3\t120\t7\tok\nsplash\t5000\t4000\twrong\n")
        );
        assert_eq!(parse_baseline(&text), Ok(b));
        assert_eq!(parse_baseline("# only a comment\n\n"), Ok(Baseline::new()));
        for wrong in
            ["main 1 2", "main 1 2 ok 3", "main x 2 ok", "main 1 2 yes", "a 1 1 ok\na 1 1 ok"]
        {
            assert!(parse_baseline(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_count_that_rises_is_worse_one_that_falls_better() {
        let recorded = baseline(&[
            ("a", counts(10, 2, true)),
            ("b", counts(10, 2, true)),
            ("c", counts(10, 2, false)),
            ("d", counts(10, 2, true)),
            ("gone", counts(1, 1, true)),
        ]);
        assert_eq!(judge(&recorded, &recorded), Verdict::default());
        let now = baseline(&[
            ("a", counts(10, 3, true)),
            ("b", counts(9, 2, true)),
            ("c", counts(11, 1, true)),
            ("d", counts(10, 2, false)),
            ("new", counts(0, 0, true)),
        ]);
        let v = judge(&recorded, &now);
        assert_eq!(
            v.worse,
            [
                "a: strong 2 -> 3",
                "c: differing 10 -> 11",
                "d: size wrong",
                "new: not in the baseline",
                "gone: in the baseline, but no reference image",
            ]
        );
        assert_eq!(v.better, ["b: differing 10 -> 9", "c: strong 2 -> 1, size ok"]);
    }
}
