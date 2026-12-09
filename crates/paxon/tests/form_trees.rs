//! Snapshot of the control tree of every form: a rebuild of how the forms are put together
//! must leave the trees as they are. Per language and form two hashes are compared with the
//! checked-in list `tests/form_trees.txt`:
//!
//! - the structure: of every control its name, kind, caption, text, hint, items, tab order,
//!   tab stop, visibility and state, and the names of the tab stops in the order Tab reaches
//!   them. It does not depend on fonts and is compared everywhere.
//! - the geometry: the rectangle of every control after the layout. The layout takes heights
//!   from the font (measured: with another font the pages of the tab controls move, the row
//!   of tabs being as high as its text; widths of texts move nothing), so these hashes hold
//!   for Tahoma only: without an outline Tahoma of the usual height (Linux without
//!   `PAXON_FONTS`) they are not compared.
//!
//! `PAXON_BLESS=1 cargo test -p paxon --test form_trees` rewrites the list (needs Tahoma);
//! `PAXON_TREE_DUMP=<dir>` writes the descriptions that are hashed, one file per language and
//! form, to compare two states with a diff tool.

use i18n::Language;
use paxon::forms::settings;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use widgets::interact::tab_stops;
use widgets::widget::Kind;
use widgets::{Control, Fonts};

/// The fonts: Paxon.fon of the repository, Tahoma of the system.
fn fonts() -> Fonts {
    let fon = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/fonts/Paxon.fon");
    Fonts::new(Some(&fon), &[])
}

fn list_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/form_trees.txt")
}

/// FNV-1a, 64 bit: the same on every system, no crate needed.
fn fnv1a(text: &str) -> u64 {
    text.bytes()
        .fold(0xCBF2_9CE4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3))
}

/// A text on one line: control characters, the separator and the backslash escaped.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c if (c as u32) < 0x20 => write!(out, "\\x{:02X}", c as u32).unwrap(),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn option<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map_or_else(|| "-".to_string(), |v| v.to_string())
}

/// The items of a list box or combo box as designed.
fn items(kind: &Kind) -> &[String] {
    match kind {
        Kind::ListBox(lb) => &lb.items,
        Kind::ComboBox(cb) => &cb.items,
        _ => &[],
    }
}

/// One line per control, children indented below their parent: what does not depend on fonts
/// into `structure`, the rectangles into `geometry`.
fn describe(c: &Control, depth: usize, structure: &mut String, geometry: &mut String) {
    let indent = "  ".repeat(depth);
    let kind = c.kind.type_name();
    write!(
        structure,
        "{indent}{} {kind} caption={} text={} hint={} order={} stop={} visible={} enabled={}",
        c.name,
        quoted(c.caption()),
        quoted(c.text()),
        quoted(&c.hint),
        option(c.tab_order),
        option(c.tab_stop),
        c.visible,
        c.enabled,
    )
    .unwrap();
    for item in items(&c.kind) {
        write!(structure, " item={}", quoted(item)).unwrap();
    }
    structure.push('\n');
    let r = c.rect;
    writeln!(geometry, "{indent}{} {kind} {},{},{},{}", c.name, r.x, r.y, r.w, r.h).unwrap();
    for child in &c.children {
        describe(child, depth + 1, structure, geometry);
    }
}

/// The names from the form down to the control at `path`.
fn names(root: &Control, path: &[usize]) -> String {
    let mut out = root.name.clone();
    let mut c = root;
    for &i in path {
        c = &c.children[i];
        out.push('/');
        out.push_str(&c.name);
    }
    out
}

/// The descriptions of a form: structure (with the tab stops in order) and geometry.
fn descriptions(form: &Control) -> (String, String) {
    let (mut structure, mut geometry) = (String::new(), String::new());
    describe(form, 0, &mut structure, &mut geometry);
    structure.push_str("tab stops:\n");
    for path in tab_stops(form) {
        writeln!(structure, "  {}", names(form, &path)).unwrap();
    }
    (structure, geometry)
}

/// Every form as designed, and the settings dialog with each of its pages (`settings-N`, as
/// the reference images are named).
fn all_forms(lang: Language, fonts: &Fonts) -> Vec<(String, Control)> {
    let mut out: Vec<(String, Control)> = paxon::forms::ALL
        .iter()
        .map(|(name, build)| (name.to_string(), build(lang, fonts)))
        .collect();
    for (page, (sub, _)) in settings::PAGES.iter().enumerate() {
        let mut form = settings::build(lang, fonts);
        let sub = paxon::forms::by_name(sub).unwrap_or_else(|| panic!("no form {sub}"));
        assert!(settings::embed_page(&mut form, page, sub(lang, fonts), fonts));
        out.push((format!("{}-{page}", settings::id::FORM), form));
    }
    out
}

fn code(lang: Language) -> &'static str {
    match lang {
        Language::German => "DE",
        Language::English => "EN",
        Language::French => "FR",
    }
}

/// The height of Tahoma 8 the geometry is recorded with.
const TAHOMA_HEIGHT: i32 = 13;

const HEADER: &str = "\
# Hashes of the control trees of the forms (crates/paxon/tests/form_trees.rs).
# Rewritten by: PAXON_BLESS=1 cargo test -p paxon --test form_trees
# language/form structure geometry
";

/// `language/form` → (structure, geometry) of the list.
fn read_list(text: &str) -> BTreeMap<String, (String, String)> {
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let mut parts = l.split_whitespace();
            let mut next = || parts.next().unwrap_or_else(|| panic!("form_trees.txt: {l:?}"));
            (next().to_string(), (next().to_string(), next().to_string()))
        })
        .collect()
}

#[test]
fn the_control_trees_are_the_recorded_ones() {
    let fonts = fonts();
    let face = fonts.face("Tahoma", -11, false);
    let tahoma = matches!(face, widgets::Face::Outline(..)) && face.height() == TAHOMA_HEIGHT;
    let dump = std::env::var_os("PAXON_TREE_DUMP").map(PathBuf::from);
    if let Some(dir) = &dump {
        std::fs::create_dir_all(dir).unwrap();
    }
    let mut now = BTreeMap::new();
    for lang in Language::ALL {
        // texts taken with `tr!` while a form is built follow the language set
        i18n::set_language(lang);
        for (name, form) in all_forms(lang, &fonts) {
            let (structure, geometry) = descriptions(&form);
            let key = format!("{}/{name}", code(lang));
            if let Some(dir) = &dump {
                let text = format!("{structure}geometry:\n{geometry}");
                std::fs::write(dir.join(format!("{}-{name}.txt", code(lang))), text).unwrap();
            }
            let hashes =
                (format!("{:016x}", fnv1a(&structure)), format!("{:016x}", fnv1a(&geometry)));
            assert!(now.insert(key.clone(), hashes).is_none(), "{key} twice");
        }
    }
    i18n::set_language(Language::German);

    if std::env::var_os("PAXON_BLESS").is_some() {
        assert!(tahoma, "the geometry is recorded with Tahoma; none found");
        let mut text = HEADER.to_string();
        for (key, (structure, geometry)) in &now {
            writeln!(text, "{key} {structure} {geometry}").unwrap();
        }
        std::fs::write(list_file(), text).unwrap();
        return;
    }

    let text = std::fs::read_to_string(list_file()).expect("tests/form_trees.txt");
    let recorded = read_list(&text);
    if !tahoma {
        eprintln!("no Tahoma: the geometry of the forms is not compared");
    }
    let mut wrong = Vec::new();
    for (key, (structure, geometry)) in &now {
        match recorded.get(key) {
            None => wrong.push(format!("{key}: not in the list")),
            Some((s, g)) => {
                if s != structure {
                    wrong.push(format!("{key}: structure {structure}, recorded {s}"));
                }
                if tahoma && g != geometry {
                    wrong.push(format!("{key}: geometry {geometry}, recorded {g}"));
                }
            }
        }
    }
    for key in recorded.keys().filter(|k| !now.contains_key(*k)) {
        wrong.push(format!("{key}: in the list, but no such form"));
    }
    assert!(
        wrong.is_empty(),
        "the control trees differ from tests/form_trees.txt:\n  {}\n\
         PAXON_TREE_DUMP=<dir> writes the descriptions (compare with those of the state before); \
         if the change is meant, PAXON_BLESS=1 records it.",
        wrong.join("\n  ")
    );
}

#[test]
fn the_hash_and_the_quoting_are_fixed() {
    // FNV-1a test vectors
    assert_eq!(fnv1a(""), 0xCBF2_9CE4_8422_2325);
    assert_eq!(fnv1a("a"), 0xAF63_DC4C_8601_EC8C);
    assert_eq!(fnv1a("foobar"), 0x8594_4171_F739_67E8);
    assert_eq!(quoted("a \"b\"\\\r\n"), "\"a \\\"b\\\"\\\\\\x0D\\x0A\"");
    let list = read_list("# c\n\nDE/a 01 02\nFR/b 03 04\n");
    assert_eq!(list["DE/a"], ("01".to_string(), "02".to_string()));
    assert_eq!(list.len(), 2);
}
