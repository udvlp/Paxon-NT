//! The ports of the core as the node (PaxNet) has them. A frame port is one port. A device with
//! layer 2 of its own (hostmode TNC, FlexNet) is one for each of its radio ports, and only a way
//! to the prompt and from there to stations ([`node::PortConfig::access`]): the device takes
//! connects to the calls it is given, and sends text. The node works there if the settings say
//! so ([`NodeSettings::link_ports`]).

use std::collections::BTreeSet;

use ax25::Callsign;
use config::NodeSettings;
use devices::hostmode::MonitorFrame;
use node::Input;

use super::node::NodeHost;
use super::programs::device_frame;
use super::{Core, Layer, PortEntry};
use crate::RadioId;
use crate::ids::PortId;
use crate::link::DiscLevel;
use crate::port::PortInfo;

/// In the number of a port of the node: above that of the port in the core stands which of its
/// radio ports it is, if it is one of a device.
const RADIO: u32 = 20;

/// The port `no`, or its radio port `radio`, as the node names it.
pub(super) fn port_of(no: PortId, radio: Option<RadioId>) -> node::Port {
    let radio = match radio {
        None => 0,
        Some(RadioId::Only) => 1,
        Some(RadioId::Port(n)) => 2 + u32::from(n),
    };
    node::Port(radio << RADIO | no.0)
}

/// Where a port of the node is: the reverse of [`port_of`].
pub(super) fn place_of(port: node::Port) -> (PortId, Option<RadioId>) {
    let radio = match port.0 >> RADIO {
        0 => None,
        1 => Some(RadioId::Only),
        n => Some(RadioId::Port(u8::try_from(n - 2).unwrap_or(u8::MAX))),
    };
    (PortId(port.0 & ((1 << RADIO) - 1)), radio)
}

/// A port as its number names it.
pub(super) struct Numbered {
    pub(super) port: PortId,
    /// The radio port of a device with layer 2 of its own; its `info` is that of the radio port.
    pub(super) radio: Option<RadioId>,
    pub(super) number: u32,
    pub(super) info: PortInfo,
}

impl Numbered {
    /// The kind and the name in the tables at the prompt.
    pub(super) fn kind_and_name(&self) -> (&str, &str) {
        if self.radio.is_some() { ("Access", &self.info.name) } else { self.info.kind_and_name() }
    }

    /// Whether the node works there.
    pub(super) fn is_on(&self, s: &NodeSettings) -> bool {
        match self.radio {
            Some(_) => self.info.is_in(&s.link_ports),
            None => !self.info.is_in(&s.ports_off),
        }
    }
}

/// The radio ports of a device the node can work on (there is no AX.25 on that for Pactor).
fn radios(p: &PortEntry) -> impl Iterator<Item = (RadioId, PortInfo)> {
    let device = if let Layer::Device(d) = &p.layer { Some(d) } else { None };
    let all = device.filter(|_| p.running).into_iter().flat_map(|d| d.radio_ports());
    all.filter(|r| r.handle != RadioId::PACTOR).map(|r| {
        let info = PortInfo { name: r.name.clone(), id: r.id.clone(), ..PortInfo::default() };
        (r.handle, info)
    })
}

impl Core {
    /// The ports the node could work on, also those it does not.
    pub(super) fn numbered(&self) -> Vec<Numbered> {
        let port = |p: &PortEntry| {
            let ours = matches!(p.layer, Layer::Frame(_)) && !self.is_lent(p.no);
            // (one that could not be opened has told nothing)
            let info = self.info_of(p).filter(|_| ours)?;
            let number = self.number_of(p.no, Some(&info));
            Some(Numbered { port: p.no, radio: None, number, info })
        };
        let mut all: Vec<Numbered> = self.ports.iter().filter_map(port).collect();
        all.extend(self.numbered_radios());
        all.sort_by_key(|p| p.number);
        all
    }

    /// The radio ports of the devices with layer 2 of their own. The first of a device has the
    /// number of the device, another one the next that is free, unless the settings give it one.
    pub(super) fn numbered_radios(&self) -> Vec<Numbered> {
        let settings = self.node.as_ref().map(|h| h.settings());
        let given = |info: &PortInfo| settings.and_then(|s| s.port_number(&info.node_id()));
        let mut used: BTreeSet<u32> = self.device_numbers.values().copied().collect();
        used.extend(settings.into_iter().flat_map(|s| s.numbered_ports().map(|p| p.0)));
        used.extend(self.ports.iter().map(|p| self.device_number(p.no)));
        let mut all = Vec::new();
        for p in &self.ports {
            for (i, (radio, info)) in radios(p).enumerate() {
                let number = match given(&info) {
                    Some(n) => n,
                    None if i == 0 => self.number_of(p.no, None),
                    None => (1..).find(|n| !used.contains(n)).unwrap_or(u32::MAX),
                };
                used.insert(number);
                all.push(Numbered { port: p.no, radio: Some(radio), number, info });
            }
        }
        all
    }

    /// What the first radio port of the device `p` tells about itself.
    pub(super) fn first_radio(p: &PortEntry) -> Option<PortInfo> {
        radios(p).next().map(|(_, info)| info)
    }

    /// The number of a port of the node.
    pub(super) fn node_number(&self, port: node::Port) -> u32 {
        let known = self.node.as_ref().and_then(|h| h.node().config().port(port));
        known.map_or_else(|| self.device_number(place_of(port).0), |p| p.number)
    }

    /// The node ends with the program, and is to go on after it: its links in devices do not.
    pub(super) fn end_access_links(&mut self) {
        let now = self.clock();
        let Core { ports, node: Some(h), .. } = self else { return };
        for p in ports.iter_mut().filter(|p| matches!(p.layer, Layer::Device(_))) {
            while let Some(i) = h.links.iter().position(|l| l.port == p.no) {
                let l = h.links.remove(i);
                l.end(p.layer(), DiscLevel::Cancel);
                h.input(now, Input::Down { link: l.id, reason: ax25::Reason::Normal });
            }
        }
    }
}

impl NodeHost {
    /// The port of the node that is the radio port of port `no` for which `is` holds, else the
    /// first there: not every device tells which it was.
    fn access_port(&self, no: PortId, is: impl Fn(RadioId) -> bool) -> Option<node::Port> {
        let there = || {
            let ports = self.node().config().ports.iter().map(|p| p.port);
            ports.filter(move |p| place_of(*p).0 == no && place_of(*p).1.is_some())
        };
        there().find(|p| place_of(*p).1.is_some_and(&is)).or_else(|| there().next())
    }

    /// The port a connect in the device of port `no` has come over.
    pub(super) fn called_port(&self, no: PortId, radio: Option<RadioId>) -> Option<node::Port> {
        self.access_port(no, |r| Some(r) == radio)
    }

    /// A frame a device tells of for its monitor, as the node takes it. Of its own frames a TNC
    /// does not say that they are: `own` tells whether a call is used by another part of the
    /// program there.
    pub(super) fn monitored(
        &self,
        no: PortId,
        m: &MonitorFrame,
        own: impl Fn(&Callsign) -> bool,
    ) -> Option<Input> {
        let hears = |r: RadioId| r.number().is_none_or(|n| n == m.port);
        let port = self.access_port(no, hears)?;
        // (nothing of a radio port the node does not work on)
        if !place_of(port).1.is_some_and(hears) {
            return None;
        }
        let frame = device_frame(m)?;
        let config = self.node().config();
        let (src, dest) = (frame.src, frame.dest);
        let of_node = config.calls.contains(&src) && config.station(src).is_none();
        let of_visitor = || {
            let mut links = self.links.iter().filter(|l| l.port == no);
            links.any(|l| (l.my, l.peer) == (src, dest))
        };
        let of_us = of_node || config.own.contains(&src) || own(&src) || of_visitor();
        let repeated = frame.via.iter().any(|d| d.repeated);
        match () {
            _ if m.sent || of_us && !repeated => Some(Input::Sent { port, frame }),
            // heard again from a digipeater
            _ if of_us && !of_node => None,
            _ => Some(Input::Heard { port, frame }),
        }
    }
}

/// The digipeaters in a path of a device ("DB0ABC DB0XYZ* 3"), without its radio port.
pub(super) fn digis_of(path: &str) -> Vec<ax25::Digi> {
    let words = path.split_whitespace().skip(1).map(|w| w.trim_end_matches('*'));
    let calls = words.filter(|w| w.parse::<u8>().is_err()).filter_map(Callsign::parse);
    calls.map(|call| ax25::Digi { call, repeated: false }).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use config::DeviceKind;
    use devices::hostmode::{
        FrameType, LinkCommand, LinkDevice, LinkEvent, LinkSink, MonitorFrame, RadioPort, Refusal,
    };
    use node::Port;

    use super::super::node_remote::Sysop;
    use super::*;
    use crate::api::{Command, LinkParams, MyCall, Settings};
    use crate::testing::{TestCore, TestNet, ch};
    use crate::{ConnStatus, Event, LoopbackPort, OutputKind, RequestId};

    #[test]
    fn the_numbers_of_radio_ports() {
        let all = [None, Some(RadioId::Only), Some(RadioId::Port(0)), Some(RadioId::PACTOR)];
        for radio in all {
            let port = port_of(PortId(7), radio);
            assert_eq!(place_of(port), (PortId(7), radio));
            assert!(![Port::PROGRAM, Port::NETROM, Port::INTERNET].contains(&port));
        }
        assert_eq!(port_of(PortId(7), None), Port(7));
    }

    #[test]
    fn the_digipeaters_of_a_device() {
        let digis = |s| digis_of(s).iter().map(|d| d.call.to_string()).collect::<Vec<_>>();
        assert_eq!(digis("DB0ABC 3 DB0XYZ* DB0QQQ"), ["DB0XYZ", "DB0QQQ"]);
        assert!(digis("DB0ABC").is_empty());
    }

    const TNC: PortId = PortId(1);
    const RADIO_PORT: PortId = PortId(2);
    const NODE: PortId = PortId(9);

    #[derive(Default)]
    struct Shared {
        sink: Option<LinkSink>,
        commands: Vec<LinkCommand>,
    }

    struct Device(Arc<Mutex<Shared>>);

    impl LinkDevice for Device {
        fn command(&self, c: LinkCommand) -> bool {
            self.0.lock().unwrap().commands.push(c);
            true
        }

        fn close(&mut self, _keep_links: bool) {}
    }

    /// The core with the node (DB0NOD, DB0NOD-1), a TNC with two radio ports and a frame port
    /// with a station.
    struct Bed {
        net: TestNet,
        core: TestCore,
        station: TestCore,
        /// What the station has received.
        text: String,
        ended: bool,
        tnc: Arc<Mutex<Shared>>,
    }

    impl Bed {
        fn new() -> Bed {
            Bed::with(&["HM31"])
        }

        fn with(link_ports: &[&str]) -> Bed {
            let net = TestNet::new();
            let core = |call: &str| {
                let my_calls = vec![MyCall::new(call, &[0])];
                net.core(
                    Settings { my_calls, ..Settings::default() },
                    Arc::new(crate::NoExtensions),
                )
            };
            let (core, station) = (core("DL1OWN"), core("DG1FAZ"));
            let tnc = Arc::new(Mutex::new(Shared::default()));
            let of_device = Arc::clone(&tnc);
            let open: crate::LinkOpener = Box::new(move |sink, _| {
                of_device.lock().unwrap().sink = Some(sink);
                Box::new(Device(of_device))
            });
            let params = LinkParams::default();
            core.send(core.devices().add_link_port(TNC, open, params, Vec::new()));
            let (a, b, _) = LoopbackPort::pair("a", "b");
            for (core, no, port) in [(&core, RADIO_PORT, a), (&station, PortId(1), b)] {
                let params = ax25::Params::default();
                core.send(core.devices().add_port(no, Box::new(port), params, Vec::new()));
            }
            let (text, ended) = (String::new(), false);
            let mut bed = Bed { net, core, station, text, ended, tnc };
            bed.set(link_ports);
            bed.event(LinkEvent::Info {
                device_name: "TNC3".into(),
                version: String::new(),
                ports: [1, 2]
                    .map(|n| RadioPort {
                        name: format!("TNC3 Kanal {n}"),
                        handle: RadioId::Port(n),
                        id: format!("HM3{n}"),
                    })
                    .into(),
                pactor_channel: None,
            });
            bed
        }

        fn set(&mut self, link_ports: &[&str]) {
            let settings = NodeSettings {
                call: "DB0NOD".into(),
                ssid_high: 1,
                link_ports: link_ports.iter().map(|p| p.to_string()).collect(),
                ..NodeSettings::default()
            };
            let device = DeviceKind::Node(settings);
            self.core.send(Command::AddPort { port: NODE, device, saved: Vec::new() });
            self.net.settle();
        }

        fn event(&mut self, e: LinkEvent) {
            assert!(self.tnc.lock().unwrap().sink.as_ref().unwrap().send(e));
            self.net.settle();
        }

        fn commands(&mut self) -> Vec<LinkCommand> {
            self.net.settle();
            std::mem::take(&mut self.tnc.lock().unwrap().commands)
        }

        fn incoming(&mut self, handle: u16, path: &str, my_call: &str, radio: u8) {
            self.commands();
            self.event(LinkEvent::Incoming {
                handle,
                path: path.into(),
                my_call: my_call.into(),
                connect_text: true,
                radio: Some(RadioId::Port(radio)),
            });
        }

        fn data(&mut self, handle: u16, data: &str) {
            self.event(LinkEvent::Data { handle, data: data.as_bytes().to_vec() });
        }

        fn status(&mut self, handle: u16, unack: usize) {
            let status = devices::hostmode::LinkStatus {
                state: 4,
                ax25_state: 4,
                unack,
                tries: 0,
                max_frame: None,
                frack: None,
                disconnecting: false,
                window: None,
            };
            self.event(LinkEvent::LinkStatus { handle, status });
        }

        /// Some time passes; what the station has received since the last time.
        fn wait(&mut self) -> &str {
            self.net.advance(Duration::from_secs(5));
            self.text.clear();
            for e in self.station.take_events() {
                match e {
                    Event::Output { kind: OutputKind::Received, text, .. } => {
                        self.text.push_str(&text);
                    }
                    Event::Channel { info } => {
                        self.ended |= info.status == ConnStatus::Disconnected;
                    }
                    _ => {}
                }
            }
            &self.text
        }

        /// The station connects.
        fn call(&mut self, path: &str) {
            self.station.send(Command::Connect {
                request: RequestId(1),
                port: PortId(1),
                radio: None,
                my_call: "DG1FAZ".into(),
                path: path.into(),
                channel: None,
            });
            self.wait();
        }

        /// A line of the station, and what comes back.
        fn line(&mut self, text: &str) -> &str {
            self.station.send(Command::SendText { channel: ch(1), text: format!("{text}\r") });
            self.wait()
        }

        /// The request, the calls, the path and the radio port of the one connect.
        fn connect(&mut self) -> (u32, String, String, RadioId) {
            let all = self.commands();
            let mut found = all.iter().filter_map(|c| match c {
                LinkCommand::Connect { request, port, path, my_calls, .. } => {
                    Some((*request, my_calls.join(" "), path.clone(), *port))
                }
                _ => None,
            });
            let one = found.next().unwrap_or_else(|| panic!("{all:?}"));
            assert_eq!(found.next(), None);
            one
        }
    }

    fn sent(commands: &[LinkCommand], to: u16) -> String {
        let data = commands.iter().filter_map(|c| match c {
            LinkCommand::Send { handle, data } if *handle == to => Some(&data[..]),
            _ => None,
        });
        String::from_utf8(data.flatten().copied().collect()).unwrap()
    }

    fn own_calls(commands: &[LinkCommand]) -> Option<Vec<Vec<String>>> {
        commands.iter().rev().find_map(|c| match c {
            LinkCommand::OwnCalls(calls) => Some(calls.clone()),
            _ => None,
        })
    }

    /// The device gets the calls of the node as one list, and loses them again.
    #[test]
    fn the_calls_of_the_node_in_the_device() {
        let mut bed = Bed::new();
        let calls = own_calls(&bed.commands()).unwrap();
        assert_eq!(calls, [vec!["DL1OWN"], vec!["DB0NOD", "DB0NOD-1"]]);
        bed.set(&[]);
        assert_eq!(own_calls(&bed.commands()).unwrap(), [["DL1OWN"]]);
        // without the setting nothing changes for the device
        let mut bed = Bed::with(&[]);
        assert_eq!(own_calls(&bed.commands()), None);
    }

    /// A station at the TNC gets the prompt, and connects from there to one on a frame port. It
    /// is held while its answers wait, and its link ends once it has got them.
    #[test]
    fn a_visitor_over_a_device() {
        let mut bed = Bed::new();
        bed.incoming(3, "DL7QQQ", "DB0NOD", 1);
        let c = bed.commands();
        assert!(c.contains(&LinkCommand::Accept { handle: 3 }), "{c:?}");
        assert!(sent(&c, 3).starts_with("PaxNet "), "{c:?}");
        bed.status(3, 0);
        bed.data(3, "PARMS\r");
        let text = sent(&bed.commands(), 3);
        assert!(text.contains("   1 TNC3 Kanal 1         Access"), "{text}");
        assert!(!text.contains("Kanal 2"), "{text}");
        bed.status(3, 0);
        bed.data(3, "USERS\r");
        let text = sent(&bed.commands(), 3);
        assert!(text.contains("   1 DL7QQQ"), "{text}");

        bed.status(3, 0);
        bed.data(3, "C 2:DG1FAZ\r");
        bed.wait();
        let text = sent(&bed.commands(), 3);
        assert!(text.contains("*** connected to DG1FAZ"), "{text}");
        bed.line("hello");
        assert!(sent(&bed.commands(), 3).contains("hello\r"));
        bed.status(3, 0);

        // the station is gone: the text first, the end behind it
        bed.data(3, "Q\r");
        bed.event(LinkEvent::Disconnected {
            handle: 3,
            reason: devices::hostmode::Reason::Normal,
            path: None,
        });
        assert_eq!(bed.wait(), "Q\n");
        assert!(bed.ended);
        assert!(bed.core.with_core(|c| c.node.as_ref().unwrap().links.is_empty()));
    }

    /// QUIT: the device ends the link once it has sent everything.
    #[test]
    fn a_link_ends_after_its_data() {
        let mut bed = Bed::new();
        bed.incoming(3, "DL7QQQ", "DB0NOD-1", 1);
        bed.data(3, "Q\r");
        let ends = |c: &[LinkCommand]| {
            c.iter().any(|c| matches!(c, LinkCommand::Disconnect { handle: 3, .. }))
        };
        let c = bed.commands();
        assert!(sent(&c, 3).ends_with("73 de DB0NOD\r") && !ends(&c), "{c:?}");
        bed.status(3, 1);
        assert!(!ends(&bed.commands()));
        bed.status(3, 0);
        assert!(ends(&bed.commands()));
    }

    /// A station on the frame port reaches one at the TNC, under its own call with the SSID
    /// turned round; a link that does not come about is told.
    #[test]
    fn out_over_a_device() {
        let mut bed = Bed::new();
        bed.call("DB0NOD");
        bed.commands();
        bed.line("C 1:DL7QQQ DB0AAA");
        let (request, my, path, radio) = bed.connect();
        assert_eq!((my.as_str(), path.as_str()), ("DG1FAZ-15", "DL7QQQ DB0AAA"));
        assert_eq!(radio, RadioId::Port(1));
        let result = Err(devices::hostmode::ConnectError::NoFreeChannel);
        bed.event(LinkEvent::ConnectResult { request, result });
        assert!(bed.wait().contains("*** busy from DL7QQQ"), "{}", bed.text);

        bed.line("C 1:DL7QQQ");
        let (request, ..) = bed.connect();
        bed.event(LinkEvent::ConnectResult { request, result: Ok((4, "DG1FAZ-15".into())) });
        bed.event(LinkEvent::Connected { handle: 4, path: "DL7QQQ".into() });
        bed.wait();
        bed.line("hello");
        assert_eq!(sent(&bed.commands(), 4), "hello\r");
        // a block longer than a frame
        bed.data(4, &"x".repeat(600));
        assert_eq!(bed.wait().matches('x').count(), 600);

        // given up before the device has answered: its link ends when it comes
        bed.event(LinkEvent::Disconnected {
            handle: 4,
            reason: devices::hostmode::Reason::Normal,
            path: None,
        });
        bed.wait();
        bed.line("C 1:DL7QQQ");
        let (request, ..) = bed.connect();
        bed.line("");
        bed.event(LinkEvent::ConnectResult { request, result: Ok((4, "DG1FAZ-15".into())) });
        let c = bed.commands();
        assert!(c.iter().any(|c| matches!(c, LinkCommand::Disconnect { handle: 4, .. })), "{c:?}");
        // the device goes meanwhile
        bed.line("C 1:DL7QQQ");
        bed.connect();
        bed.core.send(Command::RemovePort { port: TNC });
        assert!(bed.wait().contains("*** failure with DL7QQQ"), "{}", bed.text);
    }

    /// The device has taken the link already: whom the node does not take gets a line, then the
    /// end. So does a caller on a radio port the node does not work on, if the device can tell.
    #[test]
    fn turned_away() {
        let mut bed = Bed::new();
        let settings = NodeSettings {
            call: "DB0NOD".into(),
            link_ports: vec!["HM31".into()],
            blocked: vec!["DL7QQQ".into()],
            ..NodeSettings::default()
        };
        let device = DeviceKind::Node(settings);
        bed.core.send(Command::AddPort { port: NODE, device, saved: Vec::new() });
        bed.net.settle();
        let busy = LinkCommand::Refuse {
            handle: 3,
            how: Refusal::Busy { text: b"*** DB0NOD: busy\r".to_vec() },
        };
        bed.incoming(3, "DL7QQQ", "DB0NOD", 1);
        assert!(bed.commands().contains(&busy));
        assert!(bed.core.with_core(|c| c.node.as_ref().unwrap().links.is_empty()));
    }

    /// The program keeps its own calls, and the number of a link that has gone unheard is that
    /// of the next caller.
    #[test]
    fn whose_connect_it_is() {
        let mut bed = Bed::new();
        bed.incoming(2, "DL7QQQ", "DL1OWN", 1);
        bed.net.settle();
        assert_eq!(bed.core.with_core(|c| c.conns.len()), 1);
        bed.incoming(3, "DL7QQQ", "DB0NOD", 1);
        bed.incoming(3, "DL7AAA DB0XYZ", "DB0NOD", 1);
        let peers = bed.core.with_core(|c| {
            let links = &c.node.as_ref().unwrap().links;
            links.iter().map(|l| l.peer.to_string()).collect::<Vec<_>>()
        });
        assert_eq!(peers, ["DL7AAA"]);
    }

    /// The second radio port has the next free number, or that of the settings; MODE switches
    /// it, but knows nothing else there.
    #[test]
    fn the_second_radio_port() {
        let mut bed = Bed::with(&["HM31", "HM32"]);
        let numbers = |bed: &Bed| {
            bed.core.with_core(|c| {
                let ports = &c.node.as_ref().unwrap().node().config().ports;
                ports.iter().map(|p| (p.number, p.name.clone())).collect::<Vec<_>>()
            })
        };
        let names: Vec<(u32, String)> = numbers(&bed);
        let first = (1, "TNC3 Kanal 1".to_string());
        assert_eq!((&names[0], names[2].1.as_str()), (&first, "TNC3 Kanal 2"));
        assert_eq!(names[2].0, 3);
        bed.incoming(5, "DL7QQQ", "DB0NOD", 2);
        bed.data(5, "USERS\r");
        let text = sent(&bed.commands(), 5);
        assert!(text.contains("   3 DL7QQQ"), "{text}");
    }

    /// The sysop switches a radio port on with MODE; what a frame port can do besides is
    /// refused there, and so is a neighbour.
    #[test]
    fn mode_of_a_radio_port() {
        use node::{Change, Mode};
        let mut bed = Bed::with(&[]);
        bed.call("DB0NOD");
        let change = |bed: &mut Bed, change: Change| {
            let who = Sysop {
                link: bed.core.with_core(|c| c.node.as_ref().unwrap().links[0].id),
                port: node::Port::PROGRAM,
                own: true,
                peer: Callsign::parse("DL7QQQ").unwrap(),
                since: 0,
            };
            let answer = bed.core.with_core(|c| c.change(&who, &change));
            bed.net.settle();
            answer
        };
        let shown = change(&mut bed, Change::ShowModes(None)).unwrap();
        let line =
            |shown: &str| shown.split('\r').find(|l| l.contains("Kanal 1")).unwrap().to_string();
        assert!(line(&shown).contains("Access") && line(&shown).contains(" - "), "{shown}");
        let mode = |mode| Change::Mode { port: 1, mode };
        let refused = change(&mut bed, mode(Mode { netrom: true, ..Mode::default() }));
        assert_eq!(refused, Err("port 1 is for access only: + or -".into()));
        change(&mut bed, mode(Mode::default())).unwrap();
        assert_eq!(own_calls(&bed.commands()).unwrap()[1], ["DB0NOD", "DB0NOD-1"]);
        let shown = change(&mut bed, Change::ShowModes(Some(1))).unwrap();
        assert!(line(&shown).contains(" + "), "{shown}");
        bed.incoming(3, "DL7QQQ", "DB0NOD", 1);
        assert!(sent(&bed.commands(), 3).starts_with("PaxNet "));
        // off again: its visitors go
        change(&mut bed, mode(Mode { off: true, ..Mode::default() })).unwrap();
        assert_eq!(own_calls(&bed.commands()).unwrap(), [["DL1OWN"]]);
    }

    fn heard(src: &str, dest: &str, digis: &str, port: u8) -> LinkEvent {
        LinkEvent::Monitor(MonitorFrame {
            port,
            src: src.into(),
            dest: dest.into(),
            digis: digis.into(),
            pid: 0xF0,
            kind: FrameType::Ui,
            command: true,
            text: b"hi".to_vec(),
            ..MonitorFrame::default()
        })
    }

    /// Stations the TNC hears are known at the prompt; the frames of the core, which the TNC
    /// reports like any other, are not.
    #[test]
    fn stations_heard_by_the_device() {
        let mut bed = Bed::new();
        bed.incoming(3, "DL7QQQ", "DB0NOD", 1);
        for (src, dest, digis, port) in [
            ("DL7AAA", "QST", "", 1),
            ("DL7BBB", "QST", "", 2),
            ("DB0NOD", "DL7QQQ", "", 1),
            ("DL1OWN", "QST", "", 1),
            ("DL1OWN", "QST", "DB0XYZ*", 1),
        ] {
            bed.event(heard(src, dest, digis, port));
        }
        bed.commands();
        bed.status(3, 0);
        bed.data(3, "MH\r");
        let text = sent(&bed.commands(), 3);
        assert!(text.contains("   1 DL7AAA"), "{text}");
        for not in ["DL7BBB", "DL1OWN", "DB0NOD"] {
            assert!(!text.contains(not), "{not}: {text}");
        }
        // it is found without the number of the port
        bed.status(3, 0);
        bed.data(3, "C DL7AAA\r");
        let (_, my, path, _) = bed.connect();
        assert_eq!((my.as_str(), path.as_str()), ("DL7QQQ-15", "DL7AAA"));
    }

    /// A station that takes nothing: the device keeps what comes for it on the other side.
    #[test]
    fn a_slow_link_holds_the_device() {
        let mut bed = Bed::new();
        bed.incoming(3, "DL7QQQ", "DB0NOD", 1);
        bed.data(3, "C 1:DL7AAA\r");
        let (request, ..) = bed.connect();
        bed.event(LinkEvent::ConnectResult { request, result: Ok((4, "DL7QQQ-15".into())) });
        bed.event(LinkEvent::Connected { handle: 4, path: "DL7AAA".into() });
        bed.commands();
        for _ in 0..40 {
            bed.data(4, &"x".repeat(256));
        }
        let hold = |on| LinkCommand::Hold { handle: 4, on };
        let c = bed.commands();
        assert!(c.contains(&hold(true)) && !c.contains(&hold(false)), "{c:?}");
        for _ in 0..10 {
            bed.status(3, 0);
        }
        let c = bed.commands();
        assert!(c.contains(&hold(false)), "{c:?}");
    }

    /// The end of the program with a restart to follow: the links in the device do not wait.
    #[test]
    fn the_end_of_the_program() {
        let mut bed = Bed::new();
        bed.incoming(3, "DL7QQQ", "DB0NOD", 1);
        bed.commands();
        bed.core.shutdown(true);
        let c = std::mem::take(&mut bed.tnc.lock().unwrap().commands);
        assert!(c.iter().any(|c| matches!(c, LinkCommand::Disconnect { handle: 3, .. })), "{c:?}");
    }
}
