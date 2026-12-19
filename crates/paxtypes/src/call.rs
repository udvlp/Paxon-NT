//! Callsigns as text.

/// The callsign without SSID: everything before the first '-'.
pub fn strip_ssid(call: &str) -> &str {
    call.split_once('-').map_or(call, |(base, _)| base)
}
