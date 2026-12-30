//! What a window in a browser is drawn on: its canvas. In place of softbuffer's, which turns a
//! picture into the browser's form a byte at a time: for a window as large as a 4K screen that
//! took ten times as long as drawing it.

use std::rc::Rc;

use softbuffer::SoftBufferError;
use wasm_bindgen::{Clamped, JsCast};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, ImageData};
use winit::platform::web::WindowExtWeb;
use winit::window::Window;

use crate::window::paint::{changed_rows, to_rgba};

pub(in crate::window) struct Surface {
    canvas: HtmlCanvasElement,
    context: CanvasRenderingContext2d,
    size: (u32, u32),
    /// The picture the canvas shows; empty: none yet.
    shown: Vec<u32>,
    /// Kept for the next pictures: the one to be shown, and its rows as the browser takes them.
    next: Vec<u32>,
    rgba: Vec<u8>,
}

fn error(what: &str) -> SoftBufferError {
    SoftBufferError::PlatformError(Some(what.into()), None)
}

impl Surface {
    pub(in crate::window) fn new(window: &Rc<dyn Window>) -> Result<Surface, SoftBufferError> {
        let canvas = window.canvas().map(|c| c.clone()).ok_or_else(|| error("no canvas"))?;
        let context = canvas.get_context("2d").ok().flatten();
        let context = context.and_then(|c| c.dyn_into().ok()).ok_or_else(|| error("no context"))?;
        Ok(Surface {
            canvas,
            context,
            size: (0, 0),
            shown: Vec::new(),
            next: Vec::new(),
            rgba: Vec::new(),
        })
    }

    /// Shows the picture of `width` × `height` pixels that `draw` makes, all of it; only the rows
    /// that changed go to the browser.
    pub(in crate::window) fn show(
        &mut self,
        (width, height): (u32, u32),
        draw: impl FnOnce(&mut [u32]),
    ) -> Result<(), SoftBufferError> {
        if self.size != (width, height) {
            // (which empties the canvas)
            self.canvas.set_width(width);
            self.canvas.set_height(height);
            self.size = (width, height);
            self.shown.clear();
        }
        let w = width as usize;
        self.next.resize(w * height as usize, 0);
        draw(&mut self.next);
        let rows = match self.shown.is_empty() {
            true => Some((0, height as usize - 1)),
            false => changed_rows(&self.shown, &self.next, w),
        };
        let Some((first, last)) = rows else { return Ok(()) };
        to_rgba(&self.next[first * w..(last + 1) * w], &mut self.rgba);
        let image = ImageData::new_with_u8_clamped_array(Clamped(&self.rgba), width);
        let image = image.map_err(|_| error("no image"))?;
        self.context
            .put_image_data(&image, 0.0, first as f64)
            .map_err(|_| error("the canvas takes no image"))?;
        std::mem::swap(&mut self.shown, &mut self.next);
        Ok(())
    }
}
