//! The words of the states and errors the core reports as types: the window says them in its
//! own language, which may differ from the core's.

use paxcore::{ConnStatus, ConnectError, DeviceStatus};

/// The text of a state or error in the window's language.
pub trait StatusText {
    /// The text as Paxon shows it.
    fn text(self) -> &'static str;
}

impl StatusText for DeviceStatus {
    fn text(self) -> &'static str {
        i18n::tr!(match self {
            DeviceStatus::Ready => i18n::device::STATUS_READY,
            DeviceStatus::Init => i18n::device::STATUS_INIT,
            DeviceStatus::Error => i18n::device::STATUS_ERROR,
            DeviceStatus::Inactive => i18n::device::STATUS_INACTIVE,
        })
    }
}

impl StatusText for ConnStatus {
    fn text(self) -> &'static str {
        i18n::tr!(match self {
            ConnStatus::Disconnected => i18n::channel::STATE_DISCONNECTED,
            ConnStatus::Disconnecting => i18n::channel::STATE_DISCONNECT,
            ConnStatus::Connecting => i18n::channel::STATE_CONNECT,
            ConnStatus::Connected => i18n::channel::STATE_CONNECTED,
        })
    }
}

/// The message of the connect dialog.
impl StatusText for ConnectError {
    fn text(self) -> &'static str {
        use i18n::connect as C;
        i18n::tr!(match self {
            ConnectError::DeviceTimeout => C::DEVICE_TIMEOUT,
            ConnectError::NotSimultaneous => C::NOT_SIMULTANEOUS,
            ConnectError::Unknown => C::UNKNOWN_ERROR,
            ConnectError::NoDevice => C::NO_DEVICE,
            ConnectError::ChannelAlreadyConnected => C::CHANNEL_ALREADY_CONNECTED,
            ConnectError::NoSsid => C::NO_SSID,
            ConnectError::DeviceError => C::DEVICE_ERROR,
            ConnectError::NoFreeChannel => C::NO_FREE_CHANNEL,
        })
    }
}

/// A port's state as the window shows it: "Bereit - host:10093", or the status alone.
pub fn port_text(status: DeviceStatus, detail: &str) -> String {
    if detail.is_empty() {
        status.text().to_string()
    } else {
        format!("{} - {detail}", status.text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_port_with_and_without_detail() {
        i18n::isolate_thread();
        i18n::set_language(i18n::Language::German);
        assert_eq!(port_text(DeviceStatus::Ready, ""), "Bereit");
        assert_eq!(port_text(DeviceStatus::Ready, "host:10093"), "Bereit - host:10093");
        i18n::set_language(i18n::Language::English);
        assert_eq!(port_text(DeviceStatus::Error, "COM3"), "Error - COM3");
    }
}
