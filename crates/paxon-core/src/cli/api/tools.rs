//! What scripts and AI agents can do: the functions with their parameters, one table for
//! `--api` and `--mcp`. The names stay: scripts use them.

use std::time::Duration;

use serde_json::{Map, Value, json};

/// A function of the interface.
#[derive(Debug)]
pub(super) struct Tool {
    pub(super) name: &'static str,
    /// It makes the station send, or ends a connection.
    pub(super) sends: bool,
    /// Only with a folder for files (`--files`).
    files: bool,
    pub(super) about: &'static str,
    params: &'static [Param],
}

#[derive(Debug)]
struct Param {
    name: &'static str,
    kind: Kind,
    required: bool,
    about: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Text,
    /// Text that may come as a number (a port).
    Name,
    Whole,
    Seconds,
    Switch,
}

const fn need(name: &'static str, kind: Kind, about: &'static str) -> Param {
    Param { name, kind, required: true, about }
}

const fn may(name: &'static str, kind: Kind, about: &'static str) -> Param {
    Param { name, kind, required: false, about }
}

const fn reads(name: &'static str, about: &'static str, params: &'static [Param]) -> Tool {
    Tool { name, sends: false, files: false, about, params }
}

const fn sends(name: &'static str, about: &'static str, params: &'static [Param]) -> Tool {
    Tool { name, sends: true, files: false, about, params }
}

const CHANNEL: Param = need("channel", Kind::Whole, "number of the channel");
const PORT: Param = may(
    "port",
    Kind::Name,
    "number or name of the port as status lists it, or \"paxnet\" for the node of this station; \
     not needed if only one port is ready",
);
const MY_CALL: Param =
    may("my_call", Kind::Text, "own callsign to use; without: the first one of the settings");
const WAIT: Param =
    may("wait", Kind::Seconds, "wait up to this many seconds for text of the other station");
const UNTIL: Param = may(
    "until",
    Kind::Text,
    "with wait: stop as soon as the text received has this in it, such as the prompt",
);
const QUIET: Param = may(
    "quiet",
    Kind::Seconds,
    "with wait: stop once text has come and then nothing more for so many seconds; 5 unless \
     until is given",
);

static TOOLS: [Tool; 13] = [
    reads(
        "status",
        "The station: own callsigns, ports (devices with their radio channels) and their state, \
         whether the node PaxNet runs.",
        &[],
    ),
    reads("channels", "The connections now, each on a channel, with files being sent.", &[]),
    reads(
        "read",
        "Text of a channel, oldest first, as blocks of one kind: received (from the other \
         station), sent (own text), status and info (from Paxon). Without after: the last lines. \
         next is where to go on: give it as after the next time.",
        &[
            CHANNEL,
            may("after", Kind::Text, "next of an earlier answer: only what came after it"),
            may("lines", Kind::Whole, "at most this many lines; 200 unless given"),
            WAIT,
            UNTIL,
            QUIET,
        ],
    ),
    reads(
        "monitor",
        "Frames heard and sent on the radio channels, oldest first; the last 2000 are kept.",
        &[
            may(
                "calls",
                Kind::Text,
                "only frames from, to or over these callsigns, separated by commas; * stands for \
                 any characters",
            ),
            may("port", Kind::Name, "only this port"),
            may("after", Kind::Text, "next of an earlier answer: only frames after it"),
            may("frames", Kind::Whole, "at most this many; 100 unless given"),
            may("wait", Kind::Seconds, "wait up to this many seconds for a frame"),
        ],
    ),
    reads("heard", "The stations heard, with path, level and how many seconds ago.", &[]),
    reads(
        "stations",
        "The station database: callsign, name, type and notes.",
        &[may("search", Kind::Text, "only stations with this in callsign, name or notes")],
    ),
    reads("paxnet", "The node PaxNet of this station: neighbours, destinations, visitors.", &[]),
    sends(
        "connect",
        "Connects to a station and waits until the connection is up. To read what the station \
         says first, call read with after = next of the answer. The connection ends with this \
         program at the latest.",
        &[
            need(
                "call",
                Kind::Text,
                "callsign, with digipeaters if needed: \"DB0XYZ\", \"DL1ABC via DB0XYZ\"",
            ),
            PORT,
            may("radio", Kind::Name, "radio channel of a port that has several, id or name"),
            MY_CALL,
            may("wait", Kind::Seconds, "wait up to this many seconds; 45 unless given"),
        ],
    ),
    sends(
        "send",
        "Sends a line of text (or several) on a connection. With wait it returns what comes \
         back, as read does; with wait 0 only next, to read from there.",
        &[CHANNEL, need("text", Kind::Text, "the text; a line end is added"), WAIT, UNTIL, QUIET],
    ),
    sends(
        "disconnect",
        "Ends the connection of a channel once all has been sent.",
        &[
            CHANNEL,
            may("now", Kind::Switch, "do not wait for text that has not gone out yet"),
            may("wait", Kind::Seconds, "wait up to this many seconds for the end; 30 unless given"),
        ],
    ),
    sends(
        "ping",
        "Sends one test frame to a station, without a connection, and measures the time until \
         its answer. Many stations do not answer.",
        &[need("call", Kind::Text, "callsign, with digipeaters if needed"), PORT, MY_CALL],
    ),
    Tool {
        name: "send_file",
        sends: true,
        files: true,
        about: "Sends a file of the folder for files on a connection. The other station has to \
                expect it. channels shows how far it is; read shows how it ended.",
        params: &[
            CHANNEL,
            need("file", Kind::Text, "name of the file in the folder"),
            may(
                "protocol",
                Kind::Text,
                "autobin (unless given), didadit, yapp, 7plus, gotext or text",
            ),
        ],
    },
    Tool {
        name: "received_file",
        sends: false,
        files: true,
        about: "Files received from other stations. Without name: the list, newest first. With \
                name: copies the file into the folder for files, and returns its text if it is \
                a text of up to 64 KB.",
        params: &[may("name", Kind::Text, "name of the file in the list")],
    },
];

/// The functions there are; `files`: with a folder for files.
pub(super) fn all(files: bool) -> impl Iterator<Item = &'static Tool> {
    TOOLS.iter().filter(move |t| files || !t.files)
}

/// The function `name`.
pub(super) fn find(name: &str, files: bool) -> Result<&'static Tool, String> {
    if let Some(t) = TOOLS.iter().find(|t| t.name == name) {
        if t.files && !files {
            return Err(format!("{name} needs a folder for files: start with --files FOLDER"));
        }
        return Ok(t);
    }
    let names: Vec<&str> = all(files).map(|t| t.name).collect();
    Err(format!("no function \"{name}\"; there are: {}", names.join(", ")))
}

impl Tool {
    /// The JSON schema of the parameters.
    pub(super) fn schema(&self) -> Value {
        let mut properties = Map::new();
        for p in self.params {
            let kind = match p.kind {
                Kind::Text | Kind::Name => "string",
                Kind::Whole => "integer",
                Kind::Seconds => "number",
                Kind::Switch => "boolean",
            };
            properties.insert(p.name.into(), json!({ "type": kind, "description": p.about }));
        }
        let required: Vec<&str> =
            self.params.iter().filter(|p| p.required).map(|p| p.name).collect();
        json!({
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        })
    }
}

/// The arguments of a call, checked against the table.
#[derive(Debug)]
pub(super) struct Args(Map<String, Value>);

impl Args {
    pub(super) fn of(tool: &Tool, given: Map<String, Value>) -> Result<Args, String> {
        let mut args = Map::new();
        for (name, value) in given {
            let Some(p) = tool.params.iter().find(|p| p.name == name) else {
                let names: Vec<&str> = tool.params.iter().map(|p| p.name).collect();
                let there = if names.is_empty() { "none".into() } else { names.join(", ") };
                return Err(format!("{}: no parameter \"{name}\"; there are: {there}", tool.name));
            };
            if value.is_null() {
                continue;
            }
            let wrong = |what: &str| format!("{}: {name} has to be {what}", tool.name);
            // (what a model writes as text is taken for what it means)
            let read = value.as_str().and_then(|s| s.trim().parse::<f64>().ok());
            let number = value.as_f64().or(read);
            let value = match p.kind {
                Kind::Text => value.as_str().map(Value::from).ok_or_else(|| wrong("text"))?,
                Kind::Name => match &value {
                    Value::Number(n) => n.to_string().into(),
                    Value::String(_) => value,
                    _ => return Err(wrong("text")),
                },
                Kind::Whole => number
                    .filter(|n| n.fract() == 0.0 && (0.0..=1e9).contains(n))
                    .map(|n| Value::from(n as u64))
                    .ok_or_else(|| wrong("a whole number"))?,
                Kind::Seconds => number
                    .filter(|n| (0.0..=1e9).contains(n))
                    .map(Value::from)
                    .ok_or_else(|| wrong("a number of seconds"))?,
                Kind::Switch => {
                    value.as_bool().map(Value::from).ok_or_else(|| wrong("true or false"))?
                }
            };
            args.insert(name, value);
        }
        if let Some(p) = tool.params.iter().find(|p| p.required && !args.contains_key(p.name)) {
            return Err(format!("{}: {} is missing ({})", tool.name, p.name, p.about));
        }
        Ok(Args(args))
    }

    pub(super) fn text(&self, name: &str) -> Option<&str> {
        self.0.get(name)?.as_str()
    }

    pub(super) fn whole(&self, name: &str) -> Option<usize> {
        usize::try_from(self.0.get(name)?.as_u64()?).ok()
    }

    pub(super) fn seconds(&self, name: &str) -> Option<Duration> {
        Duration::try_from_secs_f64(self.0.get(name)?.as_f64()?).ok()
    }

    pub(super) fn is_on(&self, name: &str) -> bool {
        self.0.get(name).and_then(Value::as_bool).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(tool: &str, given: Value) -> Result<Args, String> {
        let Value::Object(given) = given else { panic!() };
        Args::of(find(tool, true)?, given)
    }

    #[test]
    fn arguments_are_checked() {
        let a = args("connect", json!({ "call": "DB0XYZ", "port": 2, "wait": "7.5" })).unwrap();
        assert_eq!((a.text("call"), a.text("port")), (Some("DB0XYZ"), Some("2")));
        assert_eq!(a.seconds("wait"), Some(Duration::from_millis(7500)));
        let a = args("read", json!({ "channel": "3", "after": null })).unwrap();
        assert_eq!((a.whole("channel"), a.text("after")), (Some(3), None));
        for (tool, given, why) in [
            ("connect", json!({}), "call is missing"),
            ("connect", json!({ "call": 5 }), "has to be text"),
            ("read", json!({ "channel": 1.5 }), "a whole number"),
            ("read", json!({ "channel": -1 }), "a whole number"),
            ("read", json!({ "channel": 1, "wait": -3 }), "a number of seconds"),
            ("status", json!({ "x": 1 }), "no parameter \"x\"; there are: none"),
            ("nonsense", json!({}), "no function"),
        ] {
            let e = args(tool, given).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
    }

    #[test]
    fn files_only_with_a_folder() {
        assert!(find("send_file", false).unwrap_err().contains("--files"));
        assert!(find("send_file", true).is_ok());
        assert_eq!(all(true).count(), TOOLS.len());
        assert_eq!(all(false).count(), TOOLS.len() - 2);
    }

    /// Scripts and agents rely on the names: a change to them is seen here.
    #[test]
    fn the_names_stay() {
        let named = |t: &Tool| {
            let one = |p: &Param| format!("{}{}", p.name, if p.required { "!" } else { "" });
            format!("{}({})", t.name, t.params.iter().map(one).collect::<Vec<_>>().join(" "))
        };
        let names: Vec<String> = all(true).map(named).collect();
        assert_eq!(
            names,
            [
                "status()",
                "channels()",
                "read(channel! after lines wait until quiet)",
                "monitor(calls port after frames wait)",
                "heard()",
                "stations(search)",
                "paxnet()",
                "connect(call! port radio my_call wait)",
                "send(channel! text! wait until quiet)",
                "disconnect(channel! now wait)",
                "ping(call! port my_call)",
                "send_file(channel! file! protocol)",
                "received_file(name)",
            ]
        );
    }
}
