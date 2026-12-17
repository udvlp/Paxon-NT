//! The display page: the console font size and the colours of output, input and monitor,
//! with a sample of each.

use super::bind::Bind;
use super::{
    FONT_PERCENTS, PAGE_DISPLAY, Page, checked, fill_console, page_mut, rgb, selected,
    setting_color,
};
use crate::forms::display::id as display;
use config::{Color, Config};
use widgets::{Control, Rgb};

/// The colour buttons of the page and their settings.
pub(super) fn color_fields(c: &mut config::Colors) -> [(&'static str, &mut Color); 13] {
    [
        (display::OUTPUT_RECEIVED, &mut c.output_received),
        (display::OUTPUT_SENT, &mut c.output_sent),
        (display::OUTPUT_STATUS, &mut c.output_status),
        (display::OUTPUT_LOCAL, &mut c.output_local),
        (display::OUTPUT_BACKGROUND, &mut c.output_background),
        (display::INPUT_NEW, &mut c.input_new),
        (display::INPUT_SENT, &mut c.input_sent),
        (display::INPUT_BACKGROUND, &mut c.input_background),
        (display::MONITOR_HEADER_RECEIVED, &mut c.monitor_header_received),
        (display::MONITOR_HEADER_SENT, &mut c.monitor_header_sent),
        (display::MONITOR_DATA, &mut c.monitor_data),
        (display::MONITOR_LOCAL, &mut c.monitor_local),
        (display::MONITOR_BACKGROUND, &mut c.monitor_background),
    ]
}

/// Whether `id` is one of the colour buttons.
pub(super) fn is_color_button(id: &str) -> bool {
    [&display::OUTPUT_COLORS[..], &display::INPUT_COLORS, &display::MONITOR_COLORS]
        .iter()
        .any(|buttons| buttons.contains(&id))
}

/// The lines of the output sample between the connect and the disconnect line: colour and
/// text.
const OUTPUT_EXAMPLE: [(u8, &str); 8] = [
    (10, "RMNC/FlexNet V3.3h Digi Grosser Feldberg/Taunus JO40FF\n"),
    (10, "(A)ktuell (I)nfo (M)ailbox (H)elp\n"),
    (10, "=>"),
    (1, "links\n"),
    (10, "DB0AIS  0-15    3/4   P6\n"),
    (10, "=>"),
    (1, "quit\n"),
    (10, "73!\n"),
];
const INPUT_EXAMPLE: [(u8, &str); 4] =
    [(2, "links\n"), (2, "help\n"), (2, "c db0ais-8\n"), (15, "list dg1faz 1-")];
const MONITOR_EXAMPLE: [(u8, &str); 8] = [
    (6, "[Initialisierung TNC: COM2, 38400]\n"),
    (6, "  T15: ok\n"),
    (1, "[DG1FAZ-1 > DB0DAR SABM+]\n"),
    (10, "[DB0DAR > DG1FAZ-1 UA-]\n"),
    (10, "[DB0DAR > DG1FAZ-1 I00^]\n"),
    (5, "RMNC/FlexNet V3.3h * Digipeater Technische Hochschule Darmstadt\n"),
    (5, "(A)ktuell (H)ilfe (I)nfo (D)estinations (MH)-Liste (L)inks\n"),
    (1, "[DG1FAZ-1 > DB0DAR RR1-]\n"),
];

fn lines(sample: &[(u8, &str)]) -> Vec<(u8, String)> {
    sample.iter().map(|&(c, t)| (c, t.to_string())).collect()
}

/// The appearances in the order of the combo box.
const APPEARANCES: [config::Appearance; 3] =
    [config::Appearance::System, config::Appearance::Light, config::Appearance::Dark];

static BINDS: [Bind; 3] = [
    Bind::Choice {
        id: display::APPEARANCE,
        items: || {
            use i18n::form::display as t;
            [t::APPEARANCE_SYSTEM, t::APPEARANCE_LIGHT, t::APPEARANCE_DARK]
                .iter()
                .map(|t| t.text().to_string())
                .collect()
        },
        get: |c| APPEARANCES.iter().position(|&a| a == c.display.appearance),
        set: |c, i| c.display.appearance = APPEARANCES.get(i).copied().unwrap_or_default(),
    },
    Bind::Choice {
        id: display::FONT_SIZE,
        items: || FONT_PERCENTS.iter().map(|p| format!("{p} %")).collect(),
        // the configured size, 100 % until it comes
        get: |c| {
            FONT_PERCENTS
                .iter()
                .position(|&p| p == c.display.font_percent)
                .or_else(|| FONT_PERCENTS.iter().position(|&p| p == 100))
        },
        set: |c, i| {
            if let Some(&p) = FONT_PERCENTS.get(i) {
                c.display.font_percent = p;
            }
        },
    },
    Bind::Check {
        id: display::MODERN_FONT,
        get: |c| c.display.modern_font,
        set: |c, on| c.display.modern_font = on,
    },
];

#[derive(Clone, Debug, Default)]
pub(super) struct DisplayPage;

impl DisplayPage {
    /// The colours of the buttons whose name passes `which`.
    fn show_colors(form: &mut Control, colors: &mut config::Colors, which: impl Fn(&str) -> bool) {
        for (name, color) in color_fields(colors) {
            if which(name)
                && let Some(b) = form.find_mut(name)
            {
                b.color = rgb(*color);
            }
        }
    }

    /// The sample of the output, input or monitor (as the page of colours shows) in the chosen
    /// font size and colours.
    pub(super) fn example(form: &mut Control) {
        let percent = selected(form, display::FONT_SIZE)
            .and_then(|i| FONT_PERCENTS.get(i).copied())
            .unwrap_or(100);
        let modern = checked(form, display::MODERN_FONT).unwrap_or(true);
        let page = page_mut(form, PAGE_DISPLAY);
        let button = |name: &str| page.find(name).map(|b| b.color).unwrap_or(Rgb::new(0, 0, 0));
        let tab =
            page.find(display::COLOR_PAGES).map(|pc| pc.active_page().unwrap_or(0)).unwrap_or(0);
        let connected = i18n::display::EXAMPLE_CONNECTED_TO.text();
        let disconnected = i18n::display::EXAMPLE_DISCONNECTED_FROM.text();
        #[allow(clippy::type_complexity)]
        let (lines, palette, bg): (Vec<(u8, String)>, Vec<(usize, Rgb)>, Rgb) = match tab {
            1 => (
                lines(&INPUT_EXAMPLE),
                vec![(15, button(display::INPUT_NEW)), (2, button(display::INPUT_SENT))],
                button(display::INPUT_BACKGROUND),
            ),
            2 => (
                lines(&MONITOR_EXAMPLE),
                vec![
                    (10, button(display::MONITOR_HEADER_RECEIVED)),
                    (1, button(display::MONITOR_HEADER_SENT)),
                    (5, button(display::MONITOR_DATA)),
                    (6, button(display::MONITOR_LOCAL)),
                ],
                button(display::MONITOR_BACKGROUND),
            ),
            _ => {
                // the status lines, translated, around the sample
                let mut lines = vec![(15, format!("{connected}\n"))];
                lines.extend(self::lines(&OUTPUT_EXAMPLE));
                lines.push((15, format!("{disconnected}\n")));
                (
                    lines,
                    vec![
                        (10, button(display::OUTPUT_RECEIVED)),
                        (1, button(display::OUTPUT_SENT)),
                        (15, button(display::OUTPUT_STATUS)),
                        (8, button(display::OUTPUT_LOCAL)),
                    ],
                    button(display::OUTPUT_BACKGROUND),
                )
            }
        };
        let Some(c) = page.find_mut(display::EXAMPLE) else { return };
        fill_console(c, &lines, (percent, modern), &palette, bg);
        // the connect and disconnect images before the status lines
        if tab == 0
            && let Some(buf) = c.console.as_mut()
        {
            for y in 0..buf.rows {
                let line = buf.line(y);
                let image = if line == connected {
                    crate::resources::gutter_image(paxcore::LineMark::Connected)
                } else if line == disconnected {
                    crate::resources::gutter_image(paxcore::LineMark::Disconnected)
                } else {
                    continue;
                };
                buf.set_gutter_image(y as i32, image);
            }
        }
    }

    /// A colour dialog closed with OK for the button `button`: its colour.
    pub(super) fn color_chosen(form: &mut Control, button: &str, color: Rgb) {
        if let Some(b) = form.find_mut(button) {
            b.color = color;
        }
        Self::example(form);
    }
}

impl Page for DisplayPage {
    fn key(&self) -> &'static str {
        display::FONT_SIZE
    }

    fn binds(&self) -> &'static [Bind] {
        &BINDS
    }

    fn fill(&mut self, form: &mut Control, c: &Config) {
        let mut colors = c.display.colors.clone();
        Self::show_colors(form, &mut colors, |_| true);
        Self::example(form);
    }

    fn apply(&mut self, form: &mut Control, c: &mut Config) {
        for (name, color) in color_fields(&mut c.display.colors) {
            if let Some(b) = form.find(name) {
                // keep system colours that look the same
                if rgb(*color) != b.color {
                    *color = setting_color(b.color);
                }
            }
        }
    }

    fn change(&mut self, form: &mut Control, id: &str) -> bool {
        if matches!(id, display::COLOR_PAGES | display::FONT_SIZE | display::MODERN_FONT) {
            Self::example(form);
            return true;
        }
        false
    }

    fn click(&mut self, form: &mut Control, id: &str) -> Option<super::Reply> {
        if id == display::MODERN_FONT {
            Self::example(form);
            return Some(super::Reply::Done);
        }
        let buttons: &[&str] = match id {
            display::OUTPUT_DEFAULTS => &display::OUTPUT_COLORS,
            display::INPUT_DEFAULTS => &display::INPUT_COLORS,
            display::MONITOR_DEFAULTS => &display::MONITOR_COLORS,
            _ => return None,
        };
        let mut defaults = config::Colors::default();
        Self::show_colors(form, &mut defaults, |n| buttons.contains(&n));
        Self::example(form);
        Some(super::Reply::Done)
    }
}
