//! A live form drawn: its controls, over them the open menus and the hints.

use crate::bitmap::Bitmap;
use crate::font::ScaledFonts;
use crate::form::Control;

impl Control {
    /// Renders the form with the open popup menus of `menus` and the hints of `hint` above
    /// them (a live form; the bars' looks come from `Toolbar::look`, written by `Interaction`).
    pub fn render_with<'f>(
        &self,
        fonts: impl Into<ScaledFonts<'f>>,
        menus: &crate::menu::MenuState,
        hint: &crate::hint::HintState,
    ) -> Bitmap {
        let mut bmp = Bitmap::new(0, 0, self.color);
        self.render_with_into(fonts, menus, hint, &mut bmp);
        bmp
    }

    /// `render_with` into `bmp`, in its memory: a window draws every frame into the same one.
    pub fn render_with_into<'f>(
        &self,
        fonts: impl Into<ScaledFonts<'f>>,
        menus: &crate::menu::MenuState,
        hint: &crate::hint::HintState,
        bmp: &mut Bitmap,
    ) {
        let fonts = fonts.into();
        self.render_into(fonts, crate::color::dark(), bmp);
        // the bars are collected only while popups can be open
        if menus.is_active() {
            menus.paint_popups(&crate::menu::Menus::new(self, fonts), bmp);
        }
        let face = crate::hint::hint_face(fonts);
        for h in hint.visible() {
            crate::hint::paint(bmp, h, &face);
        }
    }
}
