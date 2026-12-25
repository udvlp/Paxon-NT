//! Every form of Paxon can be worked with the keyboard and the mouse: Tab and
//! Shift+Tab reach every tab stop in order, keys on each focused control, clicks and the wheel
//! on every visible control. Checked throughout: nothing panics, the focus stays on a shown and
//! enabled control, the form still renders.
//!
//! Findings that are no errors of the input model but gaps (a key without effect where Windows
//! controls have one) are printed; `cargo test --test forms -- --nocapture` shows them.
//!

use paxon::forms::main::id as main_win;
use paxon::forms::settings::id as settings;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use widgets::input::{Key, Mods, MouseButton};
use widgets::interact::{Interaction, Path as CPath, find_path, hit_test, origin, tab_stops};
use widgets::widget::{ComboStyle, Kind};
use widgets::{Control, Fonts, Rect, Scale};

/// The form `name` of `paxon::forms`, in German.
fn load(name: &str, fonts: &Fonts) -> Control {
    let build = paxon::forms::by_name(name).unwrap_or_else(|| panic!("no form {name}"));
    build(i18n::Language::German, fonts)
}

/// The fonts: Paxon.fon of the repository, Selawik as the dialog font.
fn fonts() -> Fonts {
    let fon = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/fonts/Paxon.fon");
    Fonts::new(Some(&fon), &[]).with_selawik()
}

// The pages of the settings dialog and the tab each goes onto: the table of the program.
use paxon::forms::settings::PAGES as SETTINGS_PAGES;

/// The main window with the consoles Paxon creates at start (as `paxon` fills it); the
/// channel console takes the focus (`tab_stop` for channels other than 0).
fn main_window(fonts: &Fonts) -> Control {
    let mut form = load(main_win::FORM, fonts);
    for (no, panel) in [(0, main_win::MONITOR), (1, main_win::OUTPUT)] {
        let Some(parent) = form.find_mut(panel) else { continue };
        let kind = Kind::Console(widgets::widget::Console::new(80, 100));
        let mut console = Control::new(&main_win::console(no), kind, Rect::new(0, 0, 10, 10));
        console.align = widgets::form::Align::Fill;
        console.color = widgets::Rgb::hex(0xFFFFFF);
        console.font =
            widgets::form::FontSpec { name: "Paxon".into(), height: -12, ..parent.font.clone() };
        console.tab_stop = Some(no != 0);
        let mut buf = widgets::console::Buffer::new(80, 100);
        for i in 0..120 {
            buf.write(&format!("Zeile {i}: Paxon 3.7\r\n"));
        }
        console.set_console(Some(buf));
        parent.children.push(console);
    }
    form.layout(fonts);
    form
}

/// The forms to check: every form, the settings dialog also with each of its pages.
fn forms() -> Vec<(String, Option<usize>)> {
    let mut out: Vec<(String, Option<usize>)> =
        paxon::forms::ALL.iter().map(|(n, _)| (n.to_string(), None)).collect();
    out.extend((0..SETTINGS_PAGES.len()).map(|p| (settings::FORM.to_string(), Some(p))));
    out
}

fn build(unit: &str, page: Option<usize>, fonts: &Fonts) -> Control {
    let mut form = if unit == main_win::FORM { main_window(fonts) } else { load(unit, fonts) };
    if let Some(page) = page {
        let sub = load(SETTINGS_PAGES[page].0, fonts);
        assert!(paxon::forms::settings::embed_page(&mut form, page, sub, fonts));
    }
    fill_lists(&mut form);
    form
}

/// Lists as the program fills them: 30 items or rows, so that they scroll.
fn fill_lists(c: &mut Control) {
    let item = |i: usize| format!("{} {i}", ["Kiss", "Axudp", "Hostmode"][i % 3]);
    match &mut c.kind {
        Kind::ListBox(lb) if lb.items.is_empty() => {
            for i in 0..30 {
                widgets::lists::add_item(lb, &item(i));
            }
        }
        Kind::ComboBox(cb) if cb.items.is_empty() => {
            for i in 0..30 {
                widgets::lists::add_item(cb.as_mut(), &item(i));
            }
        }
        Kind::ListView(lv) => {
            let cols = widgets::lists::columns(lv).len().max(1);
            lv.list.rows = (0..30)
                .map(|i| widgets::lists::Row::new((0..cols).map(|k| format!("Zelle {i}.{k}"))))
                .collect();
        }
        _ => {}
    }
    for ch in &mut c.children {
        fill_lists(ch);
    }
}

/// Controls that take the focus when clicked.
fn takes_focus(k: &Kind) -> bool {
    match k {
        Kind::Tabs(t) => !t.hidden,
        _ => matches!(
            k,
            Kind::Button(_)
                | Kind::ColorButton
                | Kind::CheckBox(_)
                | Kind::RadioButton(_)
                | Kind::Edit(_)
                | Kind::InputLine(_)
                | Kind::ComboBox(_)
                | Kind::ListBox(_)
                | Kind::ListView(_)
                | Kind::Console(_)
        ),
    }
}

/// The items of a list box or combo box.
/// A control's properties as text, without its list state, which `keys` looks at apart.
fn props(kind: &Kind) -> String {
    let mut k = kind.clone();
    match &mut k {
        Kind::ListBox(lb) => lb.list = Default::default(),
        Kind::ListView(lv) => lv.list = Default::default(),
        Kind::ComboBox(cb) => cb.list = Default::default(),
        _ => {}
    }
    format!("{k:?}")
}

/// The rows of a list view (none for other controls).
fn rows(c: &Control) -> &[widgets::lists::Row] {
    c.list().map_or(&[], |l| l.rows.as_slice())
}

fn list_items(k: &Kind) -> &[String] {
    match k {
        Kind::ListBox(lb) => &lb.items,
        Kind::ComboBox(cb) => &cb.items,
        _ => &[],
    }
}

const NONE: Mods = Mods { shift: false, ctrl: false, alt: false };
const SHIFT: Mods = Mods { shift: true, ctrl: false, alt: false };
const ALT: Mods = Mods { shift: false, ctrl: false, alt: true };

fn node<'a>(root: &'a Control, path: &[usize]) -> Option<&'a Control> {
    path.iter().try_fold(root, |c, &i| c.children.get(i))
}

/// The path of the control `id`.
fn path_of(root: &Control, id: widgets::ControlId) -> Option<CPath> {
    if root.id() == id {
        return Some(Vec::new());
    }
    root.children.iter().enumerate().find_map(|(i, c)| {
        let mut p = path_of(c, id)?;
        p.insert(0, i);
        Some(p)
    })
}

/// The children on screen (as interact.rs decides it): the visible ones; of a tab control or
/// stack the page shown.
fn shown(c: &Control) -> Vec<usize> {
    if matches!(c.kind, Kind::Tabs(_)) {
        return c.active_page().into_iter().collect();
    }
    if let Kind::Stack(st) = &c.kind {
        let index = st.page_index;
        return (index < c.children.len()).then_some(index).into_iter().collect();
    }
    (0..c.children.len()).filter(|&i| c.children[i].visible).collect()
}

/// Whether every control on the path is shown and enabled.
fn is_shown(root: &Control, path: &[usize]) -> bool {
    let mut c = root;
    for &i in path {
        if !shown(c).contains(&i) {
            return false;
        }
        c = &c.children[i];
        if !c.enabled {
            return false;
        }
    }
    true
}

/// All shown controls, parents first.
fn shown_controls(root: &Control) -> Vec<CPath> {
    fn walk(c: &Control, path: &mut CPath, out: &mut Vec<CPath>) {
        for i in shown(c) {
            path.push(i);
            out.push(path.clone());
            walk(&c.children[i], path, out);
            path.pop();
        }
    }
    let mut out = Vec::new();
    walk(root, &mut Vec::new(), &mut out);
    out
}

/// One form at work, with what went wrong.
struct Run<'a> {
    label: String,
    fonts: &'a Fonts,
    /// The scale the form is rendered at (100 % but in `all_forms_render_at_fractional_scales`).
    scale: Scale,
    form: Control,
    ia: Interaction,
    /// Errors: the test fails.
    errors: Vec<String>,
    /// Gaps compared with Windows controls: printed.
    findings: Vec<String>,
}

impl<'a> Run<'a> {
    fn new(label: &str, form: Control, fonts: &'a Fonts) -> Self {
        let mut form = form;
        let mut ia = Interaction::new(&mut form);
        // (Windows does not take two threads at the system's at once)
        ia.set_clipboard(widgets::edit::MemoryClipboard::default());
        Run {
            label: label.to_string(),
            fonts,
            scale: Scale::ONE,
            form,
            ia,
            errors: Vec::new(),
            findings: Vec::new(),
        }
    }

    fn name(&self, path: &[usize]) -> String {
        node(&self.form, path)
            .map_or_else(|| format!("{path:?}"), |c| format!("{} ({})", c.name, c.kind.type_name()))
    }

    fn focused(&self) -> String {
        self.focus_path().map_or_else(|| "nothing".to_string(), |p| self.name(&p))
    }

    /// Where the focus is.
    fn focus_path(&self) -> Option<CPath> {
        self.ia.focus().and_then(|id| path_of(&self.form, id))
    }

    fn error(&mut self, what: String) {
        self.errors.push(format!("{}: {what}", self.label));
    }

    fn finding(&mut self, what: String) {
        let f = format!("{}: {what}", self.label);
        if !self.findings.contains(&f) {
            self.findings.push(f);
        }
    }

    /// The focus is on a shown, enabled control (or nowhere on a form without tab stops).
    fn check_focus(&mut self, after: &str) {
        match self.focus_path() {
            Some(p) if !is_shown(&self.form, &p) => {
                let n = self.name(&p);
                self.error(format!(
                    "after {after} the focus is on {n}, which is hidden or disabled"
                ));
            }
            None if !tab_stops(&self.form).is_empty() => {
                self.error(format!("after {after} nothing has the focus"))
            }
            _ => {}
        }
    }

    /// Renders the form at `self.scale`: its size is the logical size times the factor,
    /// rounded (± 1).
    fn render(&mut self, after: &str) {
        let fonts = self.fonts.at(self.scale);
        let bmp = self.ia.render(&self.form, fonts);
        let f = self.scale.factor() as f64;
        let near =
            |got: u32, logical: i32| (got as f64 - (logical as f64 * f).round()).abs() <= 1.0;
        let (w, h) = (self.form.rect.w, self.form.rect.h);
        if !near(bmp.width(), w) || !near(bmp.height(), h) {
            let (bw, bh) = (bmp.width(), bmp.height());
            self.error(format!(
                "after {after} the rendering at {} is {bw} × {bh} for {w} × {h}",
                self.scale
            ));
        }
        if self.scale.is_one() && (bmp.width(), bmp.height()) != (w as u32, h as u32) {
            self.error(format!("after {after} the rendering has the wrong size"));
        }
    }

    fn key(&mut self, key: Key, mods: Mods) {
        self.ia.key_down(&mut self.form, self.fonts, key, mods);
        self.ia.key_up(&mut self.form, key);
        self.check_focus(&format!("{key:?} {mods:?}"));
    }

    fn text(&mut self, text: &str) {
        self.ia.text(&mut self.form, self.fonts, text);
        self.check_focus(&format!("typing {text:?}"));
    }

    fn press(&mut self, x: i32, y: i32, button: MouseButton, what: &str) {
        self.ia.mouse_move(&mut self.form, self.fonts, x, y);
        self.ia.mouse_down(&mut self.form, self.fonts, x, y, button, NONE);
        self.ia.mouse_up(&mut self.form, self.fonts, x, y, button, NONE);
        self.check_focus(what);
    }

    /// Closes an open drop-down list or menu, as Escape does.
    fn close_popups(&mut self) {
        let dropped = shown_controls(&self.form).into_iter().any(|p| {
            node(&self.form, &p)
                .is_some_and(|c| matches!(&c.kind, Kind::ComboBox(cb) if cb.dropped))
        });
        if dropped || self.ia.menus().is_active() {
            self.key(Key::Escape, NONE);
            if self.ia.menus().is_active() {
                self.key(Key::Escape, NONE);
            }
        }
    }

    /// Tab from each stop goes to the next one in tab order, Shift+Tab back; every stop is
    /// reached.
    fn tab_cycle(&mut self) {
        let stops = tab_stops(&self.form);
        if stops.is_empty() {
            return;
        }
        let n = stops.len();
        let mut reached = Vec::new();
        for _ in 0..=n {
            self.key(Key::Tab, NONE);
            reached.extend(self.focus_path());
        }
        for s in &stops {
            if !reached.contains(s) {
                let name = self.name(s);
                self.error(format!("Tab never reaches {name}"));
            }
        }
        for (i, s) in stops.iter().enumerate() {
            let next = &stops[(i + 1) % n];
            self.ia.put_focus(node(&self.form, s).map(Control::id));
            self.key(Key::Tab, NONE);
            if self.focus_path().as_ref() != Some(next) && n > 1 {
                let (from, to, got) = (self.name(s), self.name(next), self.focused());
                self.error(format!("Tab from {from} goes to {got}, not {to}"));
                continue;
            }
            self.key(Key::Tab, SHIFT);
            if self.focus_path().as_ref() != Some(s) {
                let (from, got) = (self.name(next), self.focused());
                let to = self.name(s);
                self.error(format!("Shift+Tab from {from} goes to {got}, not {to}"));
            }
        }
        self.render("Tab");
    }

    /// Keys on the focused control; checks what Windows controls would do where it
    /// is cheap to tell.
    fn keys(&mut self, path: &CPath) {
        let c = node(&self.form, path).unwrap().clone();
        let name = format!("{} ({})", c.name, c.kind.type_name());
        let read_only = matches!(&c.kind, Kind::Edit(e) if e.read_only);
        // typing: "a" (the filled lists have items "Axudp …"), "z" for the rows "Zelle …"
        let list_view = matches!(c.kind, Kind::ListView(_));
        let before = (props(&c.kind), c.list().and_then(|l| l.focus));
        self.text(if list_view { "z" } else { "a" });
        let changed = node(&self.form, path)
            .map(|c| (props(&c.kind), c.list().and_then(|l| l.focus)))
            != Some(before);
        let input_text = c.input_line().map(|il| il.text());
        let input_changed =
            node(&self.form, path).and_then(|c| c.input_line()).map(|il| il.text()) != input_text;
        match &c.kind {
            Kind::Edit(_) if !read_only && !changed => {
                self.finding(format!("typing into {name} does not change its text"))
            }
            Kind::InputLine(_) if !input_changed => {
                self.finding(format!("typing into {name} does not change its text"))
            }
            Kind::ComboBox(cb) if cb.style != ComboStyle::DropDownList && !changed => {
                self.finding(format!("typing into {name} (csDropDown) does not change its text"))
            }
            Kind::ComboBox(_) | Kind::ListBox(_) if !list_items(&c.kind).is_empty() && !changed => {
                self.finding(format!(
                    "typing the first letter of an item in {name} does not select it"
                ))
            }
            _ if list_view && !rows(&c).is_empty() && !changed => self
                .finding(format!("typing the first letter of a row in {name} does not select it")),
            _ => {}
        }
        // Down moves the selection of a list
        self.ia.set_focus(&mut self.form, &c.name);
        let before = node(&self.form, path).map(|c| (props(&c.kind), c.list().cloned()));
        self.key(Key::Down, NONE);
        let after = node(&self.form, path).map(|c| (props(&c.kind), c.list().cloned()));
        let filled = !list_items(&c.kind).is_empty() || !rows(&c).is_empty();
        if matches!(c.kind, Kind::ListBox(_) | Kind::ListView(_) | Kind::ComboBox(_))
            && filled
            && before == after
        {
            self.finding(format!("Down does not change the selection of {name}"));
        }
        // Page Up scrolls a console back
        if matches!(c.kind, Kind::Console(_)) {
            self.ia.set_focus(&mut self.form, &c.name);
            self.key(Key::PageUp, NONE);
            if node(&self.form, path).and_then(|c| c.console()).is_some_and(|b| b.at_bottom()) {
                self.finding(format!("Page Up does not scroll {name}"));
            }
        }
        // Space on a check box toggles it, on a list view with check boxes the row's check
        if matches!(&c.kind, Kind::CheckBox(_))
            || matches!(&c.kind, Kind::ListView(lv) if lv.checkboxes || lv.four_state)
        {
            self.ia.set_focus(&mut self.form, &c.name);
            let before = node(&self.form, path)
                .map(|c| (props(&c.kind), rows(c).iter().map(|r| r.check).collect::<Vec<_>>()));
            self.key(Key::Space, NONE);
            let after = node(&self.form, path)
                .map(|c| (props(&c.kind), rows(c).iter().map(|r| r.check).collect::<Vec<_>>()));
            if before == after {
                self.finding(format!("Space does not toggle {name}"));
            }
        }
        // navigation and the other keys
        self.ia.set_focus(&mut self.form, &c.name);
        for (key, mods) in [
            (Key::Down, NONE),
            (Key::Up, NONE),
            (Key::Right, NONE),
            (Key::Left, NONE),
            (Key::End, NONE),
            (Key::Home, NONE),
            (Key::PageDown, NONE),
            (Key::PageUp, NONE),
            (Key::Space, NONE),
            (Key::Backspace, NONE),
            (Key::Delete, NONE),
            (Key::Down, ALT),
            (Key::Down, NONE),
            (Key::Enter, NONE),
            (Key::F(4), NONE),
            (Key::Escape, NONE),
        ] {
            self.key(key, mods);
        }
        self.close_popups();
        self.render(&format!("keys on {name}"));
    }

    /// Clicks with both buttons and the wheel on the centre of every shown control.
    fn clicks(&mut self) {
        for path in shown_controls(&self.form) {
            if !is_shown(&self.form, &path) {
                continue;
            }
            let c = node(&self.form, &path).unwrap();
            if c.rect.w <= 0 || c.rect.h <= 0 {
                continue;
            }
            let (ox, oy) = origin(&self.form, &path);
            let (x, y) = (ox + c.rect.w / 2, oy + c.rect.h / 2);
            if x < 0 || y < 0 || x >= self.form.rect.w || y >= self.form.rect.h {
                continue;
            }
            let name = format!("{} ({})", c.name, c.kind.type_name());
            let focusable = takes_focus(&c.kind);
            let on_top = hit_test(&self.form, x, y).as_ref() == Some(&path);
            self.press(x, y, MouseButton::Left, &format!("a click on {name}"));
            if !self.scale.is_one() {
                // with what the click opened (a drop-down list, a menu)
                self.render(&format!("a click on {name}"));
            }
            if focusable && on_top && self.focus_path().as_ref() != Some(&path) {
                let got = self.focused();
                self.error(format!("a click on {name} focuses {got}"));
            }
            if self.ia.capture().is_some() {
                self.error(format!("after a click on {name} the mouse stays captured"));
            }
            if let Some(p) = shown_controls(&self.form)
                .into_iter()
                .find(|p| node(&self.form, p).is_some_and(|c| c.ui.pressed))
            {
                let n = self.name(&p);
                self.error(format!("after a click on {name} {n} stays pressed"));
            }
            self.close_popups();
            self.press(x, y, MouseButton::Right, &format!("a right click on {name}"));
            self.close_popups();
            self.ia.wheel(&mut self.form, self.fonts, x, y, -3);
            self.ia.wheel(&mut self.form, self.fonts, x, y, 3);
            self.check_focus(&format!("the wheel on {name}"));
        }
        self.ia.mouse_leave(&mut self.form);
        if let Some(p) = shown_controls(&self.form)
            .into_iter()
            .find(|p| node(&self.form, p).is_some_and(|c| c.ui.hot))
        {
            let n = self.name(&p);
            self.error(format!("{n} stays hot after the mouse left the window"));
        }
        self.render("clicks");
    }
}

/// Runs `f` on a fresh form; a panic is an error.
fn with_form(
    fonts: &Fonts,
    unit: &str,
    page: Option<usize>,
    label: &str,
    out: &mut (Vec<String>, Vec<String>),
    f: impl FnOnce(&mut Run),
) {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let mut run = Run::new(label, build(unit, page, fonts), fonts);
        f(&mut run);
        (run.errors, run.findings)
    }));
    match result {
        Ok((e, f)) => {
            out.0.extend(e);
            for x in f {
                if !out.1.contains(&x) {
                    out.1.push(x);
                }
            }
        }
        Err(p) => {
            let msg = p
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            out.0.push(format!("{label}: panic: {msg}"));
        }
    }
}

#[test]
fn all_forms_are_operable() {
    let fonts = fonts();
    let mut out = (Vec::new(), Vec::new());
    let all = forms();
    assert!(all.len() >= 38 + 9, "{} forms", all.len());
    for (unit, page) in &all {
        let label = match page {
            Some(p) => format!("{unit} + {}", SETTINGS_PAGES[*p].0),
            None => unit.clone(),
        };
        with_form(&fonts, unit, *page, &label, &mut out, |run| run.tab_cycle());
        with_form(&fonts, unit, *page, &label, &mut out, |run| run.clicks());
        // the keys on each tab stop, each on a fresh form
        let stops = {
            let mut form = build(unit, *page, &fonts);
            let _ = Interaction::new(&mut form);
            tab_stops(&form)
                .into_iter()
                .filter_map(|p| node(&form, &p).map(|c| c.name.clone()))
                .collect::<Vec<_>>()
        };
        for stop in stops {
            with_form(&fonts, unit, *page, &label, &mut out, |run| {
                if !run.ia.set_focus(&mut run.form, &stop) {
                    run.error(format!("cannot focus the tab stop {stop}"));
                    return;
                }
                let path = find_path(&run.form, &stop).unwrap();
                run.keys(&path);
            });
        }
    }
    for f in &out.1 {
        println!("finding: {f}");
    }
    assert!(out.0.is_empty(), "{} errors:\n{}", out.0.len(), out.0.join("\n"));
}

/// Every form, clicked through as in `all_forms_are_operable`, renders at 125 %, 150 % and
/// 175 % (with what the clicks open) without a panic and at its logical size times the factor.
/// There are no reference images for these scales.
#[test]
fn all_forms_render_at_fractional_scales() {
    let fonts = fonts();
    let mut out = (Vec::new(), Vec::new());
    for (unit, page) in &forms() {
        let label = match page {
            Some(p) => format!("{unit} + {}", SETTINGS_PAGES[*p].0),
            None => unit.clone(),
        };
        for scale in ["1.25", "1.5", "1.75"] {
            let scale: Scale = scale.parse().unwrap();
            with_form(&fonts, unit, *page, &label, &mut out, |run| {
                run.scale = scale;
                run.render("opening");
                run.clicks();
            });
        }
    }
    assert!(out.0.is_empty(), "{} errors:\n{}", out.0.len(), out.0.join("\n"));
}
