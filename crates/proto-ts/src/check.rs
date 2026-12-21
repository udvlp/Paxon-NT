//! A decoded CBOR value checked against the model: that the generated types describe what the
//! Rust side writes (the golden messages of the tests).

use ciborium::Value;

use crate::model::{Field, Model, Ty};

/// Checks `value` against `ty`.
pub fn check(model: &Model, ty: &Ty, value: &Value) -> Result<(), String> {
    Checker { model }.check(ty, value)
}

/// The variant of the union `decl` that `value` is (its Rust name).
pub fn variant(model: &Model, decl: usize, value: &Value) -> Result<String, String> {
    let c = Checker { model };
    let Ty::Union(members) = &model.decls[decl].ty else {
        return Err(format!("{} is no union", model.decls[decl].name));
    };
    for m in members {
        if c.check(&m.ty, value).is_ok() {
            return Ok(m.variant.clone());
        }
    }
    c.check(&model.decls[decl].ty, value).map(|_| String::new())
}

struct Checker<'a> {
    model: &'a Model,
}

/// The fields a map may have, and the type of any other key's value (a flattened map).
#[derive(Clone, Default)]
struct Shape {
    fields: Vec<Field>,
    open: Option<Ty>,
}

impl Checker<'_> {
    fn deref(&self, i: usize, args: &[Ty]) -> Ty {
        let d = &self.model.decls[i];
        subst(&d.ty, &d.params, args)
    }

    fn check(&self, ty: &Ty, v: &Value) -> Result<(), String> {
        match (ty, v) {
            (Ty::Bool, Value::Bool(_)) => Ok(()),
            (Ty::Number, Value::Integer(i)) => {
                let n = i128::from(*i);
                if n.unsigned_abs() < 1 << 53 { Ok(()) } else { Err(format!("{n} is beyond 2^53")) }
            }
            (Ty::Number, Value::Float(_)) => Ok(()),
            (Ty::String, Value::Text(_)) => Ok(()),
            (Ty::Bytes, Value::Bytes(_)) => Ok(()),
            (Ty::Null, Value::Null) => Ok(()),
            (Ty::Lit(s), Value::Text(t)) if s == t => Ok(()),
            (Ty::Array(t), Value::Array(a)) => {
                for (i, e) in a.iter().enumerate() {
                    self.check(t, e).map_err(|e| format!("[{i}]: {e}"))?;
                }
                Ok(())
            }
            (Ty::Tuple(ts), Value::Array(a)) if ts.len() == a.len() => {
                for (i, (t, e)) in ts.iter().zip(a).enumerate() {
                    self.check(t, e).map_err(|e| format!("[{i}]: {e}"))?;
                }
                Ok(())
            }
            (Ty::Nullable(_), Value::Null) => Ok(()),
            (Ty::Nullable(t), v) => self.check(t, v),
            (Ty::Map(k, t), Value::Map(m)) => {
                for (key, e) in m {
                    self.check(k, key).map_err(|e| format!("key: {e}"))?;
                    self.check(t, e).map_err(|e| format!("{}: {e}", show(key)))?;
                }
                Ok(())
            }
            (Ty::Ref(i, args), v) => self
                .check(&self.deref(*i, args), v)
                .map_err(|e| format!("{}: {e}", self.model.decls[*i].name)),
            (Ty::Object(_) | Ty::And(_), Value::Map(_)) => self.object(ty, v),
            (Ty::Union(members), v) => {
                let mut fitting = Vec::new();
                for m in members {
                    match self.check(&m.ty, v) {
                        Ok(()) => return Ok(()),
                        Err(e) if self.tag_fits(&m.ty, v) => fitting.push((m.variant.clone(), e)),
                        Err(_) => {}
                    }
                }
                match fitting.as_slice() {
                    [(variant, e)] => Err(format!("{variant}: {e}")),
                    _ => Err(format!("no variant fits {}", show(v))),
                }
            }
            (ty, v) => Err(format!("{} is no {ty:?}", show(v))),
        }
    }

    /// Whether the literal fields of an object type (a tag) are those of `v`.
    fn tag_fits(&self, ty: &Ty, v: &Value) -> bool {
        let Value::Map(m) = v else { return false };
        let Ok(shapes) = self.shapes(ty) else { return false };
        shapes.iter().any(|s| {
            let lits: Vec<&Field> =
                s.fields.iter().filter(|f| matches!(f.ty, Ty::Lit(_))).collect();
            !lits.is_empty()
                && lits.iter().all(|f| {
                    m.iter().any(|(k, e)| {
                        matches!(k, Value::Text(k) if *k == f.name) && self.check(&f.ty, e).is_ok()
                    })
                })
        })
    }

    fn shapes(&self, ty: &Ty) -> Result<Vec<Shape>, String> {
        Ok(match ty {
            Ty::Object(fields) => vec![Shape { fields: fields.clone(), open: None }],
            Ty::Ref(i, args) => self.shapes(&self.deref(*i, args))?,
            Ty::Union(members) => {
                let mut all = Vec::new();
                for m in members {
                    all.extend(self.shapes(&m.ty)?);
                }
                all
            }
            Ty::And(parts) => {
                let mut acc = vec![Shape::default()];
                for p in parts {
                    let mut next = Vec::new();
                    for a in &acc {
                        for s in self.shapes(p)? {
                            let mut fields = a.fields.clone();
                            fields.extend(s.fields);
                            next.push(Shape { fields, open: a.open.clone().or(s.open) });
                        }
                    }
                    acc = next;
                }
                acc
            }
            Ty::Map(k, v) if **k == Ty::String => {
                vec![Shape { fields: Vec::new(), open: Some((**v).clone()) }]
            }
            other => return Err(format!("{other:?} is no map")),
        })
    }

    fn object(&self, ty: &Ty, v: &Value) -> Result<(), String> {
        let Value::Map(m) = v else { return Err(format!("{} is no map", show(v))) };
        let shapes = self.shapes(ty)?;
        let mut errors = Vec::new();
        for s in &shapes {
            match self.shape(s, m) {
                Ok(()) => return Ok(()),
                Err(e) => errors.push((self.tag_fits(&Ty::Object(s.fields.clone()), v), e)),
            }
        }
        let tagged: Vec<&String> = errors.iter().filter(|(t, _)| *t).map(|(_, e)| e).collect();
        Err(match (tagged.as_slice(), errors.as_slice()) {
            ([e], _) => (*e).clone(),
            (_, [(_, e)]) => e.clone(),
            _ => format!("no shape fits {}", show(v)),
        })
    }

    fn shape(&self, s: &Shape, m: &[(Value, Value)]) -> Result<(), String> {
        for f in &s.fields {
            match m.iter().find(|(k, _)| matches!(k, Value::Text(k) if *k == f.name)) {
                Some((_, e)) => self.check(&f.ty, e).map_err(|e| format!(".{}: {e}", f.name))?,
                None if f.optional => {}
                None => return Err(format!(".{} is missing", f.name)),
            }
        }
        for (k, e) in m {
            let Value::Text(k) = k else { return Err(format!("key {} is no text", show(k))) };
            if s.fields.iter().any(|f| f.name == *k) {
                continue;
            }
            match &s.open {
                Some(t) => self.check(t, e).map_err(|e| format!(".{k}: {e}"))?,
                None => return Err(format!(".{k} is not a field")),
            }
        }
        Ok(())
    }
}

/// `ty` with the parameters `params` replaced by `args`.
fn subst(ty: &Ty, params: &[String], args: &[Ty]) -> Ty {
    if params.is_empty() {
        return ty.clone();
    }
    let s = |t: &Ty| subst(t, params, args);
    match ty {
        Ty::Param(p) => match params.iter().position(|q| q == p) {
            Some(i) => args.get(i).cloned().unwrap_or(Ty::Param(p.clone())),
            None => ty.clone(),
        },
        Ty::Array(t) => Ty::Array(Box::new(s(t))),
        Ty::Tuple(ts) => Ty::Tuple(ts.iter().map(s).collect()),
        Ty::Nullable(t) => Ty::Nullable(Box::new(s(t))),
        Ty::Map(k, v) => Ty::Map(Box::new(s(k)), Box::new(s(v))),
        Ty::Ref(i, a) => Ty::Ref(*i, a.iter().map(s).collect()),
        Ty::Object(fields) => {
            Ty::Object(fields.iter().map(|f| Field { ty: s(&f.ty), ..f.clone() }).collect())
        }
        Ty::Union(members) => Ty::Union(
            members.iter().map(|m| crate::model::Member { ty: s(&m.ty), ..m.clone() }).collect(),
        ),
        Ty::And(parts) => Ty::And(parts.iter().map(s).collect()),
        other => other.clone(),
    }
}

/// A value, short, for an error.
fn show(v: &Value) -> String {
    let s = format!("{v:?}");
    if s.len() > 120 {
        format!("{}…", &s[..s.char_indices().nth(117).map_or(s.len(), |(i, _)| i)])
    } else {
        s
    }
}
