//! Another language for an open form, keeping what the user did with it.
//!
//! A form is built for a language; the running program changes it afterwards (fills lists,
//! sets captions, the user types, resizes, scrolls). To show it in another language without
//! building it anew, [`Control::retranslate`] compares it with two fresh builds, `old` in the
//! language it was built in and `new` in the other one:
//!
//! - a property that is still as `old` has it (the program and the user left it alone) takes
//!   the value of `new`: captions, hints, menu and toolbar items with their shortcuts, the
//!   columns of list views, the items of lists, positions and sizes (a few forms are laid out
//!   per language);
//! - a text that differs from `old` (set by the program) goes through `text`, the program's
//!   lookup of a text in the catalogs of the old language, which gives its translation; a
//!   text it does not know stays (names, calls, texts with numbers in them, which the program
//!   sets again itself);
//! - what the user typed (edits, input lines, consoles) and the state of the controls
//!   (selection, scroll positions, focus, check marks) stay as they are; an edit's text
//!   follows `new` only while it is as the form was built.
//!
//! Controls are matched by name, unnamed ones by their place among their siblings; menu and
//! toolbar items and context menus by name, columns and status bar panes by their place.
//! Controls, items and rows the program added have no counterpart and only go through `text`.

use crate::form::Control;
use crate::widget::{ComboStyle, Kind, MenuItem};

/// The translation of a text of the old language, if it is one of the program's.
pub type Translate<'a> = &'a dyn Fn(&str) -> Option<String>;

impl Control {
    /// Shows this form, built as `old`, in the language of `new` (see the module).
    pub fn retranslate(&mut self, old: &Control, new: &Control, text: Translate) {
        control(self, Some(old), Some(new), text);
    }
}

/// A text: as `new` while it is as `old`, else translated by `text` if it knows it.
fn string(cur: &mut String, old: Option<&String>, new: Option<&String>, text: Translate) {
    if let (Some(o), Some(n)) = (old, new)
        && cur == o
    {
        if o != n {
            cur.clone_from(n);
        }
        return;
    }
    if !cur.is_empty()
        && let Some(t) = text(cur)
    {
        *cur = t;
    }
}

/// A value: as `new` while it is as `old`.
fn value<T: PartialEq + Clone>(cur: &mut T, old: Option<&T>, new: Option<&T>) {
    if let (Some(o), Some(n)) = (old, new)
        && cur == o
        && o != n
    {
        cur.clone_from(n);
    }
}

/// The items of a list: all as `new` while they are as `old`, else each translated.
fn items(
    cur: &mut [String],
    old: Option<&Vec<String>>,
    new: Option<&Vec<String>>,
    text: Translate,
) {
    if let (Some(o), Some(n)) = (old, new)
        && cur == o.as_slice()
    {
        if o != n && o.len() == n.len() {
            cur.clone_from_slice(n);
        }
        return;
    }
    for s in cur {
        string(s, None, None, text);
    }
}

/// The counterpart of `c`, the `i`th child of its parent, among the children of `parent`:
/// by name, an unnamed control by its place; of the same kind.
fn counterpart<'a>(parent: Option<&'a Control>, c: &Control, i: usize) -> Option<&'a Control> {
    let children = &parent?.children;
    let found = if c.name.is_empty() {
        children.get(i).filter(|o| o.name.is_empty())
    } else {
        children.iter().find(|o| o.name == c.name)
    };
    found.filter(|o| std::mem::discriminant(&o.kind) == std::mem::discriminant(&c.kind))
}

/// An item of `list` by name (none for an unnamed one).
fn by_name<'a, T>(list: Option<&'a [T]>, name: &str, key: fn(&T) -> &str) -> Option<&'a T> {
    if name.is_empty() {
        return None;
    }
    list?.iter().find(|x| key(x) == name)
}

fn menu_items(
    cur: &mut [MenuItem],
    old: Option<&[MenuItem]>,
    new: Option<&[MenuItem]>,
    text: Translate,
) {
    for item in cur {
        let o = by_name(old, &item.name, |i| &i.name);
        let n = by_name(new, &item.name, |i| &i.name);
        string(&mut item.caption, o.map(|i| &i.caption), n.map(|i| &i.caption), text);
        string(&mut item.hint, o.map(|i| &i.hint), n.map(|i| &i.hint), text);
        value(&mut item.shortcut, o.map(|i| &i.shortcut), n.map(|i| &i.shortcut));
        if let Some(sub) = &mut item.submenu {
            let os = o.and_then(|i| i.submenu.as_deref());
            let ns = n.and_then(|i| i.submenu.as_deref());
            menu_items(sub, os, ns, text);
        }
    }
}

/// The kind's own properties of `old` and `new` if they are of variant `$v`.
macro_rules! of {
    ($c:expr, $v:path) => {
        $c.and_then(|c: &Control| match &c.kind {
            $v(x) => Some(x),
            _ => None,
        })
    };
}

/// Just the caption of a kind that has one.
macro_rules! caption {
    ($k:expr, $old:expr, $new:expr, $v:path, $text:expr) => {{
        let (o, n) = (of!($old, $v), of!($new, $v));
        string(&mut $k.caption, o.map(|x| &x.caption), n.map(|x| &x.caption), $text);
    }};
}

fn control(cur: &mut Control, old: Option<&Control>, new: Option<&Control>, text: Translate) {
    // (each on its own: a taller window moves a button down, its width is still that of its text)
    value(&mut cur.rect.x, old.map(|c| &c.rect.x), new.map(|c| &c.rect.x));
    value(&mut cur.rect.y, old.map(|c| &c.rect.y), new.map(|c| &c.rect.y));
    value(&mut cur.rect.w, old.map(|c| &c.rect.w), new.map(|c| &c.rect.w));
    value(&mut cur.rect.h, old.map(|c| &c.rect.h), new.map(|c| &c.rect.h));
    string(&mut cur.hint, old.map(|c| &c.hint), new.map(|c| &c.hint), text);
    match &mut cur.kind {
        Kind::Window(w) => {
            let (o, n) = (of!(old, Kind::Window), of!(new, Kind::Window));
            string(&mut w.caption, o.map(|w| &w.caption), n.map(|w| &w.caption), text);
            for a in &mut w.actions {
                let oa = by_name(o.map(|w| w.actions.as_slice()), &a.name, |a| &a.name);
                let na = by_name(n.map(|w| w.actions.as_slice()), &a.name, |a| &a.name);
                string(&mut a.caption, oa.map(|a| &a.caption), na.map(|a| &a.caption), text);
                string(&mut a.hint, oa.map(|a| &a.hint), na.map(|a| &a.hint), text);
                value(&mut a.shortcut, oa.map(|a| &a.shortcut), na.map(|a| &a.shortcut));
            }
        }
        Kind::Label(k) => caption!(k, old, new, Kind::Label, text),
        Kind::Button(k) => {
            caption!(k, old, new, Kind::Button, text);
            let (o, n) = (of!(old, Kind::Button), of!(new, Kind::Button));
            value(&mut k.widths, o.map(|b| &b.widths), n.map(|b| &b.widths));
            cur.take_caption_width();
        }
        Kind::CheckBox(k) => caption!(k, old, new, Kind::CheckBox, text),
        Kind::RadioButton(k) => caption!(k, old, new, Kind::RadioButton, text),
        Kind::GroupBox(k) => caption!(k, old, new, Kind::GroupBox, text),
        Kind::Panel(k) => caption!(k, old, new, Kind::Panel, text),
        Kind::TabPage(k) => caption!(k, old, new, Kind::TabPage, text),
        Kind::Edit(k) => {
            let (o, n) = (of!(old, Kind::Edit), of!(new, Kind::Edit));
            value(&mut k.text, o.map(|e| &e.text), n.map(|e| &e.text));
        }
        Kind::ComboBox(k) => {
            let (o, n) = (of!(old, Kind::ComboBox), of!(new, Kind::ComboBox));
            items(&mut k.items, o.map(|c| &c.items), n.map(|c| &c.items), text);
            // the text of a list without an edit is its item's; typed text stays
            if k.style == ComboStyle::DropDownList {
                string(&mut k.text, o.map(|c| &c.text), n.map(|c| &c.text), text);
            } else {
                value(&mut k.text, o.map(|c| &c.text), n.map(|c| &c.text));
            }
        }
        Kind::ListBox(k) => {
            let (o, n) = (of!(old, Kind::ListBox), of!(new, Kind::ListBox));
            items(&mut k.items, o.map(|c| &c.items), n.map(|c| &c.items), text);
        }
        Kind::ListView(k) => {
            let (o, n) = (of!(old, Kind::ListView), of!(new, Kind::ListView));
            for (i, col) in k.columns.iter_mut().enumerate() {
                let oc = o.and_then(|l| l.columns.get(i));
                let nc = n.and_then(|l| l.columns.get(i));
                string(&mut col.caption, oc.map(|c| &c.caption), nc.map(|c| &c.caption), text);
                value(&mut col.width, oc.map(|c| &c.width), nc.map(|c| &c.width));
            }
        }
        Kind::Dock(bars) => {
            let (o, n) = (of!(old, Kind::Dock), of!(new, Kind::Dock));
            for bar in bars {
                let ob = by_name(o.map(Vec::as_slice), &bar.name, |b| &b.name);
                let nb = by_name(n.map(Vec::as_slice), &bar.name, |b| &b.name);
                string(&mut bar.caption, ob.map(|b| &b.caption), nb.map(|b| &b.caption), text);
                let (oi, ni) = (ob.map(|b| b.items.as_slice()), nb.map(|b| b.items.as_slice()));
                menu_items(&mut bar.items, oi, ni, text);
            }
        }
        Kind::StatusBar(panes) => {
            let (o, n) = (of!(old, Kind::StatusBar), of!(new, Kind::StatusBar));
            for (i, p) in panes.iter_mut().enumerate() {
                let op = o.and_then(|v| v.get(i));
                let np = n.and_then(|v| v.get(i));
                string(&mut p.caption, op.map(|p| &p.caption), np.map(|p| &p.caption), text);
                string(&mut p.hint, op.map(|p| &p.hint), np.map(|p| &p.hint), text);
                value(&mut p.size, op.map(|p| &p.size), np.map(|p| &p.size));
            }
        }
        Kind::Chart(k) => {
            let (o, n) = (of!(old, Kind::Chart), of!(new, Kind::Chart));
            string(&mut k.caption, o.map(|c| &c.caption), n.map(|c| &c.caption), text);
            string(&mut k.unit, o.map(|c| &c.unit), n.map(|c| &c.unit), text);
            for (i, s) in k.series.iter_mut().enumerate() {
                let os = o.and_then(|c| c.series.get(i));
                let ns = n.and_then(|c| c.series.get(i));
                string(&mut s.name, os.map(|s| &s.name), ns.map(|s| &s.name), text);
            }
        }
        // (what is written below the grid lines is the program's, set with the values)
        Kind::Plot(k) => caption!(k, old, new, Kind::Plot, text),
        // kinds without a text of their own, or with the user's only (each named, so that a
        // new kind with a text is not forgotten here)
        Kind::ColorButton
        | Kind::Tabs(_)
        | Kind::Stack(_)
        | Kind::StackPage
        | Kind::UpDown(_)
        | Kind::Image(_)
        | Kind::Line(_)
        | Kind::Shape(_)
        | Kind::Gauge(_)
        | Kind::Console(_)
        | Kind::InputLine(_) => {}
    }
    for m in &mut cur.menus {
        let om = by_name(old.map(|c| c.menus.as_slice()), &m.name, |m| &m.name);
        let nm = by_name(new.map(|c| c.menus.as_slice()), &m.name, |m| &m.name);
        let (oi, ni) = (om.map(|m| m.items.as_slice()), nm.map(|m| m.items.as_slice()));
        menu_items(&mut m.items, oi, ni, text);
    }
    // the rows of list views are the program's
    for row in cur.list_mut().map(|st| st.rows.iter_mut()).into_iter().flatten() {
        for cell in &mut row.cells {
            string(cell, None, None, text);
        }
    }
    for (i, c) in cur.children.iter_mut().enumerate() {
        let (o, n) = (counterpart(old, c, i), counterpart(new, c, i));
        control(c, o, n, text);
    }
}

#[cfg(test)]
mod tests {
    use crate::Rect;
    use crate::form::Control;
    use crate::widget::{self, Kind};

    fn form(caption: &str, label: &str, width: i32, items: &[&str]) -> Control {
        let mut root = Control::new(
            "Form",
            Kind::Window(widget::Window { caption: caption.into(), ..Default::default() }),
            Rect::new(0, 0, 300, 200),
        );
        let l = Kind::Label(widget::Label { caption: label.into(), ..Default::default() });
        root.children.push(Control::new("Name", l, Rect::new(8, 8, width, 13)));
        let e = Kind::Edit(widget::Edit::default());
        root.children.push(Control::new("NameEdit", e, Rect::new(8 + width, 8, 100, 21)));
        let lb = widget::ListBox {
            items: items.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        root.children.push(Control::new("List", Kind::ListBox(lb), Rect::new(8, 40, 200, 100)));
        let lv = Kind::ListView(widget::ListView::default());
        root.children.push(Control::new("Rows", lv, Rect::new(8, 140, 200, 50)));
        root
    }

    fn translate(s: &str) -> Option<String> {
        match s {
            "Neu" => Some("New".into()),
            "Rufzeichen" => Some("Callsign".into()),
            _ => None,
        }
    }

    #[test]
    fn what_was_left_alone_follows_the_new_language() {
        let old = form("Einstellungen", "Name:", 40, &["eins", "zwei"]);
        let new = form("Settings", "Name of it:", 60, &["one", "two"]);
        let mut cur = old.clone();
        // the user typed and selected, the program set a caption and filled a list view
        let edit = cur.find_mut("NameEdit").unwrap();
        if let Kind::Edit(e) = &mut edit.kind {
            e.text = "DL1ABC".into();
        }
        cur.find_list_mut("Rows").unwrap().rows =
            vec![crate::lists::Row::new(["Neu", "DB0XYZ"]), crate::lists::Row::new(["Neu?"])];
        cur.set_caption("Einstellungen - DL1ABC");
        cur.retranslate(&old, &new, &translate);
        assert_eq!(cur.find("Name").unwrap().caption(), "Name of it:");
        // laid out for the language
        assert_eq!(cur.find("Name").unwrap().rect.w, 60);
        assert_eq!(cur.find("NameEdit").unwrap().rect.x, 68);
        match &cur.find("NameEdit").unwrap().kind {
            Kind::Edit(e) => assert_eq!(e.text, "DL1ABC"),
            _ => unreachable!(),
        }
        match &cur.find("List").unwrap().kind {
            Kind::ListBox(l) => assert_eq!(l.items, ["one", "two"]),
            _ => unreachable!(),
        }
        let rows = &cur.find_list("Rows").unwrap().rows;
        assert_eq!(rows[0].cells, ["New", "DB0XYZ"]);
        assert_eq!(rows[1].cells, ["Neu?"]);
        // set by the program, unknown to the catalogs: stays for the program to set again
        assert_eq!(cur.caption(), "Einstellungen - DL1ABC");
        // and back
        let mut back = cur.clone();
        back.retranslate(&new, &old, &|_| None);
        assert_eq!(back.find("Name").unwrap().caption(), "Name:");
        assert_eq!(back.find("NameEdit").unwrap().rect.x, 48);
    }

    /// Also in a window made taller, where the button has moved down.
    #[test]
    fn a_button_that_changes_its_caption_has_the_width_of_the_new_one() {
        let make = |captions: [&str; 2], widths: [i32; 2]| {
            let window = Kind::Window(Default::default());
            let mut root = Control::new("Form", window, Rect::new(0, 0, 200, 100));
            let b = widget::Button {
                caption: captions[0].into(),
                widths: captions.map(String::from).into_iter().zip(widths).collect(),
                ..Default::default()
            };
            root.children.push(Control::new("B", Kind::Button(b), Rect::new(5, 70, widths[0], 23)));
            root
        };
        let old = make(["Neu", "Rufzeichen"], [40, 80]);
        let new = make(["New", "Callsign"], [44, 70]);
        let mut cur = old.clone();
        cur.find_mut("B").unwrap().rect.y = 170;
        for (caption, width, then) in [("Neu", 40, 44), ("Rufzeichen", 80, 70)] {
            let mut cur = cur.clone();
            cur.find_mut("B").unwrap().set_caption(caption);
            assert_eq!(cur.find("B").unwrap().rect.w, width);
            cur.retranslate(&old, &new, &translate);
            assert_eq!(cur.find("B").unwrap().rect, Rect::new(5, 170, then, 23));
        }
    }

    #[test]
    fn the_texts_of_charts_and_plots_follow() {
        let make = |chart: &str, series: &str, plot: &str| {
            let mut root = Control::new("Form", Kind::Window(Default::default()), Rect::default());
            let c = widget::Chart {
                caption: chart.into(),
                series: vec![widget::Series {
                    name: series.into(),
                    color: crate::color::Rgb(0),
                    values: Vec::new(),
                    filled: false,
                }],
                ..Default::default()
            };
            root.children.push(Control::new("C", Kind::Chart(c), Rect::default()));
            let p = widget::Plot {
                caption: plot.into(),
                color: crate::color::Rgb(0),
                shape: widget::PlotShape::Curve(Vec::new()),
                ticks: Vec::new(),
                lines: Vec::new(),
            };
            root.children.push(Control::new("P", Kind::Plot(p), Rect::default()));
            root
        };
        let (old, new) = (make("Zeiten", "gesendet", "Empfang"), make("Times", "sent", "Hearing"));
        let mut cur = old.clone();
        let values = vec![1.0, 2.0];
        if let Kind::Chart(c) = &mut cur.find_mut("C").unwrap().kind {
            c.series[0].values.clone_from(&values);
        }
        cur.retranslate(&old, &new, &|_| None);
        let Kind::Chart(c) = &cur.find("C").unwrap().kind else { unreachable!() };
        assert_eq!((c.caption.as_str(), c.series[0].name.as_str()), ("Times", "sent"));
        assert_eq!(c.series[0].values, values);
        let Kind::Plot(p) = &cur.find("P").unwrap().kind else { unreachable!() };
        assert_eq!(p.caption, "Hearing");
    }

    #[test]
    fn menus_follow_by_name() {
        let menu = |caption: &str, sub: &str| {
            let mut bar = widget::Toolbar { name: "Menu".into(), ..Default::default() };
            bar.items.push(widget::MenuItem {
                name: "File".into(),
                caption: caption.into(),
                submenu: Some(vec![widget::MenuItem {
                    name: "Exit".into(),
                    caption: sub.into(),
                    ..Default::default()
                }]),
                ..Default::default()
            });
            let mut root = Control::new("Form", Kind::Window(Default::default()), Rect::default());
            root.children.push(Control::new("Dock", Kind::Dock(vec![bar]), Rect::default()));
            root
        };
        let old = menu("&Datei", "&Beenden");
        let new = menu("&File", "E&xit");
        let mut cur = old.clone();
        // an item the program added
        cur.bar_mut("Menu").unwrap().items.push(widget::MenuItem {
            name: "Recent".into(),
            caption: "Rufzeichen".into(),
            ..Default::default()
        });
        cur.retranslate(&old, &new, &translate);
        assert_eq!(cur.find_item("File").unwrap().caption, "&File");
        assert_eq!(cur.find_item("Exit").unwrap().caption, "E&xit");
        assert_eq!(cur.find_item("Recent").unwrap().caption, "Callsign");
    }
}
