//! A small builder for the forms: a control in a line or two, the tree as nested lists.
//!
//! It makes the same `Control` tree as `Control::new` and `Control::child`: a control takes
//! the font and colour of its parent when it is put in (`Control::new_child`), then its own
//! settings apply, then its children follow. So the tree is made from the top down when the
//! form is finished.

use widgets::form::{Align, Anchors, Share};
use widgets::input::Mods;
use widgets::widget::{
    Action, Button, CheckBox, CheckState, ComboBox, ComboStyle, Cursor, DialogResult, Edge, Edit,
    GroupBox, HAlign, Kind, Label, Line, LineShape, MenuItem, Panel, RadioButton, Shortcut,
    TabPage, Tabs, VAlign, Window,
};
use widgets::{Control, Fonts, Rect, Rgb};

type Op = Box<dyn FnOnce(&mut Control)>;

/// The sides a control keeps its distance to when its parent changes size, besides
/// `Anchors::TOP_LEFT` and `Anchors::ALL`.
pub mod anchor {
    use widgets::form::Anchors;

    const fn sides(left: bool, top: bool, right: bool, bottom: bool) -> Anchors {
        Anchors { left, top, right, bottom }
    }

    pub const LEFT_TOP_RIGHT: Anchors = sides(true, true, true, false);
    pub const LEFT_TOP_BOTTOM: Anchors = sides(true, true, false, true);
    pub const LEFT_RIGHT_BOTTOM: Anchors = sides(true, false, true, true);
    pub const LEFT_BOTTOM: Anchors = sides(true, false, false, true);
    pub const TOP_RIGHT: Anchors = sides(false, true, true, false);
    pub const RIGHT_BOTTOM: Anchors = sides(false, false, true, true);
}

/// A control to be made: its kind, place, settings and children.
#[must_use]
pub struct B {
    name: String,
    kind: Kind,
    rect: Rect,
    ops: Vec<Op>,
    kids: Vec<B>,
}

/// A control of any kind.
pub fn ctl(id: impl Into<String>, kind: Kind) -> B {
    B { name: id.into(), kind, rect: Rect::default(), ops: Vec::new(), kids: Vec::new() }
}

/// The form: a window `w` by `h` pixels.
pub fn window(id: &str, w: i32, h: i32, window: Window) -> B {
    ctl(id, Kind::Window(window)).at(0, 0, w, h)
}

pub fn label(id: &str, caption: String) -> B {
    ctl(id, Kind::Label(Label { caption, ..Default::default() }))
}

pub fn button(id: &str, caption: String) -> B {
    ctl(id, Kind::Button(Button { caption, ..Default::default() }))
}

/// The default button, closing the dialog with OK.
pub fn ok(id: &str, caption: String) -> B {
    ctl(
        id,
        Kind::Button(Button {
            caption,
            default: true,
            dialog_result: DialogResult::Ok,
            ..Default::default()
        }),
    )
}

/// The cancel button, closing the dialog with Cancel.
pub fn cancel(id: &str, caption: String) -> B {
    ctl(
        id,
        Kind::Button(Button {
            caption,
            cancel: true,
            dialog_result: DialogResult::Cancel,
            ..Default::default()
        }),
    )
}

pub fn check(id: &str, caption: String) -> B {
    ctl(id, Kind::CheckBox(CheckBox { caption, ..Default::default() }))
}

pub fn radio(id: &str, caption: String) -> B {
    ctl(id, Kind::RadioButton(RadioButton { caption, ..Default::default() }))
}

/// A text field of one line.
pub fn edit(id: &str) -> B {
    ctl(id, Kind::Edit(Edit { word_wrap: false, ..Default::default() }))
}

pub fn group(id: &str, caption: String) -> B {
    ctl(id, Kind::GroupBox(GroupBox { caption, ..Default::default() }))
}

/// A panel with the outer edge `edge`.
pub fn panel(id: &str, edge: Edge) -> B {
    ctl(id, Kind::Panel(Panel { outer_edge: edge, ..Default::default() }))
}

pub fn combo(id: &str, style: ComboStyle) -> B {
    ctl(id, Kind::ComboBox(Box::new(ComboBox { style, ..Default::default() })))
}

pub fn line(id: &str, shape: LineShape) -> B {
    ctl(id, Kind::Line(Line { shape, ..Default::default() }))
}

/// Tab pages, `active` shown.
pub fn tabs(id: &str, active: &str) -> B {
    ctl(id, Kind::Tabs(Tabs { active_page: active.into(), ..Default::default() }))
}

/// A page of `tabs` (it gets its place from them).
pub fn tab_page(id: &str, caption: String) -> B {
    ctl(id, Kind::TabPage(TabPage { caption, ..Default::default() }))
}

/// An action of the form (`Window::actions`).
pub fn action(name: &str, caption: String) -> Action {
    Action { name: name.into(), caption, ..Default::default() }
}

/// An item of a menu or a bar.
pub fn item(name: &str, caption: String) -> MenuItem {
    MenuItem { name: name.into(), caption, ..Default::default() }
}

/// A line between the items of a menu.
pub fn separator(name: &str) -> MenuItem {
    MenuItem { name: name.into(), separator: true, ..Default::default() }
}

/// Ctrl and `key` (a letter as its character, `b'C'`).
pub fn ctrl(key: u8) -> Option<Shortcut> {
    Some(Shortcut::new(key as u16, Mods { ctrl: true, ..Default::default() }))
}

/// The virtual key code of Delete.
pub const VK_DELETE: u16 = 46;

/// The key `key` (a virtual key code) alone.
pub fn key(key: u16) -> Option<Shortcut> {
    Some(Shortcut::new(key, Mods::default()))
}

impl B {
    pub fn at(mut self, x: i32, y: i32, w: i32, h: i32) -> B {
        self.rect = Rect::new(x, y, w, h);
        self
    }

    /// Changes the control when it is made (after it took its parent's font and colour).
    pub fn with(mut self, f: impl FnOnce(&mut Control) + 'static) -> B {
        self.ops.push(Box::new(f));
        self
    }

    /// Its place in the Tab order.
    pub fn tab(self, n: i32) -> B {
        self.with(move |c| c.tab_order = Some(n))
    }

    /// What it does, shown when the mouse rests on it; its name for screen readers if it has no
    /// caption.
    pub fn hint(self, text: String) -> B {
        self.with(move |c| {
            c.hint = text;
            c.show_hint = Some(true);
        })
    }

    pub fn tab_stop(self, on: bool) -> B {
        self.with(move |c| c.tab_stop = Some(on))
    }

    pub fn no_tab_stop(self) -> B {
        self.tab_stop(false)
    }

    pub fn anchors(self, anchors: Anchors) -> B {
        self.with(move |c| c.anchors = anchors)
    }

    /// Part `index` of `count` controls below each other that share the height.
    pub fn share(self, index: i32, count: i32) -> B {
        self.with(move |c| c.share = Some(Share::new(index, count)))
    }

    pub fn align(self, align: Align) -> B {
        self.with(move |c| c.align = align)
    }

    pub fn disabled(self) -> B {
        self.with(|c| c.enabled = false)
    }

    pub fn hidden(self) -> B {
        self.with(|c| c.visible = false)
    }

    pub fn color(self, color: Rgb) -> B {
        self.with(move |c| c.color = color)
    }

    pub fn font(self, name: &'static str, height: i32) -> B {
        self.with(move |c| {
            c.font.name = name.into();
            c.font.height = height;
        })
    }

    pub fn font_color(self, color: Rgb) -> B {
        self.with(move |c| c.font.color = color)
    }

    pub fn bold(self) -> B {
        self.with(|c| c.font.bold = true)
    }

    pub fn mouse_events(self) -> B {
        self.with(|c| c.mouse_events = true)
    }

    pub fn cursor(self, cursor: Cursor) -> B {
        self.with(move |c| c.cursor = Some(cursor))
    }

    /// A label drawn without background.
    pub fn transparent(mut self) -> B {
        match &mut self.kind {
            Kind::Label(l) => l.transparent = true,
            k => panic!("{}: transparent {}", self.name, k.type_name()),
        }
        self
    }

    /// A label whose accelerator focuses the control `id`.
    pub fn focus(mut self, id: &str) -> B {
        match &mut self.kind {
            Kind::Label(l) => l.focus_control = Some(id.into()),
            k => panic!("{}: focus {}", self.name, k.type_name()),
        }
        self
    }

    /// A label, or a memo, broken into lines.
    pub fn wrap(mut self) -> B {
        match &mut self.kind {
            Kind::Label(l) => l.word_wrap = true,
            Kind::Edit(e) => e.word_wrap = true,
            k => panic!("{}: wrap {}", self.name, k.type_name()),
        }
        self
    }

    /// A label whose text is aligned so in its rectangle.
    pub fn text_align(mut self, h: HAlign, v: VAlign) -> B {
        match &mut self.kind {
            Kind::Label(l) => (l.align, l.valign) = (h, v),
            k => panic!("{}: text_align {}", self.name, k.type_name()),
        }
        self
    }

    /// A label without accelerator (`&` is shown).
    pub fn no_accel(mut self) -> B {
        match &mut self.kind {
            Kind::Label(l) => l.accel = false,
            k => panic!("{}: no_accel {}", self.name, k.type_name()),
        }
        self
    }

    /// A radio button that is checked.
    pub fn checked(mut self) -> B {
        match &mut self.kind {
            Kind::RadioButton(r) => r.checked = true,
            k => panic!("{}: checked {}", self.name, k.type_name()),
        }
        self
    }

    /// A check box in the state `state`.
    pub fn state(mut self, state: CheckState) -> B {
        match &mut self.kind {
            Kind::CheckBox(c) => c.state = state,
            k => panic!("{}: state {}", self.name, k.type_name()),
        }
        self
    }

    /// A check box whose caption wraps.
    pub fn multiline(mut self) -> B {
        match &mut self.kind {
            Kind::CheckBox(c) => c.multiline = true,
            k => panic!("{}: multiline {}", self.name, k.type_name()),
        }
        self
    }

    /// A panel with the inner edge `edge`.
    pub fn inner(mut self, edge: Edge) -> B {
        match &mut self.kind {
            Kind::Panel(p) => p.inner_edge = edge,
            k => panic!("{}: inner {}", self.name, k.type_name()),
        }
        self
    }

    /// An edit for numbers only.
    pub fn numbers(mut self) -> B {
        match &mut self.kind {
            Kind::Edit(e) => e.numbers_only = true,
            k => panic!("{}: numbers {}", self.name, k.type_name()),
        }
        self
    }

    /// A tab page with the image `index` on its tab.
    pub fn image(mut self, index: usize) -> B {
        match &mut self.kind {
            Kind::TabPage(p) => p.image_index = Some(index),
            k => panic!("{}: image {}", self.name, k.type_name()),
        }
        self
    }

    pub fn children(mut self, kids: impl IntoIterator<Item = B>) -> B {
        self.kids.extend(kids);
        self
    }

    /// The control as a child of `parent`.
    pub fn make_in(self, parent: &Control) -> Control {
        let c = parent.new_child(&self.name, self.kind, self.rect);
        Self::finish_control(c, self.ops, self.kids)
    }

    fn finish_control(mut c: Control, ops: Vec<Op>, kids: Vec<B>) -> Control {
        for op in ops {
            op(&mut c);
        }
        for kid in kids {
            let k = kid.make_in(&c);
            c.children.push(k);
        }
        c
    }

    /// The form, laid out.
    pub fn finish(self, fonts: &Fonts) -> Control {
        let mut form = Self::finish_control(
            Control::new(&self.name, self.kind, self.rect),
            self.ops,
            self.kids,
        );
        form.layout(fonts);
        form
    }
}
