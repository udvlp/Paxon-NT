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

/// Lightness of the colour black and white become in the dark colours.
const DARK_FROM_WHITE: f32 = 0.11;
const DARK_FROM_BLACK: f32 = 0.93;

/// The dark counterpart of a colour of the light look: its lightness mirrored (white becomes
/// a dark grey, black a light one, a dark red a light red), hue and saturation kept.
pub fn darkened(c: Rgb) -> Rgb {
    let (r, g, b) = (c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let to = DARK_FROM_WHITE + (1.0 - l) * (DARK_FROM_BLACK - DARK_FROM_WHITE);
    let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    if max == min {
        let v = byte(to);
        return Rgb::new(v, v, v);
    }
    // the hue as the position between the channels, the chroma scaled with the new lightness
    let chroma = max - min;
    let s = chroma / (1.0 - (2.0 * l - 1.0).abs());
    let new_chroma = (1.0 - (2.0 * to - 1.0).abs()) * s;
    let scale = |v: f32| to + (v - (max + min) / 2.0) / chroma * new_chroma;
    Rgb::new(byte(scale(r)), byte(scale(g)), byte(scale(b)))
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

#[cfg(test)]
mod dark_tests {
    use super::*;

    #[test]
    fn dark_colours_mirror_the_lightness_and_keep_the_hue() {
        assert_eq!(darkened(Rgb::new(255, 255, 255)), Rgb::new(28, 28, 28));
        assert_eq!(darkened(Rgb::new(0, 0, 0)), Rgb::new(237, 237, 237));
        // a dark red becomes a light red, a light blue a dark blue
        let red = darkened(Rgb::new(128, 0, 0));
        assert!(red.r() > 200 && red.g() < red.r() / 2 && red.g() == red.b(), "{red:?}");
        let blue = darkened(Rgb::new(200, 220, 255));
        assert!(lightness(blue) < 0.3 && blue.b() > blue.g() && blue.g() > blue.r(), "{blue:?}");
        // full lightness range in, the dark range out
        for c in [WINDOW, WINDOW_TEXT, HIGHLIGHT, GRAY_TEXT, Rgb::new(255, 255, 0)] {
            let l = lightness(darkened(c));
            assert!((0.10..=0.94).contains(&l), "{c:?} -> {l}");
        }
    }
}
