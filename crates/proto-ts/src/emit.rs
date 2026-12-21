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

/// The whole file: `header` (comment lines), the constants, the types.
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
        match &d.ty {
            Ty::Object(fields) => {
                out.push_str(&format!("export interface {}{params} ", d.name));
                out.push_str(&object(fields, model, "", true));
                out.push('\n');
            }
            Ty::Union(members)
                if members.iter().any(|m| !m.doc.is_empty()) || members.len() > 4 =>
            {
                out.push_str(&format!("export type {}{params} =\n", d.name));
                for m in members {
                    out.push_str(&doc_block(&m.doc, "  "));
                    out.push_str(&format!("  | {}\n", ts(&m.ty, model, "  ")));
                }
                // the semicolon after the last member
                out.pop();
                out.push_str(";\n");
            }
            ty => {
                out.push_str(&format!("export type {}{params} = {};\n", d.name, ts(ty, model, "")))
            }
        }
    }
    out
}

/// A type in TypeScript; `indent`, the indentation of the line it starts on.
fn ts(ty: &Ty, model: &Model, indent: &str) -> String {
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
fn wrap(ty: &Ty, model: &Model, indent: &str) -> String {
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

fn object(fields: &[Field], model: &Model, indent: &str, block: bool) -> String {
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
    if !block && fields.iter().all(|f| f.doc.is_empty()) && indent.len() + inline.len() < 88 {
        return format!("{{ {inline} }}");
    }
    let inner = format!("{indent}  ");
    let mut s = String::from("{\n");
    for f in fields {
        s.push_str(&doc_block(&f.doc, &inner));
        s.push_str(&format!(
            "{inner}{}{}: {};\n",
            key(&f.name),
            if f.optional { "?" } else { "" },
            ts(&f.ty, model, &inner)
        ));
    }
    s.push_str(indent);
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
    let mut q = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => q.push_str("\\\""),
            '\\' => q.push_str("\\\\"),
            '\n' => q.push_str("\\n"),
            c if (c as u32) < 0x20 => q.push_str(&format!("\\u{:04x}", c as u32)),
            c => q.push(c),
        }
    }
    q.push('"');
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
