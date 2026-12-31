//! The modules of the library build on each other in one direction.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The sources below `dir`, without the files of tests.
fn sources(dir: &Path, out: &mut Vec<(String, String)>, module: Option<&str>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let stem = path.file_stem().unwrap().to_str().unwrap().to_string();
        let module = module.unwrap_or(&stem);
        if path.is_dir() {
            sources(&path, out, Some(module));
        } else if path.extension().is_some_and(|e| e == "rs") && stem != "tests" && stem != "lib" {
            out.push((module.to_string(), std::fs::read_to_string(&path).unwrap()));
        }
    }
}

/// The modules a source names as `crate::module` or `crate::{module, ...}`, outside comments
/// and its tests.
fn named(source: &str) -> BTreeSet<String> {
    let code = source.split("#[cfg(test)]\nmod tests {").next().unwrap();
    let code: Vec<&str> = code.lines().map(|l| l.split("//").next().unwrap()).collect();
    let code = code.join("\n");
    let word = |s: &str| -> String {
        s.trim_start().chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect()
    };
    let mut names = BTreeSet::new();
    for rest in code.split("crate::").skip(1) {
        let Some(list) = rest.strip_prefix('{') else {
            names.insert(word(rest));
            continue;
        };
        let mut depth = 0;
        names.insert(word(list));
        for (i, c) in list.char_indices() {
            match c {
                '{' => depth += 1,
                '}' if depth == 0 => break,
                '}' => depth -= 1,
                ',' if depth == 0 => {
                    names.insert(word(&list[i + 1..]));
                }
                _ => {}
            }
        }
    }
    names
}

#[test]
fn no_module_builds_on_one_that_builds_on_it() {
    let mut files = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files, None);
    let mut uses: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (module, source) in &files {
        uses.entry(module.clone()).or_default().extend(named(source));
    }
    let modules: BTreeSet<String> = uses.keys().cloned().collect();
    for (module, used) in &mut uses {
        used.retain(|u| u != module && modules.contains(u));
    }
    assert!(uses["window"].contains("interact") && uses["edit"].contains("props"), "{uses:?}");
    // those that build on nothing left are taken away until none is left
    while let Some(done) = uses.iter().find(|(_, u)| u.is_empty()).map(|(m, _)| m.clone()) {
        uses.remove(&done);
        for used in uses.values_mut() {
            used.remove(&done);
        }
    }
    assert!(uses.is_empty(), "modules in a circle, or built on one: {uses:?}");
}
