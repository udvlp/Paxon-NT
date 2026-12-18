//! The devices of the ports: [`Command::AddPort`](crate::Command::AddPort) names a device as
//! the settings describe it, and the core has it built by a [`DeviceFactory`].

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, PoisonError};

use crate::api::{Command, LinkOpener, LinkParams, SavedLink};
use crate::port::Port;

/// What the settings say about a device: its kind and the settings of that kind.
pub use config::DeviceKind;

/// A device built for a port, not yet opened: the core opens it in the background.
pub enum BuiltDevice {
    /// A frame port (AXUDP, KISS, 6PACK …): layer 2 is the core's AX.25 engine with these
    /// parameters.
    Frame { transport: Box<dyn Port>, params: ax25::Params },
    /// A link port (hostmode TNC, FlexNet): layer 2 runs in the device, opened with `open`.
    Link { open: LinkOpener, params: LinkParams },
}

/// Builds the devices of the ports. It runs in the core's thread, when the core takes
/// [`Command::AddPort`]; it only builds and opens nothing (the core opens the device in the
/// background), so it must not block.
pub trait DeviceFactory: Send + Sync {
    /// The device for `port` as `device` describes it. None: no such device here; the port
    /// shows an error.
    fn build(&self, port: u32, device: &DeviceKind) -> Option<BuiltDevice>;
}

/// A factory that builds nothing: a core without devices.
pub struct NoDevices;

impl DeviceFactory for NoDevices {
    fn build(&self, _port: u32, _device: &DeviceKind) -> Option<BuiltDevice> {
        None
    }
}

/// Devices for tests: what a test hands in for a port is what the core builds for it,
/// whatever the description says. Built in the order handed in, per port.
#[derive(Default)]
pub struct TestDevices {
    waiting: Mutex<HashMap<u32, VecDeque<BuiltDevice>>>,
}

impl TestDevices {
    pub fn new() -> TestDevices {
        TestDevices::default()
    }

    fn put(&self, port: u32, device: BuiltDevice) {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.entry(port).or_default().push_back(device);
    }

    /// The command that adds `transport` as the frame port `port`.
    pub fn add_port(
        &self,
        port: u32,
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
        port: u32,
        open: LinkOpener,
        params: LinkParams,
        saved: Vec<SavedLink>,
    ) -> Command {
        self.put(port, BuiltDevice::Link { open, params });
        Command::AddPort { port, device: DeviceKind::Flexnet, saved }
    }
}

impl DeviceFactory for TestDevices {
    fn build(&self, port: u32, _device: &DeviceKind) -> Option<BuiltDevice> {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.get_mut(&port).and_then(VecDeque::pop_front)
    }
}
