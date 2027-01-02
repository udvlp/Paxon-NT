//! The program `paxon-core`: the Paxon core as a program of its own, for clients over TCP
//! ([`main`]; in the Windows and macOS packages run from the shared library, `paxon_base::shared`).
//!
//! ```text
//! paxon-core [--config FILE] [--listen ADDRESS] [--foreground] [--with-clients]
//! paxon-core [--config FILE | --system] --check | --status [--json] | --node CALL
//! paxon-core [--config FILE | --system | --access FILE] --api | --mcp [--files FOLDER]
//! paxon-core [--config FILE | --system] --self-update
//! paxon-core --list-devices
//! paxon-core [--config FILE | --user] --setup-core | --setup-paxnet | --edit
//! paxon-core [--config FILE | --system] --add-client NAME | --remove-client NAME | --clients
//! paxon-core [--config FILE | --system] --backup FILE | --restore FILE | --diagnosis FILE
//! paxon-core --install-service | --uninstall-service | --service-status [--system|--user]
//! ```
//!
//! It reads the settings (`paxon.toml` in the program's folder unless `--config` names
//! another), starts the devices, listens on `--listen` (port 7040 when it names none), else on
//! `127.0.0.1` on a free port and for other computers at `general.listen` (changed while it
//! runs, [`crate::network`]), and writes where this computer reaches it into the lock file
//! next to the settings with a key for the local clients. Other clients need a key of their
//! own (`--add-client`). It ends when a client tells it to; then the links kept go into the
//! settings. Started by the window (`--with-clients`), it also ends a few seconds after its
//! last client has gone, unless the setting `general.core_keep_running` or PaxNet switched on
//! ([`config::Config::runs_paxnet`]) keeps it (`PAXON_CORE_LINGER_MS` shortens the wait for tests). As a service (`--service`, set up by
//! `--install-service`) see [`paxon_system::service`]. `--apply-update FILE` is the update
//! helper's ([`paxon_system::upgrade`]), run as root or LocalSystem; `--install-update-helper`
//! sets up its Windows service (for the installer). `--install-update VERSION` is run as root by
//! a window of the Linux packages ([`paxon_link::packages`]). `--self-update` asks the core that
//! runs to install the newest release, as a window on another computer does.

mod api;
mod apply;
mod ask;
mod check;
mod edit;
mod hardware;
#[cfg(test)]
mod man;
mod port_check;
mod prompt;
mod questions;
mod running;
mod self_update;
mod setup_core;
mod setup_paxnet;
mod status;

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use crate::network::Network;
use crate::relay::core::{Outbox, RelayLink, RelayParts};
use crate::server::{Alone, Server};
use config::Config;
use paxon_base::paths::{clients_path, system_config};
use paxon_base::{log, version};
use paxon_engine::{core_link, host, setup};
use paxon_link::clients::{self, Clients, LOCAL};
use paxon_link::folder::FolderLock;
use paxon_link::lock::{self as core_lock, CoreLock};
use paxon_link::relay::key::identity;
use paxon_link::relay::parse_url;
use paxon_link::transport::listen_address;
use paxon_system::service::{self, Manage, Scope};
use paxon_system::session;
use proto::Hello;

const HELP: &str = "\
Paxon NT core: packet radio without windows

usage: paxon-core [OPTIONS]                  run the core

Run it
  --config FILE            the settings file, instead of the user's
  --listen ADDRESS         listen there for windows (port 7040 unless named)
  --foreground             the log on the console too

As a service
  --install-service        set it up and start it
  --uninstall-service      stop and remove it
  --service-status         whether it is set up and runs
      --system | --user    for the computer or for the user
      --config FILE, --listen ADDRESS
      --take-data FILE     the system service takes over the data of these settings
      --replace-data       in place of those it has, which are kept in a folder beside

The settings and PaxNet, the node
  --setup-core             set the access for other computers up by questions, in the
                           own network or over a relay, with the service
  --setup-paxnet           set PaxNet up by questions, the access too, with the service
  --edit                   the settings in an editor (EDITOR); they are looked over
                           before they are taken, and the service starts anew
                           all three: the system service's, --user: the user's
  --check                  look the settings over; changes and starts nothing
  --list-devices           serial ports, modems and sound cards as the settings name them

A core that runs (without --config or --system: the user's, else the system service's)
  --status                 how it does, its ports and PaxNet; --json for programs
                           exit code 1: something does not work, 2: no core runs
  --check --ports          what can be told of its ports without sending: whether the TNC
                           answers, level, busy channel, stations heard, air time, and
                           what to do; exit codes as with --status
  --node CALL              the prompt of PaxNet as its sysop, connected as CALL;
                           Quit or the end of the input (Ctrl+D) ends it
  --api                    for scripts: a JSON object per line on standard input and
                           output; {\"do\":\"help\"} lists the functions.
                           What it sends goes out at once under your callsign;
                           what it has connected ends with it
  --mcp                    the same for AI agents (Model Context Protocol)
      --files FOLDER       files are sent from there, received ones copied there
      --access FILE        the core on another computer, whose access line
                           (paxon://...) stands in this file

Clients on other computers
  --add-client NAME        a key for a client; --qr: its access line as a QR code too
  --remove-client NAME     take its key back
  --clients                list the clients
  --relay URL|off          the relay the core is reached through

Backup
  --backup FILE            --with-texts: the text of the channels too
                           --with-keys: the passwords and keys too, encrypted
                           --without-mail: without the messages of PaxNet's mailbox
  --restore FILE           --with-keys: the keys for other computers too
                           --without-mail: the mailbox stays as it is
  --diagnosis FILE         a file for a problem report

These read and change the user's settings, those of the system service with
--system, or the file of --config FILE.

  --self-update            install the newest release: the core that runs does it, as a
                           service without administrator rights of yours
  --install-update VERSION install this release over the Linux packages (as root);
                           latest: the newest
  --version, --help

The guide for PaxNet on a computer without a desktop is PAXNET.md
(/usr/share/doc/paxon-core/ on Linux).";

/// What the command line asks for.
#[derive(Debug, Default)]
struct Args {
    config: Option<PathBuf>,
    listen: Option<String>,
    foreground: bool,
    with_clients: bool,
    add_client: Option<String>,
    remove_client: Option<String>,
    list_clients: bool,
    /// `--qr`: the access line of a new client as a QR code too.
    qr: bool,
    /// `--backup FILE`, `--restore FILE`, `--diagnosis FILE` ([`paxon_backup::backup`]).
    backup: Option<PathBuf>,
    restore: Option<PathBuf>,
    diagnosis: Option<PathBuf>,
    /// `--with-texts`: the backup with the text of the channels.
    with_texts: bool,
    /// `--without-mail`: the messages of the mailbox are left out, or left alone.
    without_mail: bool,
    /// `--with-keys`: the backup with the passwords and keys, encrypted with a password asked
    /// for; the keys for other computers and the relay put back too.
    with_keys: bool,
    /// `--relay URL|off`: the relay set in the settings.
    relay: Option<String>,
    /// `--setup-core`: the access for other computers set up by questions.
    setup_core: bool,
    /// `--setup-paxnet`: PaxNet set up by questions.
    setup_paxnet: bool,
    /// `--edit`: the settings in an editor.
    edit: bool,
    /// `--check`: the settings looked over; `--ports`: the ports of the core that runs.
    check: bool,
    ports: bool,
    /// `--status`: how the core that runs does; `--json`: for programs.
    status: bool,
    json: bool,
    /// `--node CALL`: the prompt of PaxNet.
    node: Option<String>,
    /// `--api`, `--mcp`: the core that runs worked by a script or an AI agent, with
    /// `--files FOLDER` and `--access FILE`.
    api: bool,
    mcp: bool,
    files: Option<PathBuf>,
    access: Option<PathBuf>,
    /// `--list-devices`: what the settings of the devices can name.
    list_devices: bool,
    help: bool,
    version: bool,
    /// Run as the service (`--service`).
    service: bool,
    /// `--install-service`, `--uninstall-service`, `--service-status`.
    manage: Option<Manage>,
    /// `--system`, `--user`.
    scope: Option<Scope>,
    /// `--apply-update FILE`: the update helper on the request file.
    apply_update: Option<PathBuf>,
    /// `--self-update`: the newest release, by the core that runs.
    self_update: bool,
    /// `--install-update VERSION`: install that release over the Linux packages.
    install_update: Option<String>,
    /// `--install-update-helper`.
    install_helper: bool,
    /// `--step-aside`: end the core of the settings for an update (the Windows setup).
    step_aside: bool,
    /// `--come-back`: start the core of the settings, to go on without a window (after the
    /// setup, [`paxon_system::running`]).
    come_back: bool,
    /// `--close-running DIR`: end the programs that run from DIR (the Windows setup).
    close_running: Option<PathBuf>,
    /// `--again FOLDER`: the folder for the notes of `--close-running`.
    again: Option<PathBuf>,
    /// `--start-again FILE`: start the programs of such a note.
    start_again: Option<PathBuf>,
    /// `--take-data FILE`: the system service takes over the data of these settings (K-9).
    take_data: Option<PathBuf>,
    /// `--replace-data`: in place of the data the service has already.
    replace_data: bool,
    /// `--report FILE`: what setting up or removing the service said, also into this file.
    report: Option<PathBuf>,
}

impl Args {
    /// Whether it is about the settings and the data beside them, not a core that is to run:
    /// with `--system` those of the system service.
    fn about_data(&self) -> bool {
        self.check
            || self.setup_core
            || self.setup_paxnet
            || self.edit
            || self.status
            || self.node.is_some()
            || self.api
            || self.mcp
            || self.self_update
            || self.list_clients
            || self.add_client.is_some()
            || self.remove_client.is_some()
            || self.relay.is_some()
            || self.backup.is_some()
            || self.restore.is_some()
            || self.diagnosis.is_some()
    }

    /// The settings file: that of `--config`, the system service's, else the user's.
    fn settings(&self) -> Option<PathBuf> {
        // (set up by hand is above all the service of the computer)
        let scope = match self.scope {
            None if self.setup_core || self.setup_paxnet || self.edit => {
                Some(Scope::default_here())
            }
            scope => scope,
        };
        let system = scope == Some(Scope::System) && self.about_data();
        let named = self.config.clone().or_else(|| system.then(system_config));
        named.or_else(Config::default_path)
    }
}

fn parse(mut args: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut a = Args::default();
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value"));
        match arg.as_str() {
            "--config" => a.config = Some(value("--config")?.into()),
            "--listen" => a.listen = Some(value("--listen")?),
            "--foreground" => a.foreground = true,
            "--with-clients" => a.with_clients = true,
            "--add-client" => a.add_client = Some(value("--add-client")?),
            "--remove-client" => a.remove_client = Some(value("--remove-client")?),
            "--clients" => a.list_clients = true,
            "--qr" => a.qr = true,
            "--relay" => a.relay = Some(value("--relay")?),
            "--backup" => a.backup = Some(value("--backup")?.into()),
            "--restore" => a.restore = Some(value("--restore")?.into()),
            "--diagnosis" => a.diagnosis = Some(value("--diagnosis")?.into()),
            "--with-texts" => a.with_texts = true,
            "--without-mail" => a.without_mail = true,
            "--with-keys" => a.with_keys = true,
            "--setup-core" => a.setup_core = true,
            "--setup-paxnet" => a.setup_paxnet = true,
            "--edit" => a.edit = true,
            "--check" => a.check = true,
            "--ports" => a.ports = true,
            "--status" => a.status = true,
            "--json" => a.json = true,
            "--node" => a.node = Some(value("--node")?),
            "--api" => a.api = true,
            "--mcp" => a.mcp = true,
            "--files" => a.files = Some(value("--files")?.into()),
            "--access" => a.access = Some(value("--access")?.into()),
            "--list-devices" => a.list_devices = true,
            "--help" | "-h" => a.help = true,
            "--version" => a.version = true,
            "--service" => a.service = true,
            "--install-service" => a.manage = Some(Manage::Install),
            "--uninstall-service" => a.manage = Some(Manage::Uninstall),
            "--service-status" => a.manage = Some(Manage::Status),
            "--system" => a.scope = Some(Scope::System),
            "--user" => a.scope = Some(Scope::User),
            "--apply-update" => a.apply_update = Some(value("--apply-update")?.into()),
            "--self-update" => a.self_update = true,
            "--install-update" => a.install_update = Some(value("--install-update")?),
            "--install-update-helper" => a.install_helper = true,
            "--step-aside" => a.step_aside = true,
            paxon_system::running::COME_BACK => a.come_back = true,
            "--close-running" => a.close_running = Some(value("--close-running")?.into()),
            "--again" => a.again = Some(value("--again")?.into()),
            "--start-again" => a.start_again = Some(value("--start-again")?.into()),
            "--take-data" => a.take_data = Some(value("--take-data")?.into()),
            "--replace-data" => a.replace_data = true,
            "--report" => a.report = Some(value("--report")?.into()),
            _ => return Err(format!("unknown argument {arg}")),
        }
    }
    if a.ports && !a.check {
        return Err("--ports goes with --check".into());
    }
    if (a.files.is_some() || a.access.is_some()) && !(a.api || a.mcp) {
        return Err("--files and --access go with --api or --mcp".into());
    }
    if a.replace_data && a.take_data.is_none() {
        return Err("--replace-data goes with --take-data".into());
    }
    Ok(a)
}

/// The program on its command line.
pub fn main() -> std::process::ExitCode {
    std::process::ExitCode::from(exit_code())
}

/// The program on its command line; the exit code.
pub fn exit_code() -> u8 {
    const SUCCESS: u8 = 0;
    const FAILURE: u8 = 1;
    let args = match parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}\npaxon-core --help lists the options");
            return 2;
        }
    };
    if args.help {
        println!("{HELP}");
        return SUCCESS;
    }
    if args.version {
        version::print_version();
        return SUCCESS;
    }
    let said = |done: Result<(), String>| match done {
        Ok(()) => SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            FAILURE
        }
    };
    if args.list_devices {
        hardware::run();
        return SUCCESS;
    }
    if let Some(dir) = &args.close_running {
        return said(paxon_system::running::close(dir, args.again.as_deref()));
    }
    if let Some(file) = &args.start_again {
        return said(paxon_system::running::start_again(file));
    }
    if let Some(file) = args.apply_update.clone() {
        // the Windows helper is a service of its own
        let applied = service::run_as(cfg!(windows), move || {
            service::ready(|| true);
            paxon_system::upgrade::apply_request(&file)
        });
        return match applied {
            Ok(()) => SUCCESS,
            Err(e) => {
                eprintln!("{e}");
                FAILURE
            }
        };
    }
    if let Some(version) = &args.install_update {
        return said(paxon_system::upgrade::install_asked(version));
    }
    if args.install_helper {
        return match service::install_update_helper() {
            Ok(said) => {
                println!("{said}");
                SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                FAILURE
            }
        };
    }
    if let Some(what) = args.manage {
        if let Some(from) = &args.take_data {
            let from = std::path::absolute(from).unwrap_or_else(|_| from.clone());
            service::take_data_from(from, args.replace_data);
        }
        let setup = service::Setup::here(args.scope, args.config.clone(), args.listen.clone());
        let done = setup.and_then(|s| service::manage(what, &s));
        // (for the window that started this with administrator rights, K-8)
        if let Some(file) = &args.report {
            let text = match &done {
                Ok(said) => format!("ok\n{said}"),
                Err(e) => format!("error\n{e}"),
            };
            let _ = std::fs::write(file, text);
        }
        return match done {
            Ok(said) => {
                println!("{said}");
                SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                FAILURE
            }
        };
    }
    let Some(path) = args.settings() else {
        eprintln!("no folder for the settings; name a file with --config");
        return FAILURE;
    };
    let path = std::path::absolute(&path).unwrap_or(path);
    if let Some(settings) = clients::settings_beside(&path) {
        eprintln!(
            "{} holds the keys of the clients; --config takes the settings: {}",
            path.display(),
            settings.display()
        );
        return FAILURE;
    }
    // the core that runs: the user's, else that of the system service, as a window takes it
    let any = args.config.is_none() && args.scope.is_none();
    if args.status {
        return status::run(&path, any, args.json);
    }
    if args.check && args.ports {
        return port_check::run(&path, any);
    }
    if args.self_update {
        return said(self_update::run(&path, any));
    }
    if let Some(call) = &args.node {
        return said(prompt::run(&path, any, call));
    }
    if args.api || args.mcp {
        let Args { mcp, files, access, .. } = args;
        return api::run(&path, any, api::Options { mcp, files, access });
    }
    if args.setup_core {
        return said(setup_core::run(&path));
    }
    if args.setup_paxnet {
        return said(setup_paxnet::run(&path));
    }
    if args.edit {
        return said(edit::run(&path));
    }
    if args.about_data()
        && args.config.is_none()
        && args.scope.is_none()
        && !path.exists()
        && service::installed(Scope::System)
    {
        eprintln!(
            "note: {} is not there; for the settings of the system service, {}, add --system",
            path.display(),
            system_config().display()
        );
    }
    if args.check {
        return said(check::run(&path, args.scope == Some(Scope::System)));
    }
    if args.step_aside {
        return said(paxon_link::aside::step_aside(&path));
    }
    if args.come_back {
        let program = std::env::current_exe().map_err(|e| e.to_string());
        return said(program.and_then(|p| paxon_link::aside::come_back(&p, &path)));
    }
    if args.backup.is_some() || args.restore.is_some() || args.diagnosis.is_some() {
        return said(backup(&args, &path));
    }
    // a core started by a window tells it why it did not start (`failed`)
    let mut told = None;
    let mut unusable = false;
    let result = if let Some(url) = &args.relay {
        set_relay(url, &path)
    } else if args.add_client.is_some() || args.remove_client.is_some() || args.list_clients {
        manage_clients(&args, &path)
    } else {
        told = args.with_clients.then(|| path.clone());
        let broken = args.service.then(|| unusable_settings(&path)).flatten();
        unusable = broken.is_some();
        service::run_as(args.service, move || match broken {
            Some(e) => Err(e),
            None => run(&args, path),
        })
    };
    if let (Err(e), Some(settings)) = (&result, &told)
        && !paxon_link::failed::path(settings).exists()
    {
        paxon_link::failed::write(
            settings,
            &paxon_link::failed::StartFailure::Other { error: e.clone() },
        );
    }
    match result {
        // replaced by a newer version: the service starts that, else the core itself
        Ok(()) if paxon_system::upgrade::restarting() && paxon_system::upgrade::as_service() => {
            paxon_system::upgrade::RESTART_CODE
        }
        Ok(()) if paxon_system::upgrade::restarting() => {
            paxon_system::upgrade::start_again();
            SUCCESS
        }
        Ok(()) => SUCCESS,
        Err(e) => {
            log::error(&e);
            if unusable { service::UNUSABLE_SETTINGS } else { FAILURE }
        }
    }
}

/// Why the settings of a system service (one with another file than the user's usual one)
/// cannot be used, if so: there is nobody it could tell,
/// so it ends, instead of running with the defaults (without devices), and the file stays where
/// it is. A core of the user sets it aside ([`setup::load_core_config`]) and tells the window.
fn unusable_settings(path: &Path) -> Option<String> {
    if Config::default_path().as_deref() == Some(path) {
        return None;
    }
    let e = Config::load_core_tolerant(path).err()?;
    if let Some(data) = path.parent() {
        log::init_core(data, cfg!(unix));
    }
    log::to_system_log();
    Some(format!("{}: {e}\nthe core does not start without its settings", path.display()))
}

/// `--backup`, `--restore`, `--diagnosis`.
fn backup(args: &Args, settings: &Path) -> Result<(), String> {
    use paxon_backup::backup::{self, Backup, Choice, With};
    let write = |file: &Path, bytes: &[u8]| {
        backup::save(file, bytes).map_err(|e| format!("{}: {e}", file.display()))?;
        println!("{}", file.display());
        Ok(())
    };
    if let Some(file) = &args.diagnosis {
        return write(file, &backup::diagnosis(settings, "made by paxon-core")?);
    }
    if let Some(file) = &args.backup {
        let password = if args.with_keys {
            let p = ask_password("password for the passwords and keys in the backup: ")?;
            if p.is_empty() {
                return Err("no password: the passwords and keys go only encrypted".into());
            }
            Some(p)
        } else {
            None
        };
        let with = With { journals: args.with_texts, mails: !args.without_mail };
        return write(file, &backup::make(settings, with, password.as_deref())?);
    }
    let Some(file) = &args.restore else { return Ok(()) };
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut b = Backup::read(&bytes).map_err(|e| format!("{}: {e}", file.display()))?;
    if b.locked() {
        let p = ask_password("password of the backup (none: without its passwords and keys): ")?;
        if !p.is_empty() && !b.unlock(&p) {
            return Err("not the password of this backup; nothing changed".into());
        }
    }
    if let Some(running) = core_lock::running(settings) {
        return Err(format!(
            "a core runs with these settings (process {}): end it first",
            running.pid
        ));
    }
    let choice = Choice {
        settings: true,
        stations: true,
        journals: true,
        mails: !args.without_mail,
        keys: args.with_keys,
    };
    let kept = backup::restore(settings, &b, choice)?;
    println!("restored: {}, made {} by {}", file.display(), b.manifest.made, b.manifest.version);
    println!("what was there before: {}", kept.display());
    Ok(())
}

/// A line from the console (shown as it is typed) or from a pipe.
fn ask_password(question: &str) -> Result<String, String> {
    eprint!("{question}");
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).map_err(|e| e.to_string())?;
    Ok(line.trim_end_matches(['\r', '\n']).to_string())
}

/// `--add-client`, `--remove-client`, `--clients`.
fn manage_clients(args: &Args, settings: &std::path::Path) -> Result<(), String> {
    let path = clients_path(settings);
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(name) = &args.add_client {
        add_client(settings, name, args.qr)?;
    }
    if let Some(name) = &args.remove_client {
        clients::change(&path, |c| c.take_back(name)).map_err(|e| e.to_string())?;
        println!("key of client \"{name}\" taken back");
    }
    if args.list_clients {
        for client in Clients::load(&path).map_err(fail)?.clients {
            println!("{}\t{}\t{}", client.name, client.created, client.last);
        }
    }
    Ok(())
}

/// Makes a key for the client `name` and prints it with its access line, with `qr` also as a
/// QR code.
fn add_client(settings: &Path, name: &str, qr: bool) -> Result<(), String> {
    let key = clients::change(&clients_path(settings), |c| c.add(name, clients::today()))
        .map_err(|e| e.to_string())?;
    println!("key of client \"{name}\":\n{}", key.to_text());
    let line = paxon_link::access::of(settings, name, &key).to_line();
    println!("access line (the key in it: give it to this client only):\n{line}");
    if qr {
        match paxon_link::access::Qr::of(&line) {
            Some(qr) => print!("{}", qr.to_text()),
            None => println!("(too long for a QR code)"),
        }
    }
    Ok(())
}

/// `--relay URL|off`: the relay in the settings (a running core follows it), the core's ID at
/// it.
fn set_relay(url: &str, settings: &Path) -> Result<(), String> {
    let url = if url.eq_ignore_ascii_case("off") { "" } else { url.trim() };
    if !url.is_empty() {
        parse_url(url)?;
    }
    let fail = |e: config::Error| format!("{}: {e}", settings.display());
    let mut c = if settings.exists() {
        Config::load_core(settings).map_err(fail)?
    } else {
        Config::default()
    };
    c.general.relay = url.to_string();
    c.save_core(settings).map_err(fail)?;
    if url.is_empty() {
        println!("no relay");
    } else {
        let me = identity(settings).map_err(|e| e.to_string())?;
        println!(
            "relay {url}
core ID {}",
            me.core_id()
        );
    }
    Ok(())
}

/// The relay as the settings file has it now; read again only when the file has changed.
fn relay_setting(settings: &Path, seen: &Mutex<(Option<SystemTime>, String)>) -> String {
    let mut seen = seen.lock().unwrap_or_else(|e| e.into_inner());
    let modified = std::fs::metadata(settings).and_then(|m| m.modified()).ok();
    if modified != seen.0 || modified.is_none() {
        seen.0 = modified;
        if let Ok(c) = Config::load_core(settings) {
            seen.1 = c.general.relay;
        }
    }
    seen.1.clone()
}

/// The core until a client ends it.
fn run(args: &Args, path: PathBuf) -> Result<(), String> {
    paxon_system::upgrade::set_service(args.service);
    let mut loaded = setup::load_core_config(path.clone());
    // settings that do not tell the channels: those with a journal stay (CC-4)
    loaded.keep_buffered_channels();
    let data = loaded.data_folder().map(std::path::Path::to_path_buf);
    if let Some(d) = &data {
        // a service on Unix logs to stderr too: journald, launchd
        log::init_core(d, args.foreground || (args.service && cfg!(unix)));
    }
    // a service: its start, end and errors in the system's log too (K-10)
    if args.service {
        log::to_system_log();
    }
    if let Some(n) = &loaded.note {
        log::info(n);
    }
    if let Some(r) = loaded.report() {
        log::error(r);
    }
    let save = loaded.path.clone();
    let damaged = loaded.damaged.is_some();
    let mut config = loaded.config;
    // a damaged file set aside: what the core runs with is in the file at once, for the
    // windows that ask for it (not the defaults of a missing file); the same for the beacons
    // of a file of before
    let taken = paxon_engine::beacons::take_lines(&mut config);
    if (damaged || taken)
        && let Some(p) = &save
        && let Err(e) = config.save_core(p)
    {
        log::error(format_args!("{}: {e}", p.display()));
    }
    // the address of the command line (fixed), else this computer on a free port and, for
    // other computers, the address of the settings (port 7040 when it names none), changed
    // while the core runs
    let (listener, network, missed) = match args.listen.as_deref() {
        Some(a) => {
            let listen = proto::with_port(a);
            let l = TcpListener::bind(&listen).map_err(|e| format!("{listen}: {e}"))?;
            let at = l.local_addr().map_err(|e| e.to_string())?;
            (l, Network::fixed(at), None)
        }
        None => {
            let l = TcpListener::bind(ONLY_HERE).map_err(|e| format!("{ONLY_HERE}: {e}"))?;
            let listen = listen_address(&config.general.listen);
            if listen.is_empty() {
                (l, Network::default(), None)
            } else {
                let first = TcpListener::bind(&listen).map_err(|e| e.to_string());
                let missed = first.as_ref().err().map(|e| (listen.clone(), e.clone()));
                (l, Network::at_start(listen, first), missed)
            }
        }
    };
    let addr = listener.local_addr().map_err(|e| e.to_string())?;
    let lock = CoreLock::take(&path, core_lock::reachable(addr), version::RELEASE)
        .map_err(|e| e.to_string())?;
    // the journals and the station database of the folder are this core's alone (CC-5)
    let _folder = FolderLock::take(&path).map_err(|e| {
        let text = e.to_string();
        if args.with_clients {
            paxon_link::failed::write(&path, &e.into());
        }
        text
    })?;
    // what clients put here to send it is done (the core held the lock: no other uses it)
    crate::files::clear_uploads(&path);
    let (mut parts, mut report) = host::prepare(&config, &path)?;
    // (worded now: `prepare` has set the core's language)
    if let Some((listen, error)) = &missed {
        let text = i18n::tr!(i18n::main::CORE_LISTEN_FAILED, listen, error);
        report = Some(report.map_or_else(|| text.clone(), |r| format!("{r}\r\r{text}")));
    }
    let local = lock.info.key.clone();
    let clients_file = clients_path(&path);
    let keys = Arc::new(move |name: &str| {
        if name == LOCAL {
            return Some(local.clone());
        }
        let clients = Clients::load(&clients_file)
            .inspect_err(|e| log::error(format_args!("{}: {e}", clients_file.display())));
        clients.ok()?.key(name)
    });
    // the commands and devices beyond the protocol version that this core knows (K-1)
    let mut knows = paxcore::knows::knows(paxcore::Command::BEYOND);
    knows.extend(paxcore::knows::knows(paxcore::knows::DEVICES));
    knows.push(paxcore::knows::MONITOR_FILTER.into());
    knows.push(paxcore::knows::AWAY_GREETING.into());
    knows.push(paxcore::knows::NODE_PORTS.into());
    knows.push(paxcore::knows::NODE_CONVERS.into());
    knows.push(paxcore::knows::NODE_COMMANDS.into());
    knows.push(paxcore::knows::NODE_LINK_PORTS.into());
    knows.push(paxcore::knows::NODE_MAILBOX.into());
    knows.push(paxcore::knows::DEVICE_NAMES.into());
    knows.push(paxcore::knows::SEND_YAPP.into());
    knows.push(paxcore::knows::STATION_LANGUAGE.into());
    knows.push(paxcore::knows::WINLINK_PASSWORDS.into());
    knows.push(paxcore::knows::CLIENT_KEYS.into());
    let name = paxon_link::link::computer_name();
    let hello = Hello { program: version::RELEASE.into(), name, knows, ..Hello::default() };
    // the notifications for clients that are not connected go through the relay
    let outbox = Outbox::default();
    let push = {
        let outbox = outbox.clone();
        let sink = Box::new(move |n| outbox.put(n));
        crate::push::Push::new(crate::push::push_path(&path), keys.clone(), sink)
    };
    let mut server = Server::new(listener, keys, hello)
        .with_push(push)
        .with_clients(clients_path(&path))
        .with_network(network);
    // the link to a relay, following the setting (general.relay)
    let relay = {
        let settings = path.clone();
        let seen = Mutex::new((None, String::new()));
        RelayLink::start(RelayParts {
            url: Arc::new(move || relay_setting(&settings, &seen)),
            settings: path.clone(),
            clients: clients_path(&path),
            server: server.handle(),
            outbox,
        })
    };
    server = server.with_relay(Box::new(move || relay.info()));
    // told to the first window
    if let Some(text) = report {
        server = server.with_report(text);
    }
    // the windows read and change the settings there (not a file this program must not write)
    if let Some(p) = &save {
        server = server.with_settings(p.clone());
    }
    if args.with_clients {
        let settings = path.clone();
        let keep = Arc::new(move || {
            // (a port lent to another Paxon is used without a window here)
            let lends = |c: &Config| c.devices.iter().any(|d| !d.disabled && d.is_lent());
            let kept = |c: Config| c.general.core_keep_running || c.runs_paxnet() || lends(&c);
            Config::load_core(&settings).is_ok_and(kept)
        });
        let mut alone = Alone::new(keep);
        if let Some(ms) =
            std::env::var("PAXON_CORE_LINGER_MS").ok().and_then(|v| v.parse::<u64>().ok())
        {
            alone.linger = std::time::Duration::from_millis(ms);
        }
        server = server.ends_alone(alone);
    }
    let changes = {
        let server = Mutex::new(server.handle());
        Box::new(move |by: &str, change| {
            server.lock().unwrap_or_else(|e| e.into_inner()).settings_changed(by, change);
        })
    };
    parts.borrow = Some(Arc::new(|p, info| {
        Box::new(crate::borrow::BorrowedPort::new(p.clone(), info)) as Box<dyn paxcore::Port>
    }));
    let core = core_link::in_process(parts, server.attended(), changes, server.waker());
    check::log_settings(save.as_deref(), &config);
    core.lent_written(host::lent_ports(&config));
    core.disabled_written(host::disabled_devices(&config));
    host::add_ports(&*core, &mut config);
    core.programs_written(config.programs.clone());
    log::notice(format_args!(
        "Paxon NT {} listens on {addr} ({})",
        version::RELEASE,
        path.display()
    ));
    // the end of the session and termination signals end it as a client would; the windows
    // of a core they did not start connect again (a service comes back, CC-2)
    let stop = server.handle();
    let started_by_window = args.with_clients;
    session::watch(move || {
        if started_by_window {
            stop.stop(true);
        } else {
            stop.restart();
        }
        true
    });
    let pulse = server.pulse();
    service::ready(move || pulse.silent() < service::HANGS);
    let ended = server.run(core);
    service::stopping();
    // the links go into the core's files, with the settings as they are now in the file
    // (the windows have changed them meanwhile); the windows' files are theirs
    if let Some(p) = save {
        // (a damaged file was set aside at the start: not the defaults of a missing one); a
        // file that cannot be read now is not written over with the settings of the start
        // (CC-19)
        let now = if p.is_file() { Config::load_core(&p) } else { Ok(config) };
        match now {
            Ok(mut now) => {
                host::keep_links(&mut now, &ended.events, ended.device_numbers.as_deref());
                host::checked(&mut now);
                now.save_core(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            }
            Err(e) => log::error(format_args!("{}: {e}; the links are not kept", p.display())),
        }
    }
    log::notice("core ended");
    drop(lock);
    session::done();
    Ok(())
}

/// Where a core listens that may be reached from this computer only: a free port.
const ONLY_HERE: &str = "127.0.0.1:0";

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Result<Args, String> {
        parse(a.iter().map(|s| s.to_string()))
    }

    #[test]
    fn the_command_line_is_read() {
        let a = args(&["--config", "x.toml", "--listen", "0.0.0.0:4711", "--foreground"]).unwrap();
        assert_eq!(a.config, Some(PathBuf::from("x.toml")));
        assert_eq!(a.listen.as_deref(), Some("0.0.0.0:4711"));
        assert!(a.foreground);
        assert!(args(&["--with-clients"]).unwrap().with_clients);
        assert!(args(&["--config"]).is_err());
        assert!(args(&["--what"]).is_err());
        assert_eq!(
            args(&["--add-client", "laptop"]).unwrap().add_client.as_deref(),
            Some("laptop")
        );
        let a = args(&["--install-service", "--user", "--listen", "0.0.0.0:4711"]).unwrap();
        assert_eq!((a.manage, a.scope), (Some(Manage::Install), Some(Scope::User)));
        let a = args(&["--uninstall-service", "--system"]).unwrap();
        assert_eq!((a.manage, a.scope), (Some(Manage::Uninstall), Some(Scope::System)));
        let a = args(&["--install-service", "--system", "--take-data", "u.toml"]).unwrap();
        assert_eq!((a.take_data, a.replace_data), (Some(PathBuf::from("u.toml")), false));
        let again = ["--install-service", "--system", "--take-data", "u.toml", "--replace-data"];
        assert!(args(&again).unwrap().replace_data);
        assert!(args(&["--install-service", "--system", "--replace-data"]).is_err());
        assert_eq!(args(&["--service-status"]).unwrap().manage, Some(Manage::Status));
        assert!(args(&["--service", "--config", "x.toml"]).unwrap().service);
        let a = args(&["--install-update", "4.0.4049"]).unwrap();
        assert_eq!(a.install_update.as_deref(), Some("4.0.4049"));
        assert!(args(&["--install-update"]).is_err());
        assert!(args(&["--self-update"]).unwrap().self_update);
        let a = args(&["--api", "--files", "out", "--access", "line.txt"]).unwrap();
        assert!(a.api && !a.mcp);
        assert_eq!((a.files, a.access), (Some("out".into()), Some("line.txt".into())));
        assert!(args(&["--mcp"]).unwrap().mcp);
        assert!(args(&["--files", "out"]).is_err());
        assert!(args(&["--status", "--access", "line.txt"]).is_err());
    }

    #[test]
    fn the_settings_it_is_about() {
        let of = |a: &[&str]| args(a).unwrap().settings();
        assert_eq!(of(&["--check", "--system"]), Some(system_config()));
        assert_eq!(of(&["--system", "--add-client", "x"]), Some(system_config()));
        assert_eq!(of(&["--check", "--system", "--config", "x"]), Some("x".into()));
        assert_eq!(of(&["--status", "--system"]), Some(system_config()));
        assert_eq!(of(&["--node", "DL1ABC", "--system"]), Some(system_config()));
        assert_eq!(of(&["--self-update", "--system"]), Some(system_config()));
        assert_eq!(of(&["--api", "--system"]), Some(system_config()));
        assert_eq!(of(&["--mcp"]), Config::default_path());
        assert_eq!(of(&["--edit", "--system"]), Some(system_config()));
        assert_eq!(of(&["--setup-paxnet", "--user"]), Config::default_path());
        let here =
            if cfg!(target_os = "macos") { Config::default_path() } else { Some(system_config()) };
        assert_eq!(of(&["--edit"]), here);
        assert_eq!(of(&["--setup-core"]), here);
        assert_eq!(of(&["--check"]), Config::default_path());
        assert_eq!(of(&["--clients", "--user"]), Config::default_path());
        // (a core that is to run has no scope)
        assert_eq!(of(&["--system"]), Config::default_path());
    }

    /// The help names every option but those only Paxon itself uses.
    #[test]
    fn the_help_is_complete() {
        let source = include_str!("cli.rs");
        let (_, parser) = source.split_once("match arg.as_str() {").unwrap();
        let (parser, _) = parser.split_once("unknown argument").unwrap();
        let of_paxon = [
            "--with-clients",
            "--service",
            "--apply-update",
            "--install-update-helper",
            "--step-aside",
            "--close-running",
            "--again",
            "--start-again",
            "--report",
        ];
        let options = parser.lines().filter_map(|l| l.trim().strip_prefix('"')?.split('"').next());
        let options: Vec<&str> = options.filter(|o| o.starts_with("--")).collect();
        assert!(options.len() > 20);
        let part = |c: char| c.is_ascii_alphabetic() || c == '-';
        let named: Vec<&str> = HELP.split(|c| !part(c)).collect();
        for o in options {
            assert_ne!(named.contains(&o), of_paxon.contains(&o), "{o}");
        }
    }
}
