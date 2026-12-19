//! Controls: layout (positions, `Align`, `Anchors`) and painting in the Windows 11 look.

use crate::bitmap::{Bitmap, Rect};
use crate::color::{self, Rgb};
use crate::font::{Face, Fonts, ScaledFonts};
use crate::images::Assets;
use crate::theme::{self, Check, State};
use crate::widget::{self, CheckState, Kind, LineShape};
use std::num::NonZeroU32;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    None,
    Top,
    Bottom,
    Left,
    Right,
    Fill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Anchors {
    pub left: bool,
    pub top: bool,
    pub right: bool,
    pub bottom: bool,
}

impl Anchors {
    pub const TOP_LEFT: Anchors = Anchors { left: true, top: true, right: false, bottom: false };
    pub const ALL: Anchors = Anchors { left: true, top: true, right: true, bottom: true };
}

impl Default for Anchors {
    fn default() -> Self {
        Anchors::TOP_LEFT
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FontSpec {
    pub name: String,
    pub height: i32,
    pub bold: bool,
    pub color: Rgb,
}

impl Default for FontSpec {
    fn default() -> Self {
        FontSpec {
            name: crate::font::DIALOG_FONT.0.into(),
            height: crate::font::DIALOG_FONT.1,
            bold: false,
            color: color::WINDOW_TEXT,
        }
    }
}

/// What an action passes to the items that run it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionState {
    pub enabled: bool,
    pub checked: bool,
    pub visible: bool,
    pub image_index: Option<usize>,
}

/// Run-time state of a control that is not one of its properties (those, like the state of a
/// check box, the text of an edit or the active page, are in its `kind`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ui {
    /// Under the mouse.
    pub hot: bool,
    /// Pressed (mouse button down on it, or Space held).
    pub pressed: bool,
    /// Has the keyboard focus.
    pub focused: bool,
    /// Lists, memos, consoles: index of the first visible line or item.
    pub top: usize,
    /// Horizontal scroll position in pixels (edits, lists).
    pub scroll_x: i32,
    /// Combo boxes: the drop-down list is open.
    pub dropped: bool,
    /// Keyboard cues are on: a focused control shows its focus rectangle (Windows hides it
    /// until the keyboard is used, `UISF_HIDEFOCUS`).
    pub cues: bool,
    /// Buttons: whether the button looks like the default one, set by focus changes (the
    /// focused button takes the default look); `None` = as its `default` property says.
    pub default: Option<bool>,
    /// The caret is shown (focused text control, window active, in the blink phase).
    pub caret_on: bool,
}

/// The identity of a control: it stays with the control while the tree around it changes
/// (controls added, removed or moved before it). Every control the program makes gets a new
/// one; a clone keeps it (a copy of a tree is the same controls).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ControlId(NonZeroU32);

impl ControlId {
    fn next() -> ControlId {
        static NEXT: AtomicU32 = AtomicU32::new(1);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        ControlId(NonZeroU32::new(n).expect("fewer than 2^32 controls"))
    }
}

/// A control of a form.
#[derive(Debug, Clone)]
pub struct Control {
    id: ControlId,
    pub name: String,
    /// What it is, with its properties and state.
    pub kind: Kind,
    /// Position relative to the parent's top left corner.
    pub rect: Rect,
    pub align: Align,
    pub anchors: Anchors,
    pub visible: bool,
    pub enabled: bool,
    pub font: FontSpec,
    pub color: Rgb,
    /// Tooltip: a short text, optionally `short|long`.
    pub hint: String,
    /// Hints shown: `Some(on)`, or `None` to follow the parent.
    pub show_hint: Option<bool>,
    /// Position in the Tab order among its siblings (lower first; `None` after the others).
    pub tab_order: Option<i32>,
    /// Takes the focus with Tab: `Some(on)`, or `None` for the kind's default.
    pub tab_stop: Option<bool>,
    /// The context menu of the control (a menu of `menus` here or in a parent).
    pub popup_menu: Option<String>,
    /// Context menus owned by this control.
    pub menus: Vec<widget::PopupMenu>,
    /// Mouse buttons and moves over it are reported (`Event::MouseDown` and the like).
    pub mouse_events: bool,
    /// The mouse pointer over it; `None`: the default.
    pub cursor: Option<widget::Cursor>,
    pub children: Vec<Control>,
    pub ui: Ui,
    /// A control anchored to neither side of a pair moves by half of what its parent grows:
    /// the half pixel (0 or 1, horizontal and vertical) that was not moved yet, so that many
    /// small changes of the size move it as far as one large change.
    centre_rest: (i32, i32),
}

/// The shown bars of a dock with their items.
type DockBars<'a> = Vec<(&'a widget::Toolbar, Vec<crate::toolbar::Item>)>;

impl Control {
    /// A control of this kind at `rect` with the default font and colour.
    pub fn new(name: &str, kind: Kind, rect: Rect) -> Control {
        let window_colored = matches!(
            kind,
            Kind::Edit(_)
                | Kind::Console(_)
                | Kind::ListView(_)
                | Kind::ListBox(_)
                | Kind::ComboBox(_)
                | Kind::InputLine(_)
        );
        let align = match kind {
            Kind::Dock(_) => Align::Top,
            Kind::StatusBar(_) => Align::Bottom,
            _ => Align::None,
        };
        Control {
            id: ControlId::next(),
            name: name.to_string(),
            kind,
            rect,
            align,
            anchors: Anchors::TOP_LEFT,
            visible: true,
            enabled: true,
            font: FontSpec::default(),
            color: if window_colored { color::WINDOW } else { color::BTN_FACE },
            hint: String::new(),
            show_hint: None,
            tab_order: None,
            tab_stop: None,
            popup_menu: None,
            menus: Vec::new(),
            mouse_events: false,
            cursor: None,
            children: Vec::new(),
            ui: Ui::default(),
            centre_rest: (0, 0),
        }
    }

    /// A control to be added to this one at run time: it takes this control's font, and its
    /// colour unless it has the window colour of its kind (edits, lists, consoles).
    pub fn new_child(&self, name: &str, kind: Kind, rect: Rect) -> Control {
        let mut c = Control::new(name, kind, rect);
        c.font = self.font.clone();
        if c.color == color::BTN_FACE {
            c.color = self.color;
        }
        c
    }

    /// Adds a child (as [`Control::new_child`]) after `f` has set it up; for building forms.
    pub fn child(&mut self, name: &str, kind: Kind, rect: Rect, f: impl FnOnce(&mut Control)) {
        let mut c = self.new_child(name, kind, rect);
        f(&mut c);
        self.children.push(c);
    }

    pub fn id(&self) -> ControlId {
        self.id
    }

    /// The input line's model, if it is one.
    pub fn input_line(&self) -> Option<&crate::inputline::InputLine> {
        match &self.kind {
            Kind::InputLine(il) => Some(il),
            _ => None,
        }
    }

    pub fn input_line_mut(&mut self) -> Option<&mut crate::inputline::InputLine> {
        match &mut self.kind {
            Kind::InputLine(il) => Some(il),
            _ => None,
        }
    }

    /// The state of a list box, list view or combo box: rows, selection, scroll bars.
    pub fn list(&self) -> Option<&crate::lists::ListState> {
        match &self.kind {
            Kind::ListBox(lb) => Some(&lb.list),
            Kind::ListView(lv) => Some(&lv.list),
            Kind::ComboBox(cb) => Some(&cb.list),
            _ => None,
        }
    }

    pub fn list_mut(&mut self) -> Option<&mut crate::lists::ListState> {
        match &mut self.kind {
            Kind::ListBox(lb) => Some(&mut lb.list),
            Kind::ListView(lv) => Some(&mut lv.list),
            Kind::ComboBox(cb) => Some(&mut cb.list),
            _ => None,
        }
    }

    /// The list state of the control `name` (see [`Control::list`]).
    pub fn find_list(&self, name: &str) -> Option<&crate::lists::ListState> {
        self.find(name).and_then(Control::list)
    }

    pub fn find_list_mut(&mut self, name: &str) -> Option<&mut crate::lists::ListState> {
        self.find_mut(name).and_then(Control::list_mut)
    }

    /// The editing state of an edit or memo, or of a combo box's edit.
    pub fn edit_state(&self) -> Option<&crate::edit::EditState> {
        match &self.kind {
            Kind::Edit(e) => Some(&e.state),
            Kind::ComboBox(cb) => Some(&cb.edit),
            _ => None,
        }
    }

    pub fn edit_state_mut(&mut self) -> Option<&mut crate::edit::EditState> {
        match &mut self.kind {
            Kind::Edit(e) => Some(&mut e.state),
            Kind::ComboBox(cb) => Some(&mut cb.edit),
            _ => None,
        }
    }

    /// The text of a console, if it is one and has text.
    pub fn console(&self) -> Option<&crate::console::Buffer> {
        match &self.kind {
            Kind::Console(con) => con.buffer.as_deref(),
            _ => None,
        }
    }

    pub fn console_mut(&mut self) -> Option<&mut crate::console::Buffer> {
        match &mut self.kind {
            Kind::Console(con) => con.buffer.as_deref_mut(),
            _ => None,
        }
    }

    /// Gives a console its text (`None`: empty); nothing on another control.
    pub fn set_console(&mut self, buffer: Option<crate::console::Buffer>) {
        if let Kind::Console(con) = &mut self.kind {
            con.buffer = buffer.map(Box::new);
        }
    }

    /// The picture an image shows.
    pub fn picture(&self) -> Option<&std::sync::Arc<crate::images::Picture>> {
        match &self.kind {
            Kind::Image(img) => img.picture.as_ref(),
            _ => None,
        }
    }

    /// Gives an image its picture; nothing on another control.
    pub fn set_picture(&mut self, picture: Option<std::sync::Arc<crate::images::Picture>>) {
        if let Kind::Image(img) = &mut self.kind {
            img.picture = picture;
        }
    }

    /// The text of a console, taken out of it.
    pub fn take_console(&mut self) -> Option<crate::console::Buffer> {
        match &mut self.kind {
            Kind::Console(con) => con.buffer.take().map(|b| *b),
            _ => None,
        }
    }

    /// The control `id` in this tree.
    pub fn by_id(&self, id: ControlId) -> Option<&Control> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.by_id(id))
    }

    pub fn by_id_mut(&mut self, id: ControlId) -> Option<&mut Control> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter_mut().find_map(|c| c.by_id_mut(id))
    }

    pub fn find(&self, name: &str) -> Option<&Control> {
        if self.name == name {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(name))
    }

    pub fn find_mut(&mut self, name: &str) -> Option<&mut Control> {
        if self.name == name {
            return Some(self);
        }
        self.children.iter_mut().find_map(|c| c.find_mut(name))
    }

    pub fn face(&self, fonts: &Fonts) -> Face {
        fonts.face(&self.font.name, self.font.height, self.font.bold)
    }

    /// The view of the control as a console: its own area at the origin, with the cells of its
    /// font.
    pub fn console_view(&self, fonts: &Fonts) -> crate::console::View {
        crate::console::View::new(Rect::new(0, 0, self.rect.w, self.rect.h), &self.face(fonts))
    }

    /// The control's font for drawing at the scale of `fonts`.
    fn scaled_face(&self, fonts: ScaledFonts<'_>) -> Face {
        fonts.face(&self.font.name, self.font.height, self.font.bold)
    }

    pub fn caption(&self) -> &str {
        self.kind.caption()
    }

    pub fn set_caption(&mut self, text: &str) {
        self.kind.set_caption(text);
    }

    /// Whether a check box or radio button is checked.
    pub fn checked(&self) -> bool {
        match &self.kind {
            Kind::CheckBox(c) => c.state == widget::CheckState::Checked,
            Kind::RadioButton(r) => r.checked,
            _ => false,
        }
    }

    /// Checks or unchecks a check box or radio button.
    pub fn set_checked(&mut self, on: bool) {
        match &mut self.kind {
            Kind::CheckBox(c) => {
                c.state =
                    if on { widget::CheckState::Checked } else { widget::CheckState::Unchecked }
            }
            Kind::RadioButton(r) => r.checked = on,
            _ => {}
        }
    }

    /// The text of an edit, memo or combo box (lines of a memo joined with `\n`).
    pub fn text(&self) -> &str {
        match &self.kind {
            Kind::Edit(e) => &e.text,
            Kind::ComboBox(cb) => &cb.text,
            _ => "",
        }
    }

    /// Sets the text of an edit, memo or combo box; in a memo CR LF, CR and LF break lines.
    /// A text other than the one it has starts the editing anew (`WM_SETTEXT`): caret and
    /// scroll position at the start, nothing to undo. The same text changes nothing (as
    /// Delphi's `TControl.SetText`).
    pub fn set_text(&mut self, text: &str) {
        match &mut self.kind {
            Kind::Edit(e) => {
                let old = std::mem::take(&mut e.text);
                crate::edit::set_text(e, text);
                if e.text != old {
                    e.state.reset();
                }
            }
            Kind::ComboBox(cb) if cb.text != text => {
                cb.text = text.to_string();
                cb.edit.reset();
            }
            _ => {}
        }
    }

    /// The items of a list box or combo box.
    pub fn items(&self) -> &[String] {
        match &self.kind {
            Kind::ListBox(lb) => &lb.items,
            Kind::ComboBox(cb) => &cb.items,
            _ => &[],
        }
    }

    /// Replaces the items of a list box or combo box (sorted if it sorts) and selects
    /// `index`.
    pub fn set_items<S: AsRef<str>>(&mut self, items: &[S], index: Option<usize>) {
        match &mut self.kind {
            // the items are new ones: `index` is compared with the selection there was
            Kind::ListBox(lb) => {
                crate::lists::set_items(lb, items);
                crate::lists::set_selected(lb, index);
            }
            Kind::ComboBox(cb) => {
                crate::lists::set_items(cb.as_mut(), items);
                crate::lists::set_combo_index(cb, index);
            }
            _ => {}
        }
    }

    /// The selected item of a list box or combo box.
    pub fn selected(&self) -> Option<usize> {
        match &self.kind {
            Kind::ListBox(lb) => lb.selected,
            Kind::ComboBox(cb) => cb.selected,
            _ => None,
        }
    }

    /// Selects an item of a list box or combo box (a combo box with an edit takes its text).
    pub fn set_selected(&mut self, index: Option<usize>) {
        match &mut self.kind {
            Kind::ListBox(lb) => {
                crate::lists::set_selected(lb, index);
            }
            Kind::ComboBox(cb) => {
                crate::lists::set_combo_index(cb, index);
            }
            _ => {}
        }
    }

    /// Whether this is a top-level window (the root of a form).
    pub fn is_window(&self) -> bool {
        matches!(self.kind, Kind::Window(_))
    }

    /// The window properties of a form's root.
    pub fn window(&self) -> Option<&widget::Window> {
        match &self.kind {
            Kind::Window(w) => Some(w),
            _ => None,
        }
    }

    pub fn window_mut(&mut self) -> Option<&mut widget::Window> {
        match &mut self.kind {
            Kind::Window(w) => Some(w),
            _ => None,
        }
    }

    /// A form's own title bar, if it shows one (its first child, visible): the window then
    /// has no title bar of the system's.
    pub fn title_bar(&self) -> Option<&crate::titlebar::TitleBar> {
        match self.children.first() {
            Some(Control { kind: Kind::TitleBar(t), visible: true, .. }) if self.is_window() => {
                Some(t)
            }
            _ => None,
        }
    }

    pub fn title_bar_mut(&mut self) -> Option<&mut crate::titlebar::TitleBar> {
        if !self.is_window() {
            return None;
        }
        match self.children.first_mut() {
            Some(Control { kind: Kind::TitleBar(t), visible: true, .. }) => Some(t),
            _ => None,
        }
    }

    /// Shows or hides a form's own title bar (its first child, a `Kind::TitleBar`) before its
    /// window opens; the window shows it where the system allows it (not Windows before 10).
    /// The form grows or shrinks by the bar and its border (`Window::border_width`), which lies
    /// inside the form while it shows the bar (left, right and below; the bar is the top) and
    /// around it otherwise. False if the form has no bar.
    pub fn show_title_bar(&mut self, on: bool, fonts: &Fonts) -> bool {
        let b = self.window().map_or(0, |w| w.border_width.max(0));
        let Some(bar) = self.children.first_mut().filter(|c| matches!(c.kind, Kind::TitleBar(_)))
        else {
            return false;
        };
        if bar.visible != on {
            bar.visible = on;
            let d = if on { 1 } else { -1 };
            self.rect.w += d * 2 * b;
            self.rect.h += d * (b + crate::titlebar::HEIGHT);
            self.layout(fonts);
        }
        true
    }

    /// Copies the form's caption into its own title bar.
    pub fn caption_to_title_bar(&mut self) {
        let caption = self.window().map(|w| w.caption.clone()).unwrap_or_default();
        if let Some(t) = self.title_bar_mut()
            && t.caption != caption
        {
            t.caption = caption;
        }
    }

    fn state(&self) -> State {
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

    /// The area for aligned children, in the control's own coordinates.
    pub fn client_rect(&self, fonts: &Fonts) -> Rect {
        let (w, h) = (self.rect.w, self.rect.h);
        match &self.kind {
            Kind::Tabs(t) if t.hidden => {
                // tabs drawn as hidden buttons (measured)
                let top = if t.bottom { 4 } else { 6 };
                Rect::new(4, top, w - 8, h - 10)
            }
            Kind::Tabs(_) => {
                let th = self.tab_height(fonts);
                theme::tab_page_rect(Rect::new(0, 0, w, h), th)
            }
            Kind::Panel(p) => {
                let bw = p.edge_width;
                let mut inset = p.border_width;
                if p.single_border {
                    inset += 2;
                }
                if p.outer_edge != widget::Edge::None {
                    inset += bw;
                }
                if p.inner_edge != widget::Edge::None {
                    inset += bw;
                }
                Rect::new(inset, inset, w - 2 * inset, h - 2 * inset)
            }
            Kind::GroupBox(_) => {
                let th = self.face(fonts).height();
                Rect::new(2, th + 2, w - 4, h - th - 4)
            }
            _ => Rect::new(0, 0, w, h),
        }
    }

    fn tab_height(&self, fonts: &Fonts) -> i32 {
        match &self.kind {
            Kind::Tabs(t) if t.tab_height > 0 => t.tab_height,
            _ => self.face(fonts).height() + 5,
        }
    }

    fn tab_visible(&self) -> bool {
        !matches!(&self.kind, Kind::TabPage(p) if !p.tab_visible)
    }

    /// Tabs: the name of the active page.
    pub fn active_page_name(&self) -> &str {
        match &self.kind {
            Kind::Tabs(t) => &t.active_page,
            _ => "",
        }
    }

    /// Tabs: shows the page `name`.
    pub fn set_active_page(&mut self, name: &str) {
        if let Kind::Tabs(t) = &mut self.kind {
            t.active_page = name.to_string();
        }
    }

    /// Tabs: the child shown, the active page or else the first page with a tab.
    pub fn active_page(&self) -> Option<usize> {
        let active = self.active_page_name();
        let named = self.children.iter().position(|p| p.name == active);
        named.or_else(|| self.children.iter().position(Control::tab_visible))
    }

    /// Tabs: the indices of the children with a tab, and the position of the active one among
    /// them.
    pub(crate) fn tab_pages(&self) -> (Vec<usize>, usize) {
        let pages: Vec<usize> =
            (0..self.children.len()).filter(|&i| self.children[i].tab_visible()).collect();
        let active_name = self.active_page_name();
        let active = pages.iter().position(|&i| self.children[i].name == active_name).unwrap_or(0);
        (pages, active)
    }

    /// Stacks: the page shown.
    pub fn page_index(&self) -> usize {
        match &self.kind {
            Kind::Stack(s) => s.page_index,
            _ => 0,
        }
    }

    /// Tabs with visible tabs: each tab's page (child index) and rectangle in the control's
    /// coordinates, the active tab first.
    pub fn tab_rects(&self, fonts: &Fonts) -> Vec<(usize, Rect)> {
        if !matches!(&self.kind, Kind::Tabs(t) if !t.hidden) {
            return Vec::new();
        }
        let (pages, active) = self.tab_pages();
        let captions: Vec<String> =
            pages.iter().map(|&i| self.children[i].caption().to_string()).collect();
        let r = Rect::new(0, 0, self.rect.w, self.rect.h);
        let rects =
            theme::tab_rects(r, &captions, active, self.tab_height(fonts), &self.face(fonts));
        let mut tabs: Vec<(usize, Rect)> = pages.into_iter().zip(rects).collect();
        if active < tabs.len() {
            let a = tabs.remove(active);
            tabs.insert(0, a);
        }
        tabs
    }

    /// Lays out the subtree: pages fill their parent, aligned controls their parent.
    pub fn layout(&mut self, fonts: &Fonts) {
        let client = self.client_rect(fonts);
        // a page takes its new place; once it has a size, its controls follow their anchors
        let place = |c: &mut Control, r: Rect| {
            if c.rect.w <= 0 || c.rect.h <= 0 {
                c.rect = r;
            } else {
                (c.rect.x, c.rect.y) = (r.x, r.y);
                c.set_size(r.w, r.h, fonts);
            }
        };
        match self.kind {
            Kind::Tabs(_) => {
                for c in &mut self.children {
                    place(c, client);
                }
            }
            Kind::Stack(_) => {
                let r = Rect::new(0, 0, self.rect.w, self.rect.h);
                for c in &mut self.children {
                    place(c, r);
                }
            }
            _ => {
                // a form with its own title bar: the bar over the whole width, the border
                // left, right and below; the first row follows right below the bar, as below
                // the system's caption
                let client = if self.title_bar().is_some() {
                    let b = self.window().map_or(0, |w| w.border_width.max(0));
                    let (w, h) = (self.rect.w, self.rect.h);
                    let th = crate::titlebar::HEIGHT;
                    self.children[0].rect = Rect::new(0, 0, w, th);
                    Rect::new(b, th, (w - 2 * b).max(0), (h - th - b).max(0))
                } else {
                    client
                };
                self.align_children(client);
                self.place_pane_controls();
                // docks are as high as their rows at the width they got, panels with
                // `fit_dock` as their dock (at least 4 px), growing upwards; a change aligns
                // the controls again
                let face = crate::menu::menu_face(fonts);
                let assets = fonts.assets();
                for _ in 0..3 {
                    let mut changed = false;
                    for c in &mut self.children {
                        let h = match c.dock_height(&face, &assets) {
                            Some(h) => Some(h),
                            None => c.fitted_height(fonts),
                        };
                        if let Some(h) = h.filter(|&h| h != c.rect.h) {
                            if c.align == Align::Bottom {
                                c.rect.y = c.rect.bottom() - h;
                            }
                            c.rect.h = h;
                            changed = true;
                        }
                    }
                    if !changed {
                        break;
                    }
                    self.align_children(client);
                }
            }
        }
        for c in &mut self.children {
            c.layout(fonts);
        }
    }

    /// A status bar: the controls of its panes over the pane's content (TPaxonStatusbar
    /// `ContentRect`; hidden with a pane beyond the right edge).
    fn place_pane_controls(&mut self) {
        let Kind::StatusBar(panes) = &self.kind else { return };
        let bounds = widget::pane_bounds(panes, self.rect.w);
        let h = self.rect.h;
        for (pane, at) in panes.iter().zip(bounds) {
            let Some(name) = &pane.control else { continue };
            let Some(c) = self.children.iter_mut().find(|c| &c.name == name) else { continue };
            c.rect = match at {
                Some((left, size)) if pane.framed => Rect::new(left + 1, 3, size - 4, h - 4),
                Some((left, size)) => Rect::new(left, 2, size, h - 2),
                None => Rect::new(0, 0, 0, 0),
            };
        }
    }

    /// For a panel with `fit_dock`: the height of the first dock inside it once laid out at
    /// the panel's width, at least 4.
    fn fitted_height(&mut self, fonts: &Fonts) -> Option<i32> {
        fn dock(c: &Control) -> Option<&Control> {
            if matches!(c.kind, Kind::Dock(_)) {
                return Some(c);
            }
            c.children.iter().filter(|c| c.visible).find_map(dock)
        }
        if !matches!(&self.kind, Kind::Panel(p) if p.fit_dock) {
            return None;
        }
        self.layout(fonts);
        dock(self).map(|d| d.rect.h.max(4))
    }

    /// `Align` in this order: top, bottom, left, right, fill.
    fn align_children(&mut self, mut area: Rect) {
        for align in [Align::Top, Align::Bottom, Align::Left, Align::Right, Align::Fill] {
            let mut idx: Vec<usize> = (0..self.children.len())
                .filter(|&i| self.children[i].align == align && self.children[i].visible)
                .collect();
            idx.sort_by_key(|&i| {
                let r = self.children[i].rect;
                match align {
                    Align::Top => r.y,
                    Align::Bottom => -r.bottom(),
                    Align::Left => r.x,
                    Align::Right => -r.right(),
                    _ => 0,
                }
            });
            for i in idx {
                let r = &mut self.children[i].rect;
                match align {
                    Align::Top => {
                        *r = Rect::new(area.x, area.y, area.w, r.h);
                        area.y += r.h;
                        area.h -= r.h;
                    }
                    Align::Bottom => {
                        *r = Rect::new(area.x, area.bottom() - r.h, area.w, r.h);
                        area.h -= r.h;
                    }
                    Align::Left => {
                        *r = Rect::new(area.x, area.y, r.w, area.h);
                        area.x += r.w;
                        area.w -= r.w;
                    }
                    Align::Right => {
                        *r = Rect::new(area.right() - r.w, area.y, r.w, area.h);
                        area.w -= r.w;
                    }
                    Align::Fill => *r = area,
                    Align::None => {}
                }
            }
        }
    }

    /// Changes the size; children follow their anchors, then layout runs again.
    pub fn set_size(&mut self, w: i32, h: i32, fonts: &Fonts) {
        let (dx, dy) = (w - self.rect.w, h - self.rect.h);
        if dx == 0 && dy == 0 {
            return;
        }
        self.rect.w = w;
        self.rect.h = h;
        for c in &mut self.children {
            if c.align != Align::None {
                continue;
            }
            let mut r = c.rect;
            // half of the change, the odd pixel kept for the next one
            let half = |d: i32, rest: &mut i32| {
                let total = d + *rest;
                *rest = total.rem_euclid(2);
                total.div_euclid(2)
            };
            match (c.anchors.left, c.anchors.right) {
                (true, true) => r.w += dx,
                (false, true) => r.x += dx,
                (false, false) => r.x += half(dx, &mut c.centre_rest.0),
                (true, false) => {}
            }
            match (c.anchors.top, c.anchors.bottom) {
                (true, true) => r.h += dy,
                (false, true) => r.y += dy,
                (false, false) => r.y += half(dy, &mut c.centre_rest.1),
                (true, false) => {}
            }
            c.rect.x = r.x;
            c.rect.y = r.y;
            c.set_size(r.w, r.h, fonts);
        }
        self.layout(fonts);
    }

    /// Gives a window the outer size `w` × `h` (frame included, as stored from the last time):
    /// the client area is that less the frame of Windows 11 at 96 dpi.
    pub fn set_outer_size(&mut self, w: i32, h: i32, fonts: &Fonts) {
        let Some(win) = self.window_mut() else { return };
        win.outer_size = Some((w, h));
        let (fw, fh) = match win.border {
            widget::Border::None => (0, 0),
            _ => (16, 39),
        };
        let bw = 2 * win.border_width.max(0);
        self.set_size(w - fw - bw, h - fh - bw, fonts);
    }

    /// Moves the controls of `sub` (a form) onto the control `target`, as the settings dialog
    /// does with its pages: the form takes the size of the target first.
    pub fn embed(&mut self, target: &str, mut sub: Control, fonts: &Fonts) -> bool {
        let Some(t) = self.find_mut(target) else { return false };
        sub.set_size(t.rect.w, t.rect.h, fonts);
        t.children.extend(sub.children);
        t.menus.extend(sub.menus);
        t.layout(fonts);
        true
    }

    /// Renders the control (normally a form) into a new bitmap of its size, at the scale of
    /// `fonts` (the fonts themselves: scale 1).
    pub fn render<'f>(&self, fonts: impl Into<ScaledFonts<'f>>) -> Bitmap {
        self.render_as(fonts, crate::color::dark())
    }

    /// `render` light, or dark if `dark` (unless the form keeps the light colours).
    pub fn render_as<'f>(&self, fonts: impl Into<ScaledFonts<'f>>, dark: bool) -> Bitmap {
        let fonts = fonts.into();
        let dark = dark && !self.window().is_some_and(|w| w.light);
        let fill = if dark { crate::color::darkened(self.color) } else { self.color };
        let mut bmp = Bitmap::with_scale(
            self.rect.w.max(1) as u32,
            self.rect.h.max(1) as u32,
            fill,
            fonts.scale(),
        );
        bmp.set_dark(dark);
        self.paint(&mut bmp, fonts, self.color);
        self.paint_popups(&mut bmp, fonts, 0, 0);
        bmp
    }

    /// Renders the form with the open popup menus of `menus` and the hints of `hint` above
    /// them (a live form; the bars' looks come from `Toolbar::look`, written by `Interaction`).
    pub fn render_with<'f>(
        &self,
        fonts: impl Into<ScaledFonts<'f>>,
        menus: &crate::menu::MenuState,
        hint: &crate::hint::HintState,
    ) -> Bitmap {
        let fonts = fonts.into();
        let mut bmp = self.render(fonts);
        // the bars are collected only while popups can be open
        if menus.is_active() {
            menus.paint_popups(&crate::menu::Menus::new(self, fonts), &mut bmp);
        }
        let face = crate::hint::hint_face(fonts);
        for h in hint.visible() {
            crate::hint::paint(&mut bmp, h, &face);
        }
        bmp
    }

    /// The toolbars of a dock.
    pub fn bars(&self) -> &[widget::Toolbar] {
        match &self.kind {
            Kind::Dock(bars) => bars,
            _ => &[],
        }
    }

    pub fn bars_mut(&mut self) -> &mut [widget::Toolbar] {
        match &mut self.kind {
            Kind::Dock(bars) => bars,
            _ => &mut [],
        }
    }

    /// The toolbar `name` of a dock in this control or below.
    pub fn bar_mut(&mut self, name: &str) -> Option<&mut widget::Toolbar> {
        if let Kind::Dock(bars) = &mut self.kind
            && let Some(i) = bars.iter().position(|b| b.name == name)
        {
            return bars.get_mut(i);
        }
        self.children.iter_mut().find_map(|c| c.bar_mut(name))
    }

    /// The toolbar `name` of a dock in this control or below.
    pub fn bar(&self, name: &str) -> Option<&widget::Toolbar> {
        self.bars()
            .iter()
            .find(|b| b.name == name)
            .or_else(|| self.children.iter().find_map(|c| c.bar(name)))
    }

    /// Runs `f` on every menu and toolbar item of this control and below (bars, their
    /// submenus, context menus).
    pub fn for_each_item_mut(&mut self, f: &mut impl FnMut(&mut widget::MenuItem)) {
        fn walk(items: &mut [widget::MenuItem], f: &mut impl FnMut(&mut widget::MenuItem)) {
            for i in items {
                f(i);
                if let Some(sub) = i.submenu.as_mut() {
                    walk(sub, f);
                }
            }
        }
        for bar in self.bars_mut() {
            walk(&mut bar.items, f);
        }
        for m in &mut self.menus {
            walk(&mut m.items, f);
        }
        for c in &mut self.children {
            c.for_each_item_mut(f);
        }
    }

    /// The menu or toolbar item `name` in this control or below.
    pub fn find_item(&self, name: &str) -> Option<&widget::MenuItem> {
        self.find_item_by(&|i| i.name == name)
    }

    /// The first menu or toolbar item named `name` or running the action `name`.
    pub fn item_of_action(&self, name: &str) -> Option<&widget::MenuItem> {
        self.find_item_by(&|i| i.name == name || i.action.as_deref().is_some_and(|a| a == name))
    }

    /// The first menu or toolbar item in this control or below for which `f` holds.
    pub fn find_item_by(
        &self,
        f: &impl Fn(&widget::MenuItem) -> bool,
    ) -> Option<&widget::MenuItem> {
        fn find<'a>(
            items: &'a [widget::MenuItem],
            f: &impl Fn(&widget::MenuItem) -> bool,
        ) -> Option<&'a widget::MenuItem> {
            items.iter().find_map(|i| {
                if f(i) {
                    return Some(i);
                }
                find(i.submenu.as_deref()?, f)
            })
        }
        self.bars()
            .iter()
            .find_map(|b| find(&b.items, f))
            .or_else(|| self.menus.iter().find_map(|m| find(&m.items, f)))
            .or_else(|| self.children.iter().find_map(|c| c.find_item_by(f)))
    }

    /// The action `name` of the window.
    pub fn action(&self, name: &str) -> Option<&widget::Action> {
        self.window()?.actions.iter().find(|a| a.name == name)
    }

    /// Changes the action `name` and the menu and toolbar items that run it or are named so.
    pub fn update_action(&mut self, name: &str, f: impl Fn(&mut ActionState)) {
        if let Some(a) =
            self.window_mut().and_then(|w| w.actions.iter_mut().find(|a| a.name == name))
        {
            let mut s = ActionState {
                enabled: a.enabled,
                checked: a.checked,
                visible: true,
                image_index: a.image_index,
            };
            f(&mut s);
            (a.enabled, a.checked, a.image_index) = (s.enabled, s.checked, s.image_index);
        }
        self.for_each_item_mut(&mut |i| {
            if i.name == name || i.action.as_deref().is_some_and(|a| a == name) {
                let mut s = ActionState {
                    enabled: i.enabled,
                    checked: i.checked,
                    visible: i.visible,
                    image_index: i.image_index,
                };
                f(&mut s);
                (i.enabled, i.checked, i.visible, i.image_index) =
                    (s.enabled, s.checked, s.visible, s.image_index);
            }
        });
    }

    /// Opens the submenu `name` of a toolbar (as if clicked); false if there is none.
    pub fn open_menu(&mut self, name: &str) -> bool {
        for bar in self.bars_mut() {
            if bar.items.iter().any(|i| i.name == name) {
                bar.open_menu = Some(name.to_string());
                return true;
            }
        }
        self.children.iter_mut().any(|c| c.open_menu(name))
    }

    /// Where the toolbar item `name` is, in coordinates of this control.
    pub fn toolbar_item_rect(&self, fonts: &Fonts, name: &str) -> Option<Rect> {
        if matches!(self.kind, Kind::Dock(_)) {
            let face = fonts.dialog(false);
            for (r, bar, items, _) in self.dock_bars(&face, &fonts.assets()) {
                let visible: Vec<_> = bar.items.iter().filter(|c| c.visible).collect();
                if let Some(i) = visible.iter().position(|c| c.name == name) {
                    return crate::toolbar::item_rects(r, &items, &face, bar.shrink)
                        .get(i)
                        .copied();
                }
            }
        }
        self.children.iter().filter(|c| c.visible).find_map(|c| {
            let r = c.toolbar_item_rect(fonts, name)?;
            Some(if c.is_window() { r } else { r.offset(c.rect.x, c.rect.y) })
        })
    }

    /// Bar of a dock in dock coordinates, with its items and the index of its open submenu.
    fn dock_bars(
        &self,
        face: &crate::font::Face,
        assets: &Assets,
    ) -> Vec<(Rect, &widget::Toolbar, Vec<crate::toolbar::Item>, Option<usize>)> {
        let (bars, rects, _) = self.dock_layout(face, assets);
        bars.into_iter()
            .zip(rects)
            .map(|((bar, items), r)| {
                let open = bar
                    .open_menu
                    .as_deref()
                    .and_then(|n| bar.items.iter().filter(|c| c.visible).position(|c| c.name == n));
                (r, bar, items, open)
            })
            .collect()
    }

    /// The height of a dock at its width: the sum of its rows (wrapping bars make them
    /// higher); `None` for other controls.
    fn dock_height(&self, face: &crate::font::Face, assets: &Assets) -> Option<i32> {
        if !matches!(self.kind, Kind::Dock(_)) {
            return None;
        }
        Some(self.dock_layout(face, assets).2)
    }

    /// The shown bars of a dock with their items, their rects in dock coordinates and the
    /// dock's height.
    fn dock_layout(
        &self,
        face: &crate::font::Face,
        assets: &Assets,
    ) -> (DockBars<'_>, Vec<Rect>, i32) {
        let bars: DockBars<'_> = self
            .bars()
            .iter()
            .filter(|b| b.visible)
            .map(|bar| (bar, crate::toolbar::items(bar, assets)))
            .collect();
        let refs: Vec<(&widget::Toolbar, &[crate::toolbar::Item])> =
            bars.iter().map(|(b, i)| (*b, i.as_slice())).collect();
        let (rects, height) = crate::toolbar::dock_layout(self.rect.w, &refs, face);
        (bars, rects, height)
    }

    /// The drop-down list of a combo box at `combo` (its rect in form coordinates).
    pub fn dropdown_rect(&self, face: &Face, combo: Rect, bounds: Rect) -> Rect {
        let Kind::ComboBox(cb) = &self.kind else { return combo };
        crate::lists::dropdown_rect(combo, cb.items.len(), cb.drop_count, face, bounds)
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
                let sub = crate::toolbar::items_in(
                    visible[i].submenu.as_deref().unwrap_or_default(),
                    &crate::toolbar::View::of(bar, &assets),
                );
                let (w, h) = crate::toolbar::popup_size(&sub, &face);
                let popup = Rect::new(parent.x, parent.bottom() - 1, w, h);
                crate::toolbar::paint_popup(bmp, popup, &sub, &face, parent);
            }
        }
        if let Kind::ComboBox(cb) = &self.kind
            && self.ui.dropped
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
            let inner = self.paint_self(b, fonts, bg);
            if self.ui.focused && self.ui.cues {
                self.paint_focus(b, fonts.logical());
            }
            self.paint_children(b, fonts, inner);
        });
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

    /// The dotted focus rectangle of a focused control, in its coordinates.
    fn paint_focus(&self, bmp: &mut Bitmap, fonts: &Fonts) {
        let r = Rect::new(0, 0, self.rect.w, self.rect.h);
        let face = self.face(fonts);
        let focus = match &self.kind {
            Kind::Button(_) | Kind::ColorButton => Some(theme::button_focus_rect(r)),
            Kind::CheckBox(_) | Kind::RadioButton(_) if !self.caption().is_empty() => {
                Some(theme::check_focus_rect(r, self.state(), self.caption(), &face))
            }
            Kind::Tabs(_) => self
                .tab_rects(fonts)
                .first()
                .map(|&(_, a)| theme::tab_focus_rect(a, self.tab_height(fonts))),
            _ => None,
        };
        if let Some(f) = focus {
            bmp.focus_rect(f, color::WINDOW_TEXT);
        }
    }

    /// Draws the control itself in its own coordinates; returns the background for children.
    fn paint_self(&self, bmp: &mut Bitmap, fonts: ScaledFonts<'_>, bg: Rgb) -> Rgb {
        let r = Rect::new(0, 0, self.rect.w, self.paint_height(fonts));
        let face = self.scaled_face(fonts);
        let fg = self.font.color;
        let s = self.state();
        match &self.kind {
            Kind::Window(_) => {
                bmp.fill_rect(r, self.color);
                self.color
            }
            Kind::Panel(p) => {
                // With themes a panel shows its parent's background unless it has its own.
                let fill = if p.inherit_background || p.no_paint { bg } else { self.color };
                bmp.fill_rect(r, fill);
                let mut edge = r;
                if p.single_border {
                    theme::client_edge(bmp, edge);
                    edge = edge.inflate(-2, -2);
                }
                let draw_edge = |bmp: &mut Bitmap, edge: &mut Rect, kind: widget::Edge| {
                    if kind != widget::Edge::None {
                        for _ in 0..p.edge_width {
                            theme::edge(bmp, *edge, kind == widget::Edge::Raised);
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
                    theme::caption_centered(bmp, r, &p.caption, &face, fg);
                }
                fill
            }
            Kind::GroupBox(g) => {
                // Themed group boxes draw only the frame and the caption.
                let fill = if g.inherit_background { bg } else { self.color };
                bmp.fill_rect(r, fill);
                theme::groupbox(bmp, r, &g.caption, &face, fg, fill);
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
            Kind::Edit(e) if e.rich_text.is_some() => {
                let area = if e.borderless {
                    bmp.fill_rect(r, self.color);
                    r
                } else {
                    theme::edit(bmp, r, s, self.color)
                };
                let paras = crate::rtf::parse(e.rich_text.as_deref().unwrap_or("").as_bytes());
                crate::rtf::paint(bmp, fonts, area, &paras, &self.font.name, fg, e.state.top);
                bg
            }
            Kind::Edit(e) => {
                theme::edit(bmp, r, s, self.color);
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
                    &self.ui,
                    &lb.list,
                    self.enabled,
                    &face,
                    fg,
                    self.color,
                );
                bg
            }
            Kind::ListView(lv) => {
                crate::lists::paint_listview(
                    bmp,
                    r,
                    lv,
                    &self.ui,
                    &lv.list,
                    self.enabled,
                    &face,
                    &fonts.logical().assets(),
                    fg,
                    self.color,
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
            Kind::Shape(sh) => {
                bmp.fill_rect(r, sh.fill.unwrap_or(color::WINDOW));
                // a pen of width n inside the bounds
                for i in 0..sh.pen_width.max(1) {
                    bmp.frame(r.inflate(-i, -i), sh.pen);
                }
                bg
            }
            Kind::Console(con) => {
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
                        &face,
                        self.color,
                        self.ui.focused && takes_focus,
                    );
                    if self.ui.caret_on && takes_focus {
                        crate::console::paint_caret(bmp, r, buf, &face);
                    }
                });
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
                    crate::toolbar::paint_bar_look(bmp, br, &items, &bar_face, bar.menu_bar, &look);
                }
                self.color
            }
            Kind::StatusBar(panes) => {
                crate::toolbar::paint_statusbar(bmp, r, panes, &face, self.color);
                self.color
            }
            Kind::TitleBar(t) => {
                let (face, bold) = (fonts.dialog(false), fonts.dialog(true));
                crate::titlebar::paint(bmp, r, t, self.color, &face, &bold);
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
        let visible = |c: &&Control| c.visible;
        match self.kind {
            Kind::Tabs(_) => {
                if let Some(i) = self.active_page() {
                    self.children[i].paint(bmp, fonts, bg);
                }
                return;
            }
            Kind::Stack(_) => {
                if let Some(p) = self.children.get(self.page_index()) {
                    p.paint(bmp, fonts, bg);
                }
                return;
            }
            _ => {}
        }
        for c in self.children.iter().filter(visible).filter(|c| c.kind.is_graphic()) {
            c.paint(bmp, fonts, bg);
        }
        for c in self.children.iter().filter(visible).filter(|c| !c.kind.is_graphic()) {
            c.paint(bmp, fonts, bg);
        }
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

/// How far a gauge has come, 0 to 100: its progress kept within `min` and `max` (as TGauge
/// keeps it), whatever the numbers are.
/// Whether the text of a console or input line with background `bg` is drawn dark: when the
/// program draws dark and the colours the user chose are light ones; colours already dark
/// stay as they are.
fn content_dark(bmp: &Bitmap, bg: Rgb) -> bool {
    bmp.dark() && color::lightness(bg) >= 0.5
}

fn gauge_percent(g: &widget::Gauge) -> i32 {
    if g.max <= g.min {
        return 0;
    }
    let done = g.progress.clamp(g.min, g.max) as i128 - g.min as i128;
    (done * 100 / (g.max as i128 - g.min as i128)) as i32
}

#[cfg(test)]
mod tests;
