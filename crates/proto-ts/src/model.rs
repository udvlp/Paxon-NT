//! The types as serde writes them to the wire, built from the source: the model that the
//! TypeScript is written from and that the golden messages are checked against.

use std::collections::BTreeMap;

use crate::source::{Found, ModKey, Source, TypeId, TypeItem, doc};

/// A type on the wire.
#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    Bool,
    /// An integer or a float; integers stay below 2^53.
    Number,
    String,
    /// A CBOR byte string.
    Bytes,
    Null,
    /// A string of exactly this text (a variant's name).
    Lit(String),
    Array(Box<Ty>),
    Tuple(Vec<Ty>),
    /// The value or null (an `Option`).
    Nullable(Box<Ty>),
    Map(Box<Ty>, Box<Ty>),
    /// A declared type (index into [`Model::decls`]) with its type arguments.
    Ref(usize, Vec<Ty>),
    /// A type parameter of the declaration.
    Param(String),
    Object(Vec<Field>),
    Union(Vec<Member>),
    /// All of them at once: a map with the fields of each (`#[serde(flatten)]`, the tag of an
    /// internally tagged newtype variant).
    And(Vec<Ty>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub name: String,
    pub ty: Ty,
    /// May be missing: not written when empty, or read with its default.
    pub optional: bool,
    pub doc: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    pub ty: Ty,
    pub doc: String,
    /// The Rust variant (for the check that the golden messages cover each).
    pub variant: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Decl {
    pub name: String,
    pub params: Vec<String>,
    pub ty: Ty,
    pub doc: String,
    pub rust: TypeId,
}

#[derive(Default)]
pub struct Model {
    pub decls: Vec<Decl>,
}

impl Model {
    pub fn find(&self, name: &str) -> Option<usize> {
        self.decls.iter().position(|d| d.name == name)
    }
}

/// The attributes of `#[serde(...)]`: `key` or `key = "value"`; nested ones as `outer.inner`.
#[derive(Default, Debug)]
struct Serde(Vec<(String, Option<String>)>);

impl Serde {
    fn of(attrs: &[syn::Attribute]) -> Result<Serde, String> {
        let mut out = Vec::new();
        for a in attrs.iter().filter(|a| a.path().is_ident("serde")) {
            a.parse_nested_meta(|meta| parse_meta(meta, "", &mut out))
                .map_err(|e| format!("#[serde]: {e}"))?;
        }
        Ok(Serde(out))
    }

    fn has(&self, key: &str) -> bool {
        self.0.iter().any(|(k, _)| k == key)
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.0.iter().find(|(k, _)| k == key).and_then(|(_, v)| v.as_deref())
    }

    /// The name written: `rename` or `rename(serialize = ...)`.
    fn rename(&self) -> Option<&str> {
        self.get("rename").or_else(|| self.get("rename.serialize"))
    }

    fn rename_all(&self) -> Option<&str> {
        self.get("rename_all").or_else(|| self.get("rename_all.serialize"))
    }
}

fn parse_meta(
    meta: syn::meta::ParseNestedMeta,
    prefix: &str,
    out: &mut Vec<(String, Option<String>)>,
) -> syn::Result<()> {
    let name = meta.path.get_ident().map(|i| i.to_string()).unwrap_or_default();
    let key = if prefix.is_empty() { name } else { format!("{prefix}.{name}") };
    if meta.input.peek(syn::Token![=]) {
        let value: syn::LitStr = meta.value()?.parse()?;
        out.push((key, Some(value.value())));
    } else if meta.input.peek(syn::token::Paren) {
        meta.parse_nested_meta(|m| parse_meta(m, &key, out))?;
    } else {
        out.push((key, None));
    }
    Ok(())
}

/// serde's `rename_all` for a variant (written in PascalCase).
fn rename_variant(rule: Option<&str>, name: &str) -> Result<String, String> {
    Ok(match rule {
        None | Some("PascalCase") => name.to_string(),
        Some("lowercase") => name.to_ascii_lowercase(),
        Some("UPPERCASE") => name.to_ascii_uppercase(),
        Some("camelCase") => name[..1].to_ascii_lowercase() + &name[1..],
        Some("snake_case") => snake(name, '_'),
        Some("SCREAMING_SNAKE_CASE") => snake(name, '_').to_ascii_uppercase(),
        Some("kebab-case") => snake(name, '-'),
        Some("SCREAMING-KEBAB-CASE") => snake(name, '-').to_ascii_uppercase(),
        Some(r) => return Err(format!("rename_all = {r:?} unknown")),
    })
}

fn snake(name: &str, sep: char) -> String {
    let mut s = String::new();
    for (i, c) in name.char_indices() {
        if c.is_uppercase() && i > 0 {
            s.push(sep);
        }
        s.push(c.to_ascii_lowercase());
    }
    s
}

/// serde's `rename_all` for a field (written in snake_case).
fn rename_field(rule: Option<&str>, name: &str) -> Result<String, String> {
    Ok(match rule {
        None | Some("snake_case") => name.to_string(),
        Some("lowercase") => name.to_ascii_lowercase(),
        Some("UPPERCASE") | Some("SCREAMING_SNAKE_CASE") => name.to_ascii_uppercase(),
        Some("PascalCase") | Some("camelCase") => {
            let mut s = String::new();
            let mut up = rule == Some("PascalCase");
            for c in name.chars() {
                if c == '_' {
                    up = true;
                } else if up {
                    s.push(c.to_ascii_uppercase());
                    up = false;
                } else {
                    s.push(c);
                }
            }
            s
        }
        Some("kebab-case") => name.replace('_', "-"),
        Some("SCREAMING-KEBAB-CASE") => name.replace('_', "-").to_ascii_uppercase(),
        Some(r) => return Err(format!("rename_all = {r:?} unknown")),
    })
}

fn ident(i: &syn::Ident) -> String {
    let s = i.to_string();
    s.strip_prefix("r#").map(str::to_string).unwrap_or(s)
}

fn derives_serialize(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|a| match &a.meta {
        syn::Meta::List(l) if l.path.is_ident("derive") => l
            .tokens
            .to_string()
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|t| t == "Serialize"),
        _ => false,
    })
}

/// A type serialized by an `impl Serialize` of its own, as it is on the wire.
fn hand_written(id: &TypeId) -> Option<Ty> {
    match (id.module.krate.as_str(), id.name.as_str()) {
        // "#rrggbb" or "system:N" (config::color)
        ("config", "Color") => Some(Ty::String),
        _ => None,
    }
}

pub struct Builder<'a> {
    source: &'a Source,
    ids: BTreeMap<TypeId, usize>,
    todo: Vec<TypeId>,
    model: Model,
    /// The TypeScript name of a type whose Rust name is unclear or taken.
    names: BTreeMap<(String, String), String>,
}

impl<'a> Builder<'a> {
    pub fn new(source: &'a Source) -> Builder<'a> {
        Builder {
            source,
            ids: BTreeMap::new(),
            todo: Vec::new(),
            model: Model::default(),
            names: BTreeMap::new(),
        }
    }

    /// Names the type `name` of crate `krate` `ts` in TypeScript.
    pub fn name(&mut self, krate: &str, name: &str, ts: &str) {
        self.names.insert((krate.to_string(), name.to_string()), ts.to_string());
    }

    /// Adds the type `path` (`paxcore::Command`) and all it uses.
    pub fn root(&mut self, path: &str) -> Result<usize, String> {
        let segs: Vec<String> = path.split("::").map(str::to_string).collect();
        let krate = ModKey { krate: segs[0].clone(), path: Vec::new() };
        match self.source.resolve(&krate, &segs[1..]) {
            Some(Found::Type(id)) => {
                let i = self.def(id);
                self.drain()?;
                Ok(i)
            }
            other => Err(format!("{path}: {other:?}")),
        }
    }

    pub fn finish(mut self) -> Result<Model, String> {
        self.drain()?;
        // a name taken by two types: both get their crate before it
        let mut count: BTreeMap<String, usize> = BTreeMap::new();
        for d in &self.model.decls {
            *count.entry(d.name.clone()).or_default() += 1;
        }
        for d in &mut self.model.decls {
            if count[&d.name] > 1 {
                d.name = format!("{}{}", pascal(&d.rust.module.krate), d.name);
            }
        }
        Ok(self.model)
    }

    fn drain(&mut self) -> Result<(), String> {
        while let Some(id) = self.todo.pop() {
            let i = self.ids[&id];
            let (params, ty) = self.build(&id).map_err(|e| format!("{id}: {e}"))?;
            let d = &mut self.model.decls[i];
            d.params = params;
            d.ty = ty;
        }
        Ok(())
    }

    fn def(&mut self, id: TypeId) -> usize {
        if let Some(&i) = self.ids.get(&id) {
            return i;
        }
        let i = self.model.decls.len();
        let name = self
            .names
            .get(&(id.module.krate.clone(), id.name.clone()))
            .cloned()
            .unwrap_or_else(|| id.name.clone());
        self.model.decls.push(Decl {
            name,
            params: Vec::new(),
            ty: Ty::Null,
            doc: doc(self.source.item(&id).attrs()),
            rust: id.clone(),
        });
        self.ids.insert(id.clone(), i);
        self.todo.insert(0, id);
        i
    }

    fn build(&mut self, id: &TypeId) -> Result<(Vec<String>, Ty), String> {
        let source = self.source;
        let item = source.item(id);
        let m = &id.module;
        let generics = |g: &syn::Generics| -> Vec<String> {
            g.type_params().map(|p| p.ident.to_string()).collect()
        };
        match item {
            TypeItem::Alias(a) => {
                let params = generics(&a.generics);
                Ok((params.clone(), self.ty(m, &a.ty, &params)?))
            }
            _ if !derives_serialize(item.attrs()) => match hand_written(id) {
                Some(ty) => Ok((Vec::new(), ty)),
                None => Err("no #[derive(Serialize)] and no entry in model::hand_written".into()),
            },
            TypeItem::Struct(s) => {
                let params = generics(&s.generics);
                let serde = Serde::of(&s.attrs)?;
                if let Some(t) = serde.get("into").or(serde.get("try_from")).or(serde.get("from")) {
                    return Ok((params.clone(), self.ty_str(m, t, &params)?));
                }
                let ty = match &s.fields {
                    syn::Fields::Named(f) => self.object(m, f, &serde, &params)?,
                    syn::Fields::Unnamed(f) => {
                        let fields: Vec<&syn::Field> = f
                            .unnamed
                            .iter()
                            .filter(|f| {
                                let s = Serde::of(&f.attrs).unwrap_or_default();
                                !s.has("skip") && !s.has("skip_serializing")
                            })
                            .collect();
                        if fields.len() == 1 {
                            self.field_ty(m, fields[0], &params)?
                        } else {
                            Ty::Tuple(
                                fields
                                    .iter()
                                    .map(|f| self.field_ty(m, f, &params))
                                    .collect::<Result<_, _>>()?,
                            )
                        }
                    }
                    syn::Fields::Unit => Ty::Null,
                };
                Ok((params, ty))
            }
            TypeItem::Enum(e) => {
                let params = generics(&e.generics);
                let ty = self.enumeration(m, e, &params)?;
                Ok((params, ty))
            }
        }
    }

    fn enumeration(
        &mut self,
        m: &ModKey,
        e: &syn::ItemEnum,
        params: &[String],
    ) -> Result<Ty, String> {
        let serde = Serde::of(&e.attrs)?;
        if let Some(t) = serde.get("into").or(serde.get("try_from")).or(serde.get("from")) {
            return self.ty_str(m, t, params);
        }
        let tag = serde.get("tag");
        let content = serde.get("content");
        let untagged = serde.has("untagged");
        let mut members = Vec::new();
        for v in &e.variants {
            let vs = Serde::of(&v.attrs)?;
            if vs.has("skip") || vs.has("skip_serializing") {
                continue;
            }
            let name = match vs.rename() {
                Some(r) => r.to_string(),
                None => rename_variant(serde.rename_all(), &ident(&v.ident))?,
            };
            let field_rule = vs.rename_all().or(serde.get("rename_all_fields"));
            let body = match &v.fields {
                syn::Fields::Unit => None,
                syn::Fields::Named(f) => {
                    let mut fs = Serde::default();
                    if let Some(r) = field_rule {
                        fs.0.push(("rename_all".into(), Some(r.into())));
                    }
                    Some((self.object(m, f, &fs, params)?, true))
                }
                syn::Fields::Unnamed(f) => {
                    let tys: Vec<Ty> = f
                        .unnamed
                        .iter()
                        .map(|f| self.field_ty(m, f, params))
                        .collect::<Result<_, _>>()?;
                    if tys.len() == 1 {
                        Some((tys.into_iter().next().expect("one"), false))
                    } else {
                        Some((Ty::Tuple(tys), false))
                    }
                }
            };
            let ty = if untagged {
                body.map(|(t, _)| t).unwrap_or(Ty::Null)
            } else if let Some(tag) = tag {
                let tag_field = Field {
                    name: tag.into(),
                    ty: Ty::Lit(name.clone()),
                    optional: false,
                    doc: String::new(),
                };
                match (body, content) {
                    (None, _) => Ty::Object(vec![tag_field]),
                    (Some((t, _)), Some(c)) => Ty::Object(vec![
                        tag_field,
                        Field { name: c.into(), ty: t, optional: false, doc: String::new() },
                    ]),
                    (Some((Ty::Object(mut fields), true)), None) => {
                        fields.insert(0, tag_field);
                        Ty::Object(fields)
                    }
                    (Some((Ty::And(mut parts), true)), None) => {
                        parts.insert(0, Ty::Object(vec![tag_field]));
                        Ty::And(parts)
                    }
                    (Some((t, _)), None) => Ty::And(vec![Ty::Object(vec![tag_field]), t]),
                }
            } else {
                match body {
                    None => Ty::Lit(name.clone()),
                    Some((t, _)) => Ty::Object(vec![Field {
                        name: name.clone(),
                        ty: t,
                        optional: false,
                        doc: String::new(),
                    }]),
                }
            };
            members.push(Member { ty, doc: doc(&v.attrs), variant: ident(&v.ident) });
        }
        Ok(Ty::Union(members))
    }

    /// The fields of a struct or struct variant.
    fn object(
        &mut self,
        m: &ModKey,
        fields: &syn::FieldsNamed,
        container: &Serde,
        params: &[String],
    ) -> Result<Ty, String> {
        let mut own = Vec::new();
        let mut flattened = Vec::new();
        let default_all = container.has("default");
        for f in &fields.named {
            let fs = Serde::of(&f.attrs)?;
            if fs.has("skip") || fs.has("skip_serializing") {
                continue;
            }
            let rust = ident(f.ident.as_ref().expect("named field"));
            let ty = self.field_ty(m, f, params).map_err(|e| format!("{rust}: {e}"))?;
            if fs.has("flatten") {
                flattened.push(ty);
                continue;
            }
            let name = match fs.rename() {
                Some(r) => r.to_string(),
                None => rename_field(container.rename_all(), &rust)?,
            };
            let optional = default_all
                || fs.has("default")
                || fs.get("default").is_some()
                || fs.get("skip_serializing_if").is_some();
            own.push(Field { name, ty, optional, doc: doc(&f.attrs) });
        }
        if flattened.is_empty() {
            Ok(Ty::Object(own))
        } else {
            let mut parts = vec![Ty::Object(own)];
            parts.extend(flattened);
            Ok(Ty::And(parts))
        }
    }

    /// A field's type as written: its `with` module, else its type.
    fn field_ty(&mut self, m: &ModKey, f: &syn::Field, params: &[String]) -> Result<Ty, String> {
        let fs = Serde::of(&f.attrs)?;
        let with = fs.get("with").or(fs.get("serialize_with"));
        let Some(with) = with else {
            return self.ty(m, &f.ty, params);
        };
        let last = with.rsplit("::").next().unwrap_or(with);
        Ok(match last {
            // bytes as a CBOR byte string
            "serde_bytes" => match option_inner(&f.ty) {
                Some(_) => Ty::Nullable(Box::new(Ty::Bytes)),
                None => Ty::Bytes,
            },
            // paxcore::ids: a channel, 0 for none
            "channel_or_zero" => Ty::Number,
            // paxcore::api: Result<(), E> as the error or null
            "error_or_ok" => {
                let e = generic_args(&f.ty)
                    .and_then(|a| a.get(1).cloned())
                    .ok_or("error_or_ok without Result<(), E>")?;
                Ty::Nullable(Box::new(self.ty(m, &e, params)?))
            }
            // stationdb: Signal and Announcement as their numbers
            "as_number" => Ty::Number,
            // ax25::engine::persist: frames as hexadecimal text
            "hex_list" => Ty::Array(Box::new(Ty::String)),
            // stationdb: the streams kept, as hexadecimal text by name
            "hex_map" => Ty::Map(Box::new(Ty::String), Box::new(Ty::String)),
            // stationdb: written as the Option it is (read also from "default")
            "own_incoming" => self.ty(m, &f.ty, params)?,
            other => {
                return Err(format!(
                    "#[serde(with = {other:?})] unknown: add it to model::field_ty"
                ));
            }
        })
    }

    fn ty_str(&mut self, m: &ModKey, text: &str, params: &[String]) -> Result<Ty, String> {
        let t: syn::Type = syn::parse_str(text).map_err(|e| format!("{text}: {e}"))?;
        self.ty(m, &t, params)
    }

    pub fn ty(&mut self, m: &ModKey, ty: &syn::Type, params: &[String]) -> Result<Ty, String> {
        match ty {
            syn::Type::Path(p) if p.qself.is_none() => self.path(m, &p.path, params),
            syn::Type::Reference(r) => self.ty(m, &r.elem, params),
            syn::Type::Paren(p) => self.ty(m, &p.elem, params),
            syn::Type::Group(g) => self.ty(m, &g.elem, params),
            syn::Type::Tuple(t) if t.elems.is_empty() => Ok(Ty::Null),
            syn::Type::Tuple(t) => Ok(Ty::Tuple(
                t.elems.iter().map(|e| self.ty(m, e, params)).collect::<Result<_, _>>()?,
            )),
            syn::Type::Array(a) => Ok(Ty::Array(Box::new(self.ty(m, &a.elem, params)?))),
            syn::Type::Slice(s) => Ok(Ty::Array(Box::new(self.ty(m, &s.elem, params)?))),
            _ => Err("a type that is no path".into()),
        }
    }

    fn path(&mut self, m: &ModKey, path: &syn::Path, params: &[String]) -> Result<Ty, String> {
        let segs: Vec<String> = path.segments.iter().map(|s| s.ident.to_string()).collect();
        let last = path.segments.last().ok_or("empty path")?;
        let args: Vec<syn::Type> = match &last.arguments {
            syn::PathArguments::AngleBracketed(a) => a
                .args
                .iter()
                .filter_map(|a| match a {
                    syn::GenericArgument::Type(t) => Some(t.clone()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        if segs.len() == 1 && params.contains(&segs[0]) {
            return Ok(Ty::Param(segs[0].clone()));
        }
        let text = segs.join("::");
        match self.source.resolve(m, &segs) {
            Some(Found::Type(id)) => {
                if let TypeItem::Alias(a) = self.source.item(&id)
                    && a.generics.params.is_empty()
                {
                    // a plain alias: what it stands for, read in its own module
                    let target = (*a.ty).clone();
                    return self.ty(&id.module.clone(), &target, &[]);
                }
                let args = args.iter().map(|a| self.ty(m, a, params)).collect::<Result<_, _>>()?;
                Ok(Ty::Ref(self.def(id), args))
            }
            Some(Found::Outside(name)) => self.outside(m, &name, &args, params, &text),
            Some(Found::Module(_)) => Err(format!("{text} is a module")),
            None => Err(format!("{text} not found from {m}")),
        }
    }

    /// The types of std and the primitives.
    fn outside(
        &mut self,
        m: &ModKey,
        name: &str,
        args: &[syn::Type],
        params: &[String],
        text: &str,
    ) -> Result<Ty, String> {
        let arg = |i: usize, this: &mut Self| -> Result<Ty, String> {
            let a = args.get(i).ok_or_else(|| format!("{text} without type argument {i}"))?;
            this.ty(m, a, params)
        };
        Ok(match name {
            "bool" => Ty::Bool,
            "u8" | "u16" | "u32" | "u64" | "usize" | "i8" | "i16" | "i32" | "i64" | "isize"
            | "f32" | "f64" => Ty::Number,
            "String" | "str" | "char" | "PathBuf" | "Path" | "OsString" => Ty::String,
            "Vec" | "VecDeque" | "BTreeSet" | "HashSet" => Ty::Array(Box::new(arg(0, self)?)),
            "Option" => Ty::Nullable(Box::new(arg(0, self)?)),
            "Box" | "Arc" | "Rc" | "Cow" => arg(0, self)?,
            "BTreeMap" | "HashMap" => Ty::Map(Box::new(arg(0, self)?), Box::new(arg(1, self)?)),
            _ => {
                return Err(format!(
                    "{text} is not known (from {m}): read its crate, or map it in model::outside"
                ));
            }
        })
    }
}

fn pascal(krate: &str) -> String {
    krate
        .split('_')
        .map(|p| {
            let mut c = p.chars();
            match c.next() {
                Some(f) => f.to_ascii_uppercase().to_string() + c.as_str(),
                None => String::new(),
            }
        })
        .collect()
}

fn generic_args(ty: &syn::Type) -> Option<Vec<syn::Type>> {
    let syn::Type::Path(p) = ty else { return None };
    let syn::PathArguments::AngleBracketed(a) = &p.path.segments.last()?.arguments else {
        return None;
    };
    Some(
        a.args
            .iter()
            .filter_map(|a| match a {
                syn::GenericArgument::Type(t) => Some(t.clone()),
                _ => None,
            })
            .collect(),
    )
}

fn option_inner(ty: &syn::Type) -> Option<syn::Type> {
    let syn::Type::Path(p) = ty else { return None };
    if p.path.segments.last()?.ident != "Option" {
        return None;
    }
    generic_args(ty)?.into_iter().next()
}
