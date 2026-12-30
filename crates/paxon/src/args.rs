//! The command line: what the program is asked to do, parsed before anything runs. A flag
//! that needs a value and has none, or a value that is not what the flag takes, is an error
//! and no start with other settings than those asked for. The developer modes are the
//! program `paxon-dev`.

use std::path::PathBuf;

use crate::setup::Import;
use i18n::Language;

/// The usage shown for a command line that cannot be understood.
pub const USAGE: &str = "\
usage: paxon [--config <paxon.toml>] [--lang DE|EN|FR|ES|IT|PT|NL]
             [--import-registry | --import-reg <file.reg>]
       paxon --version";

/// What to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    Version,
    /// The program itself.
    Run {
        config: Option<PathBuf>,
        import: Option<Import>,
    },
}

/// The command line parsed: the mode and the language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub mode: Mode,
    /// `--lang`; None: the language of the settings or German.
    pub lang: Option<Language>,
}

/// The flags that take a value.
const VALUE_FLAGS: [&str; 3] = ["--lang", "--config", "--import-reg"];
/// The flags without a value.
const FLAGS: [&str; 2] = ["--import-registry", "--version"];

/// Parses the arguments after the program's name.
pub fn parse(args: &[String]) -> Result<Args, String> {
    let position = |flag: &str| args.iter().position(|a| a == flag);
    let has = |flag: &str| position(flag).is_some();
    let value = |flag: &str| -> Option<&str> {
        position(flag).and_then(|i| args.get(i + 1)).map(String::as_str)
    };
    if has("--version") {
        return Ok(Args { mode: Mode::Version, lang: None });
    }
    // every flag that takes a value has one, wherever and however often it is given; nothing
    // else is there
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if VALUE_FLAGS.contains(&a) {
            if args.get(i + 1).is_none_or(|v| v.starts_with("--")) {
                return Err(format!("{a} needs a value"));
            }
            i += 2;
        } else if FLAGS.contains(&a) {
            i += 1;
        } else {
            return Err(format!("unknown argument {a:?}"));
        }
    }
    let lang = match value("--lang") {
        Some(code) => {
            Some(Language::from_code(code).ok_or_else(|| format!("unknown language {code}"))?)
        }
        None => None,
    };
    let import = match value("--import-reg") {
        Some(f) => Some(Import::RegFile(PathBuf::from(f))),
        None => has("--import-registry").then_some(Import::Registry),
    };
    Ok(Args { mode: Mode::Run { config: value("--config").map(PathBuf::from), import }, lang })
}

/// The arguments `args` for the program started again (after an update): without the import of
/// old settings, which happened at the first start.
pub fn again(args: &[String]) -> Vec<String> {
    let mut kept = Vec::new();
    let mut args = args.iter();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--import-registry" => {}
            "--import-reg" => drop(args.next()),
            a if VALUE_FLAGS.contains(&a) => {
                kept.push(a.to_string());
                kept.extend(args.next().cloned());
            }
            a => kept.push(a.to_string()),
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_line(line: &str) -> Result<Args, String> {
        let args: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        parse(&args)
    }

    fn mode(line: &str) -> Mode {
        parse_line(line).unwrap_or_else(|e| panic!("{line}: {e}")).mode
    }

    #[test]
    fn the_program_and_its_settings() {
        assert_eq!(mode(""), Mode::Run { config: None, import: None });
        assert_eq!(
            mode("--config test/paxon.toml --import-registry"),
            Mode::Run { config: Some("test/paxon.toml".into()), import: Some(Import::Registry) }
        );
        let a = parse_line("--lang EN --import-reg old.reg").unwrap();
        assert_eq!(a.lang, Some(Language::English));
        assert_eq!(
            a.mode,
            Mode::Run { config: None, import: Some(Import::RegFile("old.reg".into())) }
        );
        assert_eq!(mode("--version --config"), Mode::Version);
    }

    /// The handbook lists every option of the usage, and no other.
    #[test]
    fn the_handbook_has_the_options() {
        let options = |text: &str| -> std::collections::BTreeSet<String> {
            let part = |s: &str| {
                let end = |c: char| !c.is_ascii_lowercase() && c != '-';
                format!("--{}", s.split(end).next().unwrap())
            };
            text.split("--")
                .skip(1)
                .filter(|s| s.starts_with(char::is_alphabetic))
                .map(part)
                .collect()
        };
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../handbook");
        for lang in ["de", "en", "fr", "es", "it", "pt", "nl"] {
            let page =
                portable::fs::read_to_string(folder.join(lang).join("reference.md")).unwrap();
            let section = page.split("{#command-line}\n").nth(1).unwrap();
            let section = section.split("\n## ").next().unwrap();
            assert_eq!(options(section), options(USAGE), "{lang}/reference");
        }
    }

    /// Started again, the program has its settings file and language, and imports nothing.
    #[test]
    fn the_arguments_of_the_program_started_again() {
        let kept = |line: &str| {
            let args: Vec<String> = line.split_whitespace().map(str::to_string).collect();
            again(&args).join(" ")
        };
        assert_eq!(kept(""), "");
        assert_eq!(kept("--config my.toml --lang EN"), "--config my.toml --lang EN");
        assert_eq!(kept("--import-reg old.reg --config my.toml"), "--config my.toml");
        assert_eq!(kept("--lang DE --import-registry"), "--lang DE");
        assert_eq!(kept("--config --import-reg"), "--config --import-reg");
    }

    /// A flag without its value is an error, not a start with the usual settings file.
    #[test]
    fn a_flag_without_its_value_is_an_error() {
        for line in [
            "--config",
            "--lang",
            "--import-reg",
            "--config --lang EN",
            "--lang EN --config",
            "--config --import-registry",
        ] {
            let e = parse_line(line).expect_err(line);
            assert!(e.contains("needs a value"), "{line}: {e}");
        }
        assert!(parse_line("--lang XX").unwrap_err().contains("unknown language"));
    }

    /// Anything else than the program's flags is an error; the developer modes are
    /// `paxon-dev`'s.
    #[test]
    fn other_arguments_are_errors() {
        for line in [
            "settings",
            "--config paxon.toml --show",
            "--render main",
            "--render-all out",
            "--run settings",
            "--selftest-axudp",
            "--config paxon.toml extra",
        ] {
            let e = parse_line(line).expect_err(line);
            assert!(e.contains("unknown argument"), "{line}: {e}");
        }
    }
}
