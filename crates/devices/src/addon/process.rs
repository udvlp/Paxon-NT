//! The program of an extension and the pipes to it.
//!
//! A thread writes, one reads and one takes what the program says on stderr: a program that
//! hangs blocks none of the device thread, which notices that nothing is answered any more.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use paxon_addon::{FromAddon, ToAddon, Unit};

/// How long the program may take to end once its stdin has closed.
const EXIT_TIMEOUT: Duration = Duration::from_secs(2);
/// Characters of a line of stderr that go to the log, and lines that wait at most.
const MAX_LINE: usize = 200;
const MAX_LINES: usize = 50;

pub(super) struct Process {
    /// None: played by a thread of the tests.
    child: Option<Child>,
    units: Option<Sender<Vec<u8>>>,
    answers: Receiver<io::Result<Unit<FromAddon>>>,
    log: Option<Receiver<String>>,
}

impl Process {
    /// Starts `program` in its folder.
    pub fn start(program: &Path) -> io::Result<Process> {
        let mut command = Command::new(program);
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Some(folder) = program.parent() {
            command.current_dir(folder);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command.spawn()?;
        let (Some(stdin), Some(stdout), Some(stderr)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            unreachable!("all three are piped");
        };
        // (from here on dropping it ends the program)
        let (_, answers) = mpsc::channel();
        let mut process = Process { child: Some(child), units: None, answers, log: None };
        (process.units, process.answers) = pipes(stdout, stdin)?;
        process.log = Some(lines(stderr)?);
        Ok(process)
    }

    /// A program played by the test at the other ends of the pipes.
    #[cfg(test)]
    pub fn played(from: impl Read + Send + 'static, to: impl Write + Send + 'static) -> Process {
        let (units, answers) = pipes(from, to).expect("threads");
        Process { child: None, units, answers, log: None }
    }

    /// Hands it over; what cannot be written any more shows in [`Process::receive`].
    pub fn send(&self, unit: &Unit<ToAddon>) -> io::Result<()> {
        let bytes = unit.to_bytes()?;
        if let Some(units) = &self.units {
            let _ = units.send(bytes);
        }
        Ok(())
    }

    /// What it says next; None: nothing within `timeout`. Err: why it says nothing any more.
    pub fn receive(&mut self, timeout: Duration) -> Result<Option<Unit<FromAddon>>, String> {
        match self.answers.recv_timeout(timeout) {
            Ok(Ok(unit)) => Ok(Some(unit)),
            Ok(Err(e)) if e.kind() == io::ErrorKind::InvalidData => {
                Err(format!("the extension is not understood: {e}"))
            }
            Ok(Err(_)) | Err(RecvTimeoutError::Disconnected) => Err(self.end()),
            Err(RecvTimeoutError::Timeout) => Ok(None),
        }
    }

    /// How it has ended.
    fn end(&mut self) -> String {
        let status = match self.child.as_mut().map(|c| wait(c, EXIT_TIMEOUT)) {
            Some(Some(status)) => format!(" ({status})"),
            _ => String::new(),
        };
        format!("the extension has ended{status}")
    }

    /// The lines it has written to stderr.
    pub fn lines(&self) -> impl Iterator<Item = String> {
        self.log.iter().flat_map(Receiver::try_iter)
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // the thread that writes ends with it and closes stdin
        self.units = None;
        if let Some(child) = &mut self.child
            && wait(child, EXIT_TIMEOUT).is_none()
        {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Waits for its end; None: it runs on.
fn wait(child: &mut Child, timeout: Duration) -> Option<std::process::ExitStatus> {
    let until = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(None) if Instant::now() < until => thread::sleep(Duration::from_millis(5)),
            Ok(status) => return status,
            Err(_) => return None,
        }
    }
}

type Pipes = (Option<Sender<Vec<u8>>>, Receiver<io::Result<Unit<FromAddon>>>);

/// The threads that write and read.
fn pipes(
    mut from: impl Read + Send + 'static,
    mut to: impl Write + Send + 'static,
) -> io::Result<Pipes> {
    let (units, rx) = mpsc::channel::<Vec<u8>>();
    thread::Builder::new().name("addon-write".into()).spawn(move || {
        for bytes in rx {
            if to.write_all(&bytes).and_then(|()| to.flush()).is_err() {
                break;
            }
        }
    })?;
    let (tx, answers) = mpsc::channel();
    thread::Builder::new().name("addon-read".into()).spawn(move || {
        while let Some(unit) = Unit::read(&mut from).transpose() {
            let end = unit.is_err();
            if tx.send(unit).is_err() || end {
                break;
            }
        }
    })?;
    Ok((Some(units), answers))
}

/// The thread that takes the lines of stderr; those nobody has taken in time get lost.
fn lines(stderr: impl Read + Send + 'static) -> io::Result<Receiver<String>> {
    let (tx, rx) = mpsc::sync_channel(MAX_LINES);
    thread::Builder::new().name("addon-log".into()).spawn(move || {
        let mut from = BufReader::new(stderr);
        let mut line = Vec::new();
        loop {
            line.clear();
            // (a line without an end is taken in pieces)
            match (&mut from).take(4096).read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            let text = String::from_utf8_lossy(&line);
            let text: String =
                text.trim_end().chars().filter(|c| !c.is_control()).take(MAX_LINE).collect();
            if let Err(mpsc::TrySendError::Disconnected(_)) = tx.try_send(text) {
                break;
            }
        }
    })?;
    Ok(rx)
}
