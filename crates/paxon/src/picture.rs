//! Pictures made smaller for sending over the air: read, turned as their camera says,
//! scaled down and written as JPEG, without what else the file told (place, camera).

use std::io::{BufRead, Cursor, Seek};
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageReader, RgbImage, RgbaImage};

/// The files offered.
const EXTENSIONS: [&str; 6] = ["jpg", "jpeg", "png", "gif", "bmp", "webp"];

/// The lengths of the longer edge offered.
pub const EDGES: [u32; 7] = [160, 320, 480, 640, 800, 1024, 1600];
/// The JPEG quality.
pub const MIN_QUALITY: u32 = 10;
pub const MAX_QUALITY: u32 = 95;

/// Whether `path` is a picture by its name.
pub fn is_picture(path: &Path) -> bool {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase());
    ext.is_some_and(|e| EXTENSIONS.contains(&e.as_str()))
}

/// The picture of a file, the way up it is meant to be seen.
pub fn open(path: &Path) -> Result<RgbImage, String> {
    let reader = ImageReader::open(path).map_err(|e| e.to_string())?;
    read(reader)
}

fn read<R: BufRead + Seek>(reader: ImageReader<R>) -> Result<RgbImage, String> {
    // by its contents, not its name; the crate's limits keep a hostile file from taking all
    // the memory
    let reader = reader.with_guessed_format().map_err(|e| e.to_string())?;
    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    // `into_decoder` limits what the decoder takes, not the picture itself
    let mut limits = image::Limits::default();
    limits.reserve(decoder.total_bytes()).map_err(|e| e.to_string())?;
    let turned = decoder.orientation().ok();
    let mut picture = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    if let Some(t) = turned {
        picture.apply_orientation(t);
    }
    Ok(on_white(picture))
}

/// The picture of the clipboard: RGBA, row by row.
pub fn from_rgba(width: usize, height: usize, bytes: Vec<u8>) -> Option<RgbImage> {
    let (w, h) = (u32::try_from(width).ok()?, u32::try_from(height).ok()?);
    if w == 0 || h == 0 {
        return None;
    }
    RgbaImage::from_raw(w, h, bytes).map(|p| on_white(p.into()))
}

/// Without transparency, which JPEG does not have: white shows through.
fn on_white(picture: DynamicImage) -> RgbImage {
    if !picture.color().has_alpha() {
        return picture.into_rgb8();
    }
    let rgba = picture.into_rgba8();
    RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let mix = |c: u8| ((c as u32 * a as u32 + 255 * (255 - a as u32) + 127) / 255) as u8;
        image::Rgb([mix(r), mix(g), mix(b)])
    })
}

/// A picture made smaller.
pub struct Shrunk {
    pub width: u32,
    pub height: u32,
    /// The JPEG file.
    pub data: Vec<u8>,
    /// How it looks then, for the preview.
    pub preview: RgbImage,
}

/// `picture` with its longer edge at most `edge` long (never larger than it is), as JPEG of
/// `quality`, and that as a preview fitting into `preview`.
pub fn shrink(
    picture: &RgbImage,
    edge: u32,
    quality: u32,
    preview: (u32, u32),
) -> Result<Shrunk, String> {
    let scaled;
    let small = match fit(picture.dimensions(), (edge, edge)) {
        size if size == picture.dimensions() => picture,
        (w, h) => {
            scaled = image::imageops::resize(picture, w, h, FilterType::CatmullRom);
            &scaled
        }
    };
    let mut data = Vec::new();
    let quality = quality.clamp(MIN_QUALITY, MAX_QUALITY) as u8;
    JpegEncoder::new_with_quality(&mut data, quality)
        .encode_image(small)
        .map_err(|e| e.to_string())?;
    let seen = read(ImageReader::new(Cursor::new(&data)))?;
    let (w, h) = fit(seen.dimensions(), preview);
    let preview = if (w, h) == seen.dimensions() {
        seen
    } else {
        image::imageops::resize(&seen, w, h, FilterType::Triangle)
    };
    Ok(Shrunk { width: small.width(), height: small.height(), data, preview })
}

/// The size of a picture in a box, its sides in proportion, never larger than it is.
fn fit((w, h): (u32, u32), (box_w, box_h): (u32, u32)) -> (u32, u32) {
    if w <= box_w && h <= box_h {
        return (w, h);
    }
    let by =
        |a: u32, b: u32, c: u32| ((a as u64 * b as u64 + c as u64 / 2) / c as u64).max(1) as u32;
    if w as u64 * box_h as u64 >= h as u64 * box_w as u64 {
        (box_w, by(h, box_w, w))
    } else {
        (by(w, box_h, h), box_h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(w: u32, h: u32) -> RgbImage {
        RgbImage::from_fn(w, h, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, 128]))
    }

    #[test]
    fn a_picture_gets_smaller_and_keeps_its_proportions() {
        let p = gradient(1600, 900);
        let s = shrink(&p, 640, 60, (314, 220)).unwrap();
        assert_eq!((s.width, s.height), (640, 360));
        assert_eq!(s.preview.dimensions(), (314, 177));
        assert_eq!(&s.data[..2], [0xFF, 0xD8]);
        let back = read(ImageReader::new(Cursor::new(&s.data))).unwrap();
        assert_eq!(back.dimensions(), (640, 360));
        let better = shrink(&p, 640, 90, (314, 220)).unwrap();
        assert!(better.data.len() > s.data.len());
        // upright; and never larger
        assert_eq!(fit((900, 1600), (640, 640)), (360, 640));
        let s = shrink(&gradient(100, 50), 640, 60, (314, 220)).unwrap();
        assert_eq!((s.width, s.height, s.preview.dimensions()), (100, 50, (100, 50)));
        assert_eq!(fit((5000, 1), (160, 160)), (160, 1));
    }

    #[test]
    fn a_transparent_picture_is_on_white() {
        let p = from_rgba(2, 1, vec![10, 20, 30, 255, 0, 0, 0, 0]).unwrap();
        assert_eq!((p.get_pixel(0, 0).0, p.get_pixel(1, 0).0), ([10, 20, 30], [255; 3]));
        assert!(from_rgba(2, 2, vec![0; 4]).is_none());
        assert!(from_rgba(0, 2, vec![]).is_none());
    }

    /// A file of a few bytes that says it is a huge picture is refused before room is made for
    /// it (here 600 MB; with more the program would end).
    #[test]
    fn a_picture_too_large_is_refused() {
        let mut bmp = Vec::new();
        gradient(1, 1).write_to(&mut Cursor::new(&mut bmp), image::ImageFormat::Bmp).unwrap();
        bmp[18..22].copy_from_slice(&20_000u32.to_le_bytes());
        bmp[22..26].copy_from_slice(&10_000u32.to_le_bytes());
        let e = read(ImageReader::new(Cursor::new(&bmp))).unwrap_err();
        assert!(e.to_lowercase().contains("memory"), "{e}");
    }

    #[test]
    fn files_are_read_by_their_contents() {
        let dir = tempfile::tempdir().unwrap();
        for (name, format) in [
            ("a.jpg", image::ImageFormat::Png),
            ("b.gif", image::ImageFormat::Gif),
            ("c.bmp", image::ImageFormat::Bmp),
            ("d.webp", image::ImageFormat::WebP),
        ] {
            let path = dir.path().join(name);
            gradient(40, 30).save_with_format(&path, format).unwrap();
            assert!(is_picture(&path));
            assert_eq!(open(&path).map(|p| p.dimensions()), Ok((40, 30)), "{name}");
        }
        let text = dir.path().join("e.JPG");
        portable::fs::write(&text, "no picture").unwrap();
        assert!(is_picture(&text) && open(&text).is_err());
        assert!(!is_picture(Path::new("jpg")) && !is_picture(Path::new("a.txt")));
    }
}
