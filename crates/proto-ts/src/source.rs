//! The Rust source of the workspace's crates, read with syn: their modules, the types and
//! constants in them and the `use` declarations, and the type a path names from a module.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// A module: the crate (its name as Rust writes it, `paxon_relay`) and the path in it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModKey {
    pub krate: String,
    pub path: Vec<String>,
}

impl ModKey {
    fn root(krate: &str) -> ModKey {
        ModKey { krate: krate.to_string(), path: Vec::new() }
    }

    fn child(&self, name: &str) -> ModKey {
        let mut path = self.path.clone();
        path.push(name.to_string());
        ModKey { krate: self.krate.clone(), path }
    }

    fn parent(&self) -> ModKey {
        let mut path = self.path.clone();
        path.pop();
        ModKey { krate: self.krate.clone(), path }
    }
}

impl std::fmt::Display for ModKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.krate)?;
        for p in &self.path {
            write!(f, "::{p}")?;
        }
        Ok(())
    }
}

/// A type defined in a module.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeId {
    pub module: ModKey,
    pub name: String,
}

impl std::fmt::Display for TypeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}::{}", self.module, self.name)
    }
}

pub enum TypeItem {
    Struct(syn::ItemStruct),
    Enum(syn::ItemEnum),
    Alias(syn::ItemType),
}

impl TypeItem {
    pub fn attrs(&self) -> &[syn::Attribute] {
        match self {
            TypeItem::Struct(s) => &s.attrs,
            TypeItem::Enum(e) => &e.attrs,
            TypeItem::Alias(a) => &a.attrs,
        }
    }
}

/// A `use` declaration, one name each: `alias` None for a glob (`use super::*`).
struct Use {
    alias: Option<String>,
    path: Vec<String>,
}

#[derive(Default)]
struct Module {
    types: BTreeMap<String, TypeItem>,
    consts: BTreeMap<String, syn::ItemConst>,
    modules: BTreeSet<String>,
    uses: Vec<Use>,
}

/// What a path names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    Type(TypeId),
    Module(ModKey),
    /// A type outside the crates read (the standard library, the prelude, a primitive): its
    /// last segment.
    Outside(String),
}

pub struct Source {
    modules: BTreeMap<ModKey, Module>,
}

impl Source {
    /// Reads the crates `crates` (their folder names under `crates/` of `workspace`).
    pub fn load(workspace: &Path, crates: &[&str]) -> Result<Source, String> {
        let mut source = Source { modules: BTreeMap::new() };
        for dir in crates {
            let krate = dir.replace('-', "_");
            let src = workspace.join("crates").join(dir).join("src");
            source.load_file(&ModKey::root(&krate), &src.join("lib.rs"), &src)?;
        }
        Ok(source)
    }

    fn load_file(&mut self, key: &ModKey, file: &Path, dir: &Path) -> Result<(), String> {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let parsed = syn::parse_file(&text).map_err(|e| format!("{}: {e}", file.display()))?;
        self.load_items(key, parsed.items, dir)
    }

    fn load_items(
        &mut self,
        key: &ModKey,
        items: Vec<syn::Item>,
        dir: &Path,
    ) -> Result<(), String> {
        self.modules.entry(key.clone()).or_default();
        for item in items {
            match item {
                syn::Item::Struct(s) if !test_only(&s.attrs) => {
                    self.module(key)
                        .types
                        .entry(s.ident.to_string())
                        .or_insert(TypeItem::Struct(s));
                }
                syn::Item::Enum(e) if !test_only(&e.attrs) => {
                    self.module(key).types.entry(e.ident.to_string()).or_insert(TypeItem::Enum(e));
                }
                syn::Item::Type(t) if !test_only(&t.attrs) => {
                    self.module(key).types.entry(t.ident.to_string()).or_insert(TypeItem::Alias(t));
                }
                syn::Item::Const(c) if !test_only(&c.attrs) => {
                    self.module(key).consts.entry(c.ident.to_string()).or_insert(c);
                }
                syn::Item::Use(u) if !test_only(&u.attrs) => {
                    let mut uses = Vec::new();
                    flatten_use(&u.tree, Vec::new(), &mut uses);
                    self.module(key).uses.extend(uses);
                }
                syn::Item::Mod(m) if !test_only(&m.attrs) => {
                    let name = m.ident.to_string();
                    self.module(key).modules.insert(name.clone());
                    let child = key.child(&name);
                    let path_attr = m.attrs.iter().find_map(|a| match &a.meta {
                        syn::Meta::NameValue(nv) if nv.path.is_ident("path") => match &nv.value {
                            syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(s), .. }) => {
                                Some(s.value())
                            }
                            _ => None,
                        },
                        _ => None,
                    });
                    match (m.content, path_attr) {
                        (Some((_, items)), _) => {
                            self.load_items(&child, items, &dir.join(&name))?
                        }
                        (None, Some(p)) => {
                            let file = dir.join(p);
                            let sub = file.with_extension("");
                            self.load_file(&child, &file, &sub)?
                        }
                        (None, None) => {
                            let flat = dir.join(format!("{name}.rs"));
                            if flat.exists() {
                                self.load_file(&child, &flat, &dir.join(&name))?
                            } else {
                                let nested = dir.join(&name);
                                self.load_file(&child, &nested.join("mod.rs"), &nested)?
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn module(&mut self, key: &ModKey) -> &mut Module {
        self.modules.entry(key.clone()).or_default()
    }

    pub fn item(&self, id: &TypeId) -> &TypeItem {
        &self.modules[&id.module].types[&id.name]
    }

    /// The constant `name` of the module `module` (`proto::stream`).
    pub fn constant(&self, module: &str, name: &str) -> Option<&syn::ItemConst> {
        let mut segs = module.split("::");
        let mut key = ModKey::root(segs.next()?);
        for s in segs {
            key = key.child(s);
        }
        self.modules.get(&key)?.consts.get(name)
    }

    /// The type or module `segs` names in the module `from`.
    pub fn resolve(&self, from: &ModKey, segs: &[String]) -> Option<Found> {
        self.resolve_depth(from, segs, 0)
    }

    fn resolve_depth(&self, from: &ModKey, segs: &[String], depth: usize) -> Option<Found> {
        if depth > 32 {
            return None;
        }
        let (first, rest) = segs.split_first()?;
        let mut found = match first.as_str() {
            "crate" => Found::Module(ModKey::root(&from.krate)),
            "self" => Found::Module(from.clone()),
            "super" => Found::Module(from.parent()),
            "std" | "core" | "alloc" => return segs.last().map(|s| Found::Outside(s.clone())),
            name => match self.lookup(from, name, depth + 1) {
                Some(f) => f,
                None if rest.is_empty() => return Some(Found::Outside(name.to_string())),
                None => return None,
            },
        };
        for seg in rest {
            found = match found {
                Found::Module(m) if seg == "super" => Found::Module(m.parent()),
                Found::Module(m) => self.lookup(&m, seg, depth + 1)?,
                _ => return None,
            };
        }
        Some(found)
    }

    /// The name `name` in the module `m`: its own items, then what it imports.
    fn lookup(&self, m: &ModKey, name: &str, depth: usize) -> Option<Found> {
        if depth > 32 {
            return None;
        }
        let module = self.modules.get(m)?;
        if module.types.contains_key(name) {
            return Some(Found::Type(TypeId { module: m.clone(), name: name.to_string() }));
        }
        if module.modules.contains(name) {
            return Some(Found::Module(m.child(name)));
        }
        for u in &module.uses {
            if u.alias.as_deref() == Some(name) {
                // a `use` that names a crate not read is outside, as is one of std
                return self
                    .resolve_depth(m, &u.path, depth + 1)
                    .or_else(|| u.path.last().map(|s| Found::Outside(s.clone())));
            }
        }
        for u in &module.uses {
            if u.alias.is_none()
                && let Some(Found::Module(g)) = self.resolve_depth(m, &u.path, depth + 1)
                && &g != m
                && let Some(f) = self.lookup(&g, name, depth + 1)
            {
                return Some(f);
            }
        }
        let root = ModKey::root(name);
        if self.modules.contains_key(&root) {
            return Some(Found::Module(root));
        }
        None
    }
}

/// An item only for the tests (`#[cfg(test)]`).
fn test_only(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|a| match &a.meta {
        syn::Meta::List(l) if l.path.is_ident("cfg") => l.tokens.to_string() == "test",
        _ => false,
    })
}

fn flatten_use(tree: &syn::UseTree, prefix: Vec<String>, out: &mut Vec<Use>) {
    match tree {
        syn::UseTree::Path(p) => {
            let mut prefix = prefix;
            prefix.push(p.ident.to_string());
            flatten_use(&p.tree, prefix, out);
        }
        syn::UseTree::Name(n) => {
            if n.ident == "self" {
                out.push(Use { alias: prefix.last().cloned(), path: prefix });
            } else {
                let mut path = prefix;
                path.push(n.ident.to_string());
                out.push(Use { alias: Some(n.ident.to_string()), path });
            }
        }
        syn::UseTree::Rename(r) => {
            let mut path = prefix;
            if r.ident != "self" {
                path.push(r.ident.to_string());
            }
            out.push(Use { alias: Some(r.rename.to_string()), path });
        }
        syn::UseTree::Glob(_) => out.push(Use { alias: None, path: prefix }),
        syn::UseTree::Group(g) => {
            for t in &g.items {
                flatten_use(t, prefix.clone(), out);
            }
        }
    }
}

/// The doc comment of an item, its lines without the space after `///`.
pub fn doc(attrs: &[syn::Attribute]) -> String {
    let mut lines = Vec::new();
    for a in attrs {
        if let syn::Meta::NameValue(nv) = &a.meta
            && nv.path.is_ident("doc")
            && let syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(s), .. }) = &nv.value
        {
            let v = s.value();
            lines.push(v.strip_prefix(' ').unwrap_or(&v).trim_end().to_string());
        }
    }
    lines.join("\n").trim().to_string()
}

/// Where the crates are: the workspace of this crate.
pub fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
