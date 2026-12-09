//! The command line: what the program is asked to do, parsed before anything runs. A flag
//! that needs a value and has none, or a value that is not what the flag takes, is an error
//! and no start with other settings than those asked for.

use std::path::PathBuf;

use i18n::Language;
use paxon::setup::Import;

/// The usage shown for a command line that cannot be understood.
pub const USAGE: &str = "\
usage: paxon [--config <paxon.toml>] [--lang EN|FR] [--import-registry | --import-reg <file.reg>]
       paxon --render <form> [--page <n>] [--lang EN|FR] [--out <file.png>] [--show]
       paxon --run <form> [--page <n>] [--lang EN|FR]
       paxon --render-all <dir> [--lang EN|FR]
       paxon --check <reference dir> [--diffs <dir>] [--scale 2] [--baseline <file.tsv> [--bless]]
       paxon --selftest-axudp
       paxon --version";

/// A rectangle of an image: x, y, width, height.
pub type Region = [i32; 4];

/// What to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    Version,
    /// The program itself.
    Run {
        config: Option<PathBuf>,
        import: Option<Import>,
    },
    SelfTest,
    Render {
        form: String,
        page: usize,
        out: Option<String>,
        show: bool,
    },
    RenderAll {
        dir: String,
    },
    Check {
        reference: String,
        diffs: Option<String>,
        /// The recorded differences the check is held against.
        baseline: Option<String>,
        /// The baseline is written, not compared with.
        bless: bool,
    },
    /// One form live in a window.
    RunForm {
        form: String,
        page: usize,
    },
    /// Development aid: advances of Tahoma 8.
    Advances {
        text: String,
    },
    /// Development aid: hex dump of a region of a PNG.
    Pixels {
        file: String,
        region: Region,
    },
    /// Development aid: enlarged crop of a PNG.
    Zoom {
        file: String,
        region: Region,
        factor: i32,
        out: String,
    },
}

/// The command line parsed: the mode and what applies to every mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub mode: Mode,
    /// `--lang`; None: the language of the settings (the program) or German.
    pub lang: Option<Language>,
    /// `--scale`: drawn as at this display scaling (2 = 200 %).
    pub scale: Option<i32>,
}

/// The flags that take a value.
const VALUE_FLAGS: [&str; 15] = [
    "--config",
    "--lang",
    "--import-reg",
    "--scale",
    "--advances",
    "--pixels",
    "--zoom",
    "--check",
    "--diffs",
    "--baseline",
    "--render-all",
    "--page",
    "--run",
    "--render",
    "--out",
];

/// The flags of the program itself; with any other argument it is one of the other modes.
const PROGRAM_VALUE_FLAGS: [&str; 3] = ["--lang", "--config", "--import-reg"];
const PROGRAM_FLAGS: [&str; 1] = ["--import-registry"];

fn region(text: &str) -> Result<Region, String> {
    let wrong = || format!("region x,y,w,h expected, not {text:?}");
    let v: Vec<i32> =
        text.split(',').map(|v| v.trim().parse()).collect::<Result<_, _>>().map_err(|_| wrong())?;
    <Region>::try_from(v).map_err(|_| wrong())
}

/// Parses the arguments after the program's name.
pub fn parse(args: &[String]) -> Result<Args, String> {
    let position = |flag: &str| args.iter().position(|a| a == flag);
    let has = |flag: &str| position(flag).is_some();
    // the argument `offset` places after `flag`; an error if the flag is there and it is not
    let after = |flag: &str, offset: usize, what: &str| -> Result<Option<&str>, String> {
        let Some(i) = position(flag) else { return Ok(None) };
        match args.get(i + offset) {
            Some(v) if !v.starts_with("--") => Ok(Some(v.as_str())),
            _ => Err(format!("{flag} needs {what}")),
        }
    };
    let value = |flag: &str| after(flag, 1, "a value");
    let number = |flag: &str, text: &str| {
        text.parse::<i32>().map_err(|_| format!("{flag}: a number expected, not {text:?}"))
    };
    if has("--version") {
        return Ok(Args { mode: Mode::Version, lang: None, scale: None });
    }
    // every flag that takes a value has one
    // every flag that takes a value has one, wherever and however often it is given
    for (i, a) in args.iter().enumerate() {
        if VALUE_FLAGS.contains(&a.as_str()) && args.get(i + 1).is_none_or(|v| v.starts_with("--"))
        {
            return Err(format!("{a} needs a value"));
        }
    }
    let lang = match value("--lang")? {
        Some(code) => {
            Some(Language::from_code(code).ok_or_else(|| format!("unknown language {code}"))?)
        }
        None => None,
    };
    let scale = match value("--scale")? {
        Some(s) => Some(
            number("--scale", s)
                .ok()
                .filter(|&n| n >= 1)
                .ok_or_else(|| format!("--scale: a factor from 1 expected, not {s:?}"))?,
        ),
        None => None,
    };
    let page = match value("--page")? {
        Some(p) => {
            p.parse::<usize>().map_err(|_| format!("--page: a number expected, not {p:?}"))?
        }
        None => 0,
    };
    let owned = |v: Option<&str>| v.map(str::to_string);
    let mode = if let Some(text) = value("--advances")? {
        Mode::Advances { text: text.into() }
    } else if let Some(file) = value("--pixels")? {
        let r = after("--pixels", 2, "a file and a region x,y,w,h")?.unwrap_or_default();
        Mode::Pixels { file: file.into(), region: region(r)? }
    } else if let Some(file) = value("--zoom")? {
        let what = "a file, a region x,y,w,h, a factor and the file to write";
        let r = after("--zoom", 2, what)?.unwrap_or_default();
        let factor = after("--zoom", 3, what)?.unwrap_or_default();
        let out = after("--zoom", 4, what)?.unwrap_or_default();
        let factor = number("--zoom", factor)
            .ok()
            .filter(|f| (1..=64).contains(f))
            .ok_or_else(|| format!("--zoom: a factor from 1 to 64 expected, not {factor:?}"))?;
        Mode::Zoom { file: file.into(), region: region(r)?, factor, out: out.into() }
    } else if let Some(reference) = value("--check")? {
        let baseline = owned(value("--baseline")?);
        let bless = has("--bless");
        if bless && baseline.is_none() {
            return Err("--bless needs --baseline <file>".into());
        }
        Mode::Check {
            reference: reference.into(),
            diffs: owned(value("--diffs")?),
            baseline,
            bless,
        }
    } else if let Some(dir) = value("--render-all")? {
        Mode::RenderAll { dir: dir.into() }
    } else if has("--selftest-axudp") {
        Mode::SelfTest
    } else if args.iter().enumerate().all(|(i, a)| {
        PROGRAM_VALUE_FLAGS.contains(&a.as_str())
            || PROGRAM_FLAGS.contains(&a.as_str())
            || (i > 0 && PROGRAM_VALUE_FLAGS.contains(&args[i - 1].as_str()))
    }) {
        // the program: no arguments but these
        let import = match value("--import-reg")? {
            Some(f) => Some(Import::RegFile(PathBuf::from(f))),
            None => has("--import-registry").then_some(Import::Registry),
        };
        Mode::Run { config: value("--config")?.map(PathBuf::from), import }
    } else if let Some(form) = value("--run")? {
        Mode::RunForm { form: form.into(), page }
    } else if let Some(form) = value("--render")? {
        Mode::Render { form: form.into(), page, out: owned(value("--out")?), show: has("--show") }
    } else {
        return Err("no mode given".into());
    };
    Ok(Args { mode, lang, scale })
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

    /// A flag without its value is an error, not a start with the usual settings file.
    #[test]
    fn a_flag_without_its_value_is_an_error() {
        for line in [
            "--config",
            "--lang",
            "--import-reg",
            "--config --lang EN",
            "--lang EN --config",
            "--render",
            "--run settings --page",
            "--check",
            "--check reference/100 --diffs",
            "--check reference/100 --baseline",
            "--check reference/100 --baseline --bless",
            "--render settings --out",
            "--scale",
        ] {
            let e = parse_line(line).expect_err(line);
            assert!(e.contains("needs a value"), "{line}: {e}");
        }
        assert!(parse_line("--lang XX").unwrap_err().contains("unknown language"));
        assert!(parse_line("--render settings --page x").is_err());
        assert!(parse_line("--check reference/200 --scale zwei").is_err());
        assert!(parse_line("--check reference/200 --scale 0").is_err());
        // nothing to write the differences to
        assert!(parse_line("--check reference/100 --bless").unwrap_err().contains("--baseline"));
        // something else than the program's flags, and no mode
        assert!(parse_line("settings").is_err());
        assert!(parse_line("--config paxon.toml --show").is_err());
    }

    #[test]
    fn rendering_and_checking() {
        assert_eq!(
            mode("--render settings --page 3 --out out/s.png --show"),
            Mode::Render {
                form: "settings".into(),
                page: 3,
                out: Some("out/s.png".into()),
                show: true
            }
        );
        assert_eq!(
            mode("--render main"),
            Mode::Render { form: "main".into(), page: 0, out: None, show: false }
        );
        assert_eq!(mode("--run connect"), Mode::RunForm { form: "connect".into(), page: 0 });
        let a = parse_line("--check reference/200 --scale 2 --diffs out/diffs").unwrap();
        assert_eq!(a.scale, Some(2));
        assert_eq!(
            a.mode,
            Mode::Check {
                reference: "reference/200".into(),
                diffs: Some("out/diffs".into()),
                baseline: None,
                bless: false
            }
        );
        assert_eq!(
            mode("--check reference/100 --baseline reference/expect-100.tsv"),
            Mode::Check {
                reference: "reference/100".into(),
                diffs: None,
                baseline: Some("reference/expect-100.tsv".into()),
                bless: false
            }
        );
        assert_eq!(
            mode("--check reference/200 --bless --baseline reference/expect-200.tsv --scale 2"),
            Mode::Check {
                reference: "reference/200".into(),
                diffs: None,
                baseline: Some("reference/expect-200.tsv".into()),
                bless: true
            }
        );
        assert_eq!(
            mode("--render-all out/all --lang FR"),
            Mode::RenderAll { dir: "out/all".into() }
        );
        assert_eq!(mode("--selftest-axudp"), Mode::SelfTest);
    }

    /// The development aids check their arguments instead of indexing past the end.
    #[test]
    fn development_aids_check_their_arguments() {
        assert_eq!(mode("--advances Paxon"), Mode::Advances { text: "Paxon".into() });
        assert_eq!(
            mode("--pixels a.png 1,2,3,4"),
            Mode::Pixels { file: "a.png".into(), region: [1, 2, 3, 4] }
        );
        assert_eq!(
            mode("--zoom a.png 1,2,3,4 8 b.png"),
            Mode::Zoom {
                file: "a.png".into(),
                region: [1, 2, 3, 4],
                factor: 8,
                out: "b.png".into()
            }
        );
        for line in [
            "--pixels a.png",
            "--pixels a.png 1,2,3",
            "--zoom a.png",
            "--zoom a.png 1,2,3,4",
            "--zoom a.png 1,2,3,4 8",
            "--zoom a.png 1,2,3,4 x b.png",
            "--zoom a.png 1,2,3,4 0 b.png",
            "--zoom a.png 1,2 8 b.png",
        ] {
            assert!(parse_line(line).is_err(), "{line}");
        }
    }
}
