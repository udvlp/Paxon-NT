//! What screen readers are told of the forms: the tree of each is whole, and every control that
//! takes the focus has a name.

use std::collections::HashSet;
use std::path::Path;

use accesskit::{NodeId, Role};
use i18n::Language;
use paxon::forms::{ALL, settings, stations};
use widgets::access::{Place, Told, tree};
use widgets::interact::Interaction;
use widgets::scale::Scale;
use widgets::widget::Kind;
use widgets::{Control, Fonts};

/// Shows page `n` of all controls with pages; whether one has so many.
fn turn(c: &mut Control, n: usize) -> bool {
    let pages = c.children.len();
    let mut more = false;
    match &mut c.kind {
        Kind::Tabs(t) if n < pages => {
            t.active_page = c.children[n].name.clone();
            more = true;
        }
        Kind::Stack(s) if n < pages => {
            s.page_index = n as _;
            more = true;
        }
        _ => {}
    }
    for ch in &mut c.children {
        more |= turn(ch, n);
    }
    more
}

fn check(name: &str, root: &mut Control, fonts: &Fonts, nameless: &mut Vec<String>) {
    let ia = Interaction::new(root);
    let place = Place { scale: Scale::ONE, inset: 0, dialog: true, modal: true, focused: true };
    let t = tree(root, &ia, fonts, &place, &mut Told::default());
    let ids: HashSet<NodeId> = t.update.nodes.iter().map(|n| n.0).collect();
    assert_eq!(ids.len(), t.update.nodes.len(), "{name}: a number twice");
    let mut children = HashSet::new();
    for (_, n) in &t.update.nodes {
        for c in n.children() {
            assert!(ids.contains(c), "{name}: a child that is not there");
            assert!(children.insert(*c), "{name}: a child of two");
        }
    }
    // all but the root are somewhere
    assert_eq!(children.len() + 1, ids.len(), "{name}: a node without a parent");
    for (id, n) in &t.update.nodes {
        let named = n.label().is_some_and(|l| l.chars().any(char::is_alphanumeric));
        let focusable = n.supports_action(accesskit::Action::Focus)
            || matches!(n.role(), Role::Button | Role::DefaultButton | Role::MenuItem);
        if focusable && !named {
            let of = t.spots[id].control;
            let c = root.by_id(of).unwrap();
            nameless.push(format!("{name}: {} {:?}", c.name, n.role()));
        }
    }
    // the adapters take it
    accesskit_consumer::Tree::new(t.update, true);
}

#[test]
fn every_form_can_be_read() {
    let fon = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/fonts/Paxon.fon");
    let fonts = Fonts::new(Some(&fon), &[]).with_selawik();
    let mut nameless = Vec::new();
    for lang in [Language::German, Language::English] {
        let mut forms: Vec<(String, Control)> =
            ALL.iter().map(|(n, build)| (n.to_string(), build(lang, &fonts))).collect();
        forms.push((settings::id::FORM.into(), paxon::settings_form::compose(lang, &fonts)));
        forms.push((stations::id::FORM.into(), stations::compose(lang, &fonts)));
        for (name, mut root) in forms {
            check(&name, &mut root, &fonts, &mut nameless);
            let mut n = 0;
            while turn(&mut root, n) {
                check(&name, &mut root, &fonts, &mut nameless);
                n += 1;
            }
        }
    }
    nameless.sort();
    nameless.dedup();
    assert!(nameless.is_empty(), "without a name:\n{}", nameless.join("\n"));
}
