//! `--api` and `--mcp`: the core that runs worked by a script or an AI agent, over standard
//! input and output. Both have the same functions ([`tools`]); what they do is in [`session`].
//! The connections made here end with the program.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use paxcore::{CoreLink, Event, Waker};
use paxon_link::access::Access;
use paxon_link::link::{CoreChoice, RemoteLink, computer_name};
use serde_json::{Map, Value, json};

use self::folder::Folder;
use self::session::{Key, Out, Session};
use super::{running, status};

mod files;
mod folder;
mod frames;
mod lines;
mod mcp;
mod session;
mod text;
mod tools;

/// The longest a call waits: a script knows what it does; agents give a call up after a minute.
const SCRIPT_WAITS: Duration = Duration::from_secs(3600);
const AGENT_WAITS: Duration = Duration::from_secs(50);

const GONE: &str = "the core has ended";

/// What a line of the input asks for.
enum Asked {
    Call {
        key: Key,
        name: String,
        args: Map<String, Value>,
    },
    /// The answer of a call is no longer wanted.
    Cancel(Key),
    /// Events are told from now on, or no longer; the answer.
    Notes(bool, String),
    /// An answer at once.
    Say(String),
    Nothing,
}

/// The protocol on standard input and output, line by line.
trait Front {
    fn line(&mut self, line: &str) -> Asked;
    /// The line that answers a call; None: nobody waits for it.
    fn answer(&mut self, key: Key, result: Result<Value, String>) -> Option<String>;
    /// The line that tells of an event.
    fn note(&mut self, note: Value) -> Option<String>;
    /// Who works the core, for its log.
    fn name(&self) -> String;
}

/// What the command line says.
#[derive(Debug, Default)]
pub(super) struct Options {
    /// `--mcp`, else `--api`.
    pub(super) mcp: bool,
    /// `--files FOLDER`
    pub(super) files: Option<PathBuf>,
    /// `--access FILE`: the core on another computer.
    pub(super) access: Option<PathBuf>,
}

/// The core that is worked.
enum There {
    Here { settings: PathBuf, or_service: bool },
    Elsewhere(Box<CoreChoice>),
}

/// What the loop is told.
enum Input {
    /// The core has events, or is gone.
    Wake,
    Line(String),
    End,
}

/// Works the core until the input ends; the exit code.
pub(super) fn run(settings: &Path, or_service: bool, options: Options) -> u8 {
    let said = |e: String| {
        eprintln!("{e}");
        status::NOT_RUNNING
    };
    let folder = match options.files.as_deref().map(Folder::open).transpose() {
        Ok(f) => f,
        Err(e) => return said(e),
    };
    let there = match &options.access {
        None => There::Here { settings: settings.into(), or_service },
        Some(file) => match access(file) {
            Ok(c) => There::Elsewhere(Box::new(c)),
            Err(e) => return said(e),
        },
    };
    let (tx, inputs) = mpsc::channel();
    let wake = {
        let tx = tx.clone();
        Arc::new(move || {
            let _ = tx.send(Input::Wake);
        })
    };
    let has_folder = folder.is_some();
    let front: Box<dyn Front> = if options.mcp {
        Box::new(mcp::Mcp::new(has_folder))
    } else {
        Box::new(lines::Lines::new(has_folder))
    };
    let limit = if options.mcp { AGENT_WAITS } else { SCRIPT_WAITS };
    let session = Session::new(folder, limit);
    let mut l = Loop { mcp: options.mcp, there, wake, front, session, link: None };
    // (an agent is told by its first call, when Paxon may have been started)
    if !options.mcp
        && let Err(e) = l.connect()
    {
        return said(e);
    }
    thread::spawn(move || read_lines(&tx));
    l.run(&inputs)
}

/// The core that the access line in `file` leads to.
fn access(file: &Path) -> Result<CoreChoice, String> {
    let at = file.display();
    let text = std::fs::read_to_string(file).map_err(|e| format!("{at}: {e}"))?;
    let line = text.trim_start_matches('\u{feff}').lines().map(str::trim);
    let line = line.into_iter().find(|l| !l.is_empty()).unwrap_or_default();
    // (the line has a key: it is not shown)
    let access = Access::parse(line).map_err(|_| format!("{at}: no access line (paxon://...)"))?;
    Ok(CoreChoice::from_access(&access))
}

/// The lines of the input to the loop.
fn read_lines(tx: &mpsc::Sender<Input>) {
    let mut input = std::io::stdin().lock();
    let mut line = Vec::new();
    while matches!(input.read_until(b'\n', &mut line), Ok(n) if n > 0) {
        let text = String::from_utf8_lossy(&line);
        let text = text.trim_start_matches('\u{feff}').trim();
        if !text.is_empty() && tx.send(Input::Line(text.into())).is_err() {
            return;
        }
        line.clear();
    }
    let _ = tx.send(Input::End);
}

struct Loop {
    mcp: bool,
    there: There,
    wake: Waker,
    front: Box<dyn Front>,
    session: Session,
    link: Option<RemoteLink>,
}

impl Loop {
    fn connect(&mut self) -> Result<(), String> {
        let name = format!("{} ({})", self.front.name(), computer_name());
        let wake = self.wake.clone();
        let link = match &self.there {
            There::Here { settings, or_service } => {
                let (_, core) = running::find(settings, *or_service)?;
                RemoteLink::connect_api(&core, name, wake)
            }
            There::Elsewhere(core) => core.connect_api(name, wake),
        };
        let link = link.map_err(|e| e.to_string())?;
        self.session.joined(link.link_state().map(|s| s.program).unwrap_or_default());
        self.link = Some(link);
        Ok(())
    }

    fn run(&mut self, inputs: &mpsc::Receiver<Input>) -> u8 {
        // the input has ended
        let mut ending = false;
        let code = loop {
            if self.give_out().is_err() {
                // (nobody reads any more)
                break 0;
            }
            if self.link.is_none() && !self.mcp {
                break status::TROUBLE;
            }
            if ending && (self.mcp || !self.session.busy()) {
                break 0;
            }
            let input = match self.session.next() {
                Some(t) => inputs.recv_timeout(t.saturating_duration_since(Instant::now())),
                None => inputs.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
            };
            match input {
                Ok(Input::Wake) => self.events(),
                Ok(Input::Line(line)) => {
                    if let Err(()) = self.line(&line) {
                        break 0;
                    }
                }
                Ok(Input::End) => ending = true,
                Err(_) => self.session.time(Instant::now()),
            }
        };
        if let Some(link) = self.link.take() {
            // (what was sent last goes out; the core ends the connections made here)
            Box::new(link).shutdown(false);
        }
        code
    }

    /// The events of the core.
    fn events(&mut self) {
        let Some(link) = &self.link else { return };
        let events = link.take_events();
        let mut gone = !link.connected();
        for e in &events {
            gone |= matches!(e, Event::Stopped { .. });
            self.session.event(e, Instant::now());
        }
        if gone {
            self.link = None;
            self.session.lost(GONE);
            if self.session.notes {
                let _ = self.note(json!({ "event": "ended", "reason": GONE }));
            }
        }
    }

    fn line(&mut self, line: &str) -> Result<(), ()> {
        match self.front.line(line) {
            Asked::Call { key, name, args } => {
                if !self.session.connected()
                    && let Err(e) = self.connect()
                {
                    let answer = self.front.answer(key, Err(e));
                    return answer.map_or(Ok(()), |a| print(&a));
                }
                self.session.call(key, &name, args, Instant::now());
            }
            Asked::Cancel(key) => self.session.cancel(key),
            Asked::Notes(on, answer) => {
                self.session.notes = on;
                return print(&answer);
            }
            Asked::Say(answer) => return print(&answer),
            Asked::Nothing => {}
        }
        Ok(())
    }

    fn note(&mut self, note: Value) -> Result<(), ()> {
        self.front.note(note).map_or(Ok(()), |n| print(&n))
    }

    /// Commands to the core, answers to the output.
    fn give_out(&mut self) -> Result<(), ()> {
        loop {
            let out = self.session.take_out();
            if out.is_empty() {
                return Ok(());
            }
            for o in out {
                match o {
                    Out::Core { key, command } => {
                        let Some(link) = &self.link else { continue };
                        if link.knows(&command) {
                            link.send(*command);
                        } else if let Some(key) = key {
                            self.session.not_known(key);
                        }
                    }
                    Out::Answer { key, result } => {
                        if let Some(answer) = self.front.answer(key, result) {
                            print(&answer)?;
                        }
                    }
                    Out::Note(note) => self.note(note)?,
                }
            }
        }
    }
}

/// A line for the script or agent, at once; an error: it is gone.
fn print(line: &str) -> Result<(), ()> {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{line}").and_then(|()| out.flush()).map_err(|_| ())
}
