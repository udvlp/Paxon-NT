//! What a new client needs to reach the core, as a line ([`Access`]) and a QR code of it: made
//! with its key (`paxon-core --add-client NAME --qr`, the core switcher, Reachable from other
//! computers › QR code).

use std::path::Path;

pub use paxon_relay::access::{Access, BadAccess, PREFIX};
pub use proto::Key;

use crate::relay::key;

/// The access of the client `name` with `key` to the core of the settings file `settings`: its
/// relay and core ID there when the settings have a relay.
pub fn of(settings: &Path, name: &str, key: &proto::Key) -> Access {
    let url = config::Config::load_core(settings).map(|c| c.general.relay).unwrap_or_default();
    let relay = if url.trim().is_empty() {
        None
    } else {
        key::identity(settings).ok().map(|me| (url.trim().to_string(), me.core_id()))
    };
    Access { name: name.into(), key: key.to_text().replace('-', ""), relay, address: None }
}

/// A QR code: `width` × `width` modules, dark ones true, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Qr {
    pub width: usize,
    pub dark: Vec<bool>,
}

impl Qr {
    /// The code of `text` (error correction M); None if it is too long for one.
    pub fn of(text: &str) -> Option<Qr> {
        let code = qrcode::QrCode::with_error_correction_level(text, qrcode::EcLevel::M).ok()?;
        let dark = code.to_colors().into_iter().map(|c| c == qrcode::Color::Dark).collect();
        Some(Qr { width: code.width(), dark })
    }

    pub fn is_dark(&self, x: usize, y: usize) -> bool {
        x < self.width && y < self.width && self.dark[y * self.width + x]
    }

    /// For a terminal with a dark background: two rows a line, light modules as blocks, with
    /// the quiet zone around it.
    pub fn to_text(&self) -> String {
        let quiet = 2;
        let size = self.width + 2 * quiet;
        let light =
            |x: usize, y: usize| x < quiet || y < quiet || !self.is_dark(x - quiet, y - quiet);
        let mut out = String::new();
        for y in (0..size).step_by(2) {
            for x in 0..size {
                let top = light(x, y);
                let bottom = y + 1 >= size || light(x, y + 1);
                out.push(match (top, bottom) {
                    (true, true) => '█',
                    (true, false) => '▀',
                    (false, true) => '▄',
                    (false, false) => ' ',
                });
            }
            out.push('\n');
        }
        out
    }
}

/// The text of the first QR code found in a picture of `width` × `height` pixels, `grey`
/// giving the brightness of each (0 black); None: no code read.
pub fn read_qr(width: usize, height: usize, grey: impl Fn(usize, usize) -> u8) -> Option<String> {
    let mut img = rqrr::PreparedImage::prepare_from_greyscale(width, height, grey);
    img.detect_grids().into_iter().find_map(|g| g.decode().ok().map(|(_, text)| text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_read_back_from_its_picture() {
        let key = proto::Key::generate().unwrap();
        let line = of(Path::new("none/paxon.toml"), "laptop", &key).to_line();
        let qr = Qr::of(&line).unwrap();
        // 3 pixels a module, a quiet zone of 4 modules
        let (scale, quiet) = (3, 4);
        let size = (qr.width + 2 * quiet) * scale;
        let grey = |x: usize, y: usize| {
            let (mx, my) = (x / scale, y / scale);
            let dark = mx >= quiet && my >= quiet && qr.is_dark(mx - quiet, my - quiet);
            if dark { 0 } else { 255 }
        };
        assert_eq!(read_qr(size, size, grey).as_deref(), Some(line.as_str()));
        assert_eq!(read_qr(40, 40, |_, _| 255), None);
    }

    #[test]
    fn a_line_with_the_relay_and_its_qr_code() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        let mut c = config::Config::default();
        c.general.relay = "wss://relay.example.org".into();
        c.save(&settings).unwrap();
        let key = proto::Key::generate().unwrap();
        let a = of(&settings, "laptop", &key);
        assert_eq!(proto::Key::from_text(&a.key), Some(key.clone()));
        let (url, core) = a.relay.clone().unwrap();
        assert_eq!(url, "wss://relay.example.org");
        assert_eq!(Some(core), key::core_id(&settings));
        let line = a.to_line();
        assert_eq!(Access::parse(&line), Ok(a));
        let qr = Qr::of(&line).unwrap();
        assert_eq!(qr.dark.len(), qr.width * qr.width);
        // the finder pattern in the corner
        assert!(qr.is_dark(0, 0) && qr.is_dark(6, 0) && !qr.is_dark(1, 1) && qr.is_dark(2, 2));
        let text = qr.to_text();
        assert_eq!(text.lines().count(), (qr.width + 4).div_ceil(2));
        assert!(text.lines().all(|l| l.chars().count() == qr.width + 4));
        // without a relay: name and key only
        c.general.relay.clear();
        c.save(&settings).unwrap();
        assert_eq!(of(&settings, "laptop", &key).relay, None);
    }
}
