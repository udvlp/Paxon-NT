//! The bars between the panels of the main window, moved with the mouse:
//!
//! - the thin bar between output and input: the output grows or shrinks, the input the other
//!   way; once the input is at its minimum, the monitor gives the rest;
//! - the channel bar: the monitor grows or shrinks, the output the other way, the input moves
//!   along; once the output is at its minimum, the input gives the rest.
//!
//! While a bar is held it is drawn in the highlight colour. The heights stay within limits.

use paxon::forms::main::id as main_win;
use widgets::{Control, Fonts, Rgb, color};

/// The least heights.
const OUTPUT_MIN: i32 = 4;
const INPUT_MIN: i32 = 16;
const MONITOR_MIN: i32 = 5;

/// Which bar is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bar {
    /// The bar between output and input.
    Output,
    /// The channel bar, between input and monitor.
    Channels,
}

impl Bar {
    /// The panel drawn in the highlight colour while the bar is held.
    fn panel(self) -> &'static str {
        match self {
            Bar::Output => main_win::INPUT_SPLITTER,
            Bar::Channels => main_win::CHANNEL_SPLITTER,
        }
    }
}

/// The heights of the three areas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heights {
    pub output: i32,
    pub input: i32,
    pub monitor: i32,
}

/// The heights after moving `bar` by `dy` pixels (down is positive) from `start`.
pub fn dragged(bar: Bar, start: Heights, dy: i32) -> Heights {
    let out_spare = (start.output - OUTPUT_MIN).max(0);
    let in_spare = (start.input - INPUT_MIN).max(0);
    let mon_spare = (start.monitor - MONITOR_MIN).max(0);
    match bar {
        Bar::Output => {
            let dy = dy.clamp(-out_spare, in_spare + mon_spare);
            let from_input = dy.clamp(0, in_spare);
            Heights {
                output: start.output + dy,
                input: start.input - dy.min(0) - from_input,
                monitor: start.monitor - (dy.max(0) - from_input),
            }
        }
        Bar::Channels => {
            let dy = dy.clamp(-(out_spare + in_spare), mon_spare);
            let from_output = (-dy).clamp(0, out_spare);
            Heights {
                output: start.output + dy.max(0) - from_output,
                input: start.input - ((-dy).max(0) - from_output),
                monitor: start.monitor - dy,
            }
        }
    }
}

/// A bar held with the mouse.
#[derive(Debug)]
pub struct Drag {
    bar: Bar,
    start_y: i32,
    start: Heights,
    /// The colours of the highlighted controls before.
    colors: Vec<(String, Rgb)>,
}

impl Drag {
    /// The left button went down on `name` at form row `y`: a drag if `name` is one of the
    /// grips of the bars.
    pub fn start(root: &mut Control, name: &str, y: i32) -> Option<Drag> {
        let is = |names: &[&str]| names.iter().any(|n| n.eq_ignore_ascii_case(name));
        let bar = if is(&[main_win::INPUT_SPLITTER_BAR, main_win::INPUT_SPLITTER_CORNER]) {
            Bar::Output
        } else if is(&[
            main_win::CHANNEL_SPLITTER_CORNER,
            main_win::CHANNEL_SPLITTER_BAR,
            main_win::CHANNEL_DOCK,
        ]) {
            Bar::Channels
        } else {
            return None;
        };
        let start = heights(root)?;
        let mut colors = Vec::new();
        if let Some(p) = root.find_mut(bar.panel()) {
            highlight(p, &mut colors);
        }
        Some(Drag { bar, start_y: y, start, colors })
    }

    /// The mouse moved to form row `y`.
    pub fn move_to(&self, root: &mut Control, fonts: &Fonts, y: i32) {
        set_heights(root, fonts, dragged(self.bar, self.start, y - self.start_y));
    }

    /// The button was released: the bar in its own colour again.
    pub fn end(self, root: &mut Control) {
        for (name, c) in self.colors {
            if let Some(ctl) = root.find_mut(&name) {
                ctl.color = c;
            }
        }
    }
}

/// The panel and what it holds in the highlight colour, except the channel toolbar itself.
fn highlight(c: &mut Control, colors: &mut Vec<(String, Rgb)>) {
    colors.push((c.name.clone(), c.color));
    c.color = color::HIGHLIGHT;
    for child in &mut c.children {
        highlight(child, colors);
    }
}

/// The heights of output, input and monitor as laid out.
pub fn heights(root: &Control) -> Option<Heights> {
    let h = |n: &str| root.find(n).map(|c| c.rect.h);
    Some(Heights {
        output: h(main_win::OUTPUT)?,
        input: h(main_win::INPUT)?,
        monitor: h(main_win::MONITOR)?,
    })
}

/// Gives input and monitor these heights, stacked from the bottom of the client panel as
/// before (monitor, channel bar, input, bar); the output takes the rest.
pub fn set_heights(root: &mut Control, fonts: &Fonts, h: Heights) {
    let Some(client) = root.find_mut(main_win::CLIENT) else { return };
    let mut bottom = client.rect.h;
    for (name, height) in [
        (main_win::MONITOR, Some(h.monitor)),
        (main_win::CHANNEL_SPLITTER, None),
        (main_win::INPUT, Some(h.input)),
        (main_win::INPUT_SPLITTER, None),
    ] {
        if let Some(c) = client.find_mut(name) {
            if let Some(height) = height {
                c.rect.h = height;
            }
            c.rect.y = bottom - c.rect.h;
            bottom = c.rect.y;
        }
    }
    client.layout(fonts);
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Heights = Heights { output: 300, input: 60, monitor: 100 };

    #[test]
    fn the_bar_above_the_input_takes_from_input_then_monitor() {
        // up: the output gives, the input grows
        assert_eq!(
            dragged(Bar::Output, START, -50),
            Heights { output: 250, input: 110, monitor: 100 }
        );
        // down: the input gives down to 16, then the monitor
        assert_eq!(
            dragged(Bar::Output, START, 30),
            Heights { output: 330, input: 30, monitor: 100 }
        );
        assert_eq!(
            dragged(Bar::Output, START, 74),
            Heights { output: 374, input: 16, monitor: 70 }
        );
        // limits: output 4, monitor 5
        assert_eq!(
            dragged(Bar::Output, START, -1000),
            Heights { output: 4, input: 356, monitor: 100 }
        );
        assert_eq!(
            dragged(Bar::Output, START, 1000),
            Heights { output: 439, input: 16, monitor: 5 }
        );
    }

    #[test]
    fn the_channel_bar_moves_the_input_along() {
        // down: the monitor gives, the output grows, the input keeps its height
        assert_eq!(
            dragged(Bar::Channels, START, 40),
            Heights { output: 340, input: 60, monitor: 60 }
        );
        // up: the output gives, then the input
        assert_eq!(
            dragged(Bar::Channels, START, -100),
            Heights { output: 200, input: 60, monitor: 200 }
        );
        assert_eq!(
            dragged(Bar::Channels, START, -320),
            Heights { output: 4, input: 36, monitor: 420 }
        );
        // limits
        assert_eq!(
            dragged(Bar::Channels, START, -1000),
            Heights { output: 4, input: 16, monitor: 440 }
        );
        assert_eq!(
            dragged(Bar::Channels, START, 1000),
            Heights { output: 395, input: 60, monitor: 5 }
        );
    }

    #[test]
    fn the_total_stays_the_same() {
        for bar in [Bar::Output, Bar::Channels] {
            for dy in -500..500 {
                let h = dragged(bar, START, dy);
                assert_eq!(h.output + h.input + h.monitor, 460, "{bar:?} {dy}");
            }
        }
    }
}
