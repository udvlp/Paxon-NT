//! Painting of controls in the Windows 11 look.

use super::Control;
use crate::bitmap::{Bitmap, Rect};
use crate::color::{self, Rgb};
use crate::font::{Face, ScaledFonts};
use crate::lists::Look;
use crate::theme::{self, Check, State};
use crate::widget::{self, CheckState, Kind, LineShape};

impl Control {
    /// The control's font for drawing at the scale of `fonts`.
    pub(super) fn scaled_face(&self, fonts: ScaledFonts<'_>) -> Face {
        fonts.face(&self.font.name, self.font.height, self.font.bold)
    }

    pub(super) fn state(&self) -> State {
        let (default, left_text, multiline) = match &self.kind {
            Kind::Button(b) => (b.default, false, false),
            Kind::CheckBox(c) => (false, c.left_text, c.multiline),
            Kind::RadioButton(r) => (false, r.left_text, r.multiline),
            _ => (false, false, false),
        };
        State {
            hot: self.ui.hot,
            pressed: self.ui.pressed,
            focused: self.ui.focused,
            disabled: !self.enabled,
            default: self.ui.default.unwrap_or(default),
            left_text,
            multiline,
        }
    }

    /// Renders the control (normally a form) into a new bitmap of its size, at the scale of
    /// `fonts` (the fonts themselves: scale 1).
    pub fn render<'f>(&self, fonts: impl Into<ScaledFonts<'f>>) -> Bitmap {
        self.render_as(fonts, crate::color::dark())
    }

    /// `render` light, or dark if `dark` (unless the form keeps the light colours).
    pub fn render_as<'f>(&self, fonts: impl Into<ScaledFonts<'f>>, dark: bool) -> Bitmap {
        let mut bmp = Bitmap::new(0, 0, self.color);
        self.render_into(fonts.into(), dark, &mut bmp);
        bmp
    }

    /// `render_as` into `bmp`, which is made anew in its memory ([`Bitmap::reset`]).
    fn render_into(&self, fonts: ScaledFonts<'_>, dark: bool, bmp: &mut Bitmap) {
        let dark = self.drawn_dark(dark);
        let (w, h) = (self.rect.w.max(1) as u32, self.rect.h.max(1) as u32);
        // a form draws all of itself; another control may leave its background to its parent
        if self.is_window() && self.rect.w > 0 && self.rect.h > 0 {
            bmp.reset_unfilled(w, h, fonts.scale());
        } else {
            let fill = if dark { crate::color::darkened(self.color) } else { self.color };
            bmp.reset(w, h, fill, fonts.scale());
        }
        bmp.set_dark(dark);
        self.paint(bmp, fonts, self.color);
        self.paint_popups(bmp, fonts, 0, 0);
    }

    fn drawn_dark(&self, dark: bool) -> bool {
        dark && !self.window().is_some_and(|w| w.light)
    }

    /// Draws `part` of the form anew in `bmp`, which holds the form as it was drawn before in
    /// this size and scale, without menus, open lists or hints over it. False if it does not.
    pub(crate) fn render_part(&self, fonts: ScaledFonts<'_>, part: Rect, bmp: &mut Bitmap) -> bool {
        let (w, h) = fonts.scale().size(self.rect.w.max(1) as u32, self.rect.h.max(1) as u32);
        if (bmp.width(), bmp.height(), bmp.scale()) != (w, h, fonts.scale()) {
            return false;
        }
        bmp.set_dark(self.drawn_dark(crate::color::dark()));
        bmp.within(part, |b| self.paint(b, fonts, self.color));
        true
    }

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

    /// Paints open popup menus over everything; `(x, y)`: this control's parent in the bitmap.
    fn paint_popups(&self, bmp: &mut Bitmap, fonts: ScaledFonts<'_>, x: i32, y: i32) {
        let (x, y) = if self.is_window() { (x, y) } else { (x + self.rect.x, y + self.rect.y) };
        if matches!(self.kind, Kind::Dock(_)) {
            let face = fonts.dialog(false);
            let assets = fonts.logical().assets();
            for (r, bar, items, open) in self.dock_bars(&face, &assets) {
                let Some(i) = open else { continue };
                let parent =
                    crate::toolbar::item_rects(r, &items, &face, bar.shrink)[i].offset(x, y);
                let visible: Vec<_> = bar.items.iter().filter(|c| c.visible).collect();
                let sub = crate::toolbar::items(
                    visible[i].submenu.as_deref().unwrap_or_default(),
                    &crate::toolbar::View::of(bar, &assets),
                );
                let (w, h) = crate::toolbar::popup_size(&sub, &face, false);
                let popup = Rect::new(parent.x, parent.bottom() - 1, w, h);
                crate::toolbar::paint_popup(bmp, popup, &sub, &face, parent, &Default::default());
            }
        }
        if let Kind::ComboBox(cb) = &self.kind
            && cb.dropped
        {
            let face = self.scaled_face(fonts);
            let s = bmp.scale();
            let (w, h) = (s.logical(bmp.width() as i32), s.logical(bmp.height() as i32));
            let bounds = Rect::new(0, 0, w, h);
            let rect = self.dropdown_rect(&face, Rect::new(x, y, self.rect.w, self.rect.h), bounds);
            crate::lists::paint_dropdown(bmp, rect, cb, &cb.list, &face);
        }
        for c in self.children.iter().filter(|c| c.visible) {
            c.paint_popups(bmp, fonts, x, y);
        }
    }

    /// Paints the control at its position; `bg` is what its parent shows behind it.
    pub fn paint(&self, bmp: &mut Bitmap, fonts: ScaledFonts<'_>, bg: Rgb) {
        let r = if self.is_window() {
            Rect::new(0, 0, self.rect.w, self.rect.h)
        } else {
            self.paint_rect(fonts)
        };
        bmp.with_clip(r, |b| {
            if b.clipped_away() {
                return;
            }
            let inner = self.paint_self(b, fonts, bg);
            if self.ui.focused && self.ui.cues {
                self.paint_focus(b, fonts);
            }
            self.paint_children(b, fonts, inner);
        });
    }

    /// Fills `r`, the control's own area, with its background; not where a child covers it (in
    /// the main window form, panels and consoles lie over each other, each as large as it).
    fn fill_uncovered(&self, bmp: &mut Bitmap, fonts: ScaledFonts<'_>, r: Rect, fill: Rgb) {
        let mut over = Vec::new();
        self.children_covering(fonts, (0, 0), r, &mut over);
        let mut left = vec![r];
        for c in over {
            left = left.into_iter().flat_map(|l| without(l, c)).collect();
        }
        for l in left {
            bmp.fill_rect(l, fill);
        }
    }

    /// The parts of `clip` that the children (whose origin is at `(x, y)` there) draw every pixel
    /// of, whatever was there before.
    fn children_covering(
        &self,
        fonts: ScaledFonts<'_>,
        (x, y): (i32, i32),
        clip: Rect,
        out: &mut Vec<Rect>,
    ) {
        for c in self.children_drawn() {
            c.covering(fonts, (x, y), clip, out);
        }
    }

    /// The children that are drawn: of tabs and stacks the page shown, else the visible ones.
    fn children_drawn(&self) -> impl Iterator<Item = &Control> {
        let (paged, page) = match self.kind {
            Kind::Tabs(_) => (true, self.active_page()),
            Kind::Stack(_) => (true, Some(self.page_index())),
            _ => (false, None),
        };
        let shown =
            move |(i, c): &(usize, &Control)| if paged { page == Some(*i) } else { c.visible };
        self.children.iter().enumerate().filter(shown).map(|(_, c)| c)
    }

    /// The parts of `clip` that the control draws every pixel of ([`Self::children_covering`]).
    fn covering(
        &self,
        fonts: ScaledFonts<'_>,
        (x, y): (i32, i32),
        clip: Rect,
        out: &mut Vec<Rect>,
    ) {
        let r = self.paint_rect(fonts).offset(x, y).intersect(&clip);
        if r.w <= 0 || r.h <= 0 {
            return;
        }
        match &self.kind {
            Kind::Console(_) | Kind::Dock(_) | Kind::StatusBar(_) => out.push(r),
            Kind::Panel(p) if !panel_framed(p) => out.push(r),
            Kind::Stack(_) | Kind::StackPage => {
                self.children_covering(fonts, (x + self.rect.x, y + self.rect.y), r, out);
            }
            _ => {}
        }
    }

    /// Where the control is drawn (and clipped), in its parent's coordinates: its rectangle
    /// [`paint_height`](Self::paint_height) high; a check box or radio button with a line of
    /// text higher than itself (Segoe UI 9 in a box laid out lower) also takes in the line it
    /// centres on itself.
    fn paint_rect(&self, fonts: ScaledFonts<'_>) -> Rect {
        let (x, y, w) = (self.rect.x, self.rect.y, self.rect.w);
        let h = self.paint_height(fonts);
        if matches!(self.kind, Kind::CheckBox(_) | Kind::RadioButton(_))
            && !self.caption().contains('\n')
        {
            let fh = self.scaled_face(fonts).scaled_height(fonts.scale());
            if fh > h {
                let top = y + (h - fh) / 2;
                return Rect::new(x, top, w, fh.max(y + h - top));
            }
        }
        Rect::new(x, y, w, h)
    }

    /// The height the control is drawn with. Combo boxes take theirs from the font: scaled, the
    /// font is a little taller (14 instead of 13 px at 200 %), and so are they. A label without
    /// word wrap is at least as high as its lines (as a Delphi label with `AutoSize`): forms
    /// taken from Delphi give them the 13 px of Tahoma 8, Segoe UI 9 needs 16.
    fn paint_height(&self, fonts: ScaledFonts<'_>) -> i32 {
        let s = fonts.scale();
        if matches!(self.kind, Kind::ComboBox(_)) && !s.is_one() {
            let face = self.scaled_face(fonts);
            return self.rect.h + face.scaled_height(s) - face.height();
        }
        if let Kind::Label(l) = &self.kind
            && !l.word_wrap
            && l.valign == widget::VAlign::Top
        {
            let lines = l.caption.split('\n').count() as i32;
            return self.rect.h.max(self.scaled_face(fonts).scaled_height(s) * lines);
        }
        self.rect.h
    }

    /// The frame of a group box ends at a check box or radio button on its top line, which
    /// stands there as its caption, as it does at a caption of its own.
    fn clear_behind_captions(&self, bmp: &mut Bitmap, fonts: ScaledFonts<'_>, fill: Rgb) {
        for c in self.children.iter().filter(|c| c.visible && c.rect.y <= 0) {
            if matches!(c.kind, Kind::CheckBox(_) | Kind::RadioButton(_)) {
                let r = c.paint_rect(fonts);
                let face = c.scaled_face(fonts);
                let w = theme::check_width(c.caption(), &face, fonts.scale()).min(r.w);
                bmp.fill_rect(Rect::new(r.x, r.y, w, r.h), fill);
            }
        }
    }

    /// The dotted focus rectangle of a focused control, in its coordinates.
    fn paint_focus(&self, bmp: &mut Bitmap, fonts: ScaledFonts<'_>) {
        let r = Rect::new(0, 0, self.rect.w, self.paint_rect(fonts).h);
        let face = self.scaled_face(fonts);
        let focus = match &self.kind {
            Kind::Button(_) | Kind::ColorButton => Some(theme::button_focus_rect(r)),
            Kind::CheckBox(_) | Kind::RadioButton(_) if !self.caption().is_empty() => {
                let (s, at) = (self.state(), fonts.scale());
                Some(theme::check_focus_rect(r, s, self.caption(), &face, at))
            }
            Kind::Tabs(_) => self
                .tab_rects(fonts)
                .first()
                .map(|&(_, a)| theme::tab_focus_rect(a, self.tab_height(fonts.logical()))),
            _ => None,
        };
        if let Some(f) = focus {
            bmp.focus_rect(f, color::WINDOW_TEXT);
        }
    }

    /// Draws the control itself in its own coordinates; returns the background for children.
    fn paint_self(&self, bmp: &mut Bitmap, fonts: ScaledFonts<'_>, bg: Rgb) -> Rgb {
        let r = Rect::new(0, 0, self.rect.w, self.paint_rect(fonts).h);
        let face = self.scaled_face(fonts);
        let fg = self.font.color;
        let s = self.state();
        match &self.kind {
            Kind::Window(_) => {
                self.fill_uncovered(bmp, fonts, r, self.color);
                self.color
            }
            Kind::Panel(p) => self.paint_panel(bmp, fonts, r, p, &face, bg),
            Kind::GroupBox(g) => {
                // Themed group boxes draw only the frame and the caption.
                let fill = if g.inherit_background { bg } else { self.color };
                bmp.fill_rect(r, fill);
                theme::groupbox(bmp, r, &g.caption, &face, fg, fill);
                self.clear_behind_captions(bmp, fonts, fill);
                fill
            }
            Kind::ColorButton => {
                // The button, no caption, a colour field with a dark frame 6 px inside.
                theme::button(bmp, r, s, "", &face, fg);
                bmp.frame(Rect::new(5, 5, r.w - 10, r.h - 10), color::DK_SHADOW);
                // the colour chosen, as it is also when drawing dark
                bmp.with_dark(false, |b| {
                    b.fill_rect(Rect::new(6, 6, r.w - 12, r.h - 12), self.color);
                });
                bg
            }
            Kind::Button(b) => {
                match b.glyph.as_deref().and_then(|g| fonts.logical().assets().glyph(g)) {
                    None => theme::button(bmp, r, s, &b.caption, &face, fg),
                    Some(g) => crate::glyph::button(bmp, r, s, &g, &b.caption, &face, fg),
                }
                bg
            }
            Kind::CheckBox(c) => {
                let check = match c.state {
                    CheckState::Grayed => Check::Grayed,
                    CheckState::Checked => Check::Checked,
                    CheckState::Unchecked => Check::Unchecked,
                };
                theme::checkbox(bmp, r, check, s, &c.caption, &face, fg);
                bg
            }
            Kind::RadioButton(rb) => {
                theme::radio(bmp, r, rb.checked, s, &rb.caption, &face, fg);
                bg
            }
            Kind::Label(l) => {
                self.paint_label(bmp, r, l, &face, bg);
                bg
            }
            Kind::InputLine(input) => {
                let look = crate::inputline::Look {
                    focused: self.ui.focused,
                    caret_visible: self.ui.caret_on,
                };
                let dark = content_dark(bmp, input.background);
                bmp.with_dark(dark, |b| crate::inputline::paint(b, &face, r, input, look));
                bg
            }
            // read-only formatted text set by the program, e.g. a help text
            Kind::Edit(e @ widget::Edit { rich_text: Some(rich), .. }) => {
                let area = if e.borderless {
                    bmp.fill_rect(r, self.color);
                    r
                } else {
                    theme::edit(bmp, r, s, self.color)
                };
                crate::rtf::paint(bmp, fonts, area, &rich.paras, &self.font.name, fg, e.state.top);
                bg
            }
            Kind::Edit(e) => {
                if e.borderless {
                    bmp.fill_rect(r, self.color);
                } else {
                    theme::edit(bmp, r, s, self.color);
                }
                let areas = crate::edit::Areas::of(r, e, &face);
                let opts = crate::edit::Options::of(e);
                let look = crate::edit::Look {
                    fg: theme::text_color(s, fg),
                    focused: self.ui.focused,
                    caret_visible: self.ui.caret_on,
                };
                let st = &e.state;
                crate::edit::paint(bmp, &face, areas.area, &e.text, st, &opts, look);
                crate::edit::paint_bars(bmp, &areas, &e.text, st, &opts, &face, self.enabled);
                bg
            }
            Kind::ListBox(lb) => {
                crate::lists::paint_listbox(
                    bmp,
                    r,
                    lb,
                    &lb.list,
                    &face,
                    Look {
                        fg,
                        bg: self.color,
                        enabled: self.enabled,
                        focused: self.ui.focused,
                        cues: self.ui.cues,
                    },
                );
                bg
            }
            Kind::ListView(lv) => {
                crate::lists::ListViewAt { lv, r, face: &face, assets: &fonts.logical().assets() }
                    .paint(
                        bmp,
                        &lv.list,
                        Look {
                            fg,
                            bg: self.color,
                            enabled: self.enabled,
                            focused: self.ui.focused,
                            cues: self.ui.cues,
                        },
                    );
                bg
            }
            Kind::ComboBox(cb) => {
                if crate::lists::is_editable(cb) {
                    theme::combobox(bmp, r, false, s, "", &face, fg, self.color);
                    crate::lists::paint_combo_text(
                        bmp,
                        r,
                        cb,
                        &self.ui,
                        &face,
                        theme::text_color(s, fg),
                    );
                } else {
                    let text = cb.selected.and_then(|i| cb.items.get(i)).map_or("", String::as_str);
                    theme::combobox(bmp, r, true, s, text, &face, fg, self.color);
                }
                bg
            }
            Kind::UpDown(_) => {
                theme::updown(bmp, r, s);
                bg
            }
            Kind::Line(line) => {
                paint_line(bmp, r, line);
                bg
            }
            Kind::Tabs(t) if t.hidden => bg,
            Kind::Tabs(_) => {
                let (pages, active) = self.tab_pages();
                let captions: Vec<String> =
                    pages.iter().map(|&i| self.children[i].caption().to_string()).collect();
                theme::tabs(bmp, r, &captions, active, self.tab_height(fonts.logical()), &face);
                theme::TAB_PANE
            }
            Kind::TabPage(_) | Kind::Stack(_) | Kind::StackPage => bg,
            Kind::Gauge(g) => {
                let percent = gauge_percent(g);
                theme::gauge(bmp, r, percent, g.fore, g.back, g.border, g.show_text, &face);
                bg
            }
            Kind::Chart(c) => {
                theme::chart(bmp, r, c, &face);
                bg
            }
            Kind::Plot(p) => {
                theme::plot(bmp, r, p, &face);
                bg
            }
            Kind::Shape(sh) => {
                bmp.fill_rect(r, sh.fill.unwrap_or(color::WINDOW));
                // a pen of width n inside the bounds
                for i in 0..sh.pen_width.max(1) {
                    bmp.frame(r.inflate(-i, -i), sh.pen);
                }
                bg
            }
            Kind::Console(con) => {
                self.paint_console(bmp, r, con, &face);
                bg
            }
            Kind::Dock(_) => {
                // the button face, the highlight colour while the channel bar is dragged
                bmp.fill_rect(r, self.color);
                let bar_face = fonts.dialog(false);
                for (br, bar, items, open) in self.dock_bars(&bar_face, &fonts.logical().assets()) {
                    let shrink = bar.shrink;
                    let look = match &bar.look {
                        Some(look) => crate::toolbar::BarLook { shrink, ..look.clone() },
                        None => crate::toolbar::BarLook { open, shrink, ..Default::default() },
                    };
                    crate::toolbar::paint_bar(bmp, br, &items, &bar_face, bar.menu_bar, &look);
                }
                self.color
            }
            Kind::StatusBar(panes) => {
                crate::toolbar::paint_statusbar(bmp, r, panes, &face, self.color);
                self.color
            }
            Kind::Image(img) => {
                if let Some(p) = &img.picture {
                    crate::images::draw_picture(bmp, r, p, img);
                }
                bg
            }
        }
    }

    fn paint_children(&self, bmp: &mut Bitmap, fonts: ScaledFonts<'_>, bg: Rgb) {
        for graphic in [true, false] {
            for c in self.children_drawn().filter(|c| c.kind.is_graphic() == graphic) {
                c.paint(bmp, fonts, bg);
            }
        }
    }

    /// A panel: its background (its parent's with `inherit_background`), edges, borders and
    /// caption; returns the background for its children.
    fn paint_panel(
        &self,
        bmp: &mut Bitmap,
        fonts: ScaledFonts<'_>,
        r: Rect,
        p: &widget::Panel,
        face: &Face,
        bg: Rgb,
    ) -> Rgb {
        let fg = self.font.color;
        // With themes a panel shows its parent's background unless it has its own.
        let fill = if p.inherit_background || p.no_paint { bg } else { self.color };
        let framed = panel_framed(p);
        if framed {
            theme::panel(bmp, r, fill);
        } else {
            self.fill_uncovered(bmp, fonts, r, fill);
        }
        let mut edge = r;
        if p.single_border {
            theme::client_edge(bmp, edge);
            edge = edge.inflate(-2, -2);
        }
        let draw_edge = |bmp: &mut Bitmap, edge: &mut Rect, kind: widget::Edge| {
            if kind != widget::Edge::None {
                for _ in 0..p.edge_width {
                    if !framed {
                        theme::edge(bmp, *edge, kind == widget::Edge::Raised);
                    }
                    *edge = edge.inflate(-1, -1);
                }
            }
        };
        draw_edge(bmp, &mut edge, p.outer_edge);
        for _ in 0..p.border_width {
            bmp.frame(edge, self.color);
            edge = edge.inflate(-1, -1);
        }
        draw_edge(bmp, &mut edge, p.inner_edge);
        if !p.caption.is_empty() && !p.no_paint {
            theme::caption_centered(bmp, r, &p.caption, face, fg);
        }
        fill
    }

    /// A console: its text (or an empty screen of its size), focused only when it takes the
    /// focus, and the caret.
    fn paint_console(&self, bmp: &mut Bitmap, r: Rect, con: &widget::Console, face: &Face) {
        let empty;
        let buf = match con.buffer.as_deref() {
            Some(b) => b,
            None => {
                empty = crate::console::Buffer::new(con.cols.max(1), con.rows.max(1));
                &empty
            }
        };
        // focused only when it takes the focus
        let takes_focus = self.tab_stop == Some(true);
        let dark = content_dark(bmp, self.color);
        bmp.with_dark(dark, |bmp| {
            crate::console::paint_focused(
                bmp,
                r,
                buf,
                face,
                self.color,
                self.ui.focused && takes_focus,
            );
            if self.ui.caret_on && takes_focus {
                crate::console::paint_caret(bmp, r, buf, face);
            }
        });
    }

    fn paint_label(&self, bmp: &mut Bitmap, r: Rect, l: &widget::Label, face: &Face, bg: Rgb) {
        if !l.transparent {
            bmp.fill_rect(r, if l.own_color { self.color } else { bg });
        }
        // With access keys the text keeps its `&` markers; they are measured and drawn as
        // markers.
        let text = if l.accel { l.caption.clone() } else { l.caption.replace('&', "&&") };
        let lines = if l.word_wrap {
            theme::scaled_wrap_words(&text, r.w, face, bmp.scale())
        } else {
            text.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect()
        };
        let lh = face.scaled_height(bmp.scale());
        let total = lh * lines.len() as i32;
        let top = match l.valign {
            widget::VAlign::Center => (r.h - total) / 2,
            widget::VAlign::Bottom => r.h - total,
            widget::VAlign::Top => 0,
        };
        for (i, line) in lines.iter().enumerate() {
            let w = theme::scaled_caption_width(line, face, bmp.scale());
            let x = match l.align {
                widget::HAlign::Center => (r.w - w) / 2,
                widget::HAlign::Right => r.w - w,
                widget::HAlign::Left => 0,
            };
            let y = top + i as i32 * lh;
            if self.enabled {
                theme::draw_caption(bmp, x, y, line, face, self.font.color);
            } else {
                // disabled labels are drawn embossed
                theme::draw_caption(bmp, x + 1, y + 1, line, face, color::BTN_HIGHLIGHT);
                theme::draw_caption(bmp, x, y, line, face, color::BTN_SHADOW);
            }
        }
    }
}

/// Whether a panel is drawn with the theme's sunken frame.
fn panel_framed(p: &widget::Panel) -> bool {
    p.outer_edge == widget::Edge::Sunken && !p.single_border
}

/// What is left of `r` without `cut`: the strips above, below, left and right of it.
fn without(r: Rect, cut: Rect) -> impl Iterator<Item = Rect> {
    let c = r.intersect(&cut);
    let parts = if c.w <= 0 || c.h <= 0 {
        [r, Rect::default(), Rect::default(), Rect::default()]
    } else {
        [
            Rect::new(r.x, r.y, r.w, c.y - r.y),
            Rect::new(r.x, c.bottom(), r.w, r.bottom() - c.bottom()),
            Rect::new(r.x, c.y, c.x - r.x, c.h),
            Rect::new(c.right(), c.y, r.right() - c.right(), c.h),
        ]
    };
    parts.into_iter().filter(|p| p.w > 0 && p.h > 0)
}

/// A bevel line (`TBevel`): two lines in the edge colours, dark ones when drawing dark.
fn paint_line(bmp: &mut Bitmap, r: Rect, line: &widget::Line) {
    let (a, b) = if line.raised {
        (color::BTN_HIGHLIGHT, color::BTN_SHADOW)
    } else {
        (color::BTN_SHADOW, color::BTN_HIGHLIGHT)
    };
    // drawing dark: the dark edge colours, as they are (see `color::dark_edge`)
    let dark = bmp.dark();
    let (a, b) = if dark { (color::dark_edge(a), color::dark_edge(b)) } else { (a, b) };
    bmp.set_dark(false);
    match line.shape {
        LineShape::Top => {
            bmp.hline(0, r.w, 0, a);
            bmp.hline(0, r.w, 1, b);
        }
        LineShape::Bottom => {
            bmp.hline(0, r.w, r.h - 2, a);
            bmp.hline(0, r.w, r.h - 1, b);
        }
        LineShape::Left => {
            bmp.vline(0, 0, r.h, a);
            bmp.vline(1, 0, r.h, b);
        }
        LineShape::Right => {
            bmp.vline(r.w - 2, 0, r.h, a);
            bmp.vline(r.w - 1, 0, r.h, b);
        }
        LineShape::Frame => {
            bmp.frame(Rect::new(1, 1, r.w - 1, r.h - 1), b);
            bmp.frame(Rect::new(0, 0, r.w - 1, r.h - 1), a);
        }
        LineShape::Spacer => {}
        LineShape::Box => {
            bmp.set_dark(dark);
            theme::edge(bmp, r, line.raised);
        }
    }
    bmp.set_dark(dark);
}

/// Whether the text of a console or input line with background `bg` is drawn dark: when the
/// program draws dark and the colours the user chose are light ones; colours already dark
/// stay as they are.
fn content_dark(bmp: &Bitmap, bg: Rgb) -> bool {
    bmp.dark() && color::lightness(bg) >= 0.5
}

/// How far a gauge has come, 0 to 100: its progress kept within `min` and `max` (as TGauge
/// keeps it), whatever the numbers are.
pub(super) fn gauge_percent(g: &widget::Gauge) -> i32 {
    if g.max <= g.min {
        return 0;
    }
    let done = g.progress.clamp(g.min, g.max) as i128 - g.min as i128;
    (done * 100 / (g.max as i128 - g.min as i128)) as i32
}
