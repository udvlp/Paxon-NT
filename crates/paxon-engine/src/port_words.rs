//! The words of the check of a port ([`paxcore::PortFinding`]), for the window and for
//! `paxon-core --check --ports`, in the language of the thread ([`i18n::with_language`]).

use i18n::form::port_check as t;
use i18n::tr;
use paxcore::{PortFinding as F, PortPoint, Verdict};

/// "in Ordnung", "Fehler" or "offen".
pub fn verdict(v: Verdict) -> &'static str {
    tr!(match v {
        Verdict::Good => t::GOOD,
        Verdict::Bad => t::BAD,
        Verdict::Unknown => t::UNKNOWN,
    })
}

/// What is looked at ("Pegel").
pub fn point(f: &F) -> &'static str {
    tr!(match f {
        F::Off | F::Opening | F::Failed { .. } | F::Works => t::DEVICE,
        F::TncAnswers | F::TncSilent | F::TncUnknown => t::TNC,
        F::NoSound
        | F::Silence
        | F::Overdriven
        | F::LevelGood { .. }
        | F::LevelLow { .. }
        | F::LevelUnknown { .. } => t::LEVEL,
        F::ChannelGood | F::ChannelBusy { .. } => t::CHANNEL,
        F::Heard { .. } | F::HeardNothing { .. } => t::HEARD,
        F::Damaged { .. } | F::DamagedUnknown { .. } => t::DAMAGED,
        F::AirTimeGood { .. }
        | F::AirTimeLong { .. }
        | F::TxDelayLong { .. }
        | F::AirTimeUnknown => t::AIR_TIME,
    })
}

/// What has been found ("-12 dB").
pub fn finding(f: &F) -> String {
    // (the frames are reckoned with 256 bytes: no more exact than that)
    let about = |ms: u32| ms.saturating_add(50) / 100 * 100;
    match *f {
        F::Off => tr!(t::OFF).into(),
        F::Opening => tr!(t::OPENING).into(),
        F::Failed { ref text } if text.is_empty() => tr!(t::FAILED).into(),
        F::Failed { ref text } => text.clone(),
        F::Works => tr!(t::WORKS).into(),
        F::TncAnswers => tr!(t::TNC_ANSWERS).into(),
        F::TncSilent => tr!(t::TNC_SILENT).into(),
        F::TncUnknown => tr!(t::TNC_UNKNOWN).into(),
        F::NoSound => tr!(t::NO_SOUND).into(),
        F::Silence => tr!(t::SILENCE).into(),
        F::Overdriven => tr!(t::OVERDRIVEN).into(),
        F::LevelGood { level } => tr!(t::LEVEL_GOOD, level),
        F::LevelLow { level } => tr!(t::LEVEL_LOW, level),
        F::LevelUnknown { level } => tr!(t::LEVEL_UNKNOWN, level),
        F::ChannelGood => tr!(t::CHANNEL_GOOD).into(),
        F::ChannelBusy { minutes } => tr!(t::CHANNEL_BUSY, minutes),
        F::Heard { stations, minutes } => tr!(t::HEARD_SOME, minutes, stations),
        F::HeardNothing { minutes } => tr!(t::HEARD_NOTHING, minutes),
        F::Damaged { percent, frames } => tr!(t::DAMAGED_SHARE, format!("{percent} %"), frames),
        F::DamagedUnknown { frames } => tr!(t::DAMAGED_UNKNOWN, frames),
        F::AirTimeGood { rate, frames, ms, .. } | F::AirTimeLong { rate, frames, ms } => {
            tr!(t::AIR_TIME_GOOD, rate, frames, about(ms))
        }
        F::TxDelayLong { ms, tx_delay, .. } => tr!(t::TX_DELAY_LONG, tx_delay, about(ms)),
        F::AirTimeUnknown => tr!(t::AIR_TIME_UNKNOWN).into(),
    }
}

/// What to do about it; None: nothing.
pub fn advice(p: &PortPoint) -> Option<&'static str> {
    if p.verdict == Verdict::Good {
        return None;
    }
    Some(tr!(match &p.finding {
        F::Off => t::OFF_ADVICE,
        F::Opening => t::OPENING_ADVICE,
        F::Failed { .. } => t::FAILED_ADVICE,
        F::TncSilent => t::TNC_SILENT_ADVICE,
        F::TncUnknown => t::TNC_UNKNOWN_ADVICE,
        F::NoSound => t::NO_SOUND_ADVICE,
        F::Silence => t::SILENCE_ADVICE,
        F::Overdriven => t::OVERDRIVEN_ADVICE,
        F::LevelLow { .. } => t::LEVEL_LOW_ADVICE,
        F::LevelUnknown { .. } => t::LEVEL_UNKNOWN_ADVICE,
        F::ChannelBusy { .. } => t::CHANNEL_BUSY_ADVICE,
        F::HeardNothing { .. } => t::HEARD_NOTHING_ADVICE,
        F::Damaged { .. } => t::DAMAGED_ADVICE,
        F::DamagedUnknown { .. } => t::DAMAGED_UNKNOWN_ADVICE,
        F::AirTimeLong { .. } => t::AIR_TIME_LONG_ADVICE,
        F::TxDelayLong { .. } => t::TX_DELAY_LONG_ADVICE,
        F::AirTimeUnknown => t::AIR_TIME_UNKNOWN_ADVICE,
        F::Works
        | F::TncAnswers
        | F::LevelGood { .. }
        | F::ChannelGood
        | F::Heard { .. }
        | F::AirTimeGood { .. } => return None,
    }))
}
