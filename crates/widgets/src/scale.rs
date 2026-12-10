//! The drawing scale: how many physical pixels a logical (96 dpi) pixel covers.
//!
//! The forms are laid out in logical pixels, as the Delphi DFMs give them. A window is drawn at
//! its display's scale: Windows' 125 %, 150 %, 175 % as well as the whole factors. The scale
//! is kept as dots per inch (96 = 100 %, 120 = 125 %, 144 = 150 %, 192 = 200 %), so every
//! position comes out of integer arithmetic, the same on every system.
//!
//! **The rounding rule.** A logical coordinate `v` lies at physical pixel
//! `px(v) = ⌊(v · dpi + 48) / 96⌋`: `MulDiv(v, dpi, 96)` as Windows scales coordinates for
//! per-monitor DPI, rounding halves up (also for negative `v`, so that the mapping is
//! monotonic). Edges are scaled, never widths: a logical rectangle covers the physical pixels
//! from `px(left)` to `px(right)`, so neighbouring rectangles meet without gaps or overlaps and a
//! rectangle's physical width depends on where it lies (a 3 px wide control at 125 % is 3 or 4
//! physical pixels wide). Coordinates are mapped as absolute positions in the bitmap, never
//! relative to a parent, for the same reason. At a whole factor `px(v)` is `v · factor` exactly,
//! so 100 % and 200 % draw as before.
//!
//! The way back (mouse positions, window sizes): a physical pixel `p` belongs to the logical
//! pixel `v` whose physical pixels `px(v)..px(v + 1)` hold it, the largest `v` with
//! `px(v) ≤ p` ([`Scale::logical`]).

use std::fmt;

/// A drawing scale in dots per inch (96: 100 %). Never below 96.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Scale(u32);

/// The dots per inch of a logical pixel.
const BASE: i64 = 96;

impl Scale {
    /// 100 %.
    pub const ONE: Scale = Scale(96);
    /// The largest scale (500 %, the most Windows offers).
    pub const MAX: Scale = Scale(480);

    /// The scale of `dpi` dots per inch, kept within 100 % and 500 %.
    pub const fn from_dpi(dpi: u32) -> Scale {
        Scale(if dpi < Self::ONE.0 {
            Self::ONE.0
        } else if dpi > Self::MAX.0 {
            Self::MAX.0
        } else {
            dpi
        })
    }

    /// The scale for a factor as the system reports it (winit's `scale_factor`), to the
    /// nearest 1/96: 1.25 is 120 dpi. Not a number, or below 1: 100 %.
    pub fn from_factor(factor: f64) -> Scale {
        let dpi = (factor * BASE as f64).round();
        if dpi.is_finite() && dpi > 0.0 {
            Scale::from_dpi(dpi.min(u32::MAX as f64) as u32)
        } else {
            Scale::ONE
        }
    }

    /// A whole factor: 2 is 200 %.
    pub const fn whole(n: i32) -> Scale {
        let n = if n < 1 { 1 } else { n };
        Scale::from_dpi(n as u32 * Self::ONE.0)
    }

    pub const fn dpi(self) -> u32 {
        self.0
    }

    /// The factor (2.0 at 200 %), for what is drawn in fractions of a pixel anyway
    /// (anti-aliased shapes, font sizes).
    pub fn factor(self) -> f32 {
        self.0 as f32 / BASE as f32
    }

    /// The factor as a whole number, if it is one.
    pub const fn whole_factor(self) -> Option<i32> {
        if self.0.is_multiple_of(Self::ONE.0) { Some((self.0 / Self::ONE.0) as i32) } else { None }
    }

    pub const fn is_one(self) -> bool {
        self.0 == Self::ONE.0
    }

    /// The physical pixel of the logical coordinate `v` (the rounding rule of the module).
    /// Also the physical size of a length that does not lie anywhere (a radius, a border).
    pub const fn px(self, v: i32) -> i32 {
        (v as i64 * self.0 as i64 + BASE / 2).div_euclid(BASE) as i32
    }

    /// The fewest physical pixels a length of `v` logical pixels covers anywhere: `v · factor`
    /// rounded down (edges are rounded, so a length is this or one more).
    pub const fn min_len(self, v: i32) -> i32 {
        (v as i64 * self.0 as i64).div_euclid(BASE) as i32
    }

    /// The logical pixel that holds the physical pixel `p`: the largest `v` with
    /// `px(v) <= p`. `logical(px(v)) == v`.
    pub const fn logical(self, p: i32) -> i32 {
        (p as i64 * BASE + BASE / 2 - 1).div_euclid(self.0 as i64) as i32
    }

    /// `v` physical pixels in logical ones, rounded up (a height a program sees of a font
    /// drawn at the scale).
    pub const fn logical_ceil(self, v: i32) -> i32 {
        (v as i64 * BASE + self.0 as i64 - 1).div_euclid(self.0 as i64) as i32
    }

    /// The physical size of a logical size at the origin (a bitmap's, a window's).
    pub fn size(self, w: u32, h: u32) -> (u32, u32) {
        (self.px(w as i32).max(0) as u32, self.px(h as i32).max(0) as u32)
    }
}

impl Default for Scale {
    fn default() -> Self {
        Scale::ONE
    }
}

/// A whole factor (`fonts.at(2)`).
impl From<i32> for Scale {
    fn from(n: i32) -> Self {
        Scale::whole(n)
    }
}

/// As a factor: "1", "1.25", "2".
impl fmt::Display for Scale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (whole, rest) = (self.0 / 96, self.0 % 96);
        if rest == 0 {
            return write!(f, "{whole}");
        }
        // hundredths where they are exact (Windows' steps), else three places
        let hundredths = rest * 100;
        if hundredths % 96 == 0 {
            let h = format!("{:02}", hundredths / 96);
            write!(f, "{whole}.{}", h.trim_end_matches('0'))
        } else {
            write!(f, "{:.3}", self.0 as f64 / 96.0)
        }
    }
}

/// A factor ("1.5", "2") or a percentage ("150%").
impl std::str::FromStr for Scale {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let wrong = || format!("a scale from 1 to 5 expected (1.25, 150%), not {s:?}");
        let t = s.trim();
        let (number, per) = match t.strip_suffix('%') {
            Some(p) => (p.trim(), 100.0),
            None => (t, 1.0),
        };
        let v: f64 = number.parse().map_err(|_| wrong())?;
        let factor = v / per;
        if !factor.is_finite() || !(1.0..=5.0).contains(&factor) {
            return Err(wrong());
        }
        Ok(Scale::from_factor(factor))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_factors_multiply() {
        for n in 1..=4 {
            let s = Scale::whole(n);
            assert_eq!(s.whole_factor(), Some(n));
            for v in -50..50 {
                assert_eq!(s.px(v), v * n);
                assert_eq!(s.min_len(v), v * n);
                assert_eq!(s.logical(v * n), v);
                // every physical pixel of the logical one maps back to it
                for k in 0..n {
                    assert_eq!(s.logical(v * n + k), v);
                }
            }
        }
        assert_eq!(Scale::from(2), Scale::from_dpi(192));
        assert_eq!(Scale::from(0), Scale::ONE);
    }

    #[test]
    fn fractions_round_edges() {
        let s = Scale::from_factor(1.25);
        assert_eq!((s.dpi(), s.whole_factor(), s.factor()), (120, None, 1.25));
        // MulDiv(v, 120, 96): 0, 1.25, 2.5, 3.75, 5 → 0, 1, 3, 4, 5
        assert_eq!([0, 1, 2, 3, 4].map(|v| s.px(v)), [0, 1, 3, 4, 5]);
        // negative coordinates mirror monotonically: −2.5 → −2
        assert_eq!([-1, -2, -3, -4].map(|v| s.px(v)), [-1, -2, -4, -5]);
        let s = Scale::from_factor(1.5);
        assert_eq!([0, 1, 2, 3].map(|v| s.px(v)), [0, 2, 3, 5]);
        assert_eq!(s.min_len(3), 4);
        let s = Scale::from_factor(1.75);
        assert_eq!([0, 1, 2, 3, 4].map(|v| s.px(v)), [0, 2, 4, 5, 7]);
    }

    #[test]
    fn logical_inverts_px() {
        for dpi in [96, 100, 120, 144, 168, 192, 216, 240, 288, 480] {
            let s = Scale::from_dpi(dpi);
            for v in -300..300 {
                assert_eq!(s.logical(s.px(v)), v, "{dpi} dpi, {v}");
                // the physical pixels of `v` map back to it
                for p in s.px(v)..s.px(v + 1) {
                    assert_eq!(s.logical(p), v, "{dpi} dpi, pixel {p}");
                }
                let len = s.px(v + 7) - s.px(v);
                assert!(len == s.min_len(7) || len == s.min_len(7) + 1);
            }
            // rounded up: the fewest logical pixels whose exact length reaches `v`
            for v in 0..300 {
                let c = s.logical_ceil(v) as i64;
                assert!(c * dpi as i64 >= v as i64 * 96, "{dpi} dpi, {v}");
                assert!(c == 0 || (c - 1) * (dpi as i64) < v as i64 * 96, "{dpi} dpi, {v}");
            }
        }
    }

    #[test]
    fn factors_and_text() {
        assert_eq!(Scale::from_factor(1.0), Scale::ONE);
        assert_eq!(Scale::from_factor(0.5), Scale::ONE);
        assert_eq!(Scale::from_factor(f64::NAN), Scale::ONE);
        assert_eq!(Scale::from_factor(9.0), Scale::MAX);
        // Wayland's 1/120 steps land on the nearest 1/96
        assert_eq!(Scale::from_factor(140.0 / 120.0).dpi(), 112);
        for (text, dpi) in [("1", 96), ("1.25", 120), ("150%", 144), ("1.75", 168), ("2", 192)] {
            let s: Scale = text.parse().unwrap();
            assert_eq!(s.dpi(), dpi, "{text}");
        }
        for bad in ["0", "0.5", "x", "6", "NaN", ""] {
            assert!(bad.parse::<Scale>().is_err(), "{bad}");
        }
        let shown: Vec<String> =
            [96, 120, 144, 168, 192, 100].map(|d| Scale::from_dpi(d).to_string()).into();
        assert_eq!(shown, ["1", "1.25", "1.5", "1.75", "2", "1.042"]);
    }
}
