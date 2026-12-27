//! The lines of the settings of PaxNet that name ports by their numbers, when those change.

use crate::NodeSettings;

/// Changed numbers of ports (the old one, the new one).
pub type Renumbered = [(u32, u32)];

fn renumbered(word: &str, changed: &Renumbered) -> Option<String> {
    let old: u32 = word.parse().ok()?;
    changed.iter().find(|(o, _)| *o == old).map(|(_, new)| new.to_string())
}

/// The line with the number that is its word `at` changed; the rest stays as it was written.
pub fn renumber_word(line: &str, at: usize, changed: &Renumbered) -> String {
    let words = line.split_whitespace().nth(at);
    match words.and_then(|w| Some((w, renumbered(w, changed)?))) {
        Some((w, new)) => {
            let start = w.as_ptr() as usize - line.as_ptr() as usize;
            format!("{}{new}{}", &line[..start], &line[start + w.len()..])
        }
        None => line.to_string(),
    }
}

/// The line of a blocked station or a convers server (`[port:]callsign`) with its number changed.
pub fn renumber_rule(line: &str, changed: &Renumbered) -> String {
    match line.split_once(':').and_then(|(p, rest)| Some((renumbered(p.trim(), changed)?, rest))) {
        Some((new, rest)) => format!("{new}:{rest}"),
        None => line.to_string(),
    }
}

/// The line of a command of the sysop's own (`name [port:]callsign`) with its number changed.
pub fn renumber_command(line: &str, changed: &Renumbered) -> String {
    match line.trim().split_once(char::is_whitespace) {
        Some((name, station)) => format!("{name} {}", renumber_rule(station.trim(), changed)),
        None => line.to_string(),
    }
}

/// The line of a transmitter (its ports, at the end perhaps the speed) with its numbers changed.
pub fn renumber_shared(line: &str, changed: &Renumbered) -> String {
    let words = line.split_whitespace();
    let words: Vec<String> =
        words.map(|w| renumbered(w, changed).unwrap_or_else(|| w.to_string())).collect();
    words.join(" ")
}

impl NodeSettings {
    /// The ports have other numbers: the lines that name them name the new ones.
    pub fn renumber(&mut self, changed: &Renumbered) {
        let NodeSettings { links, search, convers, commands, beacons, blocked, shared, .. } = self;
        let change = |lines: &mut Vec<String>, line: &dyn Fn(&str) -> String| {
            for l in lines {
                *l = line(l);
            }
        };
        change(links, &|l| renumber_word(l, 0, changed));
        change(search, &|l| renumber_word(l, 0, changed));
        change(beacons, &|l| renumber_word(l, 1, changed));
        change(blocked, &|l| renumber_rule(l, changed));
        change(convers, &|l| renumber_rule(l, changed));
        change(commands, &|l| renumber_command(l, changed));
        change(shared, &|l| renumber_shared(l, changed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ports_with_other_numbers() {
        let lines = |l: &[&str]| l.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        let mut n = NodeSettings {
            links: lines(&["1 DB0ABC NETROM 1", "2 DB0XYZ"]),
            search: lines(&["2 DB0ABC"]),
            beacons: lines(&["1 1 QST :1 2", "10 * QST :x"]),
            blocked: lines(&["1:DL1* 1", "DL2ABC 1"]),
            convers: lines(&["1:DB0ABC", "DB0XYZ", "1.example:3600"]),
            commands: lines(&["M DB0ABC", "DX 1:DB0XYZ DB0DIG", "1 2:DB0XYZ"]),
            shared: lines(&["1 2 1200"]),
            ..NodeSettings::default()
        };
        n.renumber(&[(1, 2), (2, 1)]);
        assert_eq!(n.links, ["2 DB0ABC NETROM 1", "1 DB0XYZ"]);
        assert_eq!(n.search, ["1 DB0ABC"]);
        assert_eq!(n.beacons, ["1 2 QST :1 2", "10 * QST :x"]);
        assert_eq!(n.blocked, ["2:DL1* 1", "DL2ABC 1"]);
        assert_eq!(n.convers, ["2:DB0ABC", "DB0XYZ", "1.example:3600"]);
        assert_eq!(n.commands, ["M DB0ABC", "DX 2:DB0XYZ DB0DIG", "1 1:DB0XYZ"]);
        assert_eq!(n.shared, ["2 1 1200"]);
    }
}
