//! `hidapi` where there is none (a browser): no devices. Only what [`crate::aatis`] and
//! [`crate::ptt`] ask for.

use std::ffi::{CStr, CString};
use std::fmt;

#[derive(Debug)]
pub struct HidError;

impl fmt::Display for HidError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("no USB devices here")
    }
}

type Result<T> = std::result::Result<T, HidError>;

pub struct HidApi;

impl HidApi {
    pub fn new() -> Result<HidApi> {
        Err(HidError)
    }

    pub fn device_list(&self) -> std::iter::Empty<DeviceInfo> {
        std::iter::empty()
    }

    pub fn open_path(&self, _path: &CStr) -> Result<HidDevice> {
        Err(HidError)
    }
}

pub struct DeviceInfo(CString);

impl DeviceInfo {
    pub fn vendor_id(&self) -> u16 {
        0
    }

    pub fn product_id(&self) -> u16 {
        0
    }

    pub fn path(&self) -> &CStr {
        &self.0
    }

    pub fn product_string(&self) -> Option<&str> {
        None
    }
}

pub struct HidDevice;

impl HidDevice {
    pub fn write(&self, _report: &[u8]) -> Result<usize> {
        Err(HidError)
    }

    pub fn send_feature_report(&self, _report: &[u8]) -> Result<()> {
        Err(HidError)
    }

    pub fn read_timeout(&self, _report: &mut [u8], _ms: i32) -> Result<usize> {
        Err(HidError)
    }
}
