//! The devices of the ports: [`Command::AddPort`](crate::Command::AddPort) names a device as
//! the settings describe it, and the core has it built by a [`DeviceFactory`].

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, PoisonError};

use crate::api::{Calibration, Command, Hardware, LinkOpener, LinkParams, SavedLink};
use crate::ids::PortId;
use crate::port::{Port, PortInfo};

/// What the settings say about a device: its kind and the settings of that kind.
pub use config::DeviceKind;

/// A device built for a port, not yet opened: the core opens it in the background.
pub enum BuiltDevice {
    /// A frame port (AXUDP, KISS, 6PACK …): layer 2 is the core's AX.25 engine with these
    /// parameters.
    Frame { transport: Box<dyn Port>, params: ax25::Params },
    /// A link port (hostmode TNC, FlexNet, an extension): layer 2 runs in the device, opened with `open`.
    Link { open: LinkOpener, params: LinkParams },
}

/// Builds the devices of the ports. It runs in the core's thread, when the core takes
/// [`Command::AddPort`]; it only builds and opens nothing (the core opens the device in the
/// background), so it must not block.
pub trait DeviceFactory: Send + Sync {
    /// The device for `port` as `device` describes it. None: no such device here; the port
    /// shows an error.
    fn build(&self, port: PortId, device: &DeviceKind) -> Option<BuiltDevice>;

    /// What the port of a frame device with these settings tells about itself once it is open.
    /// None: only the open device knows.
    fn info(&self, _device: &DeviceKind) -> Option<PortInfo> {
        None
    }

    /// The layer 2 parameters of the port of a frame device with these settings. None: only the
    /// device just built tells them.
    fn params(&self, _device: &DeviceKind) -> Option<ax25::Params> {
        None
    }

    /// How a device with these settings is calibrated.
    fn calibration(&self, _device: &DeviceKind) -> Calibration {
        Calibration::default()
    }

    /// The devices of the computer the settings can choose from; runs beside the core thread.
    fn hardware(&self) -> Hardware {
        Hardware::default()
    }

    /// Its serial ports alone ([`Hardware::serial_ports`]), without looking for the others;
    /// runs beside the core thread.
    fn serial_ports(&self) -> Vec<String> {
        self.hardware().serial_ports
    }
}

/// A factory that builds nothing: a core without devices.
pub struct NoDevices;

impl DeviceFactory for NoDevices {
    fn build(&self, _port: PortId, _device: &DeviceKind) -> Option<BuiltDevice> {
        None
    }
}

/// Devices for tests: what a test hands in for a port is what the core builds for it,
/// whatever the description says. Built in the order handed in, per port.
#[derive(Default)]
pub struct TestDevices {
    waiting: Mutex<HashMap<PortId, VecDeque<BuiltDevice>>>,
    /// What [`DeviceFactory::hardware`] finds.
    hardware: Mutex<Hardware>,
    info: Mutex<Option<InfoOf>>,
}

/// What a device tells about itself ([`DeviceFactory::info`]).
type InfoOf = fn(&DeviceKind) -> Option<PortInfo>;

impl TestDevices {
    pub fn new() -> TestDevices {
        TestDevices::default()
    }

    /// From now on the computer has these devices.
    pub fn set_hardware(&self, hardware: Hardware) {
        *self.hardware.lock().unwrap_or_else(PoisonError::into_inner) = hardware;
    }

    /// From now on [`DeviceFactory::info`] is what `info` says; before that it is nothing.
    pub fn set_info(&self, info: InfoOf) {
        *self.info.lock().unwrap_or_else(PoisonError::into_inner) = Some(info);
    }

    fn put(&self, port: PortId, device: BuiltDevice) {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.entry(port).or_default().push_back(device);
    }

    /// The command that adds `transport` as the frame port `port`.
    pub fn add_port(
        &self,
        port: PortId,
        transport: Box<dyn Port>,
        params: ax25::Params,
        saved: Vec<SavedLink>,
    ) -> Command {
        self.put(port, BuiltDevice::Frame { transport, params });
        let device = DeviceKind::Axudp(config::AxudpSettings::default());
        Command::AddPort { port, device, saved }
    }

    /// The command that adds the link device `open` opens as the link port `port`.
    pub fn add_link_port(
        &self,
        port: PortId,
        open: LinkOpener,
        params: LinkParams,
        saved: Vec<SavedLink>,
    ) -> Command {
        self.put(port, BuiltDevice::Link { open, params });
        Command::AddPort { port, device: DeviceKind::Flexnet(Default::default()), saved }
    }
}

impl DeviceFactory for TestDevices {
    fn build(&self, port: PortId, _device: &DeviceKind) -> Option<BuiltDevice> {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.get_mut(&port).and_then(VecDeque::pop_front)
    }

    fn info(&self, device: &DeviceKind) -> Option<PortInfo> {
        let info = *self.info.lock().unwrap_or_else(PoisonError::into_inner);
        info.and_then(|info| info(device))
    }

    fn hardware(&self) -> Hardware {
        self.hardware.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}
