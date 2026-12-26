//! `--node CALL`: the prompt of PaxNet in the terminal. The core connects CALL to its PaxNet as
//! its operator does from a window, so no password is asked, and all commands of the sysop are
//! there.

use std::io::{BufRead, IsTerminal, Write};
use std::path::Path;
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use config::Config;
use paxcore::{ChannelNo, Command, Console, CoreLink, Event, OutputKind, RequestId};
use paxon_link::link::RemoteLink;

use super::running;
use super::status::Places;

/// How long the core has for its answers.
const ANSWER: Duration = Duration::from_secs(10);
/// The input has come from a file or a program and is at its end: how long PaxNet is silent
/// before the connection is ended.
const SILENT: Duration = Duration::from_secs(2);

/// What the loop is told.
enum Input {
    /// The core has events, or is gone.
    Wake,
    Line(String),
    End,
}

/// Connects `call` to PaxNet and passes lines on until one side ends it.
pub(super) fn run(settings: &Path, or_service: bool, call: &str) -> Result<(), String> {
    let me = paxtypes::Callsign::parse(call).ok_or_else(|| format!("{call} is no callsign"))?;
    // (without an SSID the core takes a free one)
    let me = if call.contains('-') { me.to_string() } else { call.trim().to_uppercase() };
    let (tx, inputs) = mpsc::channel();
    let wake = {
        let tx = tx.clone();
        Arc::new(move || {
            let _ = tx.send(Input::Wake);
        })
    };
    let (_, link) = running::connect(settings, or_service, wake)?;
    let mut s = Session { link, inputs, channel: None, before: Vec::new(), echo: false };

    let request = RequestId(1);
    s.link.send(Command::CoreSettings { request });
    let port = s.answer(|e| match e {
        Event::CoreSettings { settings, device_numbers, .. } => {
            let config = Config::from_toml_tolerant(settings).ok()?.value;
            Some(Places::new(&config, device_numbers.clone()).node())
        }
        _ => None,
    })?;
    s.link.send(Command::NodeState { request });
    let node = s.answer(|e| match e {
        Event::NodeState { state, .. } => Some(state.call.clone()),
        _ => None,
    })?;
    let port = port.filter(|_| !node.is_empty()).ok_or("PaxNet does not run on this core")?;
    s.before.clear();
    s.link.send(Command::Connect {
        request,
        channel: None,
        port,
        radio: None,
        my_call: me,
        path: node.clone(),
    });
    let connected = s.answer(|e| match e {
        Event::ConnectResult { channel, result, .. } => Some(result.map(|()| *channel)),
        _ => None,
    })?;
    let channel = connected.map_err(|e| format!("{node}: {e}"))?;
    s.channel = Some(channel.ok_or("the core has no channel")?);

    let terminal = std::io::stdin().is_terminal();
    // what is typed stands in the terminal already
    s.echo = !terminal;
    thread::spawn(move || read_lines(&tx));
    s.talk(terminal)
}

/// The lines of the input to the loop.
fn read_lines(tx: &mpsc::Sender<Input>) {
    let mut input = std::io::stdin().lock();
    let mut line = Vec::new();
    while matches!(input.read_until(b'\n', &mut line), Ok(n) if n > 0) {
        let text = String::from_utf8_lossy(&line).trim_end_matches(['\r', '\n']).to_string();
        line.clear();
        if tx.send(Input::Line(text)).is_err() {
            return;
        }
    }
    let _ = tx.send(Input::End);
}

struct Session {
    link: RemoteLink,
    inputs: mpsc::Receiver<Input>,
    /// The channel of the connection, once the core has told it.
    channel: Option<ChannelNo>,
    /// What came for the consoles before.
    before: Vec<Event>,
    /// The lines sent are shown.
    echo: bool,
}

const GONE: &str = "the core has ended";

impl Session {
    /// The first event `f` takes; what came after it is kept.
    fn answer<T>(&mut self, f: impl Fn(&Event) -> Option<T>) -> Result<T, String> {
        let until = Instant::now() + ANSWER;
        loop {
            let mut found = None;
            for e in self.link.take_events() {
                if found.is_none() {
                    found = f(&e);
                }
                self.before.push(e);
            }
            if let Some(found) = found {
                return Ok(found);
            }
            if !self.link.connected() {
                return Err(GONE.into());
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err("the core does not answer".into());
            }
            let _ = self.inputs.recv_timeout(left.min(Duration::from_secs(1)));
        }
    }

    /// Passes text both ways until the connection has ended; `terminal`: the end of the input
    /// (Ctrl+D) ends it at once.
    fn talk(&mut self, terminal: bool) -> Result<(), String> {
        let Some(channel) = self.channel else { return Ok(()) };
        // the input has ended: when the connection is to be, too
        let mut end: Option<Instant> = None;
        let mut ending = false;
        loop {
            let mut events = std::mem::take(&mut self.before);
            events.extend(self.link.take_events());
            let mut out = String::new();
            let mut ended = false;
            for e in &events {
                ended |= matches!(e, Event::Disconnected { channel: c, .. } if *c == channel);
                if let Some(text) = self.shown(e, channel) {
                    out.push_str(&plain(text));
                }
            }
            if !out.is_empty() {
                let mut stdout = std::io::stdout().lock();
                // (nobody reads any more: the connection ends with this program)
                if stdout.write_all(out.as_bytes()).and_then(|()| stdout.flush()).is_err() {
                    return Ok(());
                }
                end = end.map(|_| Instant::now() + SILENT);
            }
            if ended {
                return Ok(());
            }
            if !self.link.connected() || events.iter().any(is_stop) {
                return Err(GONE.into());
            }
            if !ending && end.is_some_and(|t| Instant::now() >= t) {
                ending = true;
                self.link.send(Command::Disconnect { channel });
            }
            let wait = match end {
                Some(t) if !ending => t.saturating_duration_since(Instant::now()),
                _ => Duration::from_secs(1),
            };
            match self.inputs.recv_timeout(wait) {
                Ok(Input::Line(text)) => {
                    self.link.send(Command::SendCommand { channel, text: text + "\n" });
                }
                Ok(Input::End) => {
                    end = Some(Instant::now() + if terminal { Duration::ZERO } else { SILENT });
                }
                Ok(Input::Wake) | Err(_) => {}
            }
        }
    }

    /// The text of the event for the terminal.
    fn shown<'a>(&self, e: &'a Event, channel: ChannelNo) -> Option<&'a str> {
        match e {
            Event::Output { channel: Console::Channel(c), kind, text } if *c == channel => {
                (self.echo || *kind != OutputKind::Sent).then_some(text)
            }
            _ => None,
        }
    }
}

fn is_stop(e: &Event) -> bool {
    matches!(e, Event::Stopped { .. })
}

/// The text without control characters: stations further on do not steer the terminal.
fn plain(text: &str) -> String {
    text.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_station_does_not_steer_the_terminal() {
        assert_eq!(plain("a\u{1b}[2Jb\u{7}\u{9b}c\td\n"), "a[2Jbc\td\n");
    }
}
