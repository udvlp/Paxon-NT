//! The tree of a small form, read as the adapters of the systems read it, and what is asked of
//! its controls.

use accesskit::{Action, ActionData, ActionRequest, NodeId, Role, Toggled, TreeId};

use super::*;
use crate::form::Control;
use crate::widget::*;

const PLACE: Place =
    Place { scale: Scale::ONE, inset: 0, dialog: false, modal: false, focused: true };

struct Bench {
    root: Control,
    ia: Interaction,
    fonts: Fonts,
    told: Told,
}

impl Bench {
    fn new() -> Bench {
        let mut root =
            Control::new("F", Kind::Window(Window::default()), Rect::new(0, 0, 400, 300));
        root.set_caption("Form");
        let label =
            |t: &str| Kind::Label(Label { caption: t.into(), accel: true, ..Label::default() });
        root.child("L", label("&Name:"), Rect::new(10, 12, 60, 16), |_| ());
        let edit = |text: &str| Edit { text: text.into(), ..Edit::default() };
        root.child("E", Kind::Edit(edit("DB0ABC")), Rect::new(80, 10, 120, 21), |_| ());
        root.child("PL", label("Password"), Rect::new(10, 42, 60, 16), |_| ());
        let secret = Edit { password_char: Some('*'), ..edit("geheim") };
        root.child("P", Kind::Edit(secret), Rect::new(80, 40, 120, 21), |_| ());
        root.child("N", Kind::Edit(edit("5")), Rect::new(80, 70, 40, 21), |_| ());
        let ud = UpDown { buddy: Some("N".into()), max: 9, position: 5, ..UpDown::default() };
        root.child("U", Kind::UpDown(ud), Rect::new(120, 70, 16, 21), |_| ());
        let check = CheckBox { caption: "&Beep".into(), ..CheckBox::default() };
        root.child("C", Kind::CheckBox(check), Rect::new(10, 100, 100, 17), |_| ());
        let combo = ComboBox {
            style: ComboStyle::DropDownList,
            items: vec!["one".into(), "two".into(), "three".into()],
            text: "one".into(),
            selected: Some(0),
            ..ComboBox::default()
        };
        root.child("O", Kind::ComboBox(Box::new(combo)), Rect::new(10, 130, 120, 21), |c| {
            c.hint = "Choice".into();
        });
        let items = (0..50).map(|i| format!("row {i}")).collect();
        let lb = ListBox { items, ..ListBox::default() };
        root.child("B", Kind::ListBox(lb), Rect::new(10, 160, 120, 100), |_| ());
        let console = Console { read_out: true, ..Console::new(40, 100) };
        root.child("K", Kind::Console(console), Rect::new(210, 10, 180, 100), |_| ());
        root.find_mut("K").unwrap().set_console(Some(console::Buffer::new(40, 100)));
        let ia = Interaction::new(&mut root);
        Bench { root, ia, fonts: Fonts::new(None, &[]), told: Told::default() }
    }

    fn tree(&mut self) -> Tree {
        tree(&self.root, &self.ia, &self.fonts, &PLACE, &mut self.told)
    }

    fn id(&self, name: &str) -> NodeId {
        id_of(self.root.find(name).unwrap().id(), Part::Control, 0)
    }

    fn ask(&mut self, to: NodeId, action: Action, data: Option<ActionData>) -> Option<Vec<Event>> {
        let request = ActionRequest { action, target_tree: TreeId::ROOT, target_node: to, data };
        act(&mut self.root, &mut self.ia, &self.fonts, &PLACE, &request)
    }

    fn text(&self, name: &str) -> &str {
        match &self.root.find(name).unwrap().kind {
            Kind::Edit(e) => &e.text,
            Kind::ComboBox(cb) => &cb.items[lists::selected(&**cb).unwrap()],
            _ => panic!("{name} has no text"),
        }
    }
}

fn read(t: &Tree) -> accesskit_consumer::Tree {
    accesskit_consumer::Tree::new(t.update.clone(), true)
}

fn get(t: &Tree, id: NodeId) -> &Node {
    &t.update.nodes.iter().find(|n| n.0 == id).expect("the node").1
}

/// The name and text of the control `id` as a screen reader gets them.
fn said(t: &Tree, id: NodeId) -> (String, String) {
    let tree = read(t);
    let mut todo = vec![tree.state().root()];
    while let Some(n) = todo.pop() {
        if n.locate().0 == id {
            return (n.label().unwrap_or_default(), n.value().unwrap_or_default());
        }
        todo.extend(n.children());
    }
    panic!("the node");
}

#[test]
fn fields_have_the_names_of_their_labels_and_their_text() {
    let mut b = Bench::new();
    let t = b.tree();
    assert_eq!(said(&t, b.id("E")), ("Name:".into(), "DB0ABC".into()));
    assert_eq!(said(&t, b.id("F")).0, "Form");
    assert_eq!(said(&t, b.id("O")), ("Choice".into(), "one".into()));
    assert_eq!(get(&t, b.id("C")).toggled(), Some(Toggled::False));
    let n = get(&t, b.id("N"));
    assert_eq!((n.role(), n.numeric_value()), (Role::SpinButton, Some(5.0)));
}

#[test]
fn a_password_is_nowhere_in_the_tree() {
    let mut b = Bench::new();
    let t = b.tree();
    assert_eq!(get(&t, b.id("P")).role(), Role::PasswordInput);
    assert!(!format!("{:?}", t.update).contains("geheim"));
    assert!(!said(&t, b.id("P")).1.contains('g'));
}

#[test]
fn the_focus_goes_where_it_is_asked_to() {
    let mut b = Bench::new();
    let id = b.id("P");
    assert_eq!(b.ask(id, Action::Focus, None), Some(Vec::new()));
    assert_eq!(b.tree().update.focus, id);
    // a label takes none
    let label = b.id("L");
    assert_eq!(b.ask(label, Action::Focus, None), None);
}

#[test]
fn controls_are_pressed_filled_and_counted() {
    let mut b = Bench::new();
    let (c, e, n, o) = (b.id("C"), b.id("E"), b.id("N"), b.id("O"));
    assert!(!b.ask(c, Action::Click, None).unwrap().is_empty());
    assert_eq!(get(&b.tree(), c).toggled(), Some(Toggled::True));
    let value = |s: &str| Some(ActionData::Value(s.into()));
    assert!(!b.ask(e, Action::SetValue, value("DB0XYZ")).unwrap().is_empty());
    assert_eq!(b.text("E"), "DB0XYZ");
    b.ask(n, Action::Increment, None).unwrap();
    assert_eq!(b.text("N"), "6");
    b.ask(o, Action::SetValue, value("three")).unwrap();
    assert_eq!(b.text("O"), "three");
    assert_eq!(b.ask(o, Action::SetValue, value("four")), None);
    assert_eq!(b.text("O"), "three");
}

#[test]
fn an_open_list_shows_its_items() {
    let mut b = Bench::new();
    let o = b.id("O");
    b.ask(o, Action::Expand, None).unwrap();
    let t = b.tree();
    assert_eq!(get(&t, o).is_expanded(), Some(true));
    let options = t.spots.values().filter(|s| s.part == Part::Option).count();
    assert_eq!(options, 3);
    let two = t.spots.iter().find(|(_, s)| s.part == Part::Option && s.index == 1).unwrap();
    b.ask(*two.0, Action::Click, None).unwrap();
    assert_eq!(b.text("O"), "two");
    assert_eq!(get(&b.tree(), o).is_expanded(), Some(false));
}

#[test]
fn a_row_is_chosen() {
    let mut b = Bench::new();
    let t = b.tree();
    let row = |t: &Tree| {
        *t.spots.iter().find(|(_, s)| s.part == Part::Row && s.index == 2).expect("the row").0
    };
    b.ask(row(&t), Action::Click, None).unwrap();
    let t = b.tree();
    assert_eq!(get(&t, row(&t)).is_selected(), Some(true));
    // only the rows on screen are there, but all are counted
    assert!(t.spots.values().filter(|s| s.part == Part::Row).count() < 15);
    assert_eq!(get(&t, b.id("B")).size_of_set(), Some(50));
}

#[test]
fn a_selection_is_told_and_made() {
    let mut b = Bench::new();
    let e = b.id("E");
    let run = id_of(b.root.find("E").unwrap().id(), Part::Run, 0);
    let at = |character_index| TextPosition { node: run, character_index };
    let sel = TextSelection { anchor: at(1), focus: at(3) };
    b.ask(e, Action::Focus, None).unwrap();
    b.ask(e, Action::SetTextSelection, Some(ActionData::SetTextSelection(sel))).unwrap();
    assert_eq!(get(&b.tree(), e).text_selection(), Some(&sel));
    b.ask(e, Action::ReplaceSelectedText, Some(ActionData::Value("-".into()))).unwrap();
    assert_eq!(b.text("E"), "D-ABC");
}

#[test]
fn a_console_reads_out_what_is_new() {
    let mut b = Bench::new();
    let live = |t: &Tree| -> Vec<String> {
        let lines = t.update.nodes.iter().filter(|n| n.1.live().is_some());
        lines.map(|n| n.1.value().unwrap_or_default().to_string()).collect()
    };
    let write = |b: &mut Bench, s: &str| {
        let c = b.root.find_mut("K").unwrap();
        c.console_mut().unwrap().write(s);
    };
    write(&mut b, "old\r\n");
    // what is there when the window is first looked at is not read out
    assert_eq!(live(&b.tree()), Vec::<String>::new());
    write(&mut b, "new\r\nlines\r\n");
    assert_eq!(live(&b.tree()), ["new", "lines"]);
    assert_eq!(live(&b.tree()), Vec::<String>::new());
}
