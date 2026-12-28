//! Reading and writing at the same time on Windows: a serial port or a named pipe opened with
//! `FILE_FLAG_OVERLAPPED`. Without it Windows serialises the I/O of a file object, also that of a
//! copy of its handle: a write waited until the read beside it had returned.

use std::fs::File;
use std::io::{self, ErrorKind, Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::ptr;
use std::time::Duration;

use windows_sys::Win32::Foundation::{
    ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_PIPE_NOT_CONNECTED, WAIT_OBJECT_0,
};
use windows_sys::Win32::Storage::FileSystem::{ReadFile, WriteFile};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

/// One end, the reading or the writing one, of a file opened with `FILE_FLAG_OVERLAPPED`; the
/// other is a copy ([`Duplex::try_clone`]), so that each has an event of its own.
pub(super) struct Duplex {
    file: File,
    /// Told by Windows when what this end has begun is done.
    event: OwnedHandle,
    /// A read that has no bytes yet is broken off after this. (Of a serial port only one that
    /// the driver has not ended by itself, as the port's timeouts say.)
    limit: Duration,
}

impl Duplex {
    /// `file` must have been opened with `FILE_FLAG_OVERLAPPED`.
    pub fn new(file: File, limit: Duration) -> io::Result<Duplex> {
        // SAFETY: default security, no name; a manual-reset event, as `GetOverlappedResult`
        // wants it
        let event = unsafe { CreateEventW(ptr::null(), 1, 0, ptr::null()) };
        if event.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the event made above, owned from here on
        let event = unsafe { OwnedHandle::from_raw_handle(event) };
        Ok(Duplex { file, event, limit })
    }

    pub fn try_clone(&self) -> io::Result<Duplex> {
        Duplex::new(self.file.try_clone()?, self.limit)
    }

    /// Runs what `begin` begins to its end and gives the number of bytes; what is not done
    /// after `limit` is broken off (`TimedOut`, unless there are some). `begin` returns what
    /// `ReadFile` or `WriteFile` does; its buffer is borrowed by the caller until this returns,
    /// and nothing is under way any more then.
    fn run(
        &mut self,
        limit: Option<Duration>,
        begin: impl FnOnce(RawHandle, *mut OVERLAPPED) -> i32,
    ) -> io::Result<usize> {
        let (file, event) = (self.file.as_raw_handle(), self.event.as_raw_handle());
        // SAFETY: OVERLAPPED is plain data
        let mut state: OVERLAPPED = unsafe { std::mem::zeroed() };
        state.hEvent = event;
        let state = &raw mut state;
        if begin(file, state) == 0 {
            let e = io::Error::last_os_error();
            if e.raw_os_error() != Some(ERROR_IO_PENDING as i32) {
                return Err(e);
            }
        }
        let mut broken_off = false;
        if let Some(limit) = limit {
            let ms = limit.as_millis().min(u128::from(u32::MAX - 1)) as u32;
            // SAFETY: the event is this end's
            if unsafe { WaitForSingleObject(event, ms) } != WAIT_OBJECT_0 {
                broken_off = true;
                // SAFETY: `state` is that of the operation begun above. (It may be done just
                // now: then there is nothing to break off, and its bytes count.)
                unsafe { CancelIoEx(file, state) };
            }
        }
        let mut n = 0;
        // SAFETY: as above; this waits until the operation is done or broken off, so that
        // neither `state` nor the buffer is used after it
        if unsafe { GetOverlappedResult(file, state, &raw mut n, 1) } != 0 {
            return Ok(n as usize);
        }
        let e = io::Error::last_os_error();
        match (broken_off, n) {
            (true, 0) => Err(ErrorKind::TimedOut.into()),
            (true, n) => Ok(n as usize),
            (false, _) => Err(e),
        }
    }
}

impl AsRawHandle for Duplex {
    fn as_raw_handle(&self) -> RawHandle {
        self.file.as_raw_handle()
    }
}

impl Read for Duplex {
    /// `TimedOut` without bytes, no bytes once the other end of a pipe has gone.
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let len = buf.len().try_into().unwrap_or(u32::MAX);
        let read = self.run(Some(self.limit), |file, state| {
            // SAFETY: `buf` has room for `len` bytes and outlives the operation (see `run`)
            unsafe { ReadFile(file, buf.as_mut_ptr(), len, ptr::null_mut(), state) }
        });
        match read {
            Ok(0) => Err(ErrorKind::TimedOut.into()),
            Err(e)
                if matches!(
                    e.raw_os_error().map(|c| c as u32),
                    Some(ERROR_BROKEN_PIPE | ERROR_PIPE_NOT_CONNECTED)
                ) =>
            {
                Ok(0)
            }
            r => r,
        }
    }
}

impl Write for Duplex {
    /// Waits until the driver has taken the bytes: a serial port has a timeout for it (then
    /// fewer of them, or none), and a write to a pipe is not broken off, as nobody could say
    /// how much of it the other end has.
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let len = buf.len().try_into().unwrap_or(u32::MAX);
        self.run(None, |file, state| {
            // SAFETY: `buf` has `len` bytes and outlives the operation (see `run`)
            unsafe { WriteFile(file, buf.as_ptr(), len, ptr::null_mut(), state) }
        })
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
