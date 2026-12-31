//! What screen readers and other assistive programs are told of a form: its controls as a tree
//! of accesskit nodes ([`tree`]) with roles, names, values, what is selected and where the focus
//! is, and what they do to it ([`act`]). The windows hand both to the system (window/access.rs).
//!
//! The controls draw themselves, so the system knows nothing of them. Panels and pages that
//! only arrange others are left out; lists and consoles show the rows on screen, fields their
//! whole text. The numbers of the nodes come from the identity of the controls and stay the same
//! from one tree to the next, so that the system reports only what has changed.

use std::collections::HashMap;

use accesskit::{
    Action, ActionData, ActionRequest, Color, HasPopup, Live, Node, NodeId, Role, SortDirection,
    TextPosition, TextSelection, Toggled, TreeId, TreeInfo, TreeUpdate,
};

use crate::bars::MenuItem;
use crate::bitmap::Rect;
use crate::console;
use crate::edit::{self, EditState, TextAt};
use crate::font::Fonts;
use crate::form::{Control, ControlId};
use crate::hint::short_hint;
use crate::input::{Event, Key, Mods};
use crate::interact::{
    Interaction, dropdown_at, find_path, is_shown, node, origin, path_of, shown, takes_focus,
};
use crate::lists::{self, ListViewAt};
use crate::menu::{Menus, dock_bars, menu_face};
use crate::props::CheckState;
use crate::scale::Scale;
use crate::theme::{parse_accel, strip_accel};
use crate::widget::{Kind, UpDown};

/// How a form is in its window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub scale: Scale,
    /// The form's border in pixels of the window.
    pub inset: i32,
    /// A dialog of another window; it takes the input away from the others.
    pub dialog: bool,
    pub modal: bool,
    /// The window has the focus: what comes into its consoles is read out.
    pub focused: bool,
}

/// What a node is of its control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Part {
    Control,
    /// A piece of a line of a text.
    Run,
    Row,
    Header,
    Tab,
    /// The page of a control with tabs.
    Page,
    Bar,
    BarItem,
    Chevron,
    Menu,
    MenuEntry,
    /// The open list of a combo box and its items.
    DropDown,
    Option,
    /// A pane of a status bar, a paragraph of a formatted text.
    Text,
    /// A line of a console and its text.
    Line,
    LineRun,
}

/// The longest piece of a line in one node: accesskit counts its characters in a byte.
const RUN: usize = 255;

/// How many bits of a node's number count the parts of a kind.
const INDEX_BITS: u32 = 28;

fn id_of(control: ControlId, part: Part, index: usize) -> NodeId {
    let index = index as u64 & ((1 << INDEX_BITS) - 1);
    NodeId((control.number() as u64) << 32 | (part as u64) << INDEX_BITS | index)
}

/// What a node stands for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub control: ControlId,
    pub part: Part,
    /// The row, column, tab, ...; of a [`Part::Run`] its first character in the text, of a
    /// [`Part::LineRun`] the line of the console.
    pub index: usize,
    /// Where it is on the form (logical pixels).
    pub rect: Rect,
}

/// The newest line of each console when it was last told: what comes later is read out.
#[derive(Debug, Clone, Default)]
pub struct Told(HashMap<ControlId, u64>);

/// A form as assistive programs see it.
#[derive(Debug, Clone)]
pub struct Tree {
    pub update: TreeUpdate,
    pub spots: HashMap<NodeId, Spot>,
}

/// The tree of the form `root`; `told` goes from one tree of the form to the next.
pub fn tree(
    root: &Control,
    ia: &Interaction,
    fonts: &Fonts,
    place: &Place,
    told: &mut Told,
) -> Tree {
    let mut b = Builder {
        root,
        ia,
        fonts,
        place,
        told,
        nodes: Vec::new(),
        spots: HashMap::new(),
        labels: HashMap::new(),
        numbers: HashMap::new(),
        focus: None,
    };
    b.collect(root);
    let mut form = Node::new(if place.dialog { Role::Dialog } else { Role::Window });
    form.set_label(root.caption());
    if place.modal {
        form.set_modal();
    }
    let around = Around { caption: root.caption(), enabled: root.enabled };
    let mut children = b.children(root, origin(root, &[]), &around);
    children.extend(b.menus());
    form.set_children(children);
    let whole = Rect::new(0, 0, root.rect.w, root.rect.h);
    let id = b.add(root.id(), Part::Control, 0, whole, form);
    let focus = b.focus.unwrap_or(id);
    let (nodes, spots) = (b.nodes, b.spots);
    let info = TreeInfo::new(id);
    Tree { update: TreeUpdate { nodes, tree: Some(info), tree_id: TreeId::ROOT, focus }, spots }
}

/// What the controls around one say of it.
#[derive(Clone, Copy)]
struct Around<'a> {
    /// The caption of the nearest group or page.
    caption: &'a str,
    enabled: bool,
}

struct Builder<'a> {
    root: &'a Control,
    ia: &'a Interaction,
    fonts: &'a Fonts,
    place: &'a Place,
    told: &'a mut Told,
    nodes: Vec<(NodeId, Node)>,
    spots: HashMap<NodeId, Spot>,
    /// The captions of the labels that name their control (`focus_control`), by its name.
    labels: HashMap<&'a str, String>,
    /// The up-down controls by the field they count in.
    numbers: HashMap<&'a str, &'a UpDown>,
    focus: Option<NodeId>,
}

fn toggled(state: CheckState) -> Toggled {
    match state {
        CheckState::Checked => Toggled::True,
        CheckState::Unchecked => Toggled::False,
        CheckState::Grayed => Toggled::Mixed,
    }
}

/// Which characters begin a word, as the caret goes by words: those after a blank.
fn word_starts(chars: &[char]) -> Vec<u8> {
    let starts = |i: usize| !chars[i].is_whitespace() && (i == 0 || chars[i - 1].is_whitespace());
    (0..chars.len()).filter(|&i| starts(i)).map(|i| i as u8).collect()
}

impl<'a> Builder<'a> {
    /// The labels and up-down controls that belong to others.
    fn collect(&mut self, c: &'a Control) {
        match &c.kind {
            Kind::Label(l) if !l.caption.is_empty() => {
                if let Some(of) = &l.focus_control {
                    self.labels.insert(of, strip_accel(&l.caption));
                }
            }
            Kind::UpDown(ud) => {
                if let Some(of) = &ud.buddy {
                    self.numbers.insert(of, ud);
                }
            }
            _ => {}
        }
        for ch in &c.children {
            self.collect(ch);
        }
    }

    /// The node `of` the control or a part of it at `r` (form coordinates).
    fn add(&mut self, of: ControlId, part: Part, index: usize, r: Rect, node: Node) -> NodeId {
        self.add_as(of, part, index, index, r, node)
    }

    /// As [`Builder::add`], numbered by `number` instead of the index of its [`Spot`].
    fn add_as(
        &mut self,
        of: ControlId,
        part: Part,
        number: usize,
        index: usize,
        r: Rect,
        mut node: Node,
    ) -> NodeId {
        let id = id_of(of, part, number);
        let px = |v: i32| (self.place.scale.px(v) + self.place.inset) as f64;
        node.set_bounds(accesskit::Rect::new(px(r.x), px(r.y), px(r.right()), px(r.bottom())));
        self.nodes.push((id, node));
        self.spots.insert(id, Spot { control: of, part, index, rect: r });
        id
    }

    /// The nodes in `c`, whose origin is at `at`.
    fn children(&mut self, c: &'a Control, at: (i32, i32), around: &Around<'a>) -> Vec<NodeId> {
        let mut ids = Vec::new();
        for i in shown(c) {
            let ch = &c.children[i];
            let r = ch.rect.offset(at.0, at.1);
            ids.extend(self.control(ch, c, r, around));
        }
        ids
    }

    /// The node of `c` at `r` on the form, or those in it if it only arranges them.
    fn control(
        &mut self,
        c: &'a Control,
        parent: &'a Control,
        r: Rect,
        around: &Around<'a>,
    ) -> Vec<NodeId> {
        let around = &Around { enabled: around.enabled && c.enabled, ..*around };
        let hint = short_hint(&c.hint);
        let named = |role: Role, caption: &str| {
            let (caption, key) = parse_accel(caption);
            let mut n = Node::new(role);
            if let Some(key) = key.and_then(|i| caption.chars().nth(i)) {
                n.set_access_key(format!("Alt+{}", key.to_uppercase()));
            }
            // (dots or a picture say nothing: "..." beside a field)
            match !says_something(&caption) && !hint.is_empty() {
                true => n.set_label(hint),
                false => {
                    n.set_label(caption);
                    if !hint.is_empty() {
                        n.set_description(hint);
                    }
                }
            }
            n
        };
        let mut n = match &c.kind {
            Kind::Window(_)
            | Kind::TabPage(_)
            | Kind::Stack(_)
            | Kind::StackPage
            | Kind::UpDown(_)
            | Kind::Line(_)
            | Kind::Shape(_) => return self.children(c, (r.x, r.y), around),
            Kind::Panel(_) | Kind::GroupBox(_) => {
                if !says_something(c.caption()) {
                    return self.children(c, (r.x, r.y), around);
                }
                let mut n = named(Role::Group, c.caption());
                let around = Around { caption: c.caption(), ..*around };
                n.set_children(self.children(c, (r.x, r.y), &around));
                return vec![self.add(c.id(), Part::Control, 0, r, n)];
            }
            Kind::Label(l) => {
                if l.caption.trim().is_empty() {
                    return Vec::new();
                }
                let text = if l.accel { strip_accel(&l.caption) } else { l.caption.clone() };
                if l.clickable {
                    let mut n = Node::new(Role::Link);
                    n.set_label(text);
                    n.add_action(Action::Click);
                    n
                } else {
                    let mut n = Node::new(Role::Label);
                    n.set_value(text);
                    n
                }
            }
            Kind::Image(i) => {
                if hint.is_empty() {
                    return Vec::new();
                }
                let mut n = named(if i.clickable { Role::Button } else { Role::Image }, "");
                if i.clickable {
                    n.add_action(Action::Click);
                }
                n
            }
            Kind::Gauge(g) => {
                let mut n = Node::new(Role::ProgressIndicator);
                n.set_numeric_value(g.progress as f64);
                n.set_min_numeric_value(g.min as f64);
                n.set_max_numeric_value(g.max as f64);
                n.set_label(self.name_of(c, parent, around));
                n
            }
            Kind::Chart(chart) => {
                let now = |s: &crate::chart::Series| {
                    let last = s.values.last().map(|v| format!("{v:.0} {}", chart.unit));
                    format!("{} {}", s.name, last.unwrap_or_default()).trim().to_string()
                };
                let values: Vec<String> = chart.series.iter().map(now).collect();
                let mut n = named(Role::Image, &chart.caption);
                n.set_description(values.join(", "));
                n
            }
            Kind::Plot(plot) => named(Role::Image, &plot.caption),
            Kind::Button(b) => {
                let role = if b.default { Role::DefaultButton } else { Role::Button };
                let mut n = named(role, &b.caption);
                n.add_action(Action::Click);
                n
            }
            Kind::ColorButton => {
                let mut n = Node::new(Role::ColorWell);
                n.set_label(self.name_of(c, parent, around));
                let (red, green, blue) = (c.color.r(), c.color.g(), c.color.b());
                n.set_color_value(Color { red, green, blue, alpha: 255 });
                n.set_value(format!("#{red:02X}{green:02X}{blue:02X}"));
                n.add_action(Action::Click);
                n
            }
            Kind::CheckBox(cb) => {
                let mut n = named(Role::CheckBox, &cb.caption);
                n.set_toggled(toggled(cb.state));
                n.add_action(Action::Click);
                n
            }
            Kind::RadioButton(rb) => {
                let mut n = named(Role::RadioButton, &rb.caption);
                n.set_toggled(rb.checked.into());
                n.add_action(Action::Click);
                n
            }
            Kind::Edit(_) => self.edit(c, r),
            Kind::InputLine(il) => {
                let mut n = Node::new(Role::MultilineTextInput);
                let face = c.face(self.fonts);
                let at = il.text_at(&face, Rect::new(0, 0, r.w, r.h));
                self.text(c, r, &mut n, &at, &il.state);
                n
            }
            Kind::ComboBox(_) => self.combo(c, r),
            Kind::ListBox(_) => self.list_box(c, r),
            Kind::ListView(_) => self.list_view(c, r, around.enabled),
            Kind::Console(_) => self.console(c, r),
            Kind::Tabs(_) => return self.tabs(c, r, around),
            Kind::Dock(_) => return self.bars(c, r, around.enabled),
            Kind::StatusBar(panes) => {
                let mut n = Node::new(Role::Status);
                for (i, at) in crate::bars::pane_bounds(panes, r.w).into_iter().enumerate() {
                    let Some((x, w)) = at.filter(|_| !panes[i].caption.is_empty()) else {
                        continue;
                    };
                    let mut pane = Node::new(Role::Label);
                    pane.set_value(strip_accel(&panes[i].caption));
                    let at = Rect::new(r.x + x, r.y, w, r.h);
                    n.push_child(self.add(c.id(), Part::Text, i, at, pane));
                }
                n
            }
        };
        if !around.enabled {
            n.set_disabled();
        }
        if takes_focus(&c.kind) {
            if n.label().is_none() {
                n.set_label(self.name_of(c, parent, around));
                if !hint.is_empty() && n.label() != Some(hint) {
                    n.set_description(hint);
                }
            }
            n.add_action(Action::Focus);
            self.focus_is(c, id_of(c.id(), Part::Control, 0));
        }
        vec![self.add(c.id(), Part::Control, 0, r, n)]
    }

    /// The focus is on `node` if it is on `c`.
    fn focus_is(&mut self, c: &Control, node: NodeId) {
        if self.ia.focus() == Some(c.id()) {
            self.focus = Some(node);
        }
    }

    /// What a control without a caption is called: by the label that names it, the one left of
    /// it or above, its hint, the group it is in, or else the window (a list that fills it).
    fn name_of(&self, c: &Control, parent: &Control, around: &Around) -> String {
        if let Some(l) = self.labels.get(c.name.as_str()) {
            return l.clone();
        }
        let near = near_caption(c, parent).map(strip_accel);
        let hint = short_hint(&c.hint);
        near.unwrap_or_else(|| {
            if hint.is_empty() { strip_accel(around.caption) } else { hint.to_string() }
        })
    }

    fn edit(&mut self, c: &'a Control, r: Rect) -> Node {
        let Kind::Edit(e) = &c.kind else { unreachable!("an edit") };
        if let Some(rich) = &e.rich_text {
            let mut n = Node::new(Role::Document);
            n.set_read_only();
            for (i, p) in rich.paras.iter().enumerate() {
                let text: String = p.runs.iter().map(|run| run.text.as_str()).collect();
                if !text.trim().is_empty() {
                    let mut para = Node::new(Role::Label);
                    para.set_value(text);
                    n.push_child(self.add(c.id(), Part::Text, i, r, para));
                }
            }
            return n;
        }
        let number = self.numbers.get(c.name.as_str()).copied();
        let role = match (e.password_char, number) {
            (Some(_), _) => Role::PasswordInput,
            (_, Some(_)) => Role::SpinButton,
            _ if e.multiline => Role::MultilineTextInput,
            _ => Role::TextInput,
        };
        let mut n = Node::new(role);
        if e.read_only {
            n.set_read_only();
        }
        if let Some(ud) = number {
            n.set_numeric_value(e.text.trim().parse::<i64>().unwrap_or(ud.position) as f64);
            n.set_min_numeric_value(ud.min.min(ud.max) as f64);
            n.set_max_numeric_value(ud.min.max(ud.max) as f64);
            n.set_numeric_value_step(ud.increment as f64);
            n.add_action(Action::Increment);
            n.add_action(Action::Decrement);
        }
        let face = c.face(self.fonts);
        let area = edit::Areas::of(Rect::new(0, 0, r.w, r.h), e, &face).area;
        let at = edit::text_at(&e.text, &e.state, &edit::Options::of(e), &face, area);
        self.text(c, r, &mut n, &at, &e.state);
        n
    }

    /// The text of a field, a node for each line, with the selection; `r`: the field.
    fn text(&mut self, c: &Control, r: Rect, n: &mut Node, at: &TextAt, st: &EditState) {
        n.add_action(Action::SetValue);
        n.add_action(Action::ReplaceSelectedText);
        n.add_action(Action::SetTextSelection);
        let lay = &at.layout;
        let factor = self.place.scale.factor();
        // the first character of each node
        let mut starts: Vec<(usize, NodeId)> = Vec::new();
        for (y, line) in lay.lines.iter().enumerate() {
            let end = if line.hard && line.end < lay.len() { line.end + 1 } else { line.end };
            let mut x = r.x + at.x;
            let top = r.y + at.y + y as i32 * lay.line_height;
            let pieces = (end - line.start).div_ceil(RUN).max(1);
            for piece in 0..pieces {
                let from = line.start + piece * RUN;
                let to = end.min(from + RUN);
                let w: i32 = lay.widths[from..to].iter().sum();
                let mut run = text_run(&lay.chars[from..to], &lay.widths[from..to], factor);
                let number = starts.len();
                if piece > 0 {
                    run.set_previous_on_line(id_of(c.id(), Part::Run, number - 1));
                }
                if piece + 1 < pieces {
                    run.set_next_on_line(id_of(c.id(), Part::Run, number + 1));
                }
                let place = Rect::new(x, top, w, lay.line_height);
                let id = self.add_as(c.id(), Part::Run, number, from, place, run);
                n.push_child(id);
                starts.push((from, id));
                x += w;
            }
        }
        let position = |i: usize| {
            let i = i.min(lay.len());
            let (from, node) = starts[starts.partition_point(|s| s.0 <= i).max(1) - 1];
            TextPosition { node, character_index: i - from }
        };
        n.set_text_selection(TextSelection {
            anchor: position(st.anchor),
            focus: position(st.caret),
        });
    }

    fn combo(&mut self, c: &'a Control, r: Rect) -> Node {
        let Kind::ComboBox(cb) = &c.kind else { unreachable!("a combo box") };
        let editable = lists::is_editable(cb);
        let mut n = Node::new(if editable { Role::EditableComboBox } else { Role::ComboBox });
        let face = c.face(self.fonts);
        if editable {
            let at = lists::combo_text_at(cb, Rect::new(0, 0, r.w, r.h), &face);
            self.text(c, r, &mut n, &at, &cb.edit);
        } else {
            // (its text is the program's; what shows is the item)
            let item = lists::selected(&**cb).and_then(|i| cb.items.get(i));
            n.set_value(item.map_or("", |i| i.as_str()));
            n.add_action(Action::SetValue);
        }
        n.set_has_popup(HasPopup::Listbox);
        n.set_expanded(cb.dropped);
        n.add_action(if cb.dropped { Action::Collapse } else { Action::Expand });
        if cb.dropped
            && let Some(path) = path_of(self.root, Some(c.id()))
        {
            let rect = dropdown_at(self.root, self.fonts, &path);
            let mut list = Node::new(Role::ListBox);
            list.set_size_of_set(cb.items.len());
            for (i, at) in lists::dropdown_shown(cb, rect, &face) {
                let hot = cb.list.drop_hot == Some(i);
                let option = list_item(&cb.items[i], i, hot);
                let id = self.add(c.id(), Part::Option, i, at, option);
                list.push_child(id);
                if hot {
                    n.set_active_descendant(id);
                }
            }
            n.push_child(self.add(c.id(), Part::DropDown, 0, rect, list));
        }
        n
    }

    fn list_box(&mut self, c: &'a Control, r: Rect) -> Node {
        let Kind::ListBox(lb) = &c.kind else { unreachable!("a list box") };
        let mut n = Node::new(Role::ListBox);
        n.set_size_of_set(lb.items.len());
        if lb.multi_select {
            n.set_multiselectable();
        }
        let chosen = lists::listbox_selected(lb, &lb.list);
        for (i, at) in lists::listbox_shown(lb, r, &c.face(self.fonts)) {
            let item = list_item(&lb.items[i], i, chosen.contains(&i));
            let id = self.add(c.id(), Part::Row, i, at, item);
            n.push_child(id);
            if lists::selected(lb) == Some(i) {
                n.set_active_descendant(id);
            }
        }
        n
    }

    fn list_view(&mut self, c: &'a Control, r: Rect, enabled: bool) -> Node {
        let Kind::ListView(lv) = &c.kind else { unreachable!("a list view") };
        let mut n = Node::new(Role::ListBox);
        let st = &lv.list;
        n.set_size_of_set(st.rows.len());
        if lv.multi_select {
            n.set_multiselectable();
        }
        let (face, assets) = (c.face(self.fonts), self.fonts.assets());
        let at = ListViewAt { lv, r, face: &face, assets: &assets };
        let order = st.shown_order(lv.columns.len());
        for (i, rect) in at.shown_headers(st) {
            let mut h = Node::new(Role::ColumnHeader);
            h.set_label(lv.columns[i].caption.as_str());
            if let Some((_, reversed)) = st.sorted.filter(|s| s.0 == i) {
                h.set_sort_direction(match reversed {
                    true => SortDirection::Descending,
                    false => SortDirection::Ascending,
                });
            }
            if lv.column_click && enabled {
                h.add_action(Action::Click);
            }
            n.push_child(self.add(c.id(), Part::Header, i, rect, h));
        }
        for (i, rect) in at.shown_rows(st) {
            let row = &st.rows[i];
            // the cells in the order of the columns, each but the first with the column's name
            let cells = order.iter().enumerate().filter_map(|(at, &col)| {
                let text = row.cells.get(col).filter(|t| !t.is_empty())?;
                let head = lv.columns[col].caption.as_str();
                let named = at > 0 && lv.show_headers && !head.is_empty();
                Some(if named { format!("{head}: {text}") } else { text.clone() })
            });
            let mut item = list_item(&cells.collect::<Vec<_>>().join(", "), i, row.selected);
            if lv.four_state || lv.checkboxes {
                item.set_toggled(row.check.is_checked().into());
            }
            let id = self.add(c.id(), Part::Row, i, rect, item);
            n.push_child(id);
            if st.focus == Some(i) {
                n.set_active_descendant(id);
            }
        }
        n
    }

    /// A console: its lines on screen. Those written since the last tree are read out if the
    /// program wants that of the console.
    fn console(&mut self, c: &'a Control, r: Rect) -> Node {
        let mut n = Node::new(Role::Terminal);
        n.set_read_only();
        let (Kind::Console(k), Some(buf)) = (&c.kind, c.console()) else { return n };
        n.add_action(Action::SetTextSelection);
        let view = c.console_view(self.fonts);
        let (first, last) = (buf.origin(&view), buf.cursor_y() as usize);
        let rows = first..(first + view.client_rows()).min(last + 1);
        let caret = buf.caret(&view);
        let factor = self.place.scale.factor();
        let told = self.told.0.insert(c.id(), buf.scrolled() + last as u64);
        for y in rows {
            // the number of the line since the console was made: it keeps its nodes when it
            // moves up
            let line = buf.scrolled() + y as u64;
            let mut chars: Vec<char> = buf.cells(y).iter().map(|&(ch, _)| ch).collect();
            let end = chars.iter().rposition(|ch| !ch.is_whitespace()).map_or(0, |i| i + 1);
            let at_caret = caret.1 == y as i32;
            // blanks at the end only as far as the caret goes
            let end = if at_caret { end.max(caret.0.max(0) as usize) } else { end };
            chars.resize(end.min(RUN - 1), ' ');
            let text: String = chars.iter().collect();
            chars.push('\n');
            let mut widths = vec![view.cw; chars.len()];
            *widths.last_mut().expect("a line break") = 0;
            let at = Rect::new(
                r.x + console::GUTTER,
                r.y + (y - first) as i32 * view.ch,
                (chars.len() as i32 - 1) * view.cw,
                view.ch,
            );
            let run = text_run(&chars, &widths, factor);
            let run = self.add_as(c.id(), Part::LineRun, line as usize, y, at, run);
            if at_caret {
                let character_index = (caret.0.max(0) as usize).min(chars.len() - 1);
                let caret = TextPosition { node: run, character_index };
                n.set_text_selection(TextSelection { anchor: caret, focus: caret });
            }
            if text.trim().is_empty() {
                n.push_child(run);
                continue;
            }
            let mut label = Node::new(Role::Label);
            label.set_value(text);
            label.push_child(run);
            if k.read_out && self.place.focused && told.is_some_and(|t| line >= t) {
                label.set_live(Live::Polite);
            }
            n.push_child(self.add_as(c.id(), Part::Line, line as usize, y, at, label));
        }
        n
    }

    /// A control with tabs: the row of tabs, which has the focus, and the page shown.
    fn tabs(&mut self, c: &'a Control, r: Rect, around: &Around<'a>) -> Vec<NodeId> {
        let Some(active) = c.active_page() else { return Vec::new() };
        let page = &c.children[active];
        let mut ids = Vec::new();
        let mut rects = c.tab_rects(self.fonts.at(self.place.scale));
        rects.sort_unstable_by_key(|t| t.0);
        let around_both = |a: Rect, b: Rect| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            Rect::new(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
        };
        if let Some(whole) = rects.iter().map(|t| t.1).reduce(around_both) {
            let mut row = Node::new(Role::TabList);
            row.set_size_of_set(rects.len());
            let hint = short_hint(&c.hint);
            row.set_label(if hint.is_empty() { strip_accel(around.caption) } else { hint.into() });
            row.add_action(Action::Focus);
            for (at, &(i, rect)) in rects.iter().enumerate() {
                let mut tab = Node::new(Role::Tab);
                tab.set_label(strip_accel(c.children[i].caption()));
                tab.set_selected(i == active);
                tab.set_position_in_set(at);
                match around.enabled {
                    true => tab.add_action(Action::Click),
                    false => tab.set_disabled(),
                }
                let id = self.add(c.id(), Part::Tab, i, rect.offset(r.x, r.y), tab);
                row.push_child(id);
                if i == active {
                    row.set_active_descendant(id);
                }
            }
            let id = self.add(c.id(), Part::Control, 0, whole.offset(r.x, r.y), row);
            self.focus_is(c, id);
            ids.push(id);
        }
        let place = page.rect.offset(r.x, r.y);
        // (pages without tabs may have captions, but nobody sees them)
        let caption = if rects.is_empty() { around.caption } else { page.caption() };
        let around = Around { caption, ..*around };
        let children = self.children(page, (place.x, place.y), &around);
        if rects.is_empty() {
            ids.extend(children);
            return ids;
        }
        let mut panel = Node::new(Role::TabPanel);
        panel.set_label(strip_accel(page.caption()));
        panel.set_children(children);
        ids.push(self.add(c.id(), Part::Page, active, place, panel));
        ids
    }

    /// The bars of a dock.
    fn bars(&mut self, c: &'a Control, r: Rect, enabled: bool) -> Vec<NodeId> {
        let face = menu_face(self.fonts);
        let mut ids = Vec::new();
        for (at, bar) in dock_bars(c, &face, &self.fonts.assets()).iter().enumerate() {
            let role = if bar.menu_bar { Role::MenuBar } else { Role::Toolbar };
            let mut n = Node::new(role);
            n.set_label(bar.toolbar().caption.as_str());
            let (open, selected) = match self.ia.menus().active_bar() {
                Some((name, open, selected)) if name == bar.name() => (open, selected),
                _ => (None, None),
            };
            for (i, rect) in bar.item_rects().iter().enumerate() {
                let Some(item) = bar.item_obj(i).filter(|m| !m.separator && rect.w > 0) else {
                    continue;
                };
                let role = if bar.menu_bar { Role::MenuItem } else { Role::Button };
                let mut node = self.menu_item(item, role, enabled);
                if item.submenu.is_some() {
                    node.set_expanded(open == Some(i));
                }
                // (a dock has few bars, a bar at most some dozen items)
                let number = at << 16 | i;
                let place = rect.offset(r.x, r.y);
                let id = self.add(c.id(), Part::BarItem, number, place, node);
                n.push_child(id);
                if selected == Some(i) {
                    self.focus = Some(id);
                }
            }
            let chevron = bar.layout().chevron;
            if chevron.w > 0 {
                let mut node = Node::new(Role::Button);
                node.set_label("»");
                node.set_has_popup(HasPopup::Menu);
                node.add_action(Action::Click);
                let place = chevron.offset(r.x, r.y);
                n.push_child(self.add(c.id(), Part::Chevron, at, place, node));
            }
            ids.push(self.add(c.id(), Part::Bar, at, bar.rect().offset(r.x, r.y), n));
        }
        ids
    }

    /// An item of a bar or menu.
    fn menu_item(&self, item: &MenuItem, role: Role, enabled: bool) -> Node {
        let actions = self.root.window().map_or(&[][..], |w| &w.actions);
        let action = item.action.as_ref().and_then(|a| actions.iter().find(|b| b.name == *a));
        let one_of = item.group != 0 || action.is_some_and(|a| a.group != 0);
        let checks = item.checked || one_of || action.is_some_and(|a| a.auto_check);
        let role = match role {
            Role::MenuItem if checks && one_of => Role::MenuItemRadio,
            Role::MenuItem if checks => Role::MenuItemCheckBox,
            other => other,
        };
        let mut n = Node::new(role);
        let (caption, hint) = (strip_accel(&item.caption), short_hint(&item.hint));
        if caption.is_empty() {
            n.set_label(hint);
        } else {
            if !hint.is_empty() && hint != caption {
                n.set_description(hint);
            }
            n.set_label(caption);
        }
        if checks {
            n.set_toggled(item.checked.into());
        }
        if let Some(sc) = item.shortcut {
            n.set_keyboard_shortcut(crate::toolbar::shortcut_text(sc));
        }
        if item.submenu.is_some() {
            n.set_has_popup(HasPopup::Menu);
        }
        match enabled && item.enabled {
            true => n.add_action(Action::Click),
            false => n.set_disabled(),
        }
        n
    }

    /// The open menus; the focus is in the topmost.
    fn menus(&mut self) -> Vec<NodeId> {
        if !self.ia.menus().is_active() {
            return Vec::new();
        }
        let menus = Menus::new(self.root, self.fonts);
        let of = self.root.id();
        let mut ids = Vec::new();
        for (level, open) in self.ia.menus().open_menus(&menus).iter().enumerate() {
            let mut n = Node::new(Role::Menu);
            let mut focus = None;
            for (i, &(rect, item)) in open.entries.iter().enumerate() {
                if item.separator {
                    continue;
                }
                let node = self.menu_item(item, Role::MenuItem, true);
                let id = self.add(of, Part::MenuEntry, level << 16 | i, rect, node);
                n.push_child(id);
                if open.selected == Some(i) {
                    focus = Some(id);
                }
            }
            let id = self.add(of, Part::Menu, level, open.rect, n);
            // (a submenu just opened by the mouse has nothing selected: the focus stays on the
            // entry it belongs to)
            if focus.is_some() || level == 0 {
                self.focus = Some(focus.unwrap_or(id));
            }
            ids.push(id);
        }
        ids
    }
}

/// A piece of a line of text, drawn `factor` times as large.
fn text_run(chars: &[char], widths: &[i32], factor: f32) -> Node {
    let mut n = Node::new(Role::TextRun);
    n.set_value(chars.iter().collect::<String>());
    n.set_character_lengths(chars.iter().map(|c| c.len_utf8() as u8).collect::<Vec<_>>());
    n.set_word_starts(word_starts(chars));
    let mut x = 0;
    let left = widths.iter().map(|w| {
        x += w;
        (x - w) as f32 * factor
    });
    n.set_character_positions(left.collect::<Vec<_>>());
    n.set_character_widths(widths.iter().map(|&w| w as f32 * factor).collect::<Vec<_>>());
    n
}

fn list_item(text: &str, i: usize, selected: bool) -> Node {
    let mut n = Node::new(Role::ListBoxOption);
    n.set_label(text);
    n.set_selected(selected);
    n.set_position_in_set(i);
    n.add_action(Action::Click);
    n
}

/// Whether a caption has words, not only dots or the like.
fn says_something(caption: &str) -> bool {
    caption.chars().any(char::is_alphanumeric)
}

/// How far above a control its label may end.
const LABEL_GAP: i32 = 12;
/// How far below the top of a control the label beside it may begin.
const LABEL_LINE: i32 = 16;

/// The caption of the label beside `c` or above it on `parent`, else that of the check box or
/// radio button before it in its line.
fn near_caption<'a>(c: &Control, parent: &'a Control) -> Option<&'a str> {
    let beside = |s: &Control| {
        let middle = s.rect.y + s.rect.h / 2;
        s.rect.x < c.rect.x
            && middle >= c.rect.y
            && middle < c.rect.bottom()
            && s.rect.y <= c.rect.y + LABEL_LINE
    };
    let above = |s: &Control| {
        s.rect.y < c.rect.y
            && s.rect.bottom() <= c.rect.y + 2
            && c.rect.y - s.rect.bottom() <= LABEL_GAP
            && s.rect.x < c.rect.right()
            && s.rect.right() > c.rect.x
    };
    let all = || shown(parent).into_iter().map(|i| &parent.children[i]);
    let labels = || {
        all().filter(|s| {
            matches!(&s.kind, Kind::Label(l) if l.focus_control.is_none()
                && says_something(&l.caption))
        })
    };
    let switches = || {
        all().filter(|s| {
            matches!(s.kind, Kind::CheckBox(_) | Kind::RadioButton(_))
                && says_something(s.caption())
        })
    };
    labels()
        .filter(|s| beside(s))
        .max_by_key(|s| s.rect.x)
        .or_else(|| labels().filter(|s| above(s)).max_by_key(|s| s.rect.y))
        .or_else(|| switches().filter(|s| beside(s)).max_by_key(|s| s.rect.x))
        .map(Control::caption)
}

/// Does to the form what an assistive program asks for; the events of its controls. `None`: it
/// asks for nothing the form can do now.
pub fn act(
    root: &mut Control,
    ia: &mut Interaction,
    fonts: &Fonts,
    place: &Place,
    request: &ActionRequest,
) -> Option<Vec<Event>> {
    let spots = tree(root, ia, fonts, place, &mut Told::default()).spots;
    let spot = *spots.get(&request.target_node)?;
    let path = path_of(root, Some(spot.control))?;
    let c = node(root, &path)?;
    let whole = spot.part == Part::Control;
    // what is not on screen in full is clicked where it is seen
    let click = |ia: &mut Interaction, root: &mut Control| {
        let (x, y) = origin(root, &path);
        let owner = node(root, &path).map_or(spot.rect, |c| Rect::new(x, y, c.rect.w, c.rect.h));
        let r = match spot.part {
            Part::Row | Part::Header => spot.rect.intersect(&owner.inflate(-2, -2)),
            _ => spot.rect,
        };
        ia.click_at(root, fonts, r.x + r.w / 2, r.y + r.h / 2)
    };
    match (request.action, &request.data) {
        (Action::Focus, _) if whole => ia.focus_on(root, &path).then(Vec::new),
        (Action::Focus, _) if spot.part == Part::Row => Some(click(ia, root)),
        (Action::Click, _) => match (spot.part, &c.kind) {
            (Part::Tab, _) => Some(ia.choose_page(root, &path, spot.index)),
            // the row chosen; its check box if it is chosen already
            (Part::Row, Kind::ListView(lv))
                if (lv.checkboxes || lv.four_state)
                    && lv.list.focus == Some(spot.index)
                    && lv.list.rows.get(spot.index).is_some_and(|r| r.selected) =>
            {
                ia.focus_on(root, &path).then(|| {
                    let mut events = ia.key_down(root, fonts, Key::Space, Mods::default());
                    events.extend(ia.key_up(root, Key::Space));
                    events
                })
            }
            (
                Part::Row
                | Part::Header
                | Part::BarItem
                | Part::Chevron
                | Part::MenuEntry
                | Part::Option,
                _,
            ) => is_shown(root, &path).then(|| click(ia, root)),
            (Part::Control, _) => Some(ia.press_control(root, &path)),
            _ => None,
        },
        (Action::Expand | Action::Collapse, _) if whole => {
            let Kind::ComboBox(cb) = &c.kind else { return None };
            if cb.dropped == (request.action == Action::Expand) || !ia.focus_on(root, &path) {
                return None;
            }
            Some(ia.key_down(root, fonts, Key::F(4), Mods::default()))
        }
        (Action::Expand | Action::Collapse, _) if spot.part == Part::BarItem => {
            is_shown(root, &path).then(|| click(ia, root))
        }
        (Action::Increment | Action::Decrement, _) => {
            let arrows = arrows_of(root, &c.name)?;
            Some(ia.step(root, &arrows, request.action == Action::Increment))
        }
        (Action::SetValue, Some(ActionData::Value(text))) => match &c.kind {
            Kind::ComboBox(cb) if !lists::is_editable(cb) => {
                let to = cb.items.iter().position(|i| **i == **text)?;
                choose(root, ia, fonts, &path, to)
            }
            Kind::Edit(e) if e.read_only => None,
            _ => Some(ia.put_text(root, fonts, &path, text)),
        },
        (Action::SetValue, Some(ActionData::NumericValue(v))) => {
            Some(ia.put_text(root, fonts, &path, &(v.round() as i64).to_string()))
        }
        (Action::ReplaceSelectedText, Some(ActionData::Value(text))) => {
            ia.focus_on(root, &path).then(|| ia.type_over(root, fonts, text))
        }
        (Action::SetTextSelection, Some(ActionData::SetTextSelection(sel))) => {
            let at = |p: &TextPosition| Some((spots.get(&p.node)?.index, p.character_index));
            let (anchor, caret) = (at(&sel.anchor)?, at(&sel.focus)?);
            if matches!(c.kind, Kind::Console(_)) {
                let view = c.console_view(fonts);
                let buf = root.by_id_mut(spot.control)?.console_mut()?;
                buf.move_caret(&view, caret.1 as i32, caret.0 as i32);
                return Some(Vec::new());
            }
            ia.select_text(root, &path, anchor.0 + anchor.1, caret.0 + caret.1).then(Vec::new)
        }
        _ => None,
    }
}

/// The up-down control that counts in the field `buddy`.
fn arrows_of(root: &Control, buddy: &str) -> Option<Vec<usize>> {
    fn name<'a>(c: &'a Control, buddy: &str) -> Option<&'a str> {
        match &c.kind {
            Kind::UpDown(ud) if ud.buddy.as_deref() == Some(buddy) => Some(&c.name),
            _ => c.children.iter().find_map(|c| name(c, buddy)),
        }
    }
    find_path(root, name(root, buddy)?)
}

/// Chooses item `to` of the combo box at `path` as the keys do: from its open list.
fn choose(
    root: &mut Control,
    ia: &mut Interaction,
    fonts: &Fonts,
    path: &[usize],
    to: usize,
) -> Option<Vec<Event>> {
    if !ia.focus_on(root, path) {
        return None;
    }
    let mut events = Vec::new();
    let dropped = |root: &Control| {
        node(root, path).is_some_and(|c| matches!(&c.kind, Kind::ComboBox(cb) if cb.dropped))
    };
    if !dropped(root) {
        events.extend(ia.key_down(root, fonts, Key::F(4), Mods::default()));
    }
    if let Some(Kind::ComboBox(cb)) = root.by_id_mut(ia.focus()?).map(|c| &mut c.kind) {
        cb.list.drop_hot = Some(to);
    }
    events.extend(ia.key_down(root, fonts, Key::Enter, Mods::default()));
    Some(events)
}

#[cfg(test)]
mod tests;
