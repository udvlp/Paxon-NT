//! The extension's side of the pipes. A program begins with [`Core::on_stdio`], answers the
//! [`Hello`] with [`Core::hello`] and takes one unit after the other with [`Core::receive`] until
//! there is none. What it writes to stderr goes to the log of the core.

use std::collections::BTreeMap;
use std::io::{self, BufWriter, Read, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use crate::message::{FromAddon, ToAddon, Unit};
use crate::{OLDEST, VERSION};

/// Once the core has gone, the program has this long to end by itself.
const LAST_MOMENT: Duration = Duration::from_secs(1);

/// What the core has told to begin with ([`ToAddon::Hello`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hello {
    pub settings: BTreeMap<String, String>,
    pub monitor: u32,
    pub calls: Vec<String>,
}

impl Hello {
    /// The value of a setting; empty: the core has none.
    pub fn setting(&self, key: &str) -> &str {
        self.settings.get(key).map_or("", String::as_str)
    }
}

/// The core at the other end of the pipes.
pub struct Core {
    units: Receiver<Unit<ToAddon>>,
    out: Box<dyn Write + Send>,
}

impl Core {
    /// Over stdin and stdout. The program ends with the core, also when it hangs then.
    pub fn on_stdio() -> io::Result<(Core, Hello)> {
        let gone = || {
            thread::sleep(LAST_MOMENT);
            std::process::exit(1);
        };
        Core::over(io::stdin(), Box::new(BufWriter::new(io::stdout())), gone)
    }

    /// Over other pipes; `gone` runs in the thread that reads, once nothing more comes.
    pub fn over(
        mut from: impl Read + Send + 'static,
        out: Box<dyn Write + Send>,
        gone: impl FnOnce() + Send + 'static,
    ) -> io::Result<(Core, Hello)> {
        let (tx, units) = mpsc::channel();
        thread::Builder::new().name("addon-read".into()).spawn(move || {
            loop {
                match Unit::read(&mut from) {
                    Ok(Some(unit)) => {
                        if tx.send(unit).is_err() {
                            break;
                        }
                    }
                    Ok(None) => break,
                    Err(e) => {
                        eprintln!("the core is not understood: {e}");
                        break;
                    }
                }
            }
            drop(tx);
            gone();
        })?;
        let mut core = Core { units, out };
        match core.receive() {
            Some(Unit::Message(ToAddon::Hello { version, settings, monitor, calls })) => {
                if version < OLDEST {
                    let error = format!("the core has version {version} of the interface");
                    core.refuse(&error)?;
                    return Err(io::Error::new(io::ErrorKind::InvalidData, error));
                }
                Ok((core, Hello { settings, monitor, calls }))
            }
            _ => Err(io::Error::new(io::ErrorKind::InvalidData, "started by the core only")),
        }
    }

    /// It can work; `text` stands in the status of the device.
    pub fn hello(&mut self, text: &str) -> io::Result<()> {
        self.tell(FromAddon::Hello { version: VERSION, text: text.into(), error: None })
    }

    /// It cannot, because of `error`.
    pub fn refuse(&mut self, error: &str) -> io::Result<()> {
        let error = Some(error.into());
        self.tell(FromAddon::Hello { version: VERSION, text: String::new(), error })
    }

    /// Waits for what comes next; None: the core has gone, or wants nothing more.
    pub fn receive(&mut self) -> Option<Unit<ToAddon>> {
        self.units.recv().ok()
    }

    /// As [`Core::receive`], but Ok(None) when nothing comes within `timeout`.
    pub fn receive_within(&mut self, timeout: Duration) -> Result<Option<Unit<ToAddon>>, Gone> {
        match self.units.recv_timeout(timeout) {
            Ok(unit) => Ok(Some(unit)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(Gone),
        }
    }

    pub fn tell(&mut self, message: FromAddon) -> io::Result<()> {
        Unit::Message(message).write(&mut self.out)
    }

    /// The samples of a transmission; [`ToAddon::Sent`] follows once they are out, and only then
    /// may the next one be handed over.
    pub fn transmit(&mut self, samples: Vec<f32>) -> io::Result<()> {
        Unit::<FromAddon>::Samples(samples).write(&mut self.out)
    }
}

/// The core has gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gone;
