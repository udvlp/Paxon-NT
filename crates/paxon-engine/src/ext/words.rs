//! The words of the core's own texts ([`paxcore::Say`]) in the core's language.

use i18n::tr;
use paxcore::DisconnectReason;
use paxcore::PasswordError;
use paxcore::say::{Aprs, MicEStatus, Say, Symbol};

/// A text of the core in the language set.
pub(crate) fn say(s: &Say) -> String {
    use i18n::channel as ch;
    match s {
        Say::Connected { my_call, call } => tr!(ch::CONNECTED_TO, my_call, call),
        Say::ConnectedVia(digis) => tr!(ch::CONNECTED_VIA, digis),
        Say::Disconnected { my_call, call, reason } => match reason {
            DisconnectReason::Normal => tr!(ch::DISCONNECTED_FROM, my_call, call),
            DisconnectReason::LinkFailure => tr!(ch::DISCONNECTED_FROM_FAILURE, my_call, call),
            DisconnectReason::Busy => tr!(ch::DISCONNECTED_FROM_BUSY, my_call, call),
        },
        Say::DisconnectedVia(digis) => tr!(ch::DISCONNECTED_VIA, digis),
        Say::NoRemote => tr!(i18n::connection::NO_REMOTE).to_string(),
        Say::Compression(true) => tr!(i18n::connection::COMPRESSION_ON).to_string(),
        Say::Compression(false) => tr!(i18n::connection::COMPRESSION_OFF).to_string(),
        Say::NoUiDestination => tr!(ch::NO_UI_DESTINATION).to_string(),
        Say::NoUiMyCall => tr!(ch::NO_UI_MYCALL).to_string(),
        Say::NoUiPort => tr!(ch::NO_UI_PORT).to_string(),
        Say::UiPortGone(id) => tr!(ch::UI_PORT_GONE, id),
        Say::NoBeaconFile(name) => tr!(ch::NO_BEACON_FILE, name),
        Say::NoNodeCall => tr!(i18n::device::NODE_NO_CALL).to_string(),
        Say::Lent(by) if by.is_empty() => tr!(i18n::device::LENT).to_string(),
        Say::Lent(by) => tr!(i18n::device::LENT_TO, by.as_str()),
        Say::NodeBadLine(line) => tr!(i18n::device::NODE_BAD_LINE, line),
        Say::FrameReject(bytes) => tr!(i18n::hostmode::FRAME_REJECT, bytes),
        Say::LinkNotResumed(call) => tr!(ch::LINK_NOT_RESUMED, call),
        Say::AllPortsBusy => tr!(i18n::hostmode::ALL_PORTS_BUSY).to_string(),
        Say::Password(PasswordError::TooManyPositions) => {
            tr!(i18n::connection::TOO_MANY_VALUES).to_string()
        }
        Say::Password(PasswordError::TooShort) => tr!(i18n::connection::TOO_SHORT).to_string(),
        Say::Aprs(a) => aprs(a),
    }
}

fn aprs(a: &Aprs) -> String {
    use i18n::aprs as t;
    match a {
        Aprs::Position => tr!(t::POSITION).to_string(),
        Aprs::Status => tr!(t::STATUS).to_string(),
        Aprs::Weather => tr!(t::WEATHER).to_string(),
        Aprs::Course(c) => tr!(t::COURSE, c),
        Aprs::Speed(s) => tr!(t::SPEED, s),
        Aprs::Altitude(m) => tr!(t::ALTITUDE, m),
        Aprs::Symbol(s) => tr!(t::SYMBOL, s),
        Aprs::Named(s) => symbol(*s).to_string(),
        Aprs::Message(to) => tr!(t::MESSAGE, to),
        Aprs::MessageNumber(n) => tr!(t::MESSAGE_NUMBER, n),
        Aprs::ReplyAck(n) => tr!(t::REPLY_ACK, n),
        Aprs::Ack { to, id } => tr!(t::ACK, to, id),
        Aprs::Reject { to, id } => tr!(t::REJECT, to, id),
        Aprs::Bulletin(n) => tr!(t::BULLETIN, n),
        Aprs::Object(n) => tr!(t::OBJECT, n),
        Aprs::ObjectKilled(n) => tr!(t::OBJECT_KILLED, n),
        Aprs::Wind { direction, kmh } => tr!(t::WIND, direction, kmh),
        Aprs::WindSpeed(kmh) => tr!(t::WIND_SPEED, kmh),
        Aprs::Gust(kmh) => tr!(t::GUST, kmh),
        Aprs::Temperature(c) => tr!(t::TEMPERATURE, c),
        Aprs::Rain(mm) => tr!(t::RAIN, *mm),
        Aprs::Snow(cm) => tr!(t::SNOW, *cm),
        Aprs::Humidity(h) => tr!(t::HUMIDITY, h),
        Aprs::Pressure(hpa) => tr!(t::PRESSURE, *hpa),
        Aprs::ThirdParty(src) => tr!(t::THIRD_PARTY, src),
        Aprs::MicE(s) => match s {
            MicEStatus::OffDuty => tr!(t::MIC_E_OFF_DUTY).to_string(),
            MicEStatus::EnRoute => tr!(t::MIC_E_EN_ROUTE).to_string(),
            MicEStatus::InService => tr!(t::MIC_E_IN_SERVICE).to_string(),
            MicEStatus::Returning => tr!(t::MIC_E_RETURNING).to_string(),
            MicEStatus::Committed => tr!(t::MIC_E_COMMITTED).to_string(),
            MicEStatus::Special => tr!(t::MIC_E_SPECIAL).to_string(),
            MicEStatus::Priority => tr!(t::MIC_E_PRIORITY).to_string(),
            MicEStatus::Custom(n) => tr!(t::MIC_E_CUSTOM, n),
            MicEStatus::Emergency => tr!(t::MIC_E_EMERGENCY).to_string(),
        },
        Aprs::Antenna { watts, height, gain } => tr!(t::ANTENNA, watts, height, gain),
        Aprs::Beam(d) => tr!(t::BEAM, d),
        Aprs::Range(km) => tr!(t::RANGE, km),
        Aprs::Telemetry { number, values } => tr!(t::TELEMETRY, number, values),
        Aprs::Bits(b) => tr!(t::BITS, b),
        Aprs::TelemetrySetup(call) => tr!(t::TELEMETRY_SETUP, call),
        Aprs::Waypoint(name) => tr!(t::WAYPOINT, name),
    }
}

fn symbol(s: Symbol) -> &'static str {
    use i18n::aprs as t;
    tr!(match s {
        Symbol::Car => t::SYMBOL_CAR,
        Symbol::House => t::SYMBOL_HOUSE,
        Symbol::Digi => t::SYMBOL_DIGI,
        Symbol::Gateway => t::SYMBOL_GATEWAY,
        Symbol::WeatherStation => t::SYMBOL_WEATHER,
        Symbol::Person => t::SYMBOL_PERSON,
        Symbol::Bicycle => t::SYMBOL_BICYCLE,
        Symbol::Motorcycle => t::SYMBOL_MOTORCYCLE,
        Symbol::Truck => t::SYMBOL_TRUCK,
        Symbol::Van => t::SYMBOL_VAN,
        Symbol::Camper => t::SYMBOL_CAMPER,
        Symbol::Bus => t::SYMBOL_BUS,
        Symbol::Ship => t::SYMBOL_SHIP,
        Symbol::Aircraft => t::SYMBOL_AIRCRAFT,
        Symbol::Helicopter => t::SYMBOL_HELICOPTER,
        Symbol::Balloon => t::SYMBOL_BALLOON,
        Symbol::Repeater => t::SYMBOL_REPEATER,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every text once (the symbols each).
    fn every() -> Vec<Say> {
        let s = |v: &str| v.to_string();
        let mut all = vec![
            Say::Connected { my_call: s("DG1FAZ"), call: s("DB0ABC") },
            Say::ConnectedVia(s("DB0XY")),
            Say::DisconnectedVia(s("DB0XY")),
            Say::NoRemote,
            Say::Compression(true),
            Say::Compression(false),
            Say::NoUiDestination,
            Say::NoUiMyCall,
            Say::NoUiPort,
            Say::UiPortGone(s("PR430:COM9")),
            Say::NoBeaconFile(s("wx.txt")),
            Say::NoNodeCall,
            Say::Lent(String::new()),
            Say::Lent(s("buero")),
            Say::NodeBadLine(s("10 QST")),
            Say::FrameReject(s("87 00 01")),
            Say::LinkNotResumed(s("DB0ABC")),
            Say::AllPortsBusy,
            Say::Password(PasswordError::TooManyPositions),
            Say::Password(PasswordError::TooShort),
        ];
        for reason in
            [DisconnectReason::Normal, DisconnectReason::LinkFailure, DisconnectReason::Busy]
        {
            all.push(Say::Disconnected { my_call: s("DG1FAZ"), call: s("DB0ABC"), reason });
        }
        let aprs = [
            Aprs::Position,
            Aprs::Status,
            Aprs::Weather,
            Aprs::Course(88),
            Aprs::Speed(67),
            Aprs::Altitude(-12),
            Aprs::Symbol(s("/x")),
            Aprs::Message(s("DG1FAZ")),
            Aprs::MessageNumber(s("12")),
            Aprs::ReplyAck(s("34")),
            Aprs::Ack { to: s("DG1FAZ"), id: s("12") },
            Aprs::Reject { to: s("DG1FAZ"), id: s("12") },
            Aprs::Bulletin(s("1")),
            Aprs::Object(s("LEADER")),
            Aprs::ObjectKilled(s("LEADER")),
            Aprs::Wind { direction: 220, kmh: 6 },
            Aprs::WindSpeed(6),
            Aprs::Gust(8),
            Aprs::Temperature(-3),
            Aprs::Rain(2.54),
            Aprs::Snow(30.48),
            Aprs::Humidity(s("50 %")),
            Aprs::Pressure(1013.2),
            Aprs::ThirdParty(s("DB0ABC")),
            Aprs::MicE(MicEStatus::OffDuty),
            Aprs::MicE(MicEStatus::EnRoute),
            Aprs::MicE(MicEStatus::InService),
            Aprs::MicE(MicEStatus::Returning),
            Aprs::MicE(MicEStatus::Committed),
            Aprs::MicE(MicEStatus::Special),
            Aprs::MicE(MicEStatus::Priority),
            Aprs::MicE(MicEStatus::Custom(3)),
            Aprs::MicE(MicEStatus::Emergency),
            Aprs::Antenna { watts: 25, height: 6, gain: 3 },
            Aprs::Beam(90),
            Aprs::Range(80),
            Aprs::Telemetry { number: s("5"), values: s("199 0 -7.3") },
            Aprs::Bits(s("01101001")),
            Aprs::TelemetrySetup(s("DB0ABC")),
            Aprs::Waypoint(s("ZIEL")),
        ];
        all.extend(aprs.into_iter().map(Say::Aprs));
        all.extend(Symbol::ALL.into_iter().map(|s| Say::Aprs(Aprs::Named(s))));
        all
    }

    /// The core's German without the program is the German of the texts.
    #[test]
    fn the_core_speaks_the_german_of_the_texts() {
        i18n::isolate_thread();
        i18n::set_language(i18n::Language::German);
        for s in every() {
            assert_eq!(say(&s), s.to_string(), "{s:?}");
        }
    }

    #[test]
    fn the_core_speaks_its_language() {
        i18n::isolate_thread();
        i18n::set_language(i18n::Language::English);
        let s = Say::Connected { my_call: "DG1FAZ".into(), call: "DB0ABC".into() };
        assert_ne!(say(&s), s.to_string());
        assert_eq!(say(&Say::Aprs(Aprs::Named(Symbol::Car))), "Car");
    }
}
