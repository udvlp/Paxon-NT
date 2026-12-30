//! How TrueType text is smoothed: the best the system offers, as its settings say.
//!
//! The program asks the system once at start ([`Smoothing::system`], [`set`]): subpixel
//! smoothing as ClearType draws it on Windows (and on Linux where the desktop asks for it),
//! greyscale on macOS (which has no subpixel smoothing since 10.14). Without that call (the
//! developer tool, tests) text is smoothed in grey, the same on every system.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

/// How outline glyphs are turned into pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Smoothing {
    /// Without smoothing: each pixel is on or off.
    Mono,
    /// Greyscale antialiasing.
    Gray,
    /// Subpixel antialiasing for a display with horizontal stripes, red on the left (`bgr`:
    /// blue on the left). The glyphs are mixed into the background with `gamma` in
    /// thousandths (ClearType's contrast: 1000–2200, 1400 by default; 1000 mixes plainly).
    Subpixel { bgr: bool, gamma: u16 },
}

/// ClearType's contrast as Windows sets it unless the user tunes it.
pub const CLEARTYPE_GAMMA: u16 = 1400;

/// The setting: the kind in the low byte (0 mono, 1 grey, 2 rgb, 3 bgr), the gamma above.
static SMOOTHING: AtomicU32 = AtomicU32::new(1);

/// The smoothing of text drawn from now on; set it before fonts are made (their glyphs are
/// kept).
pub fn set(s: Smoothing) {
    let v = match s {
        Smoothing::Mono => 0,
        Smoothing::Gray => 1,
        Smoothing::Subpixel { bgr, gamma } => (gamma as u32) << 8 | if bgr { 3 } else { 2 },
    };
    SMOOTHING.store(v, Ordering::Relaxed);
}

/// The smoothing of text ([`set`]; grey until then).
pub fn get() -> Smoothing {
    let v = SMOOTHING.load(Ordering::Relaxed);
    match v & 0xFF {
        0 => Smoothing::Mono,
        k @ (2 | 3) => Smoothing::Subpixel { bgr: k == 3, gamma: (v >> 8) as u16 },
        _ => Smoothing::Gray,
    }
}

impl Smoothing {
    /// By name, as `--smoothing` takes it: `mono`, `gray`, `rgb`, `bgr` (subpixel with
    /// ClearType's default contrast).
    pub fn from_name(name: &str) -> Option<Smoothing> {
        let subpixel = |bgr| Smoothing::Subpixel { bgr, gamma: CLEARTYPE_GAMMA };
        match name.to_ascii_lowercase().as_str() {
            "mono" | "none" => Some(Smoothing::Mono),
            "gray" | "grey" | "grayscale" => Some(Smoothing::Gray),
            "rgb" | "subpixel" | "cleartype" => Some(subpixel(false)),
            "bgr" => Some(subpixel(true)),
            _ => None,
        }
    }

    /// What the system's settings ask for. Windows: font smoothing (`SPI_GETFONTSMOOTHING`),
    /// ClearType or standard, the stripe order and ClearType's contrast. macOS: grey. Linux
    /// and the BSDs: the desktop's setting (GNOME and its kin through `gsettings`, KDE's
    /// `kdeglobals`), else fontconfig's, mixed plainly as FreeType and cairo do; grey where
    /// none says. Vertical stripes are smoothed in grey.
    pub fn system() -> Smoothing {
        system_setting().unwrap_or(Smoothing::Gray)
    }
}

#[cfg(windows)]
fn system_setting() -> Option<Smoothing> {
    const SPI_GETFONTSMOOTHING: u32 = 0x004A;
    const SPI_GETFONTSMOOTHINGTYPE: u32 = 0x200A;
    const SPI_GETFONTSMOOTHINGORIENTATION: u32 = 0x2012;
    const SPI_GETFONTSMOOTHINGCONTRAST: u32 = 0x200C;
    const FE_FONTSMOOTHINGCLEARTYPE: u32 = 2;
    const FE_FONTSMOOTHINGORIENTATIONBGR: u32 = 0;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, value: *mut u32, ini: u32) -> i32;
    }
    let get = |action: u32| {
        let mut v = 0u32;
        // SAFETY: each of these actions writes one BOOL or UINT (4 bytes) to `value`.
        let ok = unsafe { SystemParametersInfoW(action, 0, &mut v, 0) } != 0;
        ok.then_some(v)
    };
    if get(SPI_GETFONTSMOOTHING)? == 0 {
        return Some(Smoothing::Mono);
    }
    if get(SPI_GETFONTSMOOTHINGTYPE)? != FE_FONTSMOOTHINGCLEARTYPE {
        return Some(Smoothing::Gray);
    }
    let bgr = get(SPI_GETFONTSMOOTHINGORIENTATION) == Some(FE_FONTSMOOTHINGORIENTATIONBGR);
    let gamma = get(SPI_GETFONTSMOOTHINGCONTRAST)
        .filter(|g| (1000..=2200).contains(g))
        .map_or(CLEARTYPE_GAMMA, |g| g as u16);
    Some(Smoothing::Subpixel { bgr, gamma })
}

#[cfg(any(target_os = "macos", target_family = "wasm"))]
fn system_setting() -> Option<Smoothing> {
    Some(Smoothing::Gray)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn system_setting() -> Option<Smoothing> {
    let kde =
        std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.to_ascii_uppercase().contains("KDE"));
    let desktop = if kde {
        kde_setting().or_else(gnome_setting)
    } else {
        gnome_setting().or_else(kde_setting)
    };
    desktop.or_else(fontconfig_setting)
}

/// A program's output, trimmed of blanks and quotes; `None` if it cannot run or fails.
#[cfg(all(unix, not(target_os = "macos")))]
fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    out.status.success().then(|| text.trim().trim_matches('\'').to_string())
}

/// From an antialiasing switch and a stripe order (`rgb`, `bgr`, `vrgb`, `vbgr`, `none`).
#[cfg(all(unix, not(target_os = "macos")))]
fn from_order(antialias: bool, order: &str) -> Smoothing {
    match (antialias, order) {
        (false, _) => Smoothing::Mono,
        (true, "rgb") => Smoothing::Subpixel { bgr: false, gamma: 1000 },
        (true, "bgr") => Smoothing::Subpixel { bgr: true, gamma: 1000 },
        _ => Smoothing::Gray,
    }
}

/// GNOME, Cinnamon, MATE, Budgie, Pantheon: `font-antialiasing` (`none`, `grayscale`,
/// `rgba`) and `font-rgba-order`.
#[cfg(all(unix, not(target_os = "macos")))]
fn gnome_setting() -> Option<Smoothing> {
    let schema = "org.gnome.desktop.interface";
    let aa = output("gsettings", &["get", schema, "font-antialiasing"])?;
    Some(match aa.as_str() {
        "none" => Smoothing::Mono,
        "rgba" => {
            let order = output("gsettings", &["get", schema, "font-rgba-order"]);
            from_order(true, order.as_deref().unwrap_or("rgb"))
        }
        _ => Smoothing::Gray,
    })
}

/// KDE Plasma: `XftAntialias` and `XftSubPixel` in `[General]` of `kdeglobals`.
#[cfg(all(unix, not(target_os = "macos")))]
fn kde_setting() -> Option<Smoothing> {
    let dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".config")))?;
    let text = std::fs::read_to_string(dir.join("kdeglobals")).ok()?;
    let (mut general, mut antialias, mut order) = (false, None, None);
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            general = line == "[General]";
        } else if general && let Some((key, value)) = line.split_once('=') {
            match key.trim() {
                "XftAntialias" => antialias = Some(value.trim() != "false"),
                "XftSubPixel" => order = Some(value.trim().to_ascii_lowercase()),
                _ => {}
            }
        }
    }
    if antialias.is_none() && order.is_none() {
        return None;
    }
    Some(from_order(antialias.unwrap_or(true), order.as_deref().unwrap_or("none")))
}

/// fontconfig's setting for sans-serif text: `antialias` and `rgba` (1 rgb, 2 bgr, 3 vrgb,
/// 4 vbgr, 5 none, 0 unknown).
#[cfg(all(unix, not(target_os = "macos")))]
fn fontconfig_setting() -> Option<Smoothing> {
    let out = output("fc-match", &["-f", "%{antialias}|%{rgba}", "sans-serif"])?;
    let (aa, rgba) = out.split_once('|')?;
    if aa.is_empty() && rgba.is_empty() {
        return None;
    }
    let order = match rgba {
        "1" => "rgb",
        "2" => "bgr",
        _ => "none",
    };
    Some(from_order(!aa.eq_ignore_ascii_case("false"), order))
}

/// The filter that spreads each subpixel sample over its neighbours, so a stem's colour
/// fringes stay faint: FreeType's default LCD filter (weights in 256ths).
const LCD_FILTER: [u32; 5] = [8, 77, 86, 77, 8];

/// Turns a row of subpixel coverage (three samples a pixel, starting at a pixel's left edge)
/// into filtered (r, g, b) coverage per pixel; `bgr` puts the first sample into blue. The row
/// must have two samples of room on each side for the filter (see `render`).
pub(crate) fn filter_row(samples: &[u8], bgr: bool) -> Vec<[u8; 3]> {
    let n = samples.len() as isize;
    let at = |i: isize| if (0..n).contains(&i) { samples[i as usize] as u32 } else { 0 };
    let filtered: Vec<u8> = (0..n)
        .map(|i| {
            let sum: u32 = (0..5).map(|k| LCD_FILTER[k] * at(i + k as isize - 2)).sum();
            sum.div_ceil(256).min(255) as u8
        })
        .collect();
    filtered
        .as_chunks::<3>()
        .0
        .iter()
        .map(|&[r, g, b]| if bgr { [b, g, r] } else { [r, g, b] })
        .collect()
}

/// Mixing in a gamma: colour and background are taken to the gamma, mixed by the coverage
/// and taken back, so a dark stem on a light background is not drawn too heavy, as ClearType
/// mixes with its contrast.
pub struct Gamma {
    /// Each 8-bit value taken to the gamma, in 4096ths.
    to_linear: [u16; 256],
    /// Back from 4096ths.
    from_linear: Vec<u8>,
}

const LINEAR_STEPS: usize = 4096;

impl Gamma {
    /// The tables for `gamma` in thousandths, made once per gamma and kept.
    pub fn of(gamma: u16) -> &'static Gamma {
        static ALL: OnceLock<Mutex<Vec<(u16, &'static Gamma)>>> = OnceLock::new();
        let mut all = ALL.get_or_init(Mutex::default).lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&(_, g)) = all.iter().find(|(k, _)| *k == gamma) {
            return g;
        }
        let g: &'static Gamma = Box::leak(Box::new(Gamma::new(gamma)));
        all.push((gamma, g));
        g
    }

    fn new(gamma: u16) -> Gamma {
        let g = gamma.max(1) as f64 / 1000.0;
        let top = (LINEAR_STEPS - 1) as f64;
        let mut to_linear = [0u16; 256];
        for (v, t) in to_linear.iter_mut().enumerate() {
            *t = ((v as f64 / 255.0).powf(g) * top).round() as u16;
        }
        let from_linear = (0..LINEAR_STEPS)
            .map(|l| ((l as f64 / top).powf(1.0 / g) * 255.0).round() as u8)
            .collect();
        Gamma { to_linear, from_linear }
    }

    /// `f` mixed into `b` with coverage `a` (0–255).
    pub fn mix(&self, f: u8, b: u8, a: u8) -> u8 {
        let (f, b, a) =
            (self.to_linear[f as usize] as u32, self.to_linear[b as usize] as u32, a as u32);
        self.from_linear[((f * a + b * (255 - a) + 127) / 255) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_the_setting() {
        let subpixel = |bgr| Some(Smoothing::Subpixel { bgr, gamma: CLEARTYPE_GAMMA });
        assert_eq!(Smoothing::from_name("ClearType"), subpixel(false));
        assert_eq!(Smoothing::from_name("bgr"), subpixel(true));
        assert_eq!(Smoothing::from_name("grey"), Some(Smoothing::Gray));
        assert_eq!(Smoothing::from_name("mono"), Some(Smoothing::Mono));
        assert_eq!(Smoothing::from_name("fancy"), None);
        // grey until the program asks the system
        assert_eq!(get(), Smoothing::Gray);
    }

    #[test]
    fn the_filter_spreads_a_stem_over_its_neighbours() {
        // a stem one subpixel wide in the middle (green) of the second pixel
        let mut row = vec![0u8; 9];
        row[4] = 255;
        let px = filter_row(&row, false);
        assert_eq!(px.len(), 3);
        // the green subpixel strongest, red and blue next to it fainter, the pixels beside
        // only touched by the outer weights
        assert_eq!(px[1][1], 86);
        assert_eq!(px[1][0], 77);
        assert_eq!(px[1][2], 77);
        assert_eq!(px[0], [0, 0, 8]);
        assert_eq!(px[2], [8, 0, 0]);
        // blue on the left: the same samples in the other order
        assert_eq!(filter_row(&row, true)[0], [8, 0, 0]);
        // full coverage stays full
        assert!(filter_row(&[255; 9], false)[1].iter().all(|&c| c == 255));
    }

    #[test]
    fn mixing_in_a_gamma() {
        let plain = Gamma::of(1000);
        let ct = Gamma::of(CLEARTYPE_GAMMA);
        assert!(std::ptr::eq(ct, Gamma::of(CLEARTYPE_GAMMA)));
        for a in [0, 1, 64, 128, 200, 255] {
            // gamma 1: the plain mix
            let expected = ((40 * a as u32 + 230 * (255 - a as u32) + 127) / 255) as u8;
            assert!(plain.mix(40, 230, a).abs_diff(expected) <= 1, "{a}");
        }
        // no coverage keeps the background, full coverage gives the colour
        assert_eq!((ct.mix(0, 255, 0), ct.mix(0, 255, 255)), (255, 0));
        // half covered, both mixed brighter than plainly: black on white lighter, white on
        // black stronger
        assert!(ct.mix(0, 255, 128) > plain.mix(0, 255, 128));
        assert!(ct.mix(255, 0, 128) > plain.mix(255, 0, 128));
    }
}
