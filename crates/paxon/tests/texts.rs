//! The texts of the forms in every language: each access key is used once per dialog (per
//! page shown) and per menu level, and each text fits its control in the dialog font as Segoe
//! UI measures it (Windows) and as Selawik does (the built-in stand-in, everywhere).
//!
//! German keeps the texts of the Delphi original; what does not hold for them is listed in
//! the allow lists below, with the reason. English and French are made to pass.

use i18n::Language;
use paxon::forms::main::id as main_win;
use paxon::forms::settings;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use widgets::theme::{parse_accel, scaled_caption_width, scaled_wrap_words};
use widgets::widget::{Kind, MenuItem};
use widgets::{Control, Face, Fonts, Scale};

/// Texts taken with `tr!` while a form is built follow the language set for the process: one
/// test at a time sets it.
static LANGUAGE: Mutex<()> = Mutex::new(());

/// The fonts: Paxon.fon of the repository, the dialog font of the system.
fn fonts() -> Fonts {
    let fon = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/fonts/Paxon.fon");
    Fonts::new(Some(&fon), &[])
}

fn code(lang: Language) -> &'static str {
    lang.code()
}

/// Every form as designed in `lang`; the settings dialog as the program opens it, with all its
/// pages (the page forms and the bare dialog on their own are left out: they are checked there).
fn all_forms(lang: Language, fonts: &Fonts) -> Vec<(String, Control)> {
    let mut composed: Vec<&str> = settings::PAGES.iter().map(|(sub, _)| *sub).collect();
    composed.push(settings::id::FORM);
    let mut out: Vec<(String, Control)> = paxon::forms::ALL
        .iter()
        .filter(|(name, _)| !composed.contains(name))
        .map(|(name, build)| (name.to_string(), build(lang, fonts)))
        .collect();
    out.push((settings::id::FORM.to_string(), paxon::settings_form::compose(lang, fonts)));
    out.extend(tnc_variants(lang, fonts));
    // the device page while a TNC calibrates
    let mut calibrating = paxon::settings_form::compose(lang, fonts);
    let stop = i18n::form::devices::CALIBRATE_STOP.text_in(lang);
    paxon::controls::set_caption(&mut calibrating, paxon::forms::devices::id::CALIBRATE, stop);
    out.push((format!("{} (calibrating)", settings::id::FORM), calibrating));
    // and while the device selected is lent
    let mut lent = paxon::settings_form::compose(lang, fonts);
    let back = i18n::form::devices::TAKE_BACK.text_in(lang);
    paxon::controls::set_caption(&mut lent, paxon::forms::devices::id::LEND, back);
    out.push((format!("{} (lent)", settings::id::FORM), lent));
    out
}

/// The TNC dialog as the program shows it for an AATiS modem, a 6PACK and an SRP TNC, where
/// it changes captions and hides controls (`device_page.rs`, `TncSettings::show`).
fn tnc_variants(lang: Language, fonts: &Fonts) -> Vec<(String, Control)> {
    use i18n::form::tnc_device as t;
    use paxon::controls::set_caption;
    use paxon::forms::tnc_device::{self, id as tnc};
    /// Takes the controls named `names` out of the tree.
    fn remove(c: &mut Control, names: &[&str]) {
        c.children.retain(|child| !names.contains(&child.name.as_str()));
        for child in &mut c.children {
            remove(child, names);
        }
    }
    let mut aatis = tnc_device::build(lang, fonts);
    set_caption(&mut aatis, tnc::PORT_LABEL, t::MODEM_LABEL.text_in(lang));
    set_caption(&mut aatis, tnc::BAUD_RATE_LABEL, t::MODE_LABEL.text_in(lang));
    let kiss_only = [
        tnc::TX_TAIL_LABEL,
        tnc::TX_TAIL,
        tnc::SEND_PARAMS,
        tnc::CHECKSUM_LABEL,
        tnc::CHECKSUM,
        tnc::KISS_PAGE,
    ];
    let mut hidden = vec![tnc::KISS_PORT_LABEL, tnc::KISS_PORT, tnc::RTS_CTS];
    hidden.extend(kiss_only);
    remove(&mut aatis, &hidden);
    let mut sixpack = tnc_device::build(lang, fonts);
    set_caption(&mut sixpack, tnc::KISS_PORT_LABEL, t::TNC_NUMBER_LABEL.text_in(lang));
    remove(&mut sixpack, &kiss_only);
    let mut srp = tnc_device::build(lang, fonts);
    set_caption(&mut srp, tnc::KISS_PORT_LABEL, t::RING_PORT_LABEL.text_in(lang));
    tnc_device::without_radio(&mut srp);
    remove(&mut srp, &[tnc::SEND_PARAMS, tnc::CHECKSUM_LABEL, tnc::CHECKSUM]);
    remove(&mut srp, &[tnc::DATA_BAND_LABEL, tnc::DATA_BAND, tnc::AIR_RATE_LABEL, tnc::AIR_RATE]);
    vec![
        (format!("{} (AATiS)", tnc::FORM), aatis),
        (format!("{} (6PACK)", tnc::FORM), sixpack),
        (format!("{} (SRP)", tnc::FORM), srp),
    ]
}

/// Runs `f` with the forms of each language.
fn each_language(f: impl FnMut(Language, &Fonts, &[(String, Control)])) {
    each_language_in(&fonts(), f);
}

/// As `each_language`, with these fonts.
fn each_language_in(fonts: &Fonts, mut f: impl FnMut(Language, &Fonts, &[(String, Control)])) {
    let _lock = LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
    for lang in Language::ALL {
        i18n::set_language(lang);
        let forms = all_forms(lang, fonts);
        f(lang, fonts, &forms);
    }
    i18n::set_language(Language::German);
}

// Access keys ------------------------------------------------------------------------------------

/// The access key of a caption, upper case.
fn key(caption: &str) -> Option<char> {
    let (text, i) = parse_accel(caption);
    text.chars().nth(i?).map(|c| c.to_uppercase().next().unwrap_or(c))
}

/// An access key and where it is: the control's path and its caption.
type Entry = (char, String);

/// The access key of a control itself (tab pages count with their tab control).
fn own_key(c: &Control) -> Option<char> {
    match &c.kind {
        Kind::Label(l) if l.accel => key(&l.caption),
        Kind::Button(_) | Kind::CheckBox(_) | Kind::RadioButton(_) | Kind::GroupBox(_) => {
            key(c.caption())
        }
        _ => None,
    }
}

/// The access keys that can be seen together: one list per combination of the pages shown
/// (every page of every tab control or stack is one choice).
fn views(c: &Control, path: &str) -> Vec<Vec<Entry>> {
    let path = format!("{path}/{}", c.name);
    let entry = |k: char, c: &Control, path: &str| (k, format!("{path} {:?}", c.caption()));
    let mut own = Vec::new();
    if let Some(k) = own_key(c) {
        own.push(entry(k, c, &path));
    }
    match &c.kind {
        Kind::Tabs(_) | Kind::Stack(_) => {
            // the tabs are seen with every page; the pages one at a time
            for page in &c.children {
                if let Kind::TabPage(p) = &page.kind
                    && p.tab_visible
                    && let Some(k) = key(&p.caption)
                {
                    own.push(entry(k, page, &format!("{path}/{}", page.name)));
                }
            }
            let mut out = Vec::new();
            for page in &c.children {
                for children in page.children.iter().fold(vec![Vec::new()], |acc, child| {
                    product(&acc, &views(child, &format!("{path}/{}", page.name)))
                }) {
                    let mut v = own.clone();
                    v.extend(children);
                    out.push(v);
                }
            }
            if out.is_empty() { vec![own] } else { out }
        }
        _ => c.children.iter().fold(vec![own], |acc, child| product(&acc, &views(child, &path))),
    }
}

/// Every list of `a` joined with every list of `b`.
fn product(a: &[Vec<Entry>], b: &[Vec<Entry>]) -> Vec<Vec<Entry>> {
    a.iter()
        .flat_map(|x| {
            b.iter().map(move |y| {
                let mut v = x.clone();
                v.extend(y.iter().cloned());
                v
            })
        })
        .collect()
}

/// The keys used more than once in `entries`, each with where it is used.
fn duplicates(entries: &[Entry]) -> Vec<String> {
    let mut by_key: BTreeMap<char, Vec<&str>> = BTreeMap::new();
    for (k, at) in entries {
        by_key.entry(*k).or_default().push(at);
    }
    by_key
        .into_iter()
        .filter(|(_, at)| at.len() > 1)
        .map(|(k, at)| format!("'{k}': {}", at.join(", ")))
        .collect()
}

/// The menus of a control: of the menu bars and the bars' submenus, and the context menus.
fn menus(c: &Control, path: &str, out: &mut Vec<(String, Vec<MenuItem>)>) {
    let path = format!("{path}/{}", c.name);
    for bar in c.bars() {
        out.push((format!("{path}/{}", bar.name), bar.items.clone()));
    }
    for m in &c.menus {
        out.push((format!("{path}/{}", m.name), m.items.clone()));
    }
    for child in &c.children {
        menus(child, &path, out);
    }
}

/// The access keys of one menu level, and of each submenu below.
fn menu_levels(path: &str, items: &[MenuItem], out: &mut Vec<String>) {
    let entries: Vec<Entry> = items
        .iter()
        .filter(|i| !i.separator)
        .filter_map(|i| Some((key(&i.caption)?, format!("{path}/{} {:?}", i.name, i.caption))))
        .collect();
    out.extend(duplicates(&entries));
    for i in items {
        if let Some(sub) = &i.submenu {
            menu_levels(&format!("{path}/{}", i.name), sub, out);
        }
    }
}

/// The actions of the context menu over a mailbox list (`context_popup` of the program).
const BOX_POPUP: &[&str] = &[
    main_win::BOX_READ,
    main_win::BOX_ERASE,
    main_win::BOX_UNCHECK,
    main_win::BOX_RUN,
    main_win::COPY,
];

/// German access keys used twice, as in the Delphi original (texts kept as they are): the form
/// and the key.
const GERMAN_DUPLICATE_KEYS: &[(&str, char)] = &[
    // "&AutoBin" and "&Alle löschen" (the queue) on the first page of the wizard
    ("send_file", 'A'),
];

#[test]
fn every_access_key_is_used_once_per_dialog_and_menu_level() {
    let mut found = Vec::new();
    each_language(|lang, _fonts, forms| {
        for (name, form) in forms {
            let mut seen = std::collections::BTreeSet::new();
            for view in views(form, "") {
                seen.extend(duplicates(&view));
            }
            let mut levels = Vec::new();
            menus(form, "", &mut levels);
            let mut dup = Vec::new();
            for (path, items) in levels {
                menu_levels(&path, &items, &mut dup);
            }
            seen.extend(dup);
            // the context menu of the consoles over a mailbox list, made by the program from
            // actions of the main window
            if name == main_win::FORM {
                let entries: Vec<Entry> = BOX_POPUP
                    .iter()
                    .filter_map(|a| form.action(a))
                    .filter_map(|a| Some((key(&a.caption)?, format!("{} {:?}", a.name, a.caption))))
                    .collect();
                seen.extend(duplicates(&entries).into_iter().map(|d| format!("box menu: {d}")));
            }
            found.extend(seen.into_iter().map(|d| format!("{} {name}: {d}", code(lang))));
        }
        // the context menu of edits, made by the program
        use i18n::edit_menu as m;
        let entries: Vec<Entry> = [m::UNDO, m::CUT, m::COPY, m::PASTE, m::DELETE, m::SELECT_ALL]
            .iter()
            .filter_map(|id| Some((key(id.text_in(lang))?, id.name().to_string())))
            .collect();
        found.extend(
            duplicates(&entries).into_iter().map(|d| format!("{} edit menu: {d}", code(lang))),
        );
    });
    let allowed = GERMAN_DUPLICATE_KEYS
        .iter()
        .map(|&(form, k)| (format!("DE {form}: '{k}': "), String::new()));
    check(&found, allowed, "access keys used twice");
}

// Widths -----------------------------------------------------------------------------------------

/// Space a check box or radio button takes left of its caption (box and gap).
const BOX_AND_GAP: i32 = 13 + 4;
/// Least room between a button's caption and its edge, on each side. (Not for the "..." of the
/// small buttons beside a field.)
const BUTTON_PAD: i32 = 7;
/// The left end of a group box's caption.
const GROUP_CAPTION_X: i32 = 8;

/// The scales the texts are checked at: a scaled font has rounded advances of its own, so a text
/// can take more room than at 100 %.
const DPIS: [u32; 8] = [96, 120, 144, 168, 192, 240, 288, 384];

/// What does not fit in a control at one of [`DPIS`]: a description, or `None`.
fn overflow(c: &Control, fonts: &Fonts) -> Option<String> {
    DPIS.into_iter().find_map(|dpi| {
        let s = Scale::from_dpi(dpi);
        let face = fonts.at(s).face(&c.font.name, c.font.height, c.font.bold);
        overflow_at(c, &face, s).map(|o| format!("{o} at {} %", dpi * 100 / 96))
    })
}

fn overflow_at(c: &Control, face: &Face, s: Scale) -> Option<String> {
    let (w, h) = (c.rect.w, c.rect.h);
    let lines_fit = |text: &str, width: i32| {
        let lines = scaled_wrap_words(text, width, face, s);
        let wide = lines.iter().map(|l| scaled_caption_width(l, face, s)).max().unwrap_or(0);
        let high = lines.len() as i32 * face.scaled_height(s);
        (wide > width || high > h).then(|| format!("{wide}x{high} px in {width}x{h}"))
    };
    let one_line = |text: &str, width: i32| {
        let wide = text
            .split('\n')
            .map(|l| scaled_caption_width(l.trim_end_matches('\r'), face, s))
            .max()?;
        (wide > width).then(|| format!("{wide} px in {width}"))
    };
    match &c.kind {
        Kind::Label(l) if !l.caption.is_empty() => {
            let text = if l.accel { l.caption.clone() } else { l.caption.replace('&', "&&") };
            if l.word_wrap { lines_fit(&text, w) } else { one_line(&text, w) }
        }
        Kind::Button(b) if b.glyph.is_none() && !b.caption.is_empty() => {
            let pad = if b.caption == "..." { 0 } else { BUTTON_PAD };
            one_line(&b.caption, w - 2 * pad)
        }
        Kind::CheckBox(_) | Kind::RadioButton(_) if !c.caption().is_empty() => {
            let multiline = match &c.kind {
                Kind::CheckBox(x) => x.multiline,
                Kind::RadioButton(x) => x.multiline,
                _ => false,
            };
            let width = w - BOX_AND_GAP;
            if multiline { lines_fit(c.caption(), width) } else { one_line(c.caption(), width) }
        }
        Kind::GroupBox(g) if !g.caption.is_empty() => one_line(&g.caption, w - GROUP_CAPTION_X),
        // the headers of the columns that keep their width, 6 px each side of the caption
        Kind::ListView(lv) if lv.show_headers => lv
            .columns
            .iter()
            .filter(|col| !col.auto_size && !col.caption.is_empty())
            .find_map(|col| {
                let wide = face.scaled_text_width(&col.caption, s);
                (wide > col.width - 12)
                    .then(|| format!("column {:?}: {wide} px in {}", col.caption, col.width - 12))
            }),
        _ => None,
    }
}

/// Texts that do not fit, in `c` and below.
fn overflows(c: &Control, fonts: &Fonts, path: &str, out: &mut Vec<String>) {
    let path = format!("{path}/{}", c.name);
    if let Some(o) = overflow(c, fonts) {
        out.push(format!("{path} {:?}: {o}", c.caption()));
    }
    // (the last tab, made active, is drawn 2 px wider)
    for dpi in DPIS {
        let tabs = c.tab_rects(fonts.at(Scale::from_dpi(dpi)));
        if let Some(right) = tabs.iter().map(|(_, r)| r.right()).max()
            && right + 2 > c.rect.w
        {
            let percent = dpi * 100 / 96;
            out.push(format!("{path} (tabs): {right} px in {} at {percent} %", c.rect.w));
        }
    }
    for child in &c.children {
        overflows(child, fonts, &path, out);
    }
}

#[test]
fn every_text_fits_its_control() {
    let mut found = Vec::new();
    // in Selawik (built in, everywhere), and in Segoe UI where the system has it
    let mut sets = vec![(" (Selawik)", fonts().with_selawik())];
    if fonts().has_segoe() {
        sets.push((" (Segoe UI)", fonts()));
    }
    for (what, fonts) in &sets {
        each_language_in(fonts, |lang, fonts, forms| {
            for (name, form) in forms {
                let mut o = Vec::new();
                overflows(form, fonts, "", &mut o);
                found.extend(o.into_iter().map(|o| format!("{}{what} {name}: {o}", code(lang))));
            }
        });
    }
    assert!(found.is_empty(), "texts wider than their controls:\n  {}", found.join("\n  "));
}

/// The note of Running without a window, which the program writes, fits in its longest forms:
/// the computer's service on macOS (its data, the group, no microphone, the user's service
/// removed), and the way of a core on another computer with a long name.
#[test]
fn the_longest_notes_of_the_running_page_fit() {
    use i18n::form::remote_access as t;
    use paxon::forms::remote_access::id;
    let mut found = Vec::new();
    let mut sets = vec![(" (Selawik)", fonts().with_selawik())];
    if fonts().has_segoe() {
        sets.push((" (Segoe UI)", fonts()));
    }
    for (what, fonts) in &sets {
        each_language_in(fonts, |lang, fonts, forms| {
            let form = &forms.iter().find(|(n, _)| n == id::FORM).unwrap().1;
            let note = form.find(id::RUN_NOTE).unwrap();
            let f = |id: i18n::Id, arg: &str| i18n::format(id.text_in(lang), &[arg.into()]);
            let system = [
                f(t::RUN_SYSTEM_NOTE, "/Library/Application Support/Paxon NT"),
                f(t::RUN_SYSTEM_GROUP, "_paxon"),
                t::RUN_SYSTEM_NO_SOUND.text_in(lang).to_string(),
                t::RUN_REMOVE.text_in(lang).to_string(),
            ];
            let remote = [
                t::RUN_BACKGROUND_NOTE.text_in(lang).to_string(),
                f(t::RUN_REMOTE, "Funkraum-Keller-2"),
            ];
            for text in [system.join(" "), remote.join(" ")] {
                let mut c = note.clone();
                if let Kind::Label(l) = &mut c.kind {
                    l.caption = text;
                }
                if let Some(o) = overflow(&c, fonts) {
                    found.push(format!("{}{what}: {o}", code(lang)));
                }
            }
        });
    }
    assert!(found.is_empty(), "notes wider than their label:\n  {}", found.join("\n  "));
}

/// What Reachable from other computers and the experiments say of a core on another computer, with
/// a name as long as the program shows one, fits as the texts of this computer do.
#[test]
fn the_access_of_a_computer_with_a_long_name_fits() {
    use i18n::form::{experiments as e, remote_access as t};
    use paxon::forms::experiments;
    use paxon::forms::remote_access::id;
    let name = "Funkraum-Dachgeschoss-1";
    let mut found = Vec::new();
    let mut sets = vec![(" (Selawik)", fonts().with_selawik())];
    if fonts().has_segoe() {
        sets.push((" (Segoe UI)", fonts()));
    }
    for (what, fonts) in &sets {
        each_language_in(fonts, |lang, fonts, forms| {
            let form = |name: &str| &forms.iter().find(|(n, _)| n == name).unwrap().1;
            for text in [e::NOT_THERE, e::NOT_HERE] {
                let label = form(experiments::id::FORM).find(experiments::id::LEND_PORTS_TEXT);
                let mut c = label.unwrap().clone();
                c.set_caption(&i18n::format(text.text_in(lang), &[name.into()]));
                if let Some(o) = overflow(&c, fonts) {
                    found.push(format!("{}{what}: {o}", code(lang)));
                }
            }
            let form = form(id::FORM);
            for (control, text) in [
                (id::ONLY_HERE, t::ONLY_HERE_AT),
                (id::RELAY_NOTE, t::RELAY_NOTE_AT),
                (id::NOTE, t::NOT_HERE),
                (id::RUN_HEAD, t::RUN_HEAD_AT),
                (id::STOP_NOTE, t::STOP_NOTE_AT),
                (id::KISS.intro, t::KISS_INTRO_AT),
                (id::KISS.here, t::PROGRAMS_HERE_AT),
            ] {
                let mut c = form.find(control).unwrap().clone();
                c.set_caption(&i18n::format(text.text_in(lang), &[name.into()]));
                if let Some(o) = overflow(&c, fonts) {
                    found.push(format!("{}{what}: {o}", code(lang)));
                }
            }
        });
    }
    assert!(found.is_empty(), "texts wider than their controls:\n  {}", found.join("\n  "));
}

/// What Add another computer says of the access as it is typed fits into its note.
#[test]
fn the_notes_of_a_new_access_fit() {
    use i18n::form::core_connection as t;
    use paxon::forms::core_connection::id;
    let mut found = Vec::new();
    let mut sets = vec![(" (Selawik)", fonts().with_selawik())];
    if fonts().has_segoe() {
        sets.push((" (Segoe UI)", fonts()));
    }
    for (what, fonts) in &sets {
        each_language_in(fonts, |lang, fonts, forms| {
            let form = &forms.iter().find(|(n, _)| n == id::FORM).unwrap().1;
            for text in [
                t::NO_ADDRESS,
                t::NO_RELAY,
                t::BAD_ADDRESS,
                t::BAD_RELAY,
                t::BAD_CORE,
                t::BAD_KEY,
                t::NO_NAME,
                t::FROM_CLIPBOARD,
                t::FROM_ADDRESS,
                t::NOTE_CHANGE,
            ] {
                let mut c = form.find(id::NOTE).unwrap().clone();
                c.set_caption(text.text_in(lang));
                if let Some(o) = overflow(&c, fonts) {
                    found.push(format!("{}{what}: {o}", code(lang)));
                }
            }
        });
    }
    assert!(found.is_empty(), "notes wider than their label:\n  {}", found.join("\n  "));
}

/// What the add dialog says of each kind of device is there and to be read without scrolling.
#[test]
fn the_texts_about_the_kinds_of_device_fit() {
    use paxon::device_page::DeviceClass;
    use paxon::forms::add_device::id;
    use widgets::bitmap::Rect;
    let mut found = Vec::new();
    let mut sets = vec![(" (Selawik)", fonts().with_selawik())];
    if fonts().has_segoe() {
        sets.push((" (Segoe UI)", fonts()));
    }
    for (what, fonts) in &sets {
        each_language_in(fonts, |lang, fonts, forms| {
            let form = &forms.iter().find(|(n, _)| n == id::FORM).unwrap().1;
            for class in DeviceClass::ALL {
                let Some(about) = class.about() else {
                    assert!(matches!(class, DeviceClass::Node | DeviceClass::Addon), "{class:?}");
                    continue;
                };
                let mut c = form.find(id::ABOUT).unwrap().clone();
                c.set_text(about.text_in(lang));
                let face = c.face(fonts);
                let Kind::Edit(e) = &c.kind else { panic!("no memo") };
                assert!(!e.text.is_empty(), "{class:?}");
                let r = Rect::new(0, 0, c.rect.w, c.rect.h);
                if widgets::edit::Areas::of(r, e, &face).vbar.is_some() {
                    found.push(format!("{}{what}: {class:?}", code(lang)));
                }
            }
        });
    }
    assert!(found.is_empty(), "texts higher than their field:\n  {}", found.join("\n  "));
}

/// Fails unless each finding of `found` is allowed: it starts with the first and contains the
/// second text of an entry of `allowed`; and unless each entry still allows a finding.
fn check(found: &[String], allowed: impl IntoIterator<Item = (String, String)>, what: &str) {
    let allowed: Vec<(String, String)> = allowed.into_iter().collect();
    let ok =
        |f: &String, (start, part): &(String, String)| f.starts_with(start) && f.contains(part);
    let wrong: Vec<&str> =
        found.iter().filter(|f| !allowed.iter().any(|a| ok(f, a))).map(String::as_str).collect();
    assert!(wrong.is_empty(), "{what}:\n  {}", wrong.join("\n  "));
    let stale: Vec<&(String, String)> =
        allowed.iter().filter(|a| !found.iter().any(|f| ok(f, a))).collect();
    assert!(stale.is_empty(), "{what}: allowed German findings that are gone: {stale:?}");
}
