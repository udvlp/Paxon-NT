//! The transceivers that the settings of their devices tune ([`config::DeviceKind::radio`]):
//! tuned while their port runs ([`Command::SetRadio`](crate::Command::SetRadio)), and how they
//! stand ([`Event::RadioState`]).
//!
//! What is set belongs to the settings of the device. The core has them written itself, once
//! nothing has changed for [`QUIET`]: who turns through a band does not write the file with every
//! step.

use std::time::{Duration, Instant};

use paxtypes::{RadioSetting, RadioState};

use super::Core;
use crate::api::{Event, PortRadio, RequestId};
use crate::ids::PortId;

/// So long nothing changes before the settings are written.
const QUIET: Duration = Duration::from_secs(3);
/// So long links get to end before the transceiver goes to another frequency.
const ENDING: Duration = Duration::from_secs(8);

/// What is under way with the transceivers.
#[derive(Default)]
pub(super) struct Radios {
    /// Those that wait for the end of their links: what is set then, and when at the latest.
    ending: Vec<(PortId, RadioSetting, Instant)>,
    /// Those whose settings are to be written, and when: the ones written last.
    unsaved: Vec<(PortId, RadioSetting, Instant)>,
}

impl Radios {
    /// The port gets a device, or has none any more.
    pub(super) fn forget(&mut self, port: PortId) {
        self.ending.retain(|e| e.0 != port);
        self.unsaved.retain(|u| u.0 != port);
    }

    /// When [`Core::run_radios`] has something to do next.
    pub(super) fn timer(&self) -> Option<Instant> {
        self.ending.iter().chain(&self.unsaved).map(|e| e.2).min()
    }
}

/// Another frequency or mode: nobody hears the other side any more.
fn is_tuned(from: &RadioSetting, to: &RadioSetting) -> bool {
    let of = |r: &RadioSetting| (r.frequency, r.shift, r.mode);
    of(from) != of(to)
}

impl Core {
    /// Sets `radio` on the transceiver of `port`; with `disconnect` its links end first, if it
    /// goes to another frequency or mode.
    pub(super) fn set_radio(&mut self, port: PortId, radio: RadioSetting, disconnect: bool) {
        let Some(mut kind) = self.kinds.get(&port).cloned() else { return };
        let Some(now) = kind.radio() else { return };
        kind.set_radio(&radio);
        let radio = kind.radio().unwrap_or_default();
        if let Some(e) = self.radios.ending.iter_mut().find(|e| e.0 == port) {
            // (they end already)
            e.1 = radio;
            return;
        }
        if disconnect && is_tuned(&now, &radio) {
            let frame = self.port_index(port).and_then(|i| self.ports[i].frame());
            let mut any = false;
            if let Some(f) = frame {
                for (link, _) in f.engine.links() {
                    f.engine.disconnect(link, true);
                    any = true;
                }
            }
            if any {
                self.radios.ending.push((port, radio, self.now.at + ENDING));
                return;
            }
        }
        self.tune(port, radio);
    }

    fn tune(&mut self, port: PortId, radio: RadioSetting) {
        let Some(kind) = self.kinds.get_mut(&port) else { return };
        let Some(before) = kind.radio() else { return };
        kind.set_radio(&radio);
        self.same_channel.forget(port);
        let params = self.devices.params(kind);
        // (what a sysop has on trial is about other settings of the device)
        if let Some(Some(kept)) = self.trial.devices.get_mut(&port) {
            kept.set_radio(&radio);
        }
        for next in self.reopen.iter_mut().filter(|r| r.1 == port).filter_map(|r| r.2.as_mut()) {
            next.set_radio(&radio);
        }
        if let Some(f) = self.port_index(port).and_then(|i| self.ports[i].frame()) {
            if let Some(p) = params {
                // the speed of the mode, by which layer 2 waits
                let now = *f.engine.params();
                f.engine.set_params(ax25::Params { air: p.air, ..now });
            }
            if let Some(t) = &mut f.transport {
                t.set_radio(radio);
            }
        }
        let due = self.now.at + QUIET;
        match self.radios.unsaved.iter_mut().find(|u| u.0 == port) {
            Some(u) => u.2 = due,
            None if before != radio => self.radios.unsaved.push((port, before, due)),
            None => {}
        }
    }

    /// The settings file has the transceiver of `port` with `written`: what it is tuned to stays
    /// until it is told otherwise ([`Core::set_radio`]).
    pub(super) fn radio_written(&mut self, port: PortId, written: &RadioSetting) {
        if let Some(u) = self.radios.unsaved.iter_mut().find(|u| u.0 == port) {
            u.1 = *written;
        }
    }

    /// Transceivers whose links have ended, and settings to be written.
    pub(super) fn run_radios(&mut self) {
        let now = self.now.at;
        let mut i = 0;
        while let Some(&(port, radio, until)) = self.radios.ending.get(i) {
            let frame = self.port_index(port).and_then(|i| self.ports[i].frame());
            let links = frame.map_or(Vec::new(), |f| {
                let links = f.engine.links();
                if now >= until {
                    // the other station does not answer
                    links.iter().for_each(|(link, _)| f.engine.kill(*link));
                }
                links
            });
            if !links.is_empty() && now < until {
                i += 1;
                continue;
            }
            if !links.is_empty() {
                // (who has them is told while the port is still where they were)
                self.run_ports();
            }
            self.radios.ending.remove(i);
            self.tune(port, radio);
        }
        self.save_radios(false);
    }

    /// Has the settings written of the transceivers that nobody has turned for a while; `all`:
    /// at the end of the core, of the others too.
    pub(super) fn save_radios(&mut self, all: bool) {
        let now = self.now.at;
        let mut devices = Vec::new();
        self.radios.unsaved.retain(|(port, written, due)| {
            if !all && now < *due {
                return true;
            }
            let kept = self.trial.devices.get(port);
            let kind = kept.map_or_else(|| self.kinds.get(port), Option::as_ref);
            if let Some(kind) = kind.filter(|k| k.radio().is_some_and(|r| r != *written)) {
                devices.push((*port, kind.clone()));
            }
            false
        });
        if !devices.is_empty() {
            self.ext.devices_changed("", devices);
        }
    }

    /// How the transceiver of a port stands.
    pub(super) fn radio_state(&mut self, request: RequestId, port: PortId) {
        let setting = self.kinds.get(&port).and_then(|k| k.radio());
        let radio = setting.map(|setting| {
            let ending = self.radios.ending.iter().any(|e| e.0 == port);
            let entry = self.port_index(port).map(|i| &mut self.ports[i]);
            let state = entry.as_ref().filter(|p| p.running).and_then(|p| p.radio);
            let links = entry.and_then(|p| p.frame()).map(|f| f.engine.links());
            let links = links.unwrap_or_default().into_iter().map(|(_, peer)| peer).collect();
            PortRadio { setting, state, links, ending }
        });
        self.events.push(Event::RadioState { request, port, radio });
    }

    /// The transceiver of port `i` tells how it stands.
    pub(super) fn radio_told(&mut self, i: usize, state: RadioState) {
        self.ports[i].radio = Some(state);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::port::{LoopbackPort, LoopbackSwitch, Port, PortError, PortInfo, PortSink};
    use crate::testing::{TestCore, TestNet, ch};
    use crate::{Command, DisconnectReason, Extensions, MyCall, Settings};

    const PORT: PortId = PortId(0);
    const SEC: Duration = Duration::from_secs(1);

    /// A loopback end that notes what is set on its transceiver.
    struct Tuned {
        port: LoopbackPort,
        set: Arc<Mutex<Vec<RadioSetting>>>,
        sink: Arc<Mutex<Option<PortSink>>>,
    }

    impl Port for Tuned {
        fn open(&mut self, sink: PortSink) -> Result<PortInfo, PortError> {
            *self.sink.lock().unwrap() = Some(sink.clone());
            self.port.open(sink)
        }
        fn send(&mut self, frame: &[u8]) {
            self.port.send(frame);
        }
        fn close(&mut self) {
            self.port.close();
        }
        fn set_radio(&mut self, radio: RadioSetting) {
            self.set.lock().unwrap().push(radio);
        }
    }

    /// The devices the core has had written.
    #[derive(Default)]
    struct Written(Mutex<Vec<(PortId, config::DeviceKind)>>);

    impl Extensions for Written {
        fn devices_changed(&self, call: &str, devices: Vec<(PortId, config::DeviceKind)>) {
            assert_eq!(call, "");
            self.0.lock().unwrap().extend(devices);
        }
    }

    impl Written {
        fn take(&self) -> Vec<RadioSetting> {
            let all = std::mem::take(&mut *self.0.lock().unwrap());
            all.iter().map(|(_, d)| d.radio().unwrap()).collect()
        }
    }

    struct Bed {
        net: TestNet,
        core: TestCore,
        other: TestCore,
        written: Arc<Written>,
        set: Arc<Mutex<Vec<RadioSetting>>>,
        sink: Arc<Mutex<Option<PortSink>>>,
        switch: LoopbackSwitch,
    }

    fn radio(frequency: u32) -> RadioSetting {
        RadioSetting { frequency, shift: 0, mode: 1, power: 0 }
    }

    fn device(radio: RadioSetting) -> config::DeviceKind {
        let mut kind = config::DeviceKind::Pr430(Default::default());
        assert!(kind.set_radio(&radio));
        kind
    }

    fn settings(call: &str) -> Settings {
        let calls = vec![MyCall { call: call.into(), ssids: vec![0] }];
        Settings { my_calls: calls, ..Default::default() }
    }

    impl Bed {
        fn new() -> Bed {
            let net = TestNet::new();
            let written = Arc::new(Written::default());
            let core = net.core(settings("DG1FAZ"), written.clone());
            let other = net.core(settings("DB0TST"), Arc::new(crate::NoExtensions));
            let (a, b, switch) = LoopbackPort::pair("A", "B");
            let (set, sink) = (Arc::default(), Arc::default());
            let port = Tuned { port: a, set: Arc::clone(&set), sink: Arc::clone(&sink) };
            let params = ax25::Params::default();
            let mut add = core.devices().add_port(PORT, Box::new(port), params, Vec::new());
            if let Command::AddPort { device: d, .. } = &mut add {
                *d = device(radio(433_600_000));
            }
            core.send(add);
            let params = ax25::Params::default();
            other.send(other.devices().add_port(PORT, Box::new(b), params, Vec::new()));
            net.settle();
            Bed { net, core, other, written, set, sink, switch }
        }

        fn tune(&self, radio: RadioSetting, disconnect: bool) {
            self.core.send(Command::SetRadio { port: PORT, radio, disconnect });
            self.net.settle();
        }

        fn connect(&self) {
            self.core.take_events();
            self.core.send(Command::Connect {
                request: RequestId::default(),
                channel: Some(ch(1)),
                port: PORT,
                radio: None,
                my_call: "DG1FAZ".into(),
                path: "DB0TST".into(),
            });
            self.net.advance(SEC * 2);
            let events = self.core.take_events();
            assert!(events.iter().any(|e| matches!(e, Event::Connected { .. })), "{events:?}");
        }

        /// How the core tells the transceiver.
        fn asked(&self) -> Option<PortRadio> {
            self.core.send(Command::RadioState { request: RequestId(7), port: PORT });
            let events = self.core.take_events();
            let answer = events.into_iter().find_map(|e| match e {
                Event::RadioState { request: RequestId(7), port: PORT, radio } => Some(radio),
                _ => None,
            });
            answer.expect("an answer")
        }

        fn ended(&self) -> Option<DisconnectReason> {
            self.core.take_events().into_iter().find_map(|e| match e {
                Event::Disconnected { reason, .. } => Some(reason),
                _ => None,
            })
        }

        fn set(&self) -> Vec<RadioSetting> {
            std::mem::take(&mut *self.set.lock().unwrap())
        }
    }

    /// The transceiver is set at once, the settings are written once nobody turns any more.
    #[test]
    fn turning_writes_the_settings_once() {
        let bed = Bed::new();
        for step in 1..=5 {
            bed.tune(radio(433_600_000 + step * 12_500), true);
            bed.net.advance(SEC);
        }
        assert_eq!(bed.set().len(), 5);
        assert!(bed.written.take().is_empty());
        bed.net.advance(SEC * 3);
        assert_eq!(bed.written.take(), [radio(433_662_500)]);
        // back where it was in the meantime: nothing to write
        bed.tune(radio(433_700_000), true);
        bed.tune(radio(433_662_500), true);
        bed.net.advance(SEC * 5);
        assert_eq!((bed.set().len(), bed.written.take().len()), (2, 0));
        // what is not written yet is at the end
        bed.tune(radio(433_700_000), true);
        bed.core.shutdown(false);
        assert_eq!(bed.written.take(), [radio(433_700_000)]);
    }

    /// The links end with a DISC before the transceiver goes away; the power leaves them alone.
    #[test]
    fn links_end_before_another_frequency() {
        let bed = Bed::new();
        bed.connect();
        assert_eq!(bed.asked().unwrap().links, ["DB0TST"]);
        bed.tune(RadioSetting { power: 3, ..radio(433_600_000) }, true);
        assert_eq!((bed.set().len(), bed.ended()), (1, None));
        bed.other.take_events();
        bed.tune(radio(438_300_000), true);
        bed.net.advance(SEC * 2);
        assert_eq!(bed.ended(), Some(DisconnectReason::Normal));
        let other = bed.other.take_events();
        assert!(other.iter().any(|e| {
            matches!(e, Event::Disconnected { reason: DisconnectReason::Normal, .. })
        }));
        assert_eq!(bed.set(), [radio(438_300_000)]);
        let now = bed.asked().unwrap();
        assert_eq!((now.setting, now.links.len(), now.ending), (radio(438_300_000), 0, false));
    }

    /// The other station does not answer the DISC: the transceiver goes all the same.
    #[test]
    fn it_does_not_wait_for_ever() {
        let bed = Bed::new();
        bed.connect();
        bed.switch.set_down(true);
        bed.tune(radio(438_300_000), true);
        bed.net.advance(SEC * 2);
        assert!(bed.set().is_empty() && bed.asked().unwrap().ending);
        // another wish meanwhile takes its place
        bed.tune(radio(438_500_000), true);
        bed.net.advance(ENDING);
        assert_eq!(bed.set(), [radio(438_500_000)]);
        assert!(bed.asked().is_some_and(|r| !r.ending && r.links.is_empty()));
    }

    /// Settings a window writes do not turn the transceiver back.
    #[test]
    fn written_settings_leave_it_where_it_is() {
        let bed = Bed::new();
        bed.tune(radio(438_300_000), true);
        let old = device(radio(433_600_000));
        bed.core.with_core(|c| c.devices_written(vec![(PORT, old)]));
        bed.net.advance(SEC * 4);
        assert_eq!(bed.written.take(), [radio(438_300_000)]);
        assert_eq!(bed.asked().unwrap().setting, radio(438_300_000));
    }

    /// What the transceiver has told is passed on while its port runs; another device has none.
    #[test]
    fn it_tells_how_it_stands() {
        let bed = Bed::new();
        assert_eq!(bed.asked().unwrap().state, None);
        let state = RadioState { here: true, s_meter: 20, ..Default::default() };
        let sink = bed.sink.lock().unwrap().clone().unwrap();
        assert!(sink.radio(state));
        assert_eq!(bed.asked().unwrap().state, Some(state));
        sink.lost("weg");
        assert_eq!(bed.asked().unwrap().state, None);
        bed.core.send(Command::RemovePort { port: PORT });
        assert_eq!(bed.asked(), None);
    }
}
