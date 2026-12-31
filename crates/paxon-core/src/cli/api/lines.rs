//! `--api`: a JSON object per line. A request names the function in `do`, its parameters and,
//! if wanted, an `id`: `{"id":1,"do":"connect","call":"DB0XYZ"}`. The answer has the `id`, `ok`
//! and what the function gives, or `error`. Lines with `event` tell what happens meanwhile.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use super::session::Key;
use super::{Asked, Front, tools};

#[derive(Default)]
pub(super) struct Lines {
    files: bool,
    keys: Key,
    /// The `id` of the calls without an answer.
    ids: HashMap<Key, Option<Value>>,
}

impl Lines {
    pub(super) fn new(files: bool) -> Lines {
        Lines { files, ..Lines::default() }
    }
}

fn reply(id: Option<Value>, result: Result<Value, String>) -> String {
    let mut line = Map::new();
    if let Some(id) = id {
        line.insert("id".into(), id);
    }
    line.insert("ok".into(), result.is_ok().into());
    match result {
        Ok(Value::Object(fields)) => line.extend(fields),
        Ok(value) => drop(line.insert("result".into(), value)),
        Err(e) => drop(line.insert("error".into(), e.into())),
    }
    Value::Object(line).to_string()
}

impl Front for Lines {
    fn line(&mut self, line: &str) -> Asked {
        let mut fields = match serde_json::from_str(line) {
            Ok(Value::Object(fields)) => fields,
            Ok(_) => return Asked::Say(reply(None, Err("no JSON object".into()))),
            Err(e) => return Asked::Say(reply(None, Err(format!("no JSON object: {e}")))),
        };
        let id = fields.remove("id");
        let Some(Value::String(name)) = fields.remove("do") else {
            return Asked::Say(reply(id, Err("do is missing: the name of a function".into())));
        };
        match name.as_str() {
            "events" => match fields.get("on") {
                Some(Value::Bool(on)) => Asked::Notes(*on, reply(id, Ok(json!({ "on": on })))),
                _ => Asked::Say(reply(id, Err("events: on has to be true or false".into()))),
            },
            "help" => {
                let about = |t: &tools::Tool| json!({ "do": t.name, "about": t.about, "parameters": t.schema() });
                let list: Vec<Value> = tools::all(self.files).map(about).collect();
                Asked::Say(reply(id, Ok(json!({ "functions": list }))))
            }
            _ => {
                self.keys += 1;
                self.ids.insert(self.keys, id);
                Asked::Call { key: self.keys, name, args: fields }
            }
        }
    }

    fn answer(&mut self, key: Key, result: Result<Value, String>) -> Option<String> {
        self.ids.remove(&key).map(|id| reply(id, result))
    }

    fn note(&mut self, note: Value) -> Option<String> {
        Some(note.to_string())
    }

    fn name(&self) -> String {
        "script".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(l: &mut Lines, line: &str) -> Value {
        match l.line(line) {
            Asked::Say(s) => serde_json::from_str(&s).unwrap(),
            _ => panic!("{line}"),
        }
    }

    #[test]
    fn a_line_is_a_call() {
        let mut l = Lines::new(false);
        let Asked::Call { key, name, args } =
            l.line(r#"{"id":"a","do":"connect","call":"DB0XYZ"}"#)
        else {
            panic!()
        };
        assert_eq!((name.as_str(), &args["call"]), ("connect", &"DB0XYZ".into()));
        assert_eq!(args.len(), 1);
        let answer = l.answer(key, Ok(json!({ "channel": 1 })));
        assert_eq!(answer.as_deref(), Some(r#"{"channel":1,"id":"a","ok":true}"#));
        assert_eq!(l.answer(key, Ok(json!({}))), None);
        // without an id
        let Asked::Call { key, .. } = l.line(r#"{"do":"status"}"#) else { panic!() };
        assert_eq!(l.answer(key, Err("x".into())).as_deref(), Some(r#"{"error":"x","ok":false}"#));
    }

    #[test]
    fn what_is_no_request_is_answered_too() {
        let mut l = Lines::new(false);
        for line in ["nonsense", "[1]", r#"{"id":4}"#, r#"{"do":"events"}"#] {
            assert_eq!(said(&mut l, line)["ok"], false, "{line}");
        }
        assert_eq!(said(&mut l, r#"{"id":4}"#)["id"], 4);
        assert!(matches!(l.line(r#"{"do":"events","on":true}"#), Asked::Notes(true, _)));
        let help = said(&mut l, r#"{"do":"help"}"#);
        assert_eq!(help["functions"].as_array().unwrap().len(), tools::all(false).count());
    }
}
