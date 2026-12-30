//! Painting a window: a form's image copied into the window's frame buffer inside the form's
//! border, and presented.

use crate::bitmap::Bitmap;
use crate::font::Fonts;
use crate::form::Control;
use std::num::NonZeroU32;
use std::rc::Rc;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::window::Window;

use super::Surface;
use super::forms::Slot;
use super::host::FormWindow;

/// Copies `image` into a frame buffer of `width` × `height` pixels (both 0RGB), `inset` pixels
/// in from the top left; what the image does not cover is `fill`.
pub(super) fn blit(
    buf: &mut [u32],
    width: usize,
    height: usize,
    image: &Bitmap,
    inset: usize,
    fill: u32,
) {
    let (iw, ih) = (image.width() as usize, image.height() as usize);
    let src = image.pixels();
    let x0 = inset.min(width);
    let cw = iw.min(width - x0);
    for (y, row) in buf.chunks_exact_mut(width).take(height).enumerate() {
        match y.checked_sub(inset).filter(|&sy| sy < ih) {
            Some(sy) => {
                row[..x0].fill(fill);
                row[x0..x0 + cw].copy_from_slice(&src[sy * iw..sy * iw + cw]);
                row[x0 + cw..].fill(fill);
            }
            None => row.fill(fill),
        }
    }
}

/// Shows `image` in the window of `surface`. An error is the system's (the window or its
/// display is gone, a remote session was cut): the frame is lost, the program goes on.
pub(super) fn present(
    surface: &mut Surface,
    size: PhysicalSize<u32>,
    image: &Bitmap,
    inset: usize,
    fill: u32,
) -> Result<(), softbuffer::SoftBufferError> {
    let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
        return Ok(());
    };
    let (width, height) = (size.width as usize, size.height as usize);
    #[cfg(target_family = "wasm")]
    {
        surface.show((w.get(), h.get()), |buf| blit(buf, width, height, image, inset, fill))
    }
    #[cfg(not(target_family = "wasm"))]
    {
        surface.resize(w, h)?;
        let mut buf = surface.buffer_mut()?;
        blit(&mut buf, width, height, image, inset, fill);
        buf.present()
    }
}

/// The first and the last row in which two pictures `width` pixels wide differ.
#[cfg(any(target_family = "wasm", test))]
pub(super) fn changed_rows(a: &[u32], b: &[u32], width: usize) -> Option<(usize, usize)> {
    let mut rows = a.chunks_exact(width).zip(b.chunks_exact(width)).map(|(a, b)| a != b);
    Some((rows.clone().position(|d| d)?, rows.rposition(|d| d)?))
}

/// `pixels` (0RGB) as a browser takes them, in `rgba`: red, green, blue and opaque, a byte each.
#[cfg(any(target_family = "wasm", test))]
pub(super) fn to_rgba(pixels: &[u32], rgba: &mut Vec<u8>) {
    rgba.resize(pixels.len() * 4, 0);
    // (a pixel at a time, which the compiler makes four with SIMD)
    for (to, &p) in rgba.as_chunks_mut::<4>().0.iter_mut().zip(pixels) {
        *to = ((p & 0xFF) << 16 | (p & 0xFF00) | (p >> 16 & 0xFF) | 0xFF00_0000).to_le_bytes();
    }
}

/// A frame of the form's colour around the client area, inside the window. The form's
/// controls lie within it; the form's size is the size inside.
pub(super) fn form_border(root: &Control) -> i32 {
    root.window().map_or(0, |w| w.border_width.max(0))
}

pub(super) fn new_surface(window: &Rc<dyn Window>) -> Result<Surface, softbuffer::SoftBufferError> {
    #[cfg(target_family = "wasm")]
    {
        Surface::new(window)
    }
    #[cfg(not(target_family = "wasm"))]
    {
        let context = softbuffer::Context::new(window.clone())?;
        softbuffer::Surface::new(&context, window.clone())
    }
}

/// Draws a form into its window.
pub(super) fn paint_form(fonts: &Fonts, s: &mut Slot, f: &mut FormWindow) {
    // the title follows the form's caption (set anew in another language)
    if let Some(w) = s.root.window()
        && w.caption != f.title
    {
        f.window.set_title(&w.caption);
        #[cfg(target_family = "wasm")]
        super::web::set_title(s.id, &w.caption);
        f.title.clone_from(&w.caption);
    }
    s.interaction.set_caret_visible(&mut s.root, f.focused && f.caret_visible);
    s.interaction.scale = f.scale;
    let image = &mut f.frame;
    s.interaction.render_into(&s.root, fonts.at(f.scale), image);
    let shown = present(
        &mut f.surface,
        f.window.surface_size(),
        image,
        f.scale.px(f.border).max(0) as usize,
        image.tone(s.root.color).0,
    );
    // The frame is skipped and the next one gets a new surface. No redraw is asked for here:
    // while the error lasts that would never end.
    if shown.is_err()
        && let Ok(surface) = new_surface(&f.window)
    {
        f.surface = surface;
    }
    // the IME's candidate window follows the caret
    let area = s.interaction.caret_rect(&s.root, fonts);
    if let Some(r) = area.filter(|&r| Some(r) != f.ime_area) {
        // the form's image lies `px(border)` in, its pixels rounded from the form's corner
        let (k, inset) = (f.scale, f.scale.px(f.border));
        let (x, y) = (k.px(r.x), k.px(r.y));
        let (w, h) = (k.px(r.right()) - x, k.px(r.bottom()) - y);
        #[cfg(target_family = "wasm")]
        super::web::caret(
            s.id,
            crate::bitmap::Rect::new(k.logical(x + inset), k.logical(y + inset), 1, r.h),
        );
        let data = winit::window::ImeRequestData::default().with_cursor_area(
            PhysicalPosition::new(x + inset, y + inset).into(),
            PhysicalSize::new(w.max(0) as u32, h.max(0) as u32).into(),
        );
        let _ = f.window.request_ime_update(winit::window::ImeRequest::Update(data));
    }
    f.ime_area = area;
}

#[cfg(test)]
mod tests {
    use super::{changed_rows, to_rgba};

    #[test]
    fn only_the_rows_that_changed_are_shown() {
        let (a, mut b) = ([0u32; 12], [0u32; 12]);
        assert_eq!(changed_rows(&a, &b, 3), None);
        b[4] = 1;
        assert_eq!(changed_rows(&a, &b, 3), Some((1, 1)));
        b[11] = 1;
        assert_eq!(changed_rows(&a, &b, 3), Some((1, 3)));
    }

    #[test]
    fn pixels_for_a_browser() {
        let mut rgba = vec![9; 20];
        to_rgba(&[0x0012_3456, 0x00FF_0001], &mut rgba);
        assert_eq!(rgba, [0x12, 0x34, 0x56, 255, 255, 0, 1, 255]);
    }
}
