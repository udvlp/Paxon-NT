//! The man page `paxon-core(1)` of the Linux packages, made of the text of `--help`.

use std::fmt::Write as _;

/// The page `packaging/linux/paxon-core.1` of the help `help`: its lines without an indent are
/// headings (one of several lines, or with a sentence, is text), the others options with what
/// they mean from [`TEXT`] on.
pub(super) fn page(help: &str) -> String {
    let mut p = String::from(
        ".\\\" Made of the text of paxon-core --help (crates/paxon-core/src/cli.rs):\n\
         .\\\" PAXON_BLESS=1 cargo test -p paxon-core the_man_page\n\
         .TH PAXON\\-CORE 1 \"\" \"Paxon NT\"\n\
         .SH NAME\n\
         paxon\\-core \\- packet radio without windows, the core of Paxon NT with the node PaxNet\n\
         .SH SYNOPSIS\n\
         .B paxon\\-core\n\
         [\\fIOPTIONS\\fR]\n\
         .SH DESCRIPTION\n\
         Without an option that asks for something else, it runs the core.\n",
    );
    // (the first two paragraphs are the name and the usage)
    let body = help.splitn(3, "\n\n").nth(2).unwrap_or_default();
    for paragraph in body.split("\n\n") {
        let mut lines = paragraph.lines().peekable();
        if lines.peek().is_some_and(|l| !l.starts_with(' ')) && paragraph.contains("\n  ") {
            let heading = lines.next().unwrap_or_default();
            let _ = writeln!(p, ".SS {}", escaped(heading));
        } else if !paragraph.starts_with(' ') {
            let _ = writeln!(p, ".PP");
        }
        for line in lines {
            let (option, text) = match line.split_at_checked(TEXT) {
                _ if !line.starts_with(' ') => ("", line),
                Some((option, text)) if option.ends_with(' ') => (option, text),
                _ => (line, ""),
            };
            if !option.trim().is_empty() {
                let _ = writeln!(p, ".TP\n.B {}", escaped(option.trim()));
            }
            if option.trim().is_empty() && line.starts_with(' ') {
                let _ = writeln!(p, ".br");
            }
            if !text.trim().is_empty() {
                let _ = writeln!(p, "{}", escaped(text.trim()));
            }
        }
    }
    p.push_str(
        ".SH FILES\n\
         .TP\n\
         .I /var/lib/paxon/paxon.toml\n\
         the settings of the system service\n\
         .TP\n\
         .I ~/.config/paxon/paxon.toml\n\
         those of the user\n\
         .TP\n\
         .I /usr/share/doc/paxon\\-core/PAXNET.md\n\
         the guide for PaxNet, with every key of the settings file\n\
         .SH SEE ALSO\n\
         https://paxon.app/\n",
    );
    p
}

/// The column of the help in which the meaning of an option begins.
const TEXT: usize = 27;

/// `text` as it is: no hyphens for minus signs, no request at the start of a line.
fn escaped(text: &str) -> String {
    let text = text.replace('\\', "\\e").replace('-', "\\-");
    if text.starts_with(['.', '\'']) { format!("\\&{text}") } else { text }
}

#[cfg(test)]
mod tests {
    /// The handbook lists every option of the help, and no other.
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
            let page = std::fs::read_to_string(folder.join(lang).join("reference.md")).unwrap();
            let section = page.split("{#core}\n").nth(1).unwrap();
            let section = section.split("\n## ").next().unwrap();
            assert_eq!(options(section), options(super::super::HELP), "{lang}/reference");
        }
    }

    /// The file of the packages is that of the help; `PAXON_BLESS=1` writes it.
    #[test]
    fn the_man_page() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packaging/linux/paxon-core.1");
        let page = super::page(super::super::HELP);
        if std::env::var_os("PAXON_BLESS").is_some() {
            std::fs::write(&file, &page).unwrap();
        }
        let there = std::fs::read_to_string(&file).unwrap_or_default();
        assert!(there == page, "packaging/linux/paxon-core.1 is old: PAXON_BLESS=1");
        for part in [
            ".SS As a service\n",
            ".TP\n.B \\-\\-edit\n",
            "\\-\\-listen ADDRESS\n.TP",
            "\\-\\-user: the user's\n",
        ] {
            assert!(page.contains(part), "{part}{page}");
        }
    }
}
