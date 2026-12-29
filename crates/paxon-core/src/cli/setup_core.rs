//! `--setup-core`: a core without a window made reachable by questions, in German or English:
//! language and the access for windows on other computers, with its service. Devices and PaxNet
//! stay as they are: a window sets them up, or `--setup-paxnet`.

use std::path::Path;

use config::Config;

use super::ask::Ask;
use super::questions::{self, Answers, Before};

/// Asks, and sets the core up in `settings` with its service.
pub(super) fn run(settings: &Path) -> Result<(), String> {
    questions::run(settings, "--setup-core", questions, next_steps)
}

/// All questions; None: the user does not want it.
fn questions(ask: &mut Ask<'_>, before: Before) -> Result<Option<Answers>, String> {
    let Before { mut config, clients, .. } = before;
    questions::language(ask, &mut config)?;
    let client = questions::access(ask, &mut config, &clients)?;
    summary(ask, &config, client.as_deref());
    Ok(questions::sure(ask)?.then_some(Answers { config, client }))
}

/// What is to be written.
fn summary(ask: &mut Ask<'_>, c: &Config, client: Option<&str>) {
    let g = &c.general;
    ask.say("\n----------------------------------------");
    if g.listen.is_empty() && g.relay.is_empty() {
        ask.say(
            ask.t("Only this computer reaches the core.", "Nur dieser Rechner erreicht den Core."),
        );
    }
    for (what, value) in [
        (ask.t("own network", "eigenes Netz"), g.listen.as_str()),
        ("Relay", g.relay.as_str()),
        (ask.t("new key", "neuer Schlüssel"), client.unwrap_or_default()),
    ] {
        if !value.is_empty() {
            ask.say(&format!("{what}: {value}"));
        }
    }
}

/// What else is to be done.
fn next_steps(c: &Config, german: bool) -> String {
    let open: Vec<String> = questions::listen_port(c).into_iter().collect();
    let reached = !(c.general.listen.is_empty() && c.general.relay.is_empty());
    let mut t = questions::firewall(&open, german) + &questions::address_line(c, german);
    if reached {
        t += if german {
            "Im Fenster: Rechnername in der Menüzeile › Anderen Rechner hinzufügen; dort richtest \
             du auch die Geräte ein.\n"
        } else {
            "In the window: the computer's name in the menu bar › Add another computer; the \
             devices are set up there too.\n"
        };
    }
    t += if german {
        "Der Knoten PaxNet: paxon-core --setup-paxnet, der Zustand: paxon-core --status"
    } else {
        "The node PaxNet: paxon-core --setup-paxnet, how the core does: paxon-core --status"
    };
    t
}

#[cfg(test)]
mod tests {
    use super::super::questions::{ALL_NETWORKS, RELAY};
    use super::*;

    /// The answers `input` to the questions about `config`; what was asked.
    fn asked(config: Config, clients: &[&str], input: &str) -> (Option<Answers>, String) {
        let clients = clients.iter().map(|c| c.to_string()).collect();
        let (mut input, mut out) = (input.as_bytes(), Vec::new());
        let mut ask = Ask::new(&mut input, &mut out, false);
        let before = Before { config, clients, system: false };
        let answers = questions(&mut ask, before).unwrap();
        (answers, String::from_utf8(out).unwrap())
    }

    #[test]
    fn reached_in_the_own_network_and_over_a_relay() {
        let (done, said) = asked(Config::default(), &[], "de\nl\nlaptop\nj\n");
        let Answers { config: c, client } = done.expect(&said);
        assert_eq!(client.as_deref(), Some("laptop"));
        let mut only = Config::default();
        only.general.language = "de".into();
        only.general.listen = ALL_NETWORKS.into();
        // and nothing else
        assert_eq!(c.settings_toml().unwrap(), only.settings_toml().unwrap());
        for part in ["eigenes Netz: 0.0.0.0:7040", "neuer Schlüssel: laptop"] {
            assert!(said.contains(part), "{part}\n{said}");
        }
        assert!(next_steps(&c, true).starts_with("Eine Firewall muss durchlassen: 7040/tcp\n"));

        // changed: the relay instead; the key there is stays the only one
        let (done, said) = asked(c, &["laptop"], "\nr\n\nLaptop\n\n\n");
        let Answers { config: c, client } = done.expect(&said);
        assert_eq!((c.general.listen.as_str(), c.general.relay.as_str()), ("", RELAY));
        assert!(client.is_none() && said.contains("diesen Namen hat schon"), "{said}");
        assert!(!next_steps(&c, true).contains("Firewall"));
        // and nobody
        let (done, said) = asked(c, &["laptop"], "en\nn\n\n");
        let c = done.expect(&said).config;
        assert!(c.general.listen.is_empty() && c.general.relay.is_empty());
        assert!(said.contains("Only this computer"), "{said}");
        assert!(next_steps(&c, false).starts_with("The node PaxNet"));
    }

    /// A name no key can have is asked for again, before anything is written.
    #[test]
    fn a_name_no_key_can_have() {
        let long = "x".repeat(65);
        let (done, said) =
            asked(Config::default(), &[], &format!("de\nl\nLocal\n{long}\nlaptop\nj\n"));
        assert_eq!(done.expect(&said).client.as_deref(), Some("laptop"));
    }

    /// Enter to everything changes nothing, and what is not asked for stays.
    #[test]
    fn once_more() {
        let text = r#"
            version = 1
            [general]
            language = "en"
            listen = "10.0.0.1:4711"
            relay = "wss://relay.example.org"
            [[devices]]
            type = "axudp"
            host = "a.example"
            [[devices]]
            type = "node"
            call = "DB0XYZ"
        "#;
        let c = Config::from_toml(text).unwrap();
        let (done, said) = asked(c.clone(), &["laptop"], &"\n".repeat(5));
        let Answers { config, client } = done.expect(&said);
        assert_eq!(client, None);
        assert_eq!(config.settings_toml().unwrap(), c.settings_toml().unwrap());
        assert!(asked(c, &["laptop"], "\n\n\n\nn\n").0.is_none());
    }
}
