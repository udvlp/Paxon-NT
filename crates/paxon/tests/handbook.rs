//! The handbook (`handbook/`, on paxon.app) against the program: the names of controls and the
//! menu paths it prints bold are the program's in that language, every page is there in every
//! language with the same structure, its links and pictures exist, the parts for users of the
//! terminal alone name nothing they never meet, its remote commands are the program's, every kind
//! of device has its page and no experiment one, the pages the program opens (F1) exist, and every picture is drawn.
//!
//! German and English are written together. The other languages are translated from the German
//! page, `translated.txt` has the hash of the page each was made from: one whose German page
//! changed since is listed (`--nocapture`) and need not have its structure, until it is made
//! again and `PAXON_TRANSLATED=fr/kiss,nl` (pages or whole languages) records it.
//! `PAXON_HANDBOOK_LANG=fr` checks one language alone.
//!
//! Needs the feature `scenes` (`cargo test -p paxon --release --features scenes --test handbook`;
//! in a build of the whole workspace `paxon-dev` turns it on).

use i18n::Language;
use paxon::device_page::DeviceClass;
use paxon::handbook::{HELP, WITHOUT, page_of};
use paxon::scenes;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use widgets::Scale;
use widgets::widget::MenuItem;

/// The languages written together; the others are translations.
const WRITTEN: [&str; 2] = ["de", "en"];

fn languages() -> Vec<Language> {
    let only = std::env::var("PAXON_HANDBOOK_LANG").ok();
    let all = Language::ALL.into_iter();
    all.filter(|l| only.as_ref().is_none_or(|o| *o == code(*l))).collect()
}

fn codes() -> Vec<String> {
    languages().into_iter().map(code).collect()
}

/// What a user of the terminal alone never meets, by language (whole words).
const REMOTE_WORDS: [(&str, &[&str]); 7] = [
    ("de", &["Core", "paxon-core", "Relay", "Dienst", "PaxNet"]),
    ("en", &["core", "paxon-core", "relay", "service", "PaxNet"]),
    ("fr", &["core", "Core", "paxon-core", "relais", "service", "PaxNet"]),
    ("es", &["core", "Core", "paxon-core", "relé", "servicio", "PaxNet"]),
    ("it", &["core", "Core", "paxon-core", "relay", "servizio", "PaxNet"]),
    ("pt", &["core", "Core", "paxon-core", "relay", "serviço", "PaxNet"]),
    ("nl", &["core", "Core", "paxon-core", "relay", "dienst", "PaxNet"]),
];

/// What the table of the remote commands says for on and off.
const ON_OFF: [(&str, &str, &str); 7] = [
    ("de", "an", "aus"),
    ("en", "on", "off"),
    ("fr", "activé", "désactivé"),
    ("es", "activado", "desactivado"),
    ("it", "attivo", "inattivo"),
    ("pt", "ativo", "inativo"),
    ("nl", "aan", "uit"),
];

/// The page to look things up in lists the options of the program without a window too.
const NAMES_ALL: &str = "reference";

/// The kinds of boxes (`::: tip`) the website knows.
const BOXES: [&str; 4] = ["tip", "warning", "more", "since"];

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../handbook")
}

fn code(lang: Language) -> String {
    lang.code().to_lowercase()
}

/// A page of the table of contents; `optional`: of a part not everybody needs.
struct Entry {
    id: String,
    optional: bool,
}

fn contents() -> (serde_json::Value, Vec<Entry>) {
    let text = std::fs::read_to_string(folder().join("toc.json")).unwrap();
    let toc: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut pages = Vec::new();
    for part in toc["parts"].as_array().unwrap() {
        for page in part["pages"].as_array().unwrap() {
            pages.push(Entry {
                id: page["id"].as_str().unwrap().to_string(),
                optional: part["optional"].as_bool().unwrap_or(false),
            });
        }
    }
    (toc, pages)
}

/// A page as the tests need it.
#[derive(Default)]
struct Page {
    /// The text without code: neither blocks nor `code` in a line.
    text: String,
    anchors: Vec<String>,
    /// Headings, pictures and boxes in their order.
    structure: Vec<String>,
    /// The targets of links and pictures.
    targets: Vec<String>,
}

fn read(lang: &str, id: &str) -> Page {
    let file = folder().join(lang).join(format!("{id}.md"));
    let source =
        std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    assert!(!source.contains('\r'), "{lang}/{id}: CR");
    typography(lang, id, &source);
    let mut page = Page::default();
    let mut code = false;
    for line in source.lines() {
        if line.trim_start().starts_with("```") {
            code = !code;
            continue;
        }
        if code {
            continue;
        }
        if line.starts_with('#') {
            let level = line.chars().take_while(|c| *c == '#').count();
            let anchor = line
                .rsplit_once("{#")
                .and_then(|(_, a)| a.strip_suffix('}'))
                .unwrap_or_else(|| panic!("{lang}/{id}: no anchor: {line}"));
            assert!(level > 1, "{lang}/{id}: the title is in toc.json: {line}");
            page.anchors.push(anchor.to_string());
            page.structure.push(format!("{level} #{anchor}"));
        }
        if let Some(kind) = line.strip_prefix(":::").map(str::trim).filter(|k| !k.is_empty()) {
            let kind = kind.split(' ').next().unwrap();
            assert!(BOXES.contains(&kind), "{lang}/{id}: unknown box: {line}");
            page.structure.push(format!("box {kind}"));
        }
        let mut in_code = false;
        for part in line.split('`') {
            if !in_code {
                page.text.push_str(part);
            }
            in_code = !in_code;
        }
        page.text.push('\n');
    }
    assert!(!code, "{lang}/{id}: a code block without its end");
    // [text](target) and ![caption](target)
    for (at, _) in page.text.match_indices("](") {
        let target = page.text[at + 2..].split(')').next().unwrap().to_string();
        let start = page.text[..at].rfind('[').unwrap();
        if page.text[..start].ends_with('!') {
            assert!(at > start + 1, "{lang}/{id}: {target} without a caption");
            page.structure.push(target.clone());
        }
        page.targets.push(target);
    }
    page
}

/// Quotation marks are guillemets, »...« in German and English, «...» in the others; French has
/// a non-breaking space inside them and before `: ; ? !`.
fn typography(lang: &str, id: &str, source: &str) {
    let (open, close) = if WRITTEN.contains(&lang) { ('»', '«') } else { ('«', '»') };
    let marks = source.chars().filter(|c| "»«„“”".contains(*c));
    for (i, c) in marks.enumerate() {
        let wanted = if i % 2 == 0 { open } else { close };
        assert_eq!(c, wanted, "{lang}/{id}: quotation mark {}: {open}...{close}", i + 1);
    }
    assert_eq!(source.matches(open).count(), source.matches(close).count(), "{lang}/{id}: {open}");
    if lang != "fr" {
        return;
    }
    let mut block = false;
    for line in source.lines() {
        if line.trim_start().starts_with("```") {
            block = !block;
        }
        if block || line.trim_start().starts_with(':') {
            continue;
        }
        // (code counts as a letter, a target of a link as nothing)
        let text: String = line.split('`').step_by(2).collect::<Vec<_>>().join("x");
        let text: Vec<char> = text.chars().collect();
        for (i, c) in text.iter().enumerate() {
            let before = i.checked_sub(1).map_or(' ', |b| text[b]);
            let after = text.get(i + 1).copied().unwrap_or(' ');
            let ends = after.is_whitespace() || "*|)]".contains(after);
            let right = match c {
                ':' | ';' | '?' | '!' if ends => before == '\u{a0}',
                '»' => before == '\u{a0}',
                '«' => after == '\u{a0}',
                _ => true,
            };
            assert!(right, "{lang}/{id}: a non-breaking space at {c}: {line}");
        }
    }
}

/// The hash of a page as `translated.txt` has it (FNV-1a).
fn hash(lang: &str, id: &str) -> String {
    let bytes = std::fs::read(folder().join(lang).join(format!("{id}.md"))).unwrap();
    let step = |h: u64, b: &u8| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
    format!("{:016x}", bytes.iter().fold(0xcbf2_9ce4_8422_2325, step))
}

/// The German pages the translations were made from: `fr/kiss` and the hash of `de/kiss.md`.
fn translated() -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(folder().join("translated.txt")).unwrap_or_default();
    let line = |l: &str| l.split_once(' ').map(|(page, hash)| (page.into(), hash.into()));
    text.lines().filter_map(line).collect()
}

/// Whether the page has all the German one has now.
fn is_current(lang: &str, id: &str) -> bool {
    WRITTEN.contains(&lang) || translated().get(&format!("{lang}/{id}")) == Some(&hash("de", id))
}

/// The name of a control as the handbook writes it: without access key, "...", colon, arrow
/// and an explanation in brackets.
fn plain(name: &str) -> String {
    let name = name.replace("&&", "\0").replace('&', "").replace('\0', "&");
    // (the arrows of "< Back" and "Next >")
    let mut name = name.trim_matches([' ', '<', '>', ':']);
    if let Some((before, _)) = name.split_once(" (").filter(|_| name.ends_with(')')) {
        name = before;
    }
    name.trim_end_matches(['.', '…', ':', '›', '‹', ' ']).to_string()
}

/// The names a text of the program stands for: itself, and what a colon explains
/// ("Search ways for FIND: port [digipeaters]", "Horizon (1/10 s): destinations ...").
fn names(text: &str) -> impl Iterator<Item = String> {
    // (French has a non-breaking space before the colon)
    let text = text.replace('\u{a0}', " ");
    let explained = text
        .split_once(": ")
        .filter(|(name, form)| form.contains('[') || name.trim_end().ends_with(')'));
    let explained = explained.map(|(name, _)| plain(name));
    [Some(plain(&text)), explained].into_iter().flatten()
}

/// What is printed bold, line breaks in it as spaces.
fn bold(text: &str) -> Vec<String> {
    let parts: Vec<&str> = text.split("**").collect();
    assert!(parts.len() % 2 == 1, "** without its end");
    parts
        .iter()
        .skip(1)
        .step_by(2)
        .map(|b| b.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

fn submenu(items: &[MenuItem], caption: &str) -> Option<Option<Vec<MenuItem>>> {
    items.iter().find(|i| plain(&i.caption) == caption).map(|i| i.submenu.clone())
}

/// Walks the menu path `path` as far as it is in the menus; what follows is a page or a control
/// of the window it opens. The first part that is not there: the error.
fn walk(menus: &[MenuItem], path: &[String]) -> Result<(), String> {
    let mut items = menus.to_vec();
    for part in path {
        match submenu(&items, part) {
            Some(Some(sub)) => items = sub,
            Some(None) => return Ok(()),
            None => return Err(part.clone()),
        }
    }
    Ok(())
}

#[test]
fn names_and_menu_paths_are_the_programs() {
    let fonts = scenes::fonts();
    let mut wrong = Vec::new();
    for lang in languages() {
        let names: BTreeSet<String> =
            i18n::Id::all().flat_map(|id| names(id.text_in(lang))).collect();
        let mut menus = Vec::new();
        paxon::forms::main::build(lang, &fonts).for_each_item_mut(&mut |i| {
            if i.submenu.is_some() {
                menus.push(i.clone());
            }
        });
        let ids = contents().1.into_iter().map(|p| p.id).chain(["index".to_string()]);
        for id in ids {
            for b in bold(&read(&code(lang), &id).text) {
                let path: Vec<String> = b.split(" › ").map(plain).collect();
                for part in &path {
                    if !names.contains(part) {
                        wrong.push(format!("{}/{id}: no name of the program: {part}", code(lang)));
                    }
                }
                if path.len() > 1
                    && let Err(part) = walk(&menus, &path)
                {
                    wrong.push(format!("{}/{id}: {b}: no menu item {part}", code(lang)));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn every_page_is_there_in_every_language_with_the_same_structure() {
    let (toc, pages) = contents();
    let mut slugs = BTreeSet::new();
    let mut check = |entry: &serde_json::Value, id: &str, slug: bool| {
        for lang in codes() {
            let e = &entry[&lang];
            for key in ["title", "description"] {
                assert!(e[key].as_str().is_some_and(|t| !t.is_empty()), "{lang}/{id}: no {key}");
            }
            if slug {
                let s = e["slug"].as_str().unwrap_or_else(|| panic!("{lang}/{id}: no slug"));
                let fits = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
                assert!(!s.is_empty() && s.chars().all(fits), "{lang}/{id}: {s}");
                assert!(slugs.insert(format!("{lang}/{s}")), "{lang}/{s} twice");
            }
        }
    };
    check(&toc["index"], "index", false);
    let mut ids = BTreeSet::from(["index".to_string()]);
    for part in toc["parts"].as_array().unwrap() {
        for lang in codes() {
            assert!(part[&lang].is_string(), "{}: no {lang}", part["id"]);
        }
        for page in part["pages"].as_array().unwrap() {
            let id = page["id"].as_str().unwrap();
            check(page, id, true);
            assert!(ids.insert(id.to_string()), "{id} twice");
        }
    }
    assert_eq!(ids.len(), pages.len() + 1);
    for lang in codes() {
        let files: BTreeSet<String> = std::fs::read_dir(folder().join(&lang))
            .unwrap()
            .map(|f| f.unwrap().path().file_stem().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(files, ids, "{lang}: pages and toc.json");
    }
    record(&ids);
    for id in &ids {
        let de = read("de", id);
        let anchors: BTreeSet<&String> = de.anchors.iter().collect();
        assert_eq!(anchors.len(), de.anchors.len(), "{id}: an anchor twice");
        for lang in codes() {
            if is_current(&lang, id) {
                assert_eq!(de.structure, read(&lang, id).structure, "{id}: de and {lang} differ");
            } else {
                println!("{lang}/{id}: the German page changed since the translation");
            }
        }
    }
    let translated: BTreeSet<String> = translated().into_keys().collect();
    let langs = Language::ALL.map(code).into_iter().filter(|l| !WRITTEN.contains(&l.as_str()));
    let wanted: BTreeSet<String> =
        langs.flat_map(|l| ids.iter().map(move |id| format!("{l}/{id}"))).collect();
    if std::env::var_os("PAXON_HANDBOOK_LANG").is_none() {
        assert_eq!(translated, wanted, "translated.txt (PAXON_TRANSLATED)");
    }
}

/// `PAXON_TRANSLATED=fr/kiss,nl`: these translations are of the German pages of now.
fn record(ids: &BTreeSet<String>) {
    let Ok(done) = std::env::var("PAXON_TRANSLATED") else { return };
    let mut all = translated();
    for done in done.split(',') {
        let (lang, page) = done.split_once('/').map_or((done, None), |(l, p)| (l, Some(p)));
        let known = !WRITTEN.contains(&lang) && Language::from_code(lang).is_some();
        assert!(known && page.is_none_or(|p| ids.contains(p)), "PAXON_TRANSLATED: {done}");
        for id in ids.iter().filter(|id| page.is_none_or(|p| p == *id)) {
            all.insert(format!("{lang}/{id}"), hash("de", id));
        }
    }
    let text: String = all.iter().map(|(page, hash)| format!("{page} {hash}\n")).collect();
    std::fs::write(folder().join("translated.txt"), text).unwrap();
}

#[test]
fn links_and_pictures_exist() {
    let ids: Vec<String> =
        contents().1.into_iter().map(|p| p.id).chain(["index".to_string()]).collect();
    let drawings = drawings();
    let (mut used, mut drawn) = (BTreeSet::new(), BTreeSet::new());
    for lang in codes() {
        let pages: BTreeMap<&String, Page> = ids.iter().map(|id| (id, read(&lang, id))).collect();
        for (id, page) in &pages {
            for target in &page.targets {
                // "#marks": with the numbers of its areas
                if let Some(scene) = target.strip_prefix("scene:") {
                    let scene = scene.strip_suffix("#marks").unwrap_or(scene);
                    let there = scenes::ALL.iter().any(|s| s.id == scene);
                    assert!(there, "{lang}/{id}: no scene {scene}");
                    used.insert(scene.to_string());
                } else if let Some(drawing) = target.strip_prefix("drawing:") {
                    assert!(drawings.contains(drawing), "{lang}/{id}: no drawing {drawing}");
                    drawn.insert(drawing.to_string());
                } else if let Some(to) = target.strip_prefix("page:") {
                    let (to, anchor) = to.split_once('#').unwrap_or((to, ""));
                    let there = pages.get(&to.to_string()).is_some_and(|p| {
                        anchor.is_empty() || p.anchors.iter().any(|a| a == anchor)
                    });
                    assert!(there, "{lang}/{id}: no page {target}");
                } else {
                    assert!(target.starts_with("https://"), "{lang}/{id}: {target}");
                }
            }
        }
    }
    let all: BTreeSet<String> = scenes::ALL.iter().map(|s| s.id.to_string()).collect();
    assert_eq!(used, all, "scenes on the pages and those drawn");
    assert_eq!(drawn, drawings, "drawings on the pages and those there");
}

/// The drawings (`drawings/<id>.svg`): their texts are `{{key}}`, in every language in
/// `labels.json`.
fn drawings() -> BTreeSet<String> {
    let folder = folder().join("drawings");
    let labels = std::fs::read_to_string(folder.join("labels.json")).unwrap();
    let labels: serde_json::Value = serde_json::from_str(&labels).unwrap();
    let mut ids = BTreeSet::new();
    for file in std::fs::read_dir(&folder).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_none_or(|e| e != "svg") {
            continue;
        }
        let id = path.file_stem().unwrap().to_string_lossy().into_owned();
        let svg = std::fs::read_to_string(&path).unwrap();
        assert!(!svg.contains('\r'), "{id}: CR");
        let keys: BTreeSet<&str> =
            svg.split("{{").skip(1).map(|k| k.split("}}").next().unwrap()).collect();
        for lang in codes() {
            let texts = labels[&id][&lang]
                .as_object()
                .unwrap_or_else(|| panic!("labels.json: no {id} in {lang}"));
            let there: BTreeSet<&str> = texts.keys().map(String::as_str).collect();
            assert_eq!(keys, there, "{id}: the keys of the drawing and its texts in {lang}");
        }
        ids.insert(id);
    }
    let named: BTreeSet<String> = labels.as_object().unwrap().keys().cloned().collect();
    assert_eq!(named, ids, "labels.json and the drawings");
    ids
}

#[test]
fn the_remote_commands_are_the_programs() {
    let commands = config::default_remote_commands();
    for (lang, on, off) in ON_OFF {
        if !codes().iter().any(|l| l == lang) {
            continue;
        }
        let file = folder().join(lang).join("remote-commands.md");
        let source = std::fs::read_to_string(file).unwrap();
        // | `//name Anna` | `//n` | effect | on |
        let mut listed = BTreeMap::new();
        for line in source.lines().filter(|l| l.starts_with("| `//")) {
            let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
            let word = |cell: &str| {
                cell.trim_matches('`').split(' ').next().unwrap().trim_matches('/').to_string()
            };
            let name = word(cells[0]);
            assert!(name.starts_with(&word(cells[1])), "{lang}: {line}");
            let state = *cells.last().unwrap();
            assert!(state == on || state == off, "{lang}: {line}");
            assert!(listed.insert(name, state == on).is_none(), "{lang}: twice: {line}");
        }
        assert_eq!(listed, commands, "{lang}");
    }
}

#[test]
fn the_parts_for_the_terminal_do_not_name_what_comes_later() {
    for (lang, words) in REMOTE_WORDS {
        if !codes().iter().any(|l| l == lang) {
            continue;
        }
        let pages = contents().1.into_iter().filter(|p| !p.optional).map(|p| p.id);
        let pages = pages.filter(|id| id != NAMES_ALL);
        for id in pages.chain(["index".to_string()]) {
            let text = read(lang, &id).text;
            for word in text.split(|c: char| !c.is_alphanumeric() && c != '-') {
                assert!(!words.contains(&word), "{lang}/{id}: {word}");
            }
        }
    }
}

/// F1 has a page for every form, or the form is among those without; the pages and anchors
/// the program opens are in the handbook, and the pages of a form's tabs in the form.
#[test]
fn the_pages_the_program_opens_exist() {
    let fonts = scenes::fonts();
    for (form, build) in paxon::forms::ALL {
        let rows: Vec<_> = HELP.iter().filter(|(f, ..)| f == form).collect();
        assert_ne!(rows.is_empty(), !WITHOUT.contains(form), "{form}: HELP or WITHOUT");
        let root = if *form == paxon::forms::settings::id::FORM {
            paxon::settings_form::compose(Language::German, &fonts)
        } else {
            build(Language::German, &fonts)
        };
        for (_, tab, _) in rows {
            assert!(tab.is_empty() || root.find(tab).is_some(), "{form}: no page {tab}");
        }
    }
    let kinds = DeviceClass::ALL.into_iter().filter_map(page_of);
    let pages = HELP.iter().map(|(.., page)| *page).chain(kinds);
    let start =
        [paxon::handbook::START, paxon::handbook::START_SERVICE, paxon::handbook::START_VERSION];
    for page in pages.chain(start) {
        for lang in codes() {
            assert_exists(&lang, page);
        }
    }
}

/// That the handbook has `page` with its anchor (a translation the German page has left behind
/// opens at its top).
fn assert_exists(lang: &str, page: &str) {
    let (id, anchor) = page.split_once('#').unwrap_or((page, ""));
    let anchor = if is_current(lang, id) { anchor } else { "" };
    let there = read(lang, id).anchors;
    assert!(anchor.is_empty() || there.iter().any(|a| a == anchor), "{lang}: no {page}");
}

/// The READMEs leave the details to the handbook: their links lead to pages there are, in the
/// README's language.
#[test]
fn the_links_of_the_readmes_exist() {
    for (file, lang) in [("README.md", "en"), ("README.de.md", "de")] {
        let text = std::fs::read_to_string(folder().join("..").join(file)).unwrap();
        let links: Vec<_> = text.split("https://paxon.app/hb/").skip(1).collect();
        assert!(links.len() > 30, "{file}: {} links", links.len());
        for link in links {
            let link = link.split(')').next().unwrap();
            let page = link.strip_prefix(lang).and_then(|l| l.strip_prefix('/'));
            assert_exists(lang, page.unwrap_or_else(|| panic!("{file}: {link}")));
        }
    }
}

/// Every kind of device has a page of its own among the devices, which says how to add it by
/// the name in the list, what hardware or programs suit it and what to do when it does not
/// work; the overview leads there.
#[test]
fn every_kind_of_device_has_its_page() {
    let (toc, _) = contents();
    let part = toc["parts"].as_array().unwrap().iter().find(|p| p["id"] == "devices").unwrap();
    let there: BTreeSet<&str> =
        part["pages"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap()).collect();
    let mut pages = BTreeSet::new();
    for class in DeviceClass::ALL {
        let Some(id) = page_of(class) else { continue };
        assert!(pages.insert(id), "{id}: a page for two kinds of devices");
        assert!(there.contains(id), "toc.json: {id} is not among the devices");
        for language in languages() {
            let lang = code(language);
            let page = read(&lang, id);
            for anchor in ["hardware", "needs", "setup", "trouble"] {
                assert!(page.anchors.iter().any(|a| a == anchor), "{lang}/{id}: no {anchor}");
            }
            let source = std::fs::read_to_string(folder().join(&lang).join(format!("{id}.md")));
            let name = match class {
                DeviceClass::AxudpUsers => i18n::device::AXUDP_USERS.text_in(language),
                DeviceClass::Kiss => i18n::device::KISS_SERIAL.text_in(language),
                DeviceClass::Direwolf => i18n::device::KISS_TCP.text_in(language),
                _ => class.name(),
            };
            let name = format!("`{name}`");
            assert!(source.unwrap().contains(&name), "{lang}/{id}: no {name}");
            let to = format!("page:{id}");
            let overview = read(&lang, "choose-device");
            assert!(overview.targets.contains(&to), "{lang}/choose-device: no link to {id}");
        }
    }
}

/// The experiments are not described, only their dialog (`reference#experiments`): no page prints
/// the name of one, of a control it brings or of its kind of device.
#[test]
fn no_experiment_is_described() {
    use i18n::form::{devices, experiments};
    let (_, entries) = contents();
    for language in languages() {
        let lang = code(language);
        for id in entries.iter().map(|e| &e.id) {
            let page = read(&lang, id);
            let source = std::fs::read_to_string(folder().join(&lang).join(format!("{id}.md")));
            let source = source.unwrap();
            for experiment in config::Experiment::ALL {
                let (names, device) = match experiment {
                    config::Experiment::LendPorts => (
                        [experiments::LEND_PORTS, devices::LEND, devices::TAKE_BACK],
                        i18n::device::PAXON,
                    ),
                };
                for name in names.map(|n| plain(n.text_in(language))) {
                    assert!(!bold(&page.text).contains(&name), "{lang}/{id}: {name}");
                }
                let device = format!("`{}`", device.text_in(language));
                assert!(!source.contains(&device), "{lang}/{id}: {device}");
            }
        }
    }
}

#[test]
fn every_picture_is_drawn() {
    let fonts = scenes::fonts();
    for lang in languages() {
        for scene in &scenes::ALL {
            let p = scene.draw(lang, &fonts, Scale::whole(1));
            let what = format!("{}/{}", code(lang), scene.id);
            assert!(!p.title.is_empty(), "{what}: no title");
            let colours: BTreeSet<u32> = p.bitmap.pixels().iter().copied().collect();
            assert!(p.bitmap.width() > 100 && colours.len() > 10, "{what}: empty");
            for (i, m) in p.marks.iter().enumerate() {
                assert_eq!(m.number as usize, i + 1, "{what}: numbers of the marks");
                let inside = |v: f32| (0.0..=100.0).contains(&v);
                assert!(inside(m.x) && inside(m.y), "{what}: mark {} outside", m.number);
            }
        }
    }
}
