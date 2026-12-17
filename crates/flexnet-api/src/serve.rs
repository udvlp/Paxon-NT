//! The helper's side of the pipe: reads requests, calls the kernel, writes responses.

use std::collections::VecDeque;
use std::io::{self, Read, Write};

use crate::proto::{PROTOCOL_VERSION, Request, Response, fault, read_message, write_message};
use crate::{Kernel, KernelError};

/// Frames built for a connect that the helper keeps. Paxon uses a frame only right after
/// building it (`build_frame`, `qso_of`, `connect`), so the oldest ones can go.
const KEPT_FRAMES: usize = 16;

/// Runs the helper: answers the handshake with the outcome of `open`, then serves requests
/// until `input` ends or Paxon sends [`Request::Exit`]. An error of the pipe ends it as well.
/// The kernel is opened only after a valid handshake: one opened and not served would leave
/// the application registered in it.
pub fn serve<K: Kernel>(
    open: impl FnOnce() -> Result<K, KernelError>,
    input: &mut impl Read,
    output: &mut impl Write,
) -> io::Result<()> {
    let Some(body) = read_message(input)? else {
        return Ok(());
    };
    // the handshake answer carries the reason as a code (`KernelError::code`, `fault`): Paxon
    // shows it as the device error
    let kernel = match Request::decode(&body) {
        Ok(Request::Hello { version: PROTOCOL_VERSION }) => open().map_err(|e| e.code()),
        Ok(Request::Hello { version }) => Err(fault::version(PROTOCOL_VERSION, version)),
        Ok(other) => Err(fault::no_hello(&format!("{other:?}"))),
        Err(e) => Err(fault::invalid(&e)),
    };
    let mut kernel = match kernel {
        Ok(mut k) => {
            let r = Response::Hello { version: PROTOCOL_VERSION, kernel: Ok(k.digi()) };
            if let Err(e) = write_message(output, &r.encode()) {
                k.exit();
                return Err(e);
            }
            k
        }
        Err(e) => {
            let r = Response::Hello { version: PROTOCOL_VERSION, kernel: Err(e) };
            return write_message(output, &r.encode());
        }
    };

    requests(&mut kernel, input, output)
}

/// Serves requests until `input` ends, the pipe fails or Paxon sends [`Request::Exit`]. The
/// kernel is always left: without `Exit` (Paxon crashed or was killed) the application would
/// stay registered in the kernel.
fn requests<K: Kernel>(
    kernel: &mut K,
    input: &mut impl Read,
    output: &mut impl Write,
) -> io::Result<()> {
    let mut frames: VecDeque<(u32, K::Frame)> = VecDeque::new();
    let mut next_id: u32 = 0;
    let mut serve = || -> io::Result<bool> {
        while let Some(body) = read_message(input)? {
            let (response, end) = match Request::decode(&body) {
                Ok(r) => {
                    let end = r == Request::Exit;
                    (call(kernel, &mut frames, &mut next_id, r), end)
                }
                Err(e) => (Response::Error(fault::invalid(&e)), false),
            };
            write_message(output, &response.encode())?;
            if end {
                return Ok(true);
            }
        }
        Ok(false)
    };
    let result = serve();
    if !matches!(result, Ok(true)) {
        kernel.set_monitor(false);
        kernel.exit();
    }
    result.map(|_| ())
}

/// One kernel call.
fn call<K: Kernel>(
    k: &mut K,
    frames: &mut VecDeque<(u32, K::Frame)>,
    next_id: &mut u32,
    r: Request,
) -> Response {
    fn frame<F>(frames: &mut VecDeque<(u32, F)>, id: u32) -> Option<&mut F> {
        frames.iter_mut().find(|(i, _)| *i == id).map(|(_, f)| f)
    }
    match r {
        Request::Hello { .. } => Response::Error(fault::HELLO_TWICE.to_string()),
        Request::Version => Response::Text(k.version()),
        Request::Channels => Response::Channels(k.channels()),
        Request::Cmd { func, qso } => {
            k.cmd(func, qso);
            Response::Unit
        }
        Request::Stat { func, qso } => Response::U16(k.stat(func, qso)),
        Request::FramePath { qso } => Response::Path(k.frame_path(qso)),
        Request::GetI { qso } => Response::Data(k.get_i(qso)),
        Request::Ialloc { qso, len } => Response::Bool(k.ialloc(qso, len as usize)),
        Request::SendFrame { qso, data } => {
            k.send_frame(qso, &data);
            Response::Unit
        }
        Request::GetSabm { call } => Response::U16(k.get_sabm(&call)),
        Request::SendUi { src, dest, text } => Response::Bool(k.send_ui(&src, &dest, &text)),
        Request::BuildFrame { src, path, port } => {
            let (f, path) = k.build_frame(&src, &path, port);
            *next_id = next_id.wrapping_add(1);
            if frames.len() >= KEPT_FRAMES {
                frames.pop_front();
            }
            frames.push_back((*next_id, f));
            Response::Frame { id: *next_id, path }
        }
        // a frame no longer kept: no QSO
        Request::QsoOf { frame: id } => Response::U16(frame(frames, id).map_or(0, |f| k.qso_of(f))),
        Request::Connect { frame: id } => {
            Response::U16(frame(frames, id).map_or(0, |f| k.connect(f)))
        }
        Request::SetMonitor { on } => {
            k.set_monitor(on);
            Response::Unit
        }
        Request::MonitorActive => Response::Bool(k.monitor_active()),
        Request::NextMonitor => Response::Monitor(k.next_monitor()),
        Request::Exit => {
            k.exit();
            Response::Unit
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakeKernel;

    fn exchange(kernel: Result<FakeKernel, KernelError>, requests: &[Request]) -> Vec<Response> {
        let mut input = Vec::new();
        for r in requests {
            write_message(&mut input, &r.encode()).unwrap();
        }
        let mut output = Vec::new();
        serve(move || kernel, &mut input.as_slice(), &mut output).unwrap();
        let mut out = output.as_slice();
        let mut v = Vec::new();
        while let Some(b) = read_message(&mut out).unwrap() {
            v.push(Response::decode(&b).unwrap());
        }
        v
    }

    #[test]
    fn handshake_and_calls() {
        let hello = Request::Hello { version: PROTOCOL_VERSION };
        let r = exchange(
            Ok(FakeKernel::default()),
            &[
                hello.clone(),
                Request::BuildFrame { src: "DL1XYZ".into(), path: "DB0ABC".into(), port: 0 },
                Request::Connect { frame: 1 },
                Request::Connect { frame: 99 },
                Request::Exit,
                // not answered: the helper has ended
                Request::Version,
            ],
        );
        assert_eq!(r.len(), 5);
        assert_eq!(r[0], Response::Hello { version: PROTOCOL_VERSION, kernel: Ok(false) });
        assert!(matches!(r[1], Response::Frame { id: 1, .. }));
        assert_eq!(r[2], Response::U16(1));
        assert_eq!(r[3], Response::U16(0));
        assert_eq!(r[4], Response::Unit);

        let r = exchange(Err(KernelError::DllNotFound(String::new())), &[hello, Request::Version]);
        assert_eq!(
            r,
            [Response::Hello { version: PROTOCOL_VERSION, kernel: Err("dll-not-found".into()) }]
        );
        let r = exchange(Ok(FakeKernel::default()), &[Request::Hello { version: 999 }]);
        let Response::Hello { kernel: Err(e), .. } = &r[0] else { panic!("{r:?}") };
        assert_eq!(
            fault::parse(e),
            Some(fault::Fault::Version { helper: PROTOCOL_VERSION, paxon: 999 })
        );
        let r = exchange(Ok(FakeKernel::default()), &[Request::Version]);
        let Response::Hello { kernel: Err(e), .. } = &r[0] else { panic!("{r:?}") };
        assert_eq!(fault::parse(e), Some(fault::Fault::NoHello("Version".into())));
    }

    /// Without a valid handshake the kernel is not opened (nothing to leave).
    #[test]
    fn kernel_opened_only_after_the_handshake() {
        for requests in [vec![], vec![Request::Hello { version: 999 }], vec![Request::Version]] {
            let mut input = Vec::new();
            for r in &requests {
                write_message(&mut input, &r.encode()).unwrap();
            }
            let mut opened = false;
            let open = || {
                opened = true;
                Ok(FakeKernel::default())
            };
            serve(open, &mut input.as_slice(), &mut Vec::new()).unwrap();
            assert!(!opened, "{requests:?}");
        }
    }

    /// Paxon is gone without `Exit`: the helper leaves the kernel itself.
    #[test]
    fn kernel_left_when_input_ends() {
        let pipe = |requests: &[Request]| {
            let mut input = Vec::new();
            for r in requests {
                write_message(&mut input, &r.encode()).unwrap();
            }
            input
        };
        let mut k = FakeKernel::default();
        let input = pipe(&[Request::SetMonitor { on: true }, Request::Version]);
        requests(&mut k, &mut input.as_slice(), &mut Vec::new()).unwrap();
        assert!(k.exited());
        assert!(!k.monitor_active());

        // the pipe to Paxon fails
        struct Broken;
        impl Write for Broken {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let mut k = FakeKernel::default();
        let input = pipe(&[Request::Version]);
        assert!(requests(&mut k, &mut input.as_slice(), &mut Broken).is_err());
        assert!(k.exited());

        // with `Exit` the kernel is left once
        let mut k = FakeKernel::default();
        let input = pipe(&[Request::SetMonitor { on: true }, Request::Exit]);
        requests(&mut k, &mut input.as_slice(), &mut Vec::new()).unwrap();
        assert!(k.exited());
        assert!(k.monitor_active());
    }

    #[test]
    fn frames_are_dropped_after_a_while() {
        let mut reqs = vec![Request::Hello { version: PROTOCOL_VERSION }];
        for _ in 0..KEPT_FRAMES + 1 {
            reqs.push(Request::BuildFrame { src: "DL1XYZ".into(), path: "DB0ABC".into(), port: 0 });
        }
        reqs.push(Request::Connect { frame: 1 });
        reqs.push(Request::Connect { frame: 2 });
        let r = exchange(Ok(FakeKernel::default()), &reqs);
        assert_eq!(r[r.len() - 2], Response::U16(0));
        assert_eq!(r[r.len() - 1], Response::U16(1));
    }
}
