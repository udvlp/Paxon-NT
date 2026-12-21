//! The model written as TypeScript.

use crate::model::{Field, Model, Ty};

/// A constant of the protocol.
pub struct Const {
    pub name: String,
    pub value: Value,
    pub doc: String,
}

pub enum Value {
    Number(i64),
    Text(String),
    Bytes(Vec<u8>),
}

/// The whole file: `header` (comment lines), the constants, the types. Written as the app's
/// Biome formats TypeScript (`biome format`: tabs, single quotes, lines up to 256 columns),
/// so that the app takes the files as they are.
pub fn file(header: &str, consts: &[Const], model: &Model) -> String {
    let mut out = String::new();
    for line in header.lines() {
        if line.is_empty() {
            out.push_str("//\n");
        } else {
            out.push_str(&format!("// {line}\n"));
        }
    }
    out.push('\n');
    for c in consts {
        out.push_str(&doc_block(&c.doc, ""));
        let value = match &c.value {
            Value::Number(n) => n.to_string(),
            Value::Text(t) => quote(t),
            Value::Bytes(b) => format!(
                "new Uint8Array([{}])",
                b.iter().map(|b| format!("0x{b:02x}")).collect::<Vec<_>>().join(", ")
            ),
        };
        out.push_str(&format!("export const {} = {value};\n", c.name));
    }
    for d in &model.decls {
        out.push('\n');
        out.push_str(&doc_block(&d.doc, ""));
        let params =
            if d.params.is_empty() { String::new() } else { format!("<{}>", d.params.join(", ")) };
        let head = format!("export type {}{params} =", d.name);
        match &d.ty {
            Ty::Object(fields) => {
                out.push_str(&format!("export interface {}{params} ", d.name));
                out.push_str(&object(fields, model, &Indent::top(), true));
                out.push('\n');
            }
            Ty::Union(members) => {
                let member = Indent::member();
                let parts: Vec<String> =
                    members.iter().map(|m| wrap(&m.ty, model, &member)).collect();
                let one_line = parts.join(" | ");
                // a comment between the variants, or a line too long: one variant a line
                let between = members.iter().skip(1).any(|m| !m.doc.is_empty());
                let first = &members.first().map(|m| m.doc.as_str()).unwrap_or("");
                if !between && first.is_empty() && fits(&format!("{head} {one_line};")) {
                    out.push_str(&format!("{head} {one_line};\n"));
                } else if !between && !one_line.contains('\n') && fits(&format!("\t{one_line};")) {
                    out.push_str(&format!("{head}\n"));
                    out.push_str(&doc_block(first, "\t"));
                    out.push_str(&format!("\t{one_line};\n"));
                } else {
                    out.push_str(&format!("{head}\n"));
                    for (m, part) in members.iter().zip(&parts) {
                        out.push_str(&doc_block(&m.doc, "\t"));
                        out.push_str(&format!("\t| {part}\n"));
                    }
                    // the semicolon after the last variant
                    out.pop();
                    out.push_str(";\n");
                }
            }
            ty => out.push_str(&format!("{head} {};\n", ts(ty, model, &Indent::top()))),
        }
    }
    out
}

/// The longest line of Biome's format.
const WIDTH: usize = 256;

/// Whether a line fits, a tab counted as 2 columns (Biome's `indentWidth`).
fn fits(line: &str) -> bool {
    line.chars().map(|c| if c == '\t' { 2 } else { 1 }).sum::<usize>() <= WIDTH
}

/// Where an object's fields and its closing brace go, when it is written over several lines;
/// `width`, the room taken before it, for whether it stays on one line.
#[derive(Clone)]
struct Indent {
    fields: String,
    close: String,
    width: usize,
}

impl Indent {
    /// An interface.
    fn top() -> Indent {
        Indent { fields: "\t".into(), close: String::new(), width: 0 }
    }

    /// A variant of a union, one a line (`\t| {`): Biome aligns its fields after the `| `.
    fn member() -> Indent {
        Indent { fields: "\t\t\t".into(), close: "\t  ".into(), width: 2 }
    }

    /// The type of a field of an object written over several lines.
    fn inner(&self) -> Indent {
        Indent {
            fields: format!("{}\t", self.fields),
            close: self.fields.clone(),
            width: self.width + 2,
        }
    }
}

/// A type in TypeScript.
fn ts(ty: &Ty, model: &Model, indent: &Indent) -> String {
    match ty {
        Ty::Bool => "boolean".into(),
        Ty::Number => "number".into(),
        Ty::String => "string".into(),
        Ty::Bytes => "Uint8Array".into(),
        Ty::Null => "null".into(),
        Ty::Lit(s) => quote(s),
        Ty::Array(t) => format!("{}[]", wrap(t, model, indent)),
        Ty::Tuple(ts_) => {
            format!("[{}]", ts_.iter().map(|t| ts(t, model, indent)).collect::<Vec<_>>().join(", "))
        }
        Ty::Nullable(t) => match **t {
            Ty::Nullable(_) | Ty::Null => ts(t, model, indent),
            _ => format!("{} | null", wrap(t, model, indent)),
        },
        Ty::Map(k, v) => {
            let value = ts(v, model, indent);
            match &**k {
                Ty::Number => format!("{{ [key: number]: {value} }}"),
                Ty::Ref(i, args) if args.is_empty() && is_names(&model.decls[*i].ty) => {
                    format!("Partial<Record<{}, {value}>>", model.decls[*i].name)
                }
                _ => format!("{{ [key: string]: {value} }}"),
            }
        }
        Ty::Ref(i, args) => {
            let name = &model.decls[*i].name;
            if args.is_empty() {
                name.clone()
            } else {
                format!(
                    "{name}<{}>",
                    args.iter().map(|a| ts(a, model, indent)).collect::<Vec<_>>().join(", ")
                )
            }
        }
        Ty::Param(p) => p.clone(),
        Ty::Object(fields) => object(fields, model, indent, false),
        Ty::Union(members) => {
            members.iter().map(|m| wrap(&m.ty, model, indent)).collect::<Vec<_>>().join(" | ")
        }
        Ty::And(parts) => {
            parts.iter().map(|p| wrap(p, model, indent)).collect::<Vec<_>>().join(" & ")
        }
    }
}

/// A type that needs parentheses inside `[]`, `|` and `&`.
fn wrap(ty: &Ty, model: &Model, indent: &Indent) -> String {
    let s = ts(ty, model, indent);
    match ty {
        Ty::Union(m) if m.len() > 1 => format!("({s})"),
        Ty::Nullable(_) | Ty::And(_) => format!("({s})"),
        _ => s,
    }
}

/// A union of names only (an enum of unit variants).
fn is_names(ty: &Ty) -> bool {
    matches!(ty, Ty::Union(m) if m.iter().all(|m| matches!(m.ty, Ty::Lit(_))))
}

/// An object: on one line if it is short and its fields have no comments, else a field a
/// line (which Biome keeps so).
fn object(fields: &[Field], model: &Model, indent: &Indent, block: bool) -> String {
    if fields.is_empty() {
        return "{}".into();
    }
    let inline = fields
        .iter()
        .map(|f| {
            format!(
                "{}{}: {}",
                key(&f.name),
                if f.optional { "?" } else { "" },
                ts(&f.ty, model, indent)
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    if !block && fields.iter().all(|f| f.doc.is_empty()) && indent.width + inline.len() < 88 {
        return format!("{{ {inline} }}");
    }
    let inner = indent.inner();
    let mut s = String::from("{\n");
    for f in fields {
        s.push_str(&doc_block(&f.doc, &indent.fields));
        s.push_str(&format!(
            "{}{}{}: {};\n",
            indent.fields,
            key(&f.name),
            if f.optional { "?" } else { "" },
            ts(&f.ty, model, &inner)
        ));
    }
    s.push_str(&indent.close);
    s.push('}');
    s
}

fn key(name: &str) -> String {
    let plain =
        name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
    if plain { name.to_string() } else { quote(name) }
}

fn quote(s: &str) -> String {
    let mut q = String::from("'");
    for c in s.chars() {
        match c {
            '\'' => q.push_str("\\'"),
            '\\' => q.push_str("\\\\"),
            '\n' => q.push_str("\\n"),
            c if (c as u32) < 0x20 => q.push_str(&format!("\\u{:04x}", c as u32)),
            c => q.push(c),
        }
    }
    q.push('\'');
    q
}

/// The links of rustdoc as plain code: "[`Event::Hardware`]" and
/// "[`DeviceFactory`](crate::DeviceFactory)" become "`Event::Hardware`" and "`DeviceFactory`",
/// "`crate::Command::Settings`" "`Command::Settings`".
fn plain_links(doc: &str) -> String {
    let mut out = String::new();
    let mut rest = doc;
    while let Some(start) = rest.find("[`") {
        let Some(len) = rest[start + 2..].find("`]") else { break };
        out.push_str(&rest[..start]);
        out.push('`');
        out.push_str(&rest[start + 2..start + 2 + len]);
        out.push('`');
        rest = &rest[start + 2 + len + 2..];
        if rest.starts_with('(')
            && let Some(end) = rest.find(')')
        {
            rest = &rest[end + 1..];
        }
    }
    out.push_str(rest);
    out.replace("`crate::", "`")
}

fn doc_block(doc: &str, indent: &str) -> String {
    if doc.is_empty() {
        return String::new();
    }
    let doc = plain_links(doc).replace("*/", "*\\/");
    let lines: Vec<&str> = doc.lines().collect();
    if lines.len() == 1 {
        return format!("{indent}/** {} */\n", lines[0]);
    }
    let mut s = format!("{indent}/**\n");
    for l in lines {
        if l.is_empty() {
            s.push_str(&format!("{indent} *\n"));
        } else {
            s.push_str(&format!("{indent} * {l}\n"));
        }
    }
    s.push_str(&format!("{indent} */\n"));
    s
}
