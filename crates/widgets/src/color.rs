//! Colours: RGB values and the Windows 10/11 system colours.

/// A colour as `0x00RRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgb(pub u32);

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Rgb((r as u32) << 16 | (g as u32) << 8 | b as u32)
    }

    pub const fn hex(v: u32) -> Self {
        Rgb(v & 0xFF_FFFF)
    }

    pub fn r(self) -> u8 {
        (self.0 >> 16) as u8
    }

    pub fn g(self) -> u8 {
        (self.0 >> 8) as u8
    }

    pub fn b(self) -> u8 {
        self.0 as u8
    }
}

/// `GetSysColor` values of Windows 10 and 11 (unchanged since Windows 10), by index.
const SYSTEM: [u32; 31] = [
    0xC8C8C8, // 0 COLOR_SCROLLBAR
    0x000000, // 1 COLOR_BACKGROUND
    0x99B4D1, // 2 COLOR_ACTIVECAPTION
    0xBFCDDB, // 3 COLOR_INACTIVECAPTION
    0xF0F0F0, // 4 COLOR_MENU
    0xFFFFFF, // 5 COLOR_WINDOW
    0x646464, // 6 COLOR_WINDOWFRAME
    0x000000, // 7 COLOR_MENUTEXT
    0x000000, // 8 COLOR_WINDOWTEXT
    0x000000, // 9 COLOR_CAPTIONTEXT
    0xB4B4B4, // 10 COLOR_ACTIVEBORDER
    0xF4F7FC, // 11 COLOR_INACTIVEBORDER
    0xABABAB, // 12 COLOR_APPWORKSPACE
    0x0078D7, // 13 COLOR_HIGHLIGHT
    0xFFFFFF, // 14 COLOR_HIGHLIGHTTEXT
    0xF0F0F0, // 15 COLOR_BTNFACE
    0xA0A0A0, // 16 COLOR_BTNSHADOW
    0x6D6D6D, // 17 COLOR_GRAYTEXT
    0x000000, // 18 COLOR_BTNTEXT
    0x000000, // 19 COLOR_INACTIVECAPTIONTEXT
    0xFFFFFF, // 20 COLOR_BTNHIGHLIGHT
    0x696969, // 21 COLOR_3DDKSHADOW
    0xE3E3E3, // 22 COLOR_3DLIGHT
    0x000000, // 23 COLOR_INFOTEXT
    0xFFFFE1, // 24 COLOR_INFOBK
    0x000000, // 25 unused
    0x0066CC, // 26 COLOR_HOTLIGHT
    0xB9D1EA, // 27 COLOR_GRADIENTACTIVECAPTION
    0xD7E4F2, // 28 COLOR_GRADIENTINACTIVECAPTION
    0x0078D7, // 29 COLOR_MENUHILIGHT
    0xF0F0F0, // 30 COLOR_MENUBAR
];

static DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the program draws dark (`set_dark`); bitmaps of forms take it when they are made.
pub fn dark() -> bool {
    DARK.load(std::sync::atomic::Ordering::Relaxed)
}

/// Switches the program's colours to dark or back; forms painted afterwards follow.
pub fn set_dark(on: bool) {
    DARK.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The greys white and black become in the dark colours.
const DARK_FROM_WHITE: u8 = 28;
const DARK_FROM_BLACK: u8 = 237;

/// Chroma (OKLCH) up to which a colour counts as pale and from which as vivid.
const PALE_CHROMA: f32 = 0.05;
const VIVID_CHROMA: f32 = 0.12;

/// The dark counterpart of a colour of the light look: its perceived lightness (OKLCH)
/// mirrored, white becoming a dark grey, black a light one, a dark red a light red; hue and
/// chroma kept as the eye sees them (a dark blue becomes a light blue, not the lavender a
/// mirrored HSL lightness gives), the chroma reduced where the colour would leave sRGB.
/// Greys and pale colours (backgrounds) are mirrored; vivid ones only lightened, never
/// darkened, so a yellow or a light green stays what it is; in between they are blended.
/// Computed with basic arithmetic and square roots only, so it is the same on every system.
pub fn darkened(c: Rgb) -> Rgb {
    let grey = |v: u8| oklab(Rgb::new(v, v, v))[0];
    let (from_white, from_black) = (grey(DARK_FROM_WHITE), grey(DARK_FROM_BLACK));
    let [l, a, b] = oklab(c);
    let mirrored = from_white + (1.0 - l) * (from_black - from_white);
    let vivid = ((a * a + b * b).sqrt() - PALE_CHROMA) / (VIVID_CHROMA - PALE_CHROMA);
    let vivid = vivid.clamp(0.0, 1.0);
    let to = mirrored + (l.max(mirrored) - mirrored) * vivid;
    if c.r() == c.g() && c.g() == c.b() {
        // a grey stays one (L³ is its linear light)
        let v = (from_linear(to * to * to) * 255.0).round().clamp(0.0, 255.0) as u8;
        return Rgb::new(v, v, v);
    }
    if let Some(rgb) = srgb([to, a, b]) {
        return rgb;
    }
    // out of sRGB: the most chroma that fits, by bisection (a fixed number of steps)
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..20 {
        let mid = (lo + hi) / 2.0;
        if srgb([to, a * mid, b * mid]).is_some() {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    clamped([to, a * lo, b * lo])
}

/// The cube root by Newton's method (basic arithmetic only: the same on every system).
fn cbrt(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut y = if x < 1.0 { (x + 1.0) / 2.0 } else { x / 3.0 + 0.7 };
    for _ in 0..30 {
        y -= (y * y * y - x) / (3.0 * y * y);
    }
    y
}

/// The fifth root by Newton's method (as `cbrt`).
fn root5(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut y = (x + 1.0) / 2.0;
    for _ in 0..40 {
        let y4 = y * y * y * y;
        y -= (y4 * y - x) / (5.0 * y4);
    }
    y
}

/// An sRGB channel (0–1) as linear light: `((v + 0.055) / 1.055)^2.4`, the power as
/// `x² · (x²)^(1/5)`.
fn to_linear(v: f32) -> f32 {
    if v <= 0.04045 {
        return v / 12.92;
    }
    let x = (v + 0.055) / 1.055;
    let x2 = x * x;
    x2 * root5(x2)
}

/// Linear light as an sRGB channel (0–1): `1.055 · l^(1/2.4) − 0.055`, the power as
/// `∛(l · ⁴√l)` (5/12 = (1 + 1/4) / 3).
fn from_linear(l: f32) -> f32 {
    if l <= 0.0031308 {
        return l * 12.92;
    }
    1.055 * cbrt(l * l.sqrt().sqrt()) - 0.055
}

/// A colour in OKLab (L, a, b).
fn oklab(c: Rgb) -> [f32; 3] {
    let [r, g, b] = [c.r(), c.g(), c.b()].map(|v| to_linear(v as f32 / 255.0));
    let l = cbrt(0.41222146 * r + 0.53633255 * g + 0.051445995 * b);
    let m = cbrt(0.2119035 * r + 0.6806995 * g + 0.10739696 * b);
    let s = cbrt(0.08830246 * r + 0.28171885 * g + 0.6299787 * b);
    [
        0.21045426 * l + 0.7936178 * m - 0.004072047 * s,
        1.9779985 * l - 2.4285922 * m + 0.4505937 * s,
        0.025904037 * l + 0.78277177 * m - 0.80867577 * s,
    ]
}

/// An OKLab colour as linear sRGB channels.
fn linear_of(lab: [f32; 3]) -> [f32; 3] {
    let [ll, a, b] = lab;
    let l = ll + 0.39633778 * a + 0.21580376 * b;
    let m = ll - 0.105561346 * a - 0.06385417 * b;
    let s = ll - 0.08948418 * a - 1.2914855 * b;
    let (l, m, s) = (l * l * l, m * m * m, s * s * s);
    [
        4.0767417 * l - 3.3077116 * m + 0.23096994 * s,
        -1.268438 * l + 2.6097574 * m - 0.34131938 * s,
        -0.0041960863 * l - 0.7034186 * m + 1.7076147 * s,
    ]
}

/// An OKLab colour in sRGB; None if it is outside (beyond rounding).
fn srgb(lab: [f32; 3]) -> Option<Rgb> {
    let lin = linear_of(lab);
    lin.iter().all(|&v| (-0.0005..=1.0005).contains(&v)).then(|| clamped(lab))
}

/// An OKLab colour in sRGB, each channel clamped.
fn clamped(lab: [f32; 3]) -> Rgb {
    let byte = |v: f32| (from_linear(v.clamp(0.0, 1.0)) * 255.0).round().clamp(0.0, 255.0) as u8;
    let [r, g, b] = linear_of(lab).map(byte);
    Rgb::new(r, g, b)
}

/// The dark counterpart of a colour of a 3D edge (sunken or raised): the shadows darker than
/// the dark face, the highlights lighter, so an edge keeps its depth; mirrored like other
/// colours (`darkened`) they would swap and a sunken edge would look raised.
pub fn dark_edge(c: Rgb) -> Rgb {
    match c {
        BTN_SHADOW => Rgb::hex(0x141414),
        DK_SHADOW => Rgb::hex(0x0C0C0C),
        BTN_HIGHLIGHT => Rgb::hex(0x4D4D4D),
        LIGHT => Rgb::hex(0x3C3C3C),
        c => darkened(c),
    }
}

/// Relative lightness 0–1 of a colour (the HSL lightness).
pub fn lightness(c: Rgb) -> f32 {
    let (r, g, b) = (c.r() as f32, c.g() as f32, c.b() as f32);
    (r.max(g).max(b) + r.min(g).min(b)) / 2.0 / 255.0
}

pub fn system(index: usize) -> Rgb {
    Rgb(SYSTEM.get(index).copied().unwrap_or(0))
}

pub const BTN_FACE: Rgb = Rgb(SYSTEM[15]);
/// The background of windows and dialogs (not in Paxon 3): darker than the button face, as
/// the bars of the main window.
pub const FORM: Rgb = Rgb::hex(0xE8E8E8);
pub const BTN_SHADOW: Rgb = Rgb(SYSTEM[16]);
pub const BTN_HIGHLIGHT: Rgb = Rgb(SYSTEM[20]);
pub const BTN_TEXT: Rgb = Rgb(SYSTEM[18]);
pub const DK_SHADOW: Rgb = Rgb(SYSTEM[21]);
pub const LIGHT: Rgb = Rgb(SYSTEM[22]);
pub const WINDOW: Rgb = Rgb(SYSTEM[5]);
pub const WINDOW_TEXT: Rgb = Rgb(SYSTEM[8]);
pub const GRAY_TEXT: Rgb = Rgb(SYSTEM[17]);
pub const HIGHLIGHT: Rgb = Rgb(SYSTEM[13]);
pub const HIGHLIGHT_TEXT: Rgb = Rgb(SYSTEM[14]);

/// Mixes `b` into `a` with coverage `t` (0–1).
pub(crate) fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t + 0.5) as u8;
    Rgb::new(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

#[cfg(test)]
mod dark_tests {
    use super::*;

    #[test]
    fn dark_colours_mirror_the_lightness_and_keep_the_hue() {
        assert_eq!(darkened(Rgb::new(255, 255, 255)), Rgb::new(28, 28, 28));
        assert_eq!(darkened(Rgb::new(0, 0, 0)), Rgb::new(237, 237, 237));
        assert_eq!(darkened(Rgb::new(240, 240, 240)), Rgb::new(36, 36, 36));
        // a dark red becomes a light red, a light blue a dark blue
        let red = darkened(Rgb::new(128, 0, 0));
        let [r, g, b] = [red.r(), red.g(), red.b()].map(u16::from);
        assert!(r > 200 && g < r * 2 / 3 && b < r * 2 / 3, "{red:?}");
        let blue = darkened(Rgb::new(200, 220, 255));
        assert!(lightness(blue) < 0.3 && blue.b() > blue.g() && blue.g() > blue.r(), "{blue:?}");
        // a dark blue a light blue, not lavender: more green than red in it
        for c in [Rgb::new(0, 0, 128), Rgb::new(0, 0, 255), Rgb::new(0, 0, 192)] {
            let d = darkened(c);
            assert!(d.b() > 200 && d.g() > d.r() + 20, "{c:?} -> {d:?}");
        }
        // the roots behind it
        for x in [0.001f32, 0.2, 0.5, 1.0, 3.0] {
            assert!((cbrt(x) * cbrt(x) * cbrt(x) - x).abs() < 1e-5 * x.max(1.0), "{x}");
            assert!((root5(x).powi(5) - x).abs() < 1e-5 * x.max(1.0), "{x}");
        }
        for v in 0..=255u8 {
            let f = v as f32 / 255.0;
            assert!((from_linear(to_linear(f)) - f).abs() < 1e-4, "{v}");
        }
        // full lightness range in, the dark range out (perceived lightness, OKLab)
        let range = oklab(Rgb::new(27, 27, 27))[0]..=oklab(Rgb::new(238, 238, 238))[0];
        for c in [WINDOW, WINDOW_TEXT, HIGHLIGHT, GRAY_TEXT, Rgb::hex(0xFFFFE1)] {
            let l = oklab(darkened(c))[0];
            assert!(range.contains(&l), "{c:?} -> {l}");
        }
        // pale backgrounds turn dark, vivid colours are never darkened
        assert!(lightness(darkened(Rgb::hex(0xFFFFE1))) < 0.15);
        assert!(lightness(darkened(Rgb::hex(0xCCE4F7))) < 0.25);
        for c in [0xFFFF00, 0x00FF00, 0xFF0000, 0x0078D4] {
            assert_eq!(darkened(Rgb::hex(c)), Rgb::hex(c), "{c:06X}");
        }
    }
}
