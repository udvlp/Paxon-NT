//! The command line of `paxon-dev`. A flag that needs a value and has none, or a value that is
//! not what the flag takes, is an error.

use i18n::Language;

/// The usage shown for a command line that cannot be understood.
pub const USAGE: &str = "\
usage: paxon-dev --render <form> [--page <n>] [--lang <l>] [--scale <f>] [--out <file.png>] [--show]
       paxon-dev --run <form> [--page <n>] [--lang <l>]
       paxon-dev --render-all <dir> [--lang <l>] [--scale <f>]
       paxon-dev --handbook <dir> [--lang <l>]
       (<l>: DE|EN|FR|ES|IT|PT|NL;
        every mode: [--smoothing mono|gray|rgb|bgr|system], gray by default; [--dark];
        --render and --run: [--marks])
       paxon-dev --selftest-axudp
       paxon-dev --advances <text> [--scale <f>] [--out <file.png>]
       paxon-dev --pixels <file.png> <x,y,w,h>
       paxon-dev --zoom <file.png> <x,y,w,h> <factor> <out.png>
       paxon-dev --dump-proto <file | ->";

/// A rectangle of an image: x, y, width, height.
pub type Region = [i32; 4];

/// What to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    SelfTest,
    /// A recording of messages between client and core, readable (`-`: standard input).
    DumpProto {
        file: String,
    },
    Render {
        form: String,
        page: usize,
        out: Option<String>,
        show: bool,
    },
    RenderAll {
        dir: String,
    },
    /// The pictures of the handbook (`handbook/`), in the language given or in all it has.
    Handbook {
        dir: String,
    },
    /// One form live in a window.
    RunForm {
        form: String,
        page: usize,
    },
    /// Advances of the dialog font at the drawing scale; with `out` the text drawn there.
    Advances {
        text: String,
        out: Option<String>,
    },
    /// Hex dump of a region of a PNG.
    Pixels {
        file: String,
        region: Region,
    },
    /// Enlarged crop of a PNG.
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
    /// `--lang`; None: German.
    pub lang: Option<Language>,
    /// `--scale`: drawn as at this display scaling: 2 or 200% for 200 %, 1.25 or 125% for
    /// 125 % (no references exist for fractional scales; they are for looking).
    pub scale: Option<widgets::Scale>,
    /// `--smoothing`: how text is smoothed (`system`: as the program does it); None: grey,
    /// the same on every system.
    pub smoothing: Option<widgets::smoothing::Smoothing>,
    /// `--dark`: the forms drawn in the dark colours.
    pub dark: bool,
    /// `--marks`: the status marks of the menu bar shown (the main window's).
    pub marks: bool,
}

/// The flags that take a value.
const VALUE_FLAGS: [&str; 12] = [
    "--lang",
    "--smoothing",
    "--scale",
    "--advances",
    "--pixels",
    "--zoom",
    "--render-all",
    "--handbook",
    "--page",
    "--run",
    "--render",
    "--out",
];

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
        Some(s) => Some(s.parse::<widgets::Scale>().map_err(|e| format!("--scale: {e}"))?),
        None => None,
    };
    let smoothing = match value("--smoothing")? {
        Some("system") => Some(widgets::smoothing::Smoothing::system()),
        Some(s) => Some(
            widgets::smoothing::Smoothing::from_name(s)
                .ok_or_else(|| format!("--smoothing: mono, gray, rgb, bgr or system, not {s:?}"))?,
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
        Mode::Advances { text: text.into(), out: owned(value("--out")?) }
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
    } else if let Some(file) = value("--dump-proto")? {
        Mode::DumpProto { file: file.into() }
    } else if let Some(dir) = value("--render-all")? {
        Mode::RenderAll { dir: dir.into() }
    } else if let Some(dir) = value("--handbook")? {
        Mode::Handbook { dir: dir.into() }
    } else if has("--selftest-axudp") {
        Mode::SelfTest
    } else if let Some(form) = value("--run")? {
        Mode::RunForm { form: form.into(), page }
    } else if let Some(form) = value("--render")? {
        Mode::Render { form: form.into(), page, out: owned(value("--out")?), show: has("--show") }
    } else {
        return Err("no mode given".into());
    };
    Ok(Args { mode, lang, scale, smoothing, dark: has("--dark"), marks: has("--marks") })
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
    fn a_flag_without_its_value_is_an_error() {
        for line in
            ["--lang", "--render", "--run settings --page", "--render settings --out", "--scale"]
        {
            let e = parse_line(line).expect_err(line);
            assert!(e.contains("needs a value"), "{line}: {e}");
        }
        assert!(parse_line("--lang XX").unwrap_err().contains("unknown language"));
        assert!(parse_line("--render settings --page x").is_err());
        assert!(parse_line("--render main --scale zwei").is_err());
        assert!(parse_line("--render main --scale 0").is_err());
        assert!(parse_line("--render main --scale 0.9").is_err());
        // no mode
        assert!(parse_line("").is_err());
        assert!(parse_line("settings").is_err());
        assert!(parse_line("--lang EN").is_err());
    }

    #[test]
    fn rendering() {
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
        assert!(parse_line("--run main --marks").unwrap().marks);
        assert!(!parse_line("--run main").unwrap().marks);
        let a = parse_line("--render-all out/all --scale 2").unwrap();
        assert_eq!(a.scale, Some(widgets::Scale::whole(2)));
        let dpi = |line: &str| parse_line(line).unwrap().scale.map(|s| s.dpi());
        assert_eq!(dpi("--render-all out/all --scale 1.25"), Some(120));
        assert_eq!(dpi("--render main --scale 150%"), Some(144));
        let a = parse_line("--render-all out/all --lang FR").unwrap();
        assert_eq!(a.mode, Mode::RenderAll { dir: "out/all".into() });
        assert_eq!(a.lang, Some(Language::French));
        assert_eq!(mode("--handbook out/h"), Mode::Handbook { dir: "out/h".into() });
        assert_eq!(mode("--selftest-axudp"), Mode::SelfTest);
        assert_eq!(mode("--dump-proto rec.txt"), Mode::DumpProto { file: "rec.txt".into() });
    }

    /// The development aids check their arguments instead of indexing past the end.
    #[test]
    fn development_aids_check_their_arguments() {
        assert_eq!(mode("--advances Paxon"), Mode::Advances { text: "Paxon".into(), out: None });
        assert_eq!(
            mode("--advances Paxon --out a.png"),
            Mode::Advances { text: "Paxon".into(), out: Some("a.png".into()) }
        );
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
