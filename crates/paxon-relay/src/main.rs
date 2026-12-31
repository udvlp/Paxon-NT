//! `paxon-relay`: pairs Paxon clients with cores behind NAT.
//!
//! ```text
//! paxon-relay [--config FILE] [--listen ADDRESS] [--trust-proxy]
//! ```
//!
//! Settings come from the file (TOML: `listen`, `trust_proxy`, `[limits]`, `[push]`,
//! `[builds]`), the options override it. The log goes to stderr; `PAXON_RELAY_LOG` sets its level (error, warn, info,
//! debug; default info). It runs until interrupted (Ctrl+C, SIGTERM).

use std::io::Write as _;
use std::process::ExitCode;

use paxon_relay::server::{Settings, serve};

const USAGE: &str = "\
usage: paxon-relay [--config FILE] [--listen ADDRESS] [--trust-proxy]
       paxon-relay --version";

#[derive(Debug, Default)]
struct Args {
    config: Option<String>,
    listen: Option<String>,
    trust_proxy: bool,
    version: bool,
}

fn parse(mut args: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut a = Args::default();
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value"));
        match arg.as_str() {
            "--config" => a.config = Some(value("--config")?),
            "--listen" => a.listen = Some(value("--listen")?),
            "--trust-proxy" => a.trust_proxy = true,
            "--version" => a.version = true,
            _ => return Err(format!("unknown argument {arg}")),
        }
    }
    Ok(a)
}

/// Log lines to stderr: time, level, text.
struct Logger(log::LevelFilter);

impl log::Log for Logger {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= self.0 && m.target().starts_with("paxon_relay")
    }

    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            // (`eprintln!` panics when nobody reads any more)
            let now = jiff::Timestamp::now();
            let _ = writeln!(std::io::stderr(), "{now:.0} {:5} {}", r.level(), r.args());
        }
    }

    fn flush(&self) {}
}

fn start_log() {
    let level = std::env::var("PAXON_RELAY_LOG")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(log::LevelFilter::Info);
    if log::set_logger(Box::leak(Box::new(Logger(level)))).is_ok() {
        log::set_max_level(level);
    }
}

/// Completes on Ctrl+C or, on Unix, SIGTERM (how a service manager or container stops it).
async fn stop_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

fn main() -> ExitCode {
    let args = match parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if args.version {
        println!(
            "paxon-relay {} (protocol {})",
            env!("CARGO_PKG_VERSION"),
            paxon_relay::protocol::VERSION
        );
        return ExitCode::SUCCESS;
    }
    let mut settings = match &args.config {
        Some(path) => {
            let text = match std::fs::read_to_string(path) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("{path}: {e}");
                    return ExitCode::FAILURE;
                }
            };
            match Settings::from_toml(&text) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("{path}: {e}");
                    return ExitCode::FAILURE;
                }
            }
        }
        None => Settings::default(),
    };
    if let Some(listen) = args.listen {
        settings.listen = listen;
    }
    settings.trust_proxy |= args.trust_proxy;
    start_log();
    let rt = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let result = rt.block_on(async {
        let listener = tokio::net::TcpListener::bind(&settings.listen).await?;
        serve(listener, settings, stop_signal()).await
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments() {
        let a = parse(["--listen", "[::]:9000", "--trust-proxy"].map(String::from).into_iter())
            .unwrap();
        assert_eq!(a.listen.as_deref(), Some("[::]:9000"));
        assert!(a.trust_proxy);
        assert!(parse(["--listen"].map(String::from).into_iter()).is_err());
        assert!(parse(["--bogus"].map(String::from).into_iter()).is_err());
    }

    #[test]
    fn settings_file() {
        let s = Settings::from_toml("listen = \"0.0.0.0:80\"\n[limits]\nsessions_per_core = 2\n")
            .unwrap();
        assert_eq!(s.listen, "0.0.0.0:80");
        assert_eq!(s.limits.sessions_per_core, 2);
        assert_eq!(s.limits.max_frame, 65536);
        assert!(Settings::from_toml("[limits]\nnone = 1\n").is_err());
        // the sample of packaging/relay reads, every value in it uncommented too
        let sample = include_str!("../../../packaging/relay/relay.toml");
        assert!(Settings::from_toml(sample).is_ok());
        let all: String = sample
            .lines()
            .map(|l| l.strip_prefix("# ").filter(|v| v.contains(" = ")).unwrap_or(l))
            .map(|l| l.split("  #").next().unwrap_or(l).trim_end())
            .collect::<Vec<_>>()
            .join("\n");
        let s = Settings::from_toml(&all).unwrap();
        assert_eq!(s.limits.connections, 10_000);
        assert_eq!(s.listen, "127.0.0.1:8080");
    }
}
