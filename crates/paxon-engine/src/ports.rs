//! The devices of the `devices` crate as ports of the core (building, opening, sending,
//! closing).
//!
//! A device runs in threads of its own and reports through a channel of `DeviceMessage`s. The
//! adapter starts it in `Port::open`, waits a short time for it to open (so that a port that
//! cannot be opened shows its error at once) and then hands what the device reports to the
//! core's `PortSink`, in the device's own thread.

use portable::time::{Duration, Instant};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};

use devices::tnc::TncKind;
use devices::{
    AgwpeFault, Detail, Device, DeviceEvent, EventSink, FlexFault, FlexStart, ResyncStep,
    StreamFault,
};
use paxcore::{
    BuiltDevice, DeviceFactory, DeviceKind, DeviceStatus, ExtensionInfo, Port, PortError, PortInfo,
    PortSink,
};

use paxon_addon::description::{self, Fault, Found};

use crate::specs::{self, DeviceSpec};

/// How long `open` waits for the device to report that it is open. A device still starting
/// after that (a name lookup, a 6PACK or SRP TNC that does not answer yet) goes on in the background.
const OPEN_WAIT: Duration = Duration::from_secs(2);

/// The devices of the settings as the core builds them for its ports: frame ports with the
/// layer 2 parameters of the device, link ports (hostmode TNC, FlexNet) with their opener.
#[derive(Default)]
pub struct Devices {
    /// The settings file, next to which the user access over AXUDP keeps its stations; None: it
    /// does not.
    settings: Option<PathBuf>,
    /// None: ports of other Paxons cannot be opened.
    borrow: Option<Borrow>,
}

/// Makes the port of another Paxon that lends it (`paxon-core`, which has the connection to it).
pub type Borrow = Arc<dyn Fn(&config::PaxonSettings, PortInfo) -> Box<dyn Port> + Send + Sync>;

impl Devices {
    pub fn new(settings: Option<PathBuf>, borrow: Option<Borrow>) -> Devices {
        Devices { settings, borrow }
    }

    /// The folder of the extensions.
    fn extensions(&self) -> Option<PathBuf> {
        self.settings.as_deref().map(paxon_base::paths::extensions_path)
    }
}

impl DeviceFactory for Devices {
    fn build(&self, _port: paxcore::PortId, device: &DeviceKind) -> Option<BuiltDevice> {
        if let Some(mut spec) = specs::device_spec(device) {
            if let DeviceSpec::AxudpUsers(p) = &mut spec {
                let file = |s: &PathBuf| paxon_base::paths::axudp_users_path(s, p.local_port);
                p.file = self.settings.as_ref().map(file);
            }
            let params =
                specs::ax25_params(device).unwrap_or_else(|| ax25::Params::parse(spec.ax25_text()));
            let transport: Box<dyn Port> = match (device, &self.borrow) {
                (DeviceKind::Paxon(p), Some(borrow)) => borrow(p, spec.info()),
                _ => Box::new(DevicePort::new(spec)),
            };
            Some(BuiltDevice::Frame { transport, params })
        } else {
            let spec = specs::link_spec(device, self.extensions().as_deref())?;
            Some(BuiltDevice::Link { params: spec.params(), open: spec.opener() })
        }
    }

    fn info(&self, device: &DeviceKind) -> Option<PortInfo> {
        specs::device_spec(device).map(|s| s.info())
    }

    fn params(&self, device: &DeviceKind) -> Option<ax25::Params> {
        specs::ax25_params(device)
    }

    fn calibration(&self, device: &DeviceKind) -> paxcore::Calibration {
        specs::calibration(device)
    }

    fn hardware(&self) -> paxcore::Hardware {
        paxcore::Hardware {
            serial_ports: self.serial_ports(),
            modems: devices::aatis::list_modems(),
            sound_inputs: devices::soundmodem::input_devices(),
            sound_outputs: devices::soundmodem::output_devices(),
            interfaces: Vec::new(),
            system: std::env::consts::OS.into(),
            civ_ptt: true,
            sound_channels: true,
            sound_emphasis: true,
            robust_packet: true,
            user_login: true,
            cm108: devices::ptt::list_cm108(),
            extensions: self.extensions().map(|f| list_extensions(&f)).unwrap_or_default(),
        }
    }

    fn serial_ports(&self) -> Vec<String> {
        devices::tnc::list_serial_ports()
    }
}

/// The extensions in `folder`.
fn list_extensions(folder: &Path) -> Vec<ExtensionInfo> {
    let info = |(id, found): (String, Result<Found, Fault>)| match found {
        Ok(f) => ExtensionInfo { id, description: Some(f.description), fault: String::new() },
        Err(e) => ExtensionInfo { id, description: None, fault: specs::fault_text(&e) },
    };
    description::all(folder).into_iter().map(info).collect()
}

/// A device of the `devices` crate as a port of the core.
pub struct DevicePort {
    spec: DeviceSpec,
    device: Option<Box<dyn Device>>,
}

impl DevicePort {
    pub fn new(spec: DeviceSpec) -> DevicePort {
        DevicePort { spec, device: None }
    }
}

/// Where the events of a device go: to `open` while it waits for the device, then to the
/// core; after `DeviceEvent::Closed` nowhere.
enum Route {
    Opening(mpsc::Sender<DeviceEvent>),
    Core(PortSink),
    Ended,
}

/// What a device says about its status, in the language of the program.
pub fn detail_text(detail: &Detail) -> String {
    use i18n::device as D;
    use i18n::tr;
    match detail {
        Detail::None => String::new(),
        Detail::Text(t) => t.clone(),
        Detail::UdpPort(p) => tr!(D::UDP_PORT, *p),
        Detail::UdpPortFailed { port, error } => tr!(D::UDP_PORT_FAILED, *port, error.as_str()),
        Detail::PartnerTaken { port, partner } => {
            tr!(D::UDP_PARTNER_TAKEN, *port, partner.as_str())
        }
        Detail::UsersTaken(port) => tr!(D::UDP_USERS_TAKEN, *port),
        Detail::Users(n) => tr!(D::UDP_USERS, *n),
        Detail::RawSocketDenied => raw_socket_denied(std::env::consts::OS).to_string(),
        Detail::RawSocketFailed(error) => tr!(D::RAW_SOCKET_FAILED, error.as_str()),
        Detail::AddressTaken(partner) => tr!(D::AXIP_PARTNER_TAKEN, partner.as_str()),
        Detail::NoRemote => tr!(D::NO_REMOTE).to_string(),
        Detail::NoAddress => tr!(D::NO_ADDRESS).to_string(),
        Detail::HostNotFound(h) => tr!(D::HOST_NOT_FOUND, h.as_str()),
        Detail::BadFcs(n) => tr!(D::UDP_BAD_FCS, *n),
        Detail::NoPort => tr!(i18n::tnc::TNC_NO_PORT).to_string(),
        Detail::NoSound => tr!(D::SOUND_NONE).to_string(),
        Detail::SoundNotFound(d) => tr!(D::SOUND_NOT_FOUND, d.as_str()),
        Detail::OpeningPort => tr!(i18n::hostmode::OPENING_PORT).to_string(),
        Detail::OpenFailed { port, error } => format!("{port}: {error}"),
        Detail::PortShared { port, settings } => {
            tr!(D::PORT_SHARED, port.as_str(), settings.as_str())
        }
        Detail::Stream(f) => match f {
            StreamFault::WriteTimeout => tr!(D::WRITE_TIMEOUT).to_string(),
            StreamFault::Write(e) => tr!(D::WRITE_FAILED, e.as_str()),
            StreamFault::Closed => tr!(D::STREAM_CLOSED).to_string(),
            StreamFault::Read(e) => tr!(D::READ_FAILED, e.as_str()),
            StreamFault::Agwpe(f) => match f {
                AgwpeFault::NoAnswer => tr!(D::AGWPE_NO_ANSWER).to_string(),
                AgwpeFault::NoRadioPort(n) => tr!(D::AGWPE_NO_RADIO_PORT, *n),
                AgwpeFault::OutOfStep => tr!(D::AGWPE_NO_SERVER).to_string(),
            },
        },
        Detail::TncNoAnswer { port } => format!("{port} - {}", tr!(i18n::tnc::TNC_NO_ANSWER)),
        Detail::NotInRing { port, ring_port, ports } => {
            format!("{port} - {}", tr!(i18n::tnc::NOT_IN_RING, *ring_port, *ports))
        }
        Detail::Resync(step) => {
            use i18n::hostmode as H;
            let step = match step {
                ResyncStep::Start => tr!(H::START).to_string(),
                ResyncStep::Byte(n) => n.to_string(),
                ResyncStep::Receiving => tr!(H::RECEIVING).to_string(),
                ResyncStep::SwitchingToHostmode => tr!(H::SWITCHING_TO_HOSTMODE).to_string(),
            };
            format!("{}{step}", tr!(H::STATUS_PREFIX))
        }
        Detail::SendingInit => tr!(i18n::hostmode::IS_IN_HOSTMODE_SEND_INIT).to_string(),
        Detail::ErrorCount(n) => tr!(i18n::hostmode::ERROR_COUNT, *n),
        Detail::Reopening(cause) => tr!(D::REOPENING, detail_text(cause).as_str()),
        Detail::FlexStart(s) => match s {
            FlexStart::LoadingDll => tr!(D::FLEX_LOADING_DLL).to_string(),
            FlexStart::KernelInit => tr!(D::FLEX_KERNEL_INIT).to_string(),
            FlexStart::StartingHelper => tr!(D::FLEX_STARTING_HELPER).to_string(),
            FlexStart::StartingHelperElevated => tr!(D::FLEX_STARTING_HELPER_ELEVATED).to_string(),
        },
        Detail::Flex(f) => match f {
            FlexFault::DllNotFound(tried) if tried.is_empty() => {
                tr!(D::FLEX_DLL_NOT_FOUND).to_string()
            }
            FlexFault::DllNotFound(tried) => tr!(D::FLEX_DLL_NOT_FOUND_AT, tried.as_str()),
            FlexFault::Dll32Bit(dll) => tr!(D::FLEX_DLL_32BIT, dll.as_str()),
            FlexFault::DllInitFailed(dll) => tr!(D::FLEX_DLL_INIT, dll.as_str()),
            FlexFault::MissingFunctions(names) => {
                tr!(D::FLEX_MISSING_FUNCTIONS, names.join(" / ").as_str())
            }
            FlexFault::NotLoaded => tr!(D::FLEX_NOT_LOADED).to_string(),
            FlexFault::Unavailable => tr!(D::FLEX_UNAVAILABLE).to_string(),
            FlexFault::HelperNotFound(exe) => tr!(D::FLEX_HELPER_NOT_FOUND, exe.as_str()),
            FlexFault::HelperStart(e) => tr!(D::FLEX_HELPER_START, e.as_str()),
            FlexFault::HelperDeclined => tr!(D::FLEX_HELPER_DECLINED).to_string(),
            FlexFault::HelperVersion(v) => {
                tr!(D::FLEX_HELPER_VERSION, *v, devices::flexnet::PROTOCOL_VERSION)
            }
            FlexFault::HelperCrashed(code) => tr!(D::FLEX_HELPER_CRASHED, code.as_str()),
            FlexFault::HelperKilled(how) => tr!(D::FLEX_HELPER_KILLED, how.as_str()),
            FlexFault::HelperNoAnswer => tr!(D::FLEX_HELPER_NO_ANSWER).to_string(),
            FlexFault::HelperUnexpected(r) => tr!(D::FLEX_HELPER_UNEXPECTED, r.as_str()),
            FlexFault::HelperInvalid(e) => tr!(D::FLEX_HELPER_INVALID, e.as_str()),
            FlexFault::HelperHelloTwice => tr!(D::FLEX_HELPER_HELLO_TWICE).to_string(),
            FlexFault::HelperProtocol { helper, paxon } => {
                tr!(D::FLEX_HELPER_PROTOCOL, *helper, *paxon)
            }
            FlexFault::HelperNoHello(r) => tr!(D::FLEX_HELPER_NO_HELLO, r.as_str()),
            FlexFault::InvalidHello(e) => tr!(D::FLEX_INVALID_HELLO, e.as_str()),
            FlexFault::Helper(t) => tr!(D::FLEX_HELPER, t.as_str()),
            FlexFault::Other(t) => t.clone(),
        },
    }
}

/// What the core lacks on `system` (its own) to open a raw socket.
fn raw_socket_denied(system: &str) -> &'static str {
    use i18n::device as D;
    match system {
        "windows" => i18n::tr!(D::RAW_SOCKET_DENIED_WINDOWS),
        "linux" => i18n::tr!(D::RAW_SOCKET_DENIED_LINUX),
        _ => i18n::tr!(D::RAW_SOCKET_DENIED_ROOT),
    }
}

/// "Bereit - host:port" as the device list shows it.
/// Hands one event to the core; false when no more follow (or nobody listens).
fn forward(sink: &PortSink, event: DeviceEvent) -> bool {
    match event {
        DeviceEvent::Frame(f) => sink.frame(f),
        DeviceEvent::Waiting(on) => sink.waiting(on),
        DeviceEvent::FramesOut(f) => sink.frames_out(f),
        DeviceEvent::Signal(s) => sink.signal(s),
        DeviceEvent::Waterfall(w) => sink.waterfall(w),
        DeviceEvent::Radio(r) => sink.radio(r),
        DeviceEvent::Heard(h) => sink.heard(h),
        DeviceEvent::Login { call, on } => sink.login(call, on),
        DeviceEvent::Status { status, detail } => match status {
            // the serial port has gone, or another device has the AXUDP or AXIP station; the
            // device tries again
            DeviceStatus::Error if detail.tries_again() => {
                sink.lost(&detail_text(&detail));
                true
            }
            DeviceStatus::Error => {
                sink.fail(&detail_text(&detail));
                true
            }
            s => sink.status(s, &detail_text(&detail)),
        },
        DeviceEvent::Opened { .. } => true,
        // diagnostics go to stderr and the error log
        DeviceEvent::Debug(t) => {
            paxon_base::log::error(&t);
            true
        }
        DeviceEvent::Closed => false,
    }
}

impl Port for DevicePort {
    fn open(&mut self, sink: PortSink) -> Result<PortInfo, PortError> {
        self.close();
        let (tx, rx) = mpsc::channel();
        let route = Arc::new(Mutex::new(Route::Opening(tx)));
        let to = route.clone();
        let events = EventSink::from_fn(move |event| {
            let mut route = to.lock().unwrap_or_else(PoisonError::into_inner);
            match &*route {
                Route::Opening(tx) => tx.send(event).is_ok(),
                Route::Core(sink) => {
                    let on = forward(sink, event);
                    if !on {
                        *route = Route::Ended;
                    }
                    on
                }
                Route::Ended => false,
            }
        });
        let mut device = self.spec.start(events).ok_or(PortError::Closed)?;
        let deadline = Instant::now() + OPEN_WAIT;
        loop {
            let wait = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(wait) {
                Ok(event) => match event {
                    DeviceEvent::Opened { .. } => break,
                    // not there yet (Direwolf not running, USB modem unplugged): the device
                    // keeps trying, the port is lost until it reports ready
                    DeviceEvent::Status { status, detail }
                        if status == devices::DeviceStatus::Error && detail.tries_again() =>
                    {
                        forward(&sink, DeviceEvent::Status { status, detail });
                        break;
                    }
                    DeviceEvent::Status { status: devices::DeviceStatus::Error, detail } => {
                        device.close();
                        return Err(PortError::Device(detail_text(&detail)));
                    }
                    DeviceEvent::Closed => {
                        device.close();
                        return Err(PortError::Closed);
                    }
                    // Init while starting: shown by the core already
                    DeviceEvent::Status { .. } => {}
                    DeviceEvent::Debug(t) => paxon_base::log::error(&t),
                    DeviceEvent::Frame(f) => {
                        sink.frame(f);
                    }
                    DeviceEvent::Waiting(on) => {
                        sink.waiting(on);
                    }
                    DeviceEvent::FramesOut(f) => {
                        sink.frames_out(f);
                    }
                    DeviceEvent::Signal(s) => {
                        sink.signal(s);
                    }
                    DeviceEvent::Waterfall(w) => {
                        sink.waterfall(w);
                    }
                    DeviceEvent::Radio(r) => {
                        sink.radio(r);
                    }
                    DeviceEvent::Heard(h) => {
                        sink.heard(h);
                    }
                    DeviceEvent::Login { call, on } => {
                        sink.login(call, on);
                    }
                },
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => {
                    device.close();
                    return Err(PortError::Lost);
                }
            }
        }
        // what came meanwhile first, then the device's threads hand their events to the core
        // themselves (they wait for the lock meanwhile, so the order is kept)
        {
            let mut route = route.lock().unwrap_or_else(PoisonError::into_inner);
            let mut on = true;
            for event in rx.try_iter() {
                on = on && forward(&sink, event);
            }
            *route = if on { Route::Core(sink) } else { Route::Ended };
        }
        self.device = Some(device);
        Ok(self.spec.info())
    }

    fn send(&mut self, frame: &[u8]) {
        if let Some(d) = &self.device {
            d.send(vec![frame.to_vec()]);
        }
    }

    fn send_all(&mut self, frames: Vec<Vec<u8>>) {
        if let Some(d) = &self.device {
            d.send(frames);
        }
    }

    fn set_keepalive(&mut self, seconds: u32) {
        if let Some(d) = &self.device {
            d.set_keepalive(seconds);
        }
    }

    fn calibrate(&mut self, minutes: u32) {
        if let Some(d) = &self.device {
            d.calibrate(minutes);
        }
    }

    fn test_signal(&mut self, signal: paxcore::TestSignal, seconds: u32) {
        if let Some(d) = &self.device {
            d.test_signal(signal, seconds);
        }
    }

    fn set_radio(&mut self, radio: paxcore::RadioSetting) {
        if let DeviceSpec::Tnc(TncKind::Pr430(r), _) = &mut self.spec {
            *r = radio.into();
        }
        if let Some(d) = &self.device {
            d.set_radio(radio);
        }
    }

    fn set_access(&mut self, access: paxcore::ChannelAccess) {
        if let DeviceSpec::Tnc(_, p) = &mut self.spec {
            p.set_access(access);
        }
        if let Some(d) = &self.device {
            d.set_access(access);
        }
    }

    fn set_login(&mut self, call: ax25::Callsign, on: bool) {
        if let Some(d) = &self.device {
            d.set_login(call, on);
        }
    }

    fn set_dama(&mut self, on: bool) {
        if let Some(d) = &self.device {
            d.set_dama(on);
        }
    }

    fn close(&mut self) {
        // the device thread sends Closed last; a device thread left running (it did not end in
        // time) may still report, and the core ignores it (the sink belongs to an old
        // generation of the port)
        if let Some(mut d) = self.device.take() {
            d.close();
        }
    }
}

impl Drop for DevicePort {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use devices::flexnet::HelperError;
    use devices::flexnet::proto::{DecodeError, Response, fault};
    use paxcore::PortId;

    fn text(f: FlexFault) -> String {
        detail_text(&Detail::Flex(f))
    }

    /// The core gets frame ports with the device's layer 2 parameters and link ports with
    /// theirs, as the settings describe them.
    #[test]
    fn the_factory_builds_frame_and_link_ports() {
        let kiss = config::TncSettings {
            parameters: format!("{}\nO 3", config::DEFAULT_AX25_PARAMETERS),
            ..Default::default()
        };
        let Some(BuiltDevice::Frame { params, .. }) =
            Devices::default().build(PortId(0), &DeviceKind::Kiss(kiss))
        else {
            panic!("frame port expected");
        };
        assert_eq!((params.max_frame, params.air), (3, ax25::AirTime::Learn));
        let axudp = DeviceKind::Axudp(config::AxudpSettings::default());
        let Some(BuiltDevice::Frame { params, .. }) = Devices::default().build(PortId(1), &axudp)
        else {
            panic!("frame port expected");
        };
        assert_eq!(params.ax25_version(), ax25::Version::Accept);
        let hostmode = DeviceKind::HostmodeSerial(config::HostmodeSerialSettings::default());
        let Some(BuiltDevice::Link { params, .. }) = Devices::default().build(PortId(2), &hostmode)
        else {
            panic!("link port expected");
        };
        assert!(params.remote_after_idle);
        let Some(BuiltDevice::Link { params, .. }) =
            Devices::default().build(PortId(3), &DeviceKind::Flexnet(Default::default()))
        else {
            panic!("link port expected");
        };
        assert!(!params.remote_after_idle);
    }

    /// Without the right to a raw socket an AXIP port shows what is missing, and the core and
    /// its other ports run on. (With it, the port is ready.)
    #[test]
    fn an_axip_port_without_rights_says_so_and_the_core_runs_on() {
        use paxcore::{Command, CoreHandle, DeviceStatus as S, Event, NoExtensions, Settings};
        let (factory, ext) = (Arc::new(Devices::default()), Arc::new(NoExtensions));
        let core = CoreHandle::spawn(Settings::default(), ext, factory, None, None);
        let host = "127.0.0.1".to_string();
        let axip = config::AxipSettings { host: host.clone(), ..Default::default() };
        let socket = std::net::UdpSocket::bind("0.0.0.0:0").unwrap();
        let local_port = socket.local_addr().unwrap().port().into();
        drop(socket);
        let axudp = config::AxudpSettings { host, local_port, keepalive: 0, ..Default::default() };
        // the status and detail port `no` comes to rest with
        let settled = |no| loop {
            match core.events().recv_timeout(Duration::from_secs(20)).expect("status") {
                Event::PortStatus { port: PortId(p), status, detail, .. }
                    if p == no && matches!(status, S::Ready | S::Error) =>
                {
                    return (status, detail);
                }
                _ => {}
            }
        };
        let add = |port, device| {
            core.send(Command::AddPort { port: PortId(port), device, saved: Vec::new() });
        };
        add(0, DeviceKind::Axip(axip));
        match settled(0) {
            (S::Error, detail) => assert_eq!(detail, raw_socket_denied(std::env::consts::OS)),
            (_, detail) => println!("this program may open raw sockets: ready {detail:?}"),
        }
        add(1, DeviceKind::Axudp(axudp));
        assert_eq!(settled(1).0, S::Ready);
    }

    /// Each system is told what is missing there.
    #[test]
    fn the_missing_right_is_named_for_the_system() {
        for (system, right) in
            [("windows", "Administratorrechte"), ("linux", "CAP_NET_RAW"), ("macos", "root")]
        {
            assert!(raw_socket_denied(system).contains(right), "{system}");
        }
    }

    /// Two devices of the settings with the same local port run beside each other; one whose
    /// station another one has shows the error and runs once that one has gone.
    #[test]
    fn axudp_devices_share_a_local_port() {
        use paxcore::{Command, CoreHandle, DeviceStatus as S, Event, NoExtensions, Settings};
        // all at once, so that they differ; the stations stay
        let sockets = [(); 3].map(|()| std::net::UdpSocket::bind("0.0.0.0:0").unwrap());
        let [local_port, one, two] = sockets.each_ref().map(|s| s.local_addr().unwrap().port());
        let [local, _one, _two] = sockets;
        drop(local);
        let core = CoreHandle::spawn(
            Settings::default(),
            Arc::new(NoExtensions),
            Arc::new(Devices::default()),
            None,
            None,
        );
        let add = |port, remote_port: u16| {
            let device = DeviceKind::Axudp(config::AxudpSettings {
                host: "127.0.0.1".into(),
                remote_port: remote_port.into(),
                local_port: local_port.into(),
                keepalive: 0,
                ..Default::default()
            });
            core.send(Command::AddPort { port: PortId(port), device, saved: Vec::new() });
        };
        // the detail of the next event of `no` with this status
        let wait = |no, wanted: S| loop {
            match core.events().recv_timeout(Duration::from_secs(20)).expect("status") {
                Event::PortStatus { port: PortId(p), status, detail, .. }
                    if p == no && status == wanted =>
                {
                    return detail;
                }
                Event::PortStatus { status: S::Error, detail, .. } => panic!("{detail}"),
                _ => {}
            }
        };
        add(0, one);
        wait(0, S::Ready);
        add(1, two);
        wait(1, S::Ready);
        add(2, one);
        let taken = format!(
            "UDP-Port {local_port}: Ein anderes Gerät hat schon die Gegenstation 127.0.0.1:{one}"
        );
        assert_eq!(wait(2, S::Error), taken);
        core.send(Command::RemovePort { port: PortId(0) });
        wait(2, S::Ready);
    }

    /// A user logs in at PaxNet over the user access, and is still logged in on the next
    /// connection, after the core has been started anew too.
    #[test]
    fn a_user_logs_in_over_the_user_access() {
        use paxcore::{Command, CoreHandle, DeviceStatus as S, Event, NoExtensions, Settings};
        const PASSWORD: &str = "abcdefghijklmnopqrstuvwxyz0123456789";
        let folder = tempfile::tempdir().unwrap();
        let sockets = [(); 2].map(|()| std::net::UdpSocket::bind("127.0.0.1:0").unwrap());
        let [access, own] = sockets.each_ref().map(|s| u32::from(s.local_addr().unwrap().port()));
        drop(sockets);
        let start = |name: &str, devices: Vec<DeviceKind>| {
            let factory = Arc::new(Devices::new(Some(folder.path().join(name)), None));
            let ext = Arc::new(NoExtensions);
            let core = CoreHandle::spawn(Settings::default(), ext, factory, None, None);
            for (no, device) in (0..).zip(devices) {
                core.send(Command::AddPort { port: PortId(no), device, saved: Vec::new() });
                loop {
                    match core.events().recv_timeout(Duration::from_secs(20)).expect("status") {
                        Event::PortStatus { status: S::Ready, .. } => break,
                        Event::PortStatus { status: S::Error, detail, .. } => panic!("{detail}"),
                        _ => {}
                    }
                }
            }
            core
        };
        let of_node = || {
            let users = config::AxudpUsersSettings {
                local_port: access,
                login: true,
                users: vec![format!("DL1ABC {PASSWORD}")],
                ..Default::default()
            };
            let node = config::NodeSettings { call: "DB0NOD".into(), ..Default::default() };
            start("node.toml", vec![DeviceKind::AxudpUsers(users), DeviceKind::Node(node)])
        };
        let node = of_node();
        let user = start(
            "user.toml",
            vec![DeviceKind::Axudp(config::AxudpSettings {
                host: "127.0.0.1".into(),
                remote_port: access,
                local_port: own,
                ..Default::default()
            })],
        );
        // what the user gets until `wanted` is in it
        let until = |wanted: &str| {
            let mut got = String::new();
            while !got.contains(wanted) {
                match user.events().recv_timeout(Duration::from_secs(20)) {
                    Ok(Event::Output { text, .. }) => got += &text,
                    Ok(_) => {}
                    Err(_) => panic!("no {wanted:?} in {got:?}"),
                }
            }
            got
        };
        let channel = paxcore::ChannelNo::new(1).unwrap();
        let typed = |text: &str| {
            let text = format!("{text}\n");
            let channel = paxcore::Console::Channel(channel);
            user.send(Command::SendText { channel, text });
        };
        let connect = || {
            user.send(Command::Connect {
                request: paxcore::RequestId(1),
                channel: Some(channel),
                port: PortId(0),
                radio: None,
                my_call: "DL1ABC".into(),
                path: "DB0NOD".into(),
            });
        };
        connect();
        until("*** LOGIN opens the way");
        typed("convers");
        until("*** LOGIN first");
        typed("login");
        let asked = until("DB0NOD> ") + &until("\n");
        let places = asked.rsplit("DB0NOD> ").next().unwrap();
        let char = |p: &str| PASSWORD.as_bytes()[p.parse::<usize>().unwrap() - 1] as char;
        typed(&places.split_whitespace().map(char).collect::<String>());
        until("*** ok");
        typed("login");
        until("*** ok");
        typed("q");
        until("73 de DB0NOD");

        drop(node);
        let _node = of_node();
        std::thread::sleep(Duration::from_secs(1));
        connect();
        until("DB0NOD");
        typed("login");
        until("*** ok");
    }

    /// A station that nobody has entered connects through the user access, from any UDP port, and
    /// the access knows it again when the core has been started anew.
    #[test]
    fn a_station_from_anywhere_reaches_the_user_access() {
        use devices::axudp::{decode, encode};
        use paxcore::{Command, CoreHandle, DeviceStatus as S, Event, NoExtensions, Settings};
        let folder = std::env::temp_dir().join(format!("paxon-access-{}", std::process::id()));
        portable::fs::create_dir_all(&folder).unwrap();
        let settings = folder.join("test.toml");
        let sockets = [(); 2].map(|()| std::net::UdpSocket::bind("127.0.0.1:0").unwrap());
        let [local_port, _] = sockets.each_ref().map(|s| s.local_addr().unwrap().port());
        let [local, station] = sockets;
        drop(local);
        station.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let device = DeviceKind::AxudpUsers(config::AxudpUsersSettings {
            local_port: local_port.into(),
            ..Default::default()
        });
        // the core, once the port is ready with `wanted` after it
        let start = |wanted: &str| {
            let factory = Arc::new(Devices::new(Some(settings.clone()), None));
            let ext = Arc::new(NoExtensions);
            let core = CoreHandle::spawn(Settings::default(), ext, factory, None, None);
            let (port, saved) = (PortId(0), Vec::new());
            core.send(Command::AddPort { port, device: device.clone(), saved });
            loop {
                match core.events().recv_timeout(Duration::from_secs(20)).expect("status") {
                    Event::PortStatus { status: S::Ready, detail, .. } if detail == wanted => {
                        return core;
                    }
                    Event::PortStatus { status: S::Error, detail, .. } => panic!("{detail}"),
                    _ => {}
                }
            }
        };
        let core = start("");
        let call = |c: &str| ax25::Callsign::parse(c).unwrap();
        let ui = ax25::Frame {
            dest: call("CQ"),
            src: call("DL1ABC-7"),
            control: ax25::Control::from_byte(0x03),
            v2: true,
            cmd: true,
            pid: 0xF0,
            info: b"hello".to_vec(),
            ..Default::default()
        };
        station.send_to(&encode(&ui.encode()), ("127.0.0.1", local_port)).unwrap();
        loop {
            match core.events().recv_timeout(Duration::from_secs(20)).expect("the station") {
                Event::PortStatus { detail, .. } if detail == "bekannte Stationen: 1" => break,
                _ => {}
            }
        }
        drop(core);
        assert!(paxon_base::paths::axudp_users_path(&settings, local_port).exists());

        let core = start("bekannte Stationen: 1");
        core.send(Command::Connect {
            request: paxcore::RequestId(1),
            channel: None,
            port: PortId(0),
            radio: None,
            my_call: "DB0NOD".into(),
            path: "DL1ABC-7".into(),
        });
        let mut buf = [0; 512];
        let n = loop {
            match station.recv_from(&mut buf) {
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                r => break r.expect("the connect").0,
            }
        };
        let frame = ax25::Frame::decode(decode(&buf[..n]).unwrap()).unwrap();
        assert_eq!((frame.src, frame.dest), (call("DB0NOD"), call("DL1ABC-7")));
        drop(core);
        portable::fs::remove_dir_all(&folder).unwrap();
    }

    /// The failures of the FlexNet helper in the program's language (German in the tests),
    /// worded as before.
    #[test]
    fn helper_failures_are_translated() {
        let e = HelperError::Unexpected(Box::new(Response::Unit));
        assert_eq!(text(e.fault()), "FlexNet-Hilfsprogramm: unerwartete Antwort Unit");
        let e = HelperError::Decode(DecodeError("Tag 99".into()));
        assert_eq!(text(e.fault()), "FlexNet-Hilfsprogramm: ungültige Nachricht: Tag 99");
        let e = HelperError::Refused(fault::invalid(&DecodeError("Tag 99".into())));
        assert_eq!(text(e.fault()), "FlexNet-Hilfsprogramm: ungültige Nachricht: Tag 99");
        let e = HelperError::Refused(fault::HELLO_TWICE.into());
        assert_eq!(text(e.fault()), "FlexNet-Hilfsprogramm: Hello zweimal");
        let e = HelperError::Kernel(fault::version(1, 2));
        assert_eq!(text(e.fault()), "paxon-flexnet: Protokollversion 1, Paxon erwartet 2");
        let e = HelperError::Kernel(fault::no_hello("Version"));
        assert_eq!(text(e.fault()), "paxon-flexnet: Hello erwartet, nicht Version");
        let e = HelperError::Kernel(fault::invalid(&DecodeError("leer".into())));
        assert_eq!(text(e.fault()), "ungültige Nachricht: leer");
        let e = HelperError::Kernel("dll-not-found".into());
        assert_eq!(text(e.fault()), "DLL nicht gefunden");
        assert_eq!(
            text(FlexFault::HelperKilled("signal: 9 (SIGKILL)".into())),
            "FlexNet-Hilfsprogramm abgestürzt (signal: 9 (SIGKILL))"
        );
        assert_eq!(
            text(FlexFault::HelperCrashed("3".into())),
            "FlexNet-Hilfsprogramm abgestürzt (Exitcode 3)"
        );
    }
}
