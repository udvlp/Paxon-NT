//! A colour of the settings, written in the file as "#RRGGBB" or as the name of a colour of
//! the system's colour scheme ("window", "button_face" …).

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Color {
    /// Red, green, blue.
    Rgb(u8, u8, u8),
    /// A colour of the system's colour scheme by its number (as `GetSysColor` counts them:
    /// 5 window background, 15 button face …), drawn as the system shows it.
    System(u8),
}

/// The names of the system colours by number; "" for numbers without a colour.
const SYSTEM_NAMES: [&str; 31] = [
    "scrollbar",
    "desktop",
    "active_caption",
    "inactive_caption",
    "menu",
    "window",
    "window_frame",
    "menu_text",
    "window_text",
    "caption_text",
    "active_border",
    "inactive_border",
    "app_workspace",
    "highlight",
    "highlight_text",
    "button_face",
    "button_shadow",
    "gray_text",
    "button_text",
    "inactive_caption_text",
    "button_highlight",
    "dark_shadow_3d",
    "light_3d",
    "info_text",
    "info_background",
    "",
    "hot_light",
    "gradient_active_caption",
    "gradient_inactive_caption",
    "menu_highlight",
    "menu_bar",
];

/// Prefix of a system colour by number, for numbers without a name.
const SYSTEM_PREFIX: &str = "system-";

impl Color {
    pub const WHITE: Color = Color::Rgb(0xFF, 0xFF, 0xFF);
    pub const BLACK: Color = Color::Rgb(0, 0, 0);
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Color::Rgb(r, g, b) => write!(f, "#{r:02X}{g:02X}{b:02X}"),
            Color::System(n) => match SYSTEM_NAMES.get(n as usize).filter(|s| !s.is_empty()) {
                Some(name) => f.write_str(name),
                None => write!(f, "{SYSTEM_PREFIX}{n}"),
            },
        }
    }
}

/// A text that is no colour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseColorError {
    pub text: String,
}

impl fmt::Display for ParseColorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "bad colour \"{}\"", self.text)
    }
}

impl std::error::Error for ParseColorError {}

impl std::str::FromStr for Color {
    type Err = ParseColorError;

    fn from_str(s: &str) -> Result<Color, ParseColorError> {
        let bad = || ParseColorError { text: s.to_string() };
        if let Some(h) = s.strip_prefix('#') {
            if h.len() != 6 {
                return Err(bad());
            }
            let v = u32::from_str_radix(h, 16).map_err(|_| bad())?;
            Ok(Color::Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
        } else if let Some(h) = s.strip_prefix('$') {
            // written so before: a BGR colour value in hex
            u32::from_str_radix(h, 16).map(Color::from_bgr_value).map_err(|_| bad())
        } else if let Some(n) = s.strip_prefix(SYSTEM_PREFIX) {
            n.parse().map(Color::System).map_err(|_| bad())
        } else {
            let lower = s.to_ascii_lowercase();
            SYSTEM_NAMES
                .iter()
                .position(|&n| !n.is_empty() && n == lower)
                .map(|n| Color::System(n as u8))
                .ok_or_else(bad)
        }
    }
}

impl Color {
    /// A colour value of the registry and older settings files: $00BBGGRR, or a
    /// system colour with the number in the low byte when the high byte is set.
    pub(crate) fn from_bgr_value(v: u32) -> Color {
        if v >> 24 == 0 {
            Color::Rgb(v as u8, (v >> 8) as u8, (v >> 16) as u8)
        } else {
            Color::System(v as u8)
        }
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Color, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_form() {
        assert_eq!(Color::Rgb(0, 0, 0x7F).to_string(), "#00007F");
        assert_eq!("#00007F".parse::<Color>().unwrap(), Color::Rgb(0, 0, 0x7F));
        assert_eq!(Color::System(5).to_string(), "window");
        assert_eq!("Window".parse::<Color>().unwrap(), Color::System(5));
        assert_eq!(Color::System(25).to_string(), "system-25");
        assert_eq!("system-25".parse::<Color>().unwrap(), Color::System(25));
        assert!("red".parse::<Color>().is_err());
        assert!("#12345".parse::<Color>().is_err());
    }

    #[test]
    fn values_of_older_files() {
        // $7F0000 is dark blue as a BGR value
        assert_eq!("$7F0000".parse::<Color>().unwrap(), Color::Rgb(0, 0, 0x7F));
        assert_eq!("$80000005".parse::<Color>().unwrap(), Color::System(5));
    }
}
