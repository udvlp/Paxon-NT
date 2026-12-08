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
