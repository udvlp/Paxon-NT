//! `--check --ports`: what the core that runs can tell of its ports without sending, and what
//! to do about it ([`Command::CheckPort`]).

use std::fmt::Write as _;
use std::path::Path;

use paxcore::{Command, CoreLink, Event, PortPoint, RequestId, Verdict};
use paxon_engine::port_words;

use super::status::{Asked, NOT_RUNNING, TROUBLE};

/// Prints the check of every port of the core of `settings`; the exit code.
pub(super) fn run(settings: &Path, or_service: bool) -> u8 {
    match i18n::with_language(i18n::Language::English, || ask(settings, or_service)) {
        Ok((text, good)) => {
            println!("{}", text.trim_end());
            if good { 0 } else { TROUBLE }
        }
        Err(e) => {
            eprintln!("{e}");
            NOT_RUNNING
        }
    }
}

/// The text, and whether nothing is wrong.
fn ask(settings: &Path, or_service: bool) -> Result<(String, bool), String> {
    let (mut core, settings) = Asked::connect(settings, or_service)?;
    if !core.link.checks_ports() {
        return Err("the core that runs is an older one, which cannot check its ports".into());
    }
    let places = core.places()?;
    let mut text = format!("{}\n", settings.display());
    let mut good = true;
    for (line, port) in places.devices() {
        let _ = write!(text, "\n{:>4}  {}", line.number, line.name);
        let Some(port) = port.filter(|_| line.on) else {
            text.push_str("  (switched off)\n");
            continue;
        };
        text.push('\n');
        core.link.send(Command::CheckPort { request: RequestId(1), port });
        let points = core.wait(|e| match e {
            Event::PortCheck { port: p, points, .. } if p == port => Some(points),
            _ => None,
        })?;
        good &= points.iter().all(|p| p.verdict != Verdict::Bad);
        points.iter().for_each(|p| write_point(&mut text, p));
    }
    Ok((text, good))
}

fn write_point(text: &mut String, p: &PortPoint) {
    let (verdict, point) = (port_words::verdict(p.verdict), port_words::point(&p.finding));
    let _ = writeln!(text, "      {verdict:<9}  {point:<8}  {}", port_words::finding(&p.finding));
    if let Some(advice) = port_words::advice(p) {
        let _ = writeln!(text, "      {:<9}  {:<8}  > {advice}", "", "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paxcore::PortFinding;

    #[test]
    fn a_point_with_its_advice() {
        let shown = |verdict, finding| {
            i18n::with_language(i18n::Language::English, || {
                let mut text = String::new();
                write_point(&mut text, &PortPoint { verdict, finding });
                text
            })
        };
        assert_eq!(shown(Verdict::Good, PortFinding::Works), "      all right  Device    works\n");
        assert_eq!(
            shown(Verdict::Unknown, PortFinding::DamagedUnknown { frames: 3 }),
            "      open       Damaged   only 3 frames yet\n                           > The check \
             gives the share of damaged frames from 20 frames on.\n"
        );
    }
}
