//! `--check`: the settings looked over without starting anything.

use std::path::Path;

use config::Config;
use paxon_base::log;
use paxon_engine::check;
use paxon_system::rights;

/// Prints the ports, PaxNet and what is wrong with the settings; Err if something is. `system`:
/// they are those of the system service, whose account opens the devices.
pub(super) fn run(settings: &Path, system: bool) -> Result<(), String> {
    let (config, mut found) = check::check_file(settings)?;
    println!("{}", settings.display());
    println!("\nports (number, type, name in the lists of PaxNet):");
    for p in check::ports(&config).iter().filter(|p| p.kind != "node") {
        let off = if p.on { "" } else { "  (switched off)" };
        println!("{:>4}  {:<16}{}{off}", p.number, p.kind, p.name);
    }
    println!("\nPaxNet: {}", check::paxnet(&config).unwrap_or_else(|| "not switched on".into()));
    found.extend(serial_ports(&config, system));
    println!();
    if found.is_empty() {
        println!("no problems found");
        return Ok(());
    }
    for f in &found {
        println!("- {f}");
    }
    Err(match found.len() {
        1 => "1 problem found".into(),
        n => format!("{n} problems found"),
    })
}

/// What is wrong with the serial ports of the settings; `system`: the account of the system
/// service opens them.
pub(super) fn serial_ports(config: &Config, system: bool) -> Vec<String> {
    let mut found = Vec::new();
    let account = rights::system_account().filter(|_| system);
    for (at, port) in check::serial_ports(config) {
        let who = account.map_or("you have".to_string(), |a| format!("the account {a} has"));
        if port.trim().is_empty() {
            found.push(format!("{at}.port: empty"));
        } else if !check::serial_port_there(&port) {
            found.push(format!("{at}.port: {port} is not there"));
        } else if !rights::may_open(Path::new(port.trim()), account.is_some()) {
            found.push(format!("{at}.port: {who} no right to open {port}"));
        }
    }
    found
}

/// The ports, PaxNet and what is wrong with the settings in the log, at the start of the core.
pub(super) fn log_settings(settings: Option<&Path>, config: &Config) {
    for p in check::ports(config).iter().filter(|p| p.on && p.kind != "node") {
        log::info(format_args!("{p}: {}", p.kind));
    }
    if let Some(node) = check::paxnet(config) {
        log::info(format_args!("PaxNet: {node}"));
    }
    // (the file has what the settings read from it do not: keys that mean nothing)
    let file = settings.filter(|p| p.is_file()).and_then(|p| check::check_file(p).ok());
    for f in file.map_or_else(|| check::check(config), |(_, found)| found) {
        log::error(format_args!("settings: {f}"));
    }
}
