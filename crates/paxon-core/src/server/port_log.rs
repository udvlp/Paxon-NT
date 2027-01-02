//! The states of the ports in the log: only a change is told, so that a TNC that is not there,
//! tried again and again, does not fill it.

use std::collections::HashMap;

use config::Config;
use paxcore::{DeviceStatus, Event, PortId};
use paxon_base::log;
use paxon_engine::check;

use super::hub::Hub;

/// What was told last of each port: that it works, or its error.
#[derive(Default)]
pub(super) struct PortLog(HashMap<PortId, Result<(), String>>);

impl PortLog {
    /// Takes the event; the port and its state, if that is to be told.
    fn news(&mut self, e: &Event) -> Option<(PortId, Result<String, String>)> {
        let Event::PortStatus { port, status, detail, .. } = e else { return None };
        // (between two attempts a port starts again: no news)
        let state = match status {
            DeviceStatus::Ready => Ok(()),
            DeviceStatus::Error => Err(detail.clone()),
            DeviceStatus::Init | DeviceStatus::Inactive => return None,
        };
        let last = self.0.insert(*port, state.clone());
        (last.as_ref() != Some(&state)).then(|| (*port, state.map(|()| detail.clone())))
    }
}

impl Hub {
    pub(super) fn log_port(&mut self, e: &Event) {
        let Some((port, state)) = self.port_log.news(e) else { return };
        let Event::PortStatus { info, .. } = e else { return };
        let config = self.settings.path().and_then(|p| Config::load_core_tolerant(p).ok());
        let place = match self.device_numbers.as_deref() {
            Some(n) => n.iter().position(|p| *p == Some(port)),
            None => Some(port.0 as usize),
        };
        let line = config.and_then(|c| check::ports(&c.value).into_iter().nth(place?));
        // (one a sysop of PaxNet has on trial is not in the settings yet)
        let name = line.map(|l| l.to_string()).or_else(|| info.as_ref().map(|i| i.name.clone()));
        let name = name.unwrap_or_else(|| format!("device {}", port.0 + 1));
        match state {
            Ok(detail) if detail.is_empty() => log::info(format_args!("{name}: ready")),
            Ok(detail) => log::info(format_args!("{name}: ready, {detail}")),
            Err(detail) if detail.is_empty() => log::error(format_args!("{name}: does not work")),
            Err(detail) => log::error(format_args!("{name}: does not work: {detail}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_changes_are_told() {
        let mut log = PortLog::default();
        let mut news = |status, detail: &str| {
            let port = PortId(1);
            let e = Event::PortStatus { port, status, detail: detail.into(), info: None };
            log.news(&e).map(|(_, state)| state)
        };
        assert_eq!(news(DeviceStatus::Init, ""), None);
        assert_eq!(news(DeviceStatus::Error, "gone"), Some(Err("gone".into())));
        assert_eq!(news(DeviceStatus::Init, ""), None);
        assert_eq!(news(DeviceStatus::Error, "gone"), None);
        assert_eq!(news(DeviceStatus::Ready, "9600"), Some(Ok("9600".into())));
        assert_eq!(news(DeviceStatus::Ready, "1 wrong"), None);
        assert_eq!(news(DeviceStatus::Error, "gone"), Some(Err("gone".into())));
    }
}
