//! The main window's controls: the consoles, input lines and channel buttons of the channels,
//! the place of its window and panels, and its colours.

use crate::settings_form::{self, rgb};
use config::Config;
use i18n::form::display as t;
use widgets::form::Align;
use widgets::widget::{self, Kind};
use widgets::{Control, Fonts, Rect};

use crate::forms::main::id as main_win;

use super::{MONITOR_VIEW, actions, button_name, console_name, images, input_name};

/// Fills the main window for every channel: a console, an input line and a channel button
/// each; the monitor console in the monitor panel. Channel 1 is active.
pub fn build_main_window(form: &mut Control, fonts: &Fonts, config: &Config) {
    let channels = config.general.channels as usize;
    let active = 1;
    let colors = &config.display.colors;
    if let Some(parent) = form.find_mut(main_win::MONITOR) {
        let mut c = console(parent, config, &console_name(0));
        c.color = rgb(colors.monitor_background);
        c.set_console(Some(console_buffer(config)));
        parent.children.push(c);
    }
    if let Some(parent) = form.find_mut(main_win::OUTPUT) {
        let mut c = console(parent, config, MONITOR_VIEW);
        c.visible = false;
        parent.children.push(c);
    }
    add_input_line(form, config, 0, active);
    let shown = images::shown(fonts);
    if let Some(bar) = form.bar_mut(CHANNEL_TOOLBAR) {
        bar.items.push(channel_button(0, false, shown));
    }
    for no in 1..=channels {
        add_channel_controls(form, config, no, active, shown);
    }
    apply_colors(form, config);
    actions::prepare(form, config);
    // only with a core of its own (on another computer for its files): enabled once it is
    for a in [main_win::CORE_STOP, main_win::CORE_FILES, main_win::CORE_UPDATE] {
        super::ui::set_action_enabled(form, a, false);
    }
    form.layout(fonts);
}

/// A console of the main window on `parent`: font and rows of the settings.
pub(super) fn console(parent: &Control, config: &Config, name: &str) -> Control {
    let d = &config.display;
    let (font, height) = settings_form::console_font(d.font_percent as i64, d.modern_font);
    let rows = config.general.console_rows as usize;
    let monitor = name == MONITOR_VIEW || name == console_name(0);
    // the program's hints show over it (`ConsoleHints`); what is typed in it goes to the input
    // line, unless the box list's keys take it (`box_console_key`)
    let kind = Kind::Console(widget::Console {
        hints: true,
        typing_to_input: true,
        // (the monitor writes all the time)
        read_out: !monitor,
        ..widget::Console::new(80, rows)
    });
    let mut c = parent.new_child(name, kind, Rect::new(0, 0, 10, 10));
    c.align = Align::Fill;
    c.font.name = font.to_string();
    c.font.height = height as i32;
    c.tab_stop = Some(true);
    name_it(&mut c, if monitor { t::MONITOR_COLORS_PAGE } else { t::OUTPUT_COLORS_PAGE });
    c
}

/// Names a control without a caption for screen readers; the mouse shows no hint on it.
fn name_it(c: &mut Control, text: i18n::Id) {
    c.hint = i18n::tr!(text).to_string();
    c.show_hint = Some(false);
}

/// The text of a console.
pub(super) fn console_buffer(config: &Config) -> widgets::console::Buffer {
    widgets::console::Buffer::new(80, config.general.console_rows as usize)
}

/// The input line of channel `no`.
fn add_input_line(form: &mut Control, config: &Config, no: usize, active: usize) {
    let d = &config.display;
    let (font, height) = settings_form::console_font(d.font_percent as i64, d.modern_font);
    let Some(parent) = form.find_mut(main_win::INPUT) else { return };
    let mut il = widgets::inputline::InputLine::new();
    // the vertical scroll bar always shows
    il.always_bar = true;
    let kind = Kind::InputLine(Box::new(il));
    let mut edit = parent.new_child(&input_name(no), kind, Rect::new(0, 0, 10, 10));
    edit.align = Align::Fill;
    edit.font.name = font.to_string();
    edit.font.height = height as i32;
    edit.tab_order = Some(0);
    edit.visible = no == active;
    name_it(&mut edit, t::INPUT_COLORS_PAGE);
    parent.children.push(edit);
}

/// The command bar of the channel buttons.
pub(super) const CHANNEL_TOOLBAR: &str = main_win::CHANNEL_BAR;

/// The button of channel `no`; the active channel's button is down. `shown`: the program shows
/// images.
pub(super) fn channel_button(no: usize, down: bool, shown: bool) -> widget::MenuItem {
    widget::MenuItem {
        name: button_name(no),
        caption: free_caption(no, shown),
        image_and_text: true,
        image_index: Some(0),
        checked: down,
        ..widget::MenuItem::default()
    }
}

/// Adds channel `no` > 0: its console, input line and button, the button
/// inserted before the monitor's (which stays last). `shown`: the program shows images.
fn add_channel_controls(
    form: &mut Control,
    config: &Config,
    no: usize,
    active: usize,
    shown: bool,
) {
    if let Some(parent) = form.find_mut(main_win::OUTPUT) {
        let mut c = console(parent, config, &console_name(no));
        c.set_console(Some(console_buffer(config)));
        c.visible = no == active;
        parent.children.push(c);
    }
    add_input_line(form, config, no, active);
    let button = channel_button(no, no == active, shown);
    if let Some(bar) = form.bar_mut(CHANNEL_TOOLBAR) {
        let monitor = bar.items.iter().position(|b| b.name == button_name(0));
        bar.items.insert(monitor.unwrap_or(bar.items.len()), button);
    }
}

/// Gives the main window the controls of `channels` channels, whatever it has: those missing
/// are added, those above go.
pub(super) fn fit_channel_controls(
    form: &mut Control,
    config: &Config,
    channels: usize,
    active: usize,
    shown: bool,
) {
    let has = (1..).take_while(|&no| form.find(&console_name(no)).is_some()).count();
    for no in has + 1..=channels {
        add_channel_controls(form, config, no, active, shown);
    }
    for no in (channels + 1..=has).rev() {
        remove_channel_controls(form, no);
    }
}

/// The consoles of the monitor and of `channels` channels keep as many rows as the settings
/// say; one that kept another number is emptied.
pub(super) fn fit_console_rows(form: &mut Control, config: &Config, channels: usize) {
    let rows = config.general.console_rows as usize;
    for name in (0..=channels).map(console_name).chain([MONITOR_VIEW.to_string()]) {
        let Some(c) = form.find_mut(&name) else { continue };
        match &mut c.kind {
            Kind::Console(k) if k.rows != rows => k.rows = rows,
            _ => continue,
        }
        c.set_console(Some(console_buffer(config)));
    }
}

/// Removes channel `no`: its console, input line and button go.
fn remove_channel_controls(form: &mut Control, no: usize) {
    for (panel, name) in [(main_win::OUTPUT, console_name(no)), (main_win::INPUT, input_name(no))] {
        if let Some(p) = form.find_mut(panel) {
            p.children.retain(|c| c.name != name);
        }
    }
    if let Some(bar) = form.bar_mut(CHANNEL_TOOLBAR) {
        bar.items.retain(|b| b.name != button_name(no));
    }
}

/// A stored window position (logical pixels) with the display scale it was stored at (dots
/// per inch; none: inferred from the monitors when the window opens).
pub(super) fn saved_placement(x: i32, y: i32, dpi: Option<u32>) -> widget::Placement {
    widget::Placement::Saved { x, y, scale: dpi.map(widgets::Scale::from_dpi) }
}

/// The place and size of the window `root` to keep for the next time.
pub(super) fn position_of(root: &Control) -> config::Position {
    let placement = root.window().map(|w| w.placement);
    let saved = placement.and_then(|p| p.saved());
    let size = root.window().and_then(|w| w.outer_size);
    config::Position {
        x: saved.map(|(x, _)| x),
        y: saved.map(|(_, y)| y),
        dpi: placement.and_then(|p| p.saved_scale()).map(widgets::Scale::dpi),
        width: size.map(|(w, _)| w),
        height: size.map(|(_, h)| h),
    }
}

/// The window `form` where and as large as it was (kept on a monitor), else as the form says;
/// no narrower than `min_width` and no lower than the form allows.
pub(super) fn restore_position(
    form: &mut Control,
    p: config::Position,
    min_width: i32,
    fonts: &Fonts,
) {
    let Some(win) = form.window_mut() else { return };
    if let (Some(x), Some(y)) = (p.x, p.y) {
        win.placement = saved_placement(x, y, p.dpi);
    }
    win.min_width = min_width;
    let least = win.outer_size.map_or(0, |(_, h)| h).min(180).max(win.min_height);
    if let (Some(dx), Some(dy)) = (p.width, p.height) {
        form.set_outer_size(dx.max(min_width), dy.max(least), fonts);
    }
}

/// The main window where it was (its outer bounds and state), the
/// monitor and input panels as high as they were if that fits.
#[cfg(not(target_family = "wasm"))]
pub fn restore_placement(form: &mut Control, w: &config::MainWindow, fonts: &Fonts) {
    let Some(win) = form.window_mut() else { return };
    win.min_width = 340;
    win.min_height = 280;
    win.state = match w.state {
        config::WindowState::Normal => widget::WindowState::Normal,
        config::WindowState::Minimized => widget::WindowState::Minimized,
        config::WindowState::Maximized => widget::WindowState::Maximized,
    };
    let mut height = form.rect.h;
    if let (Some(dx), Some(dy)) = (w.width, w.height)
        && dx > 0
        && dy > 0
    {
        form.set_outer_size(dx, dy, fonts);
        // without a position (Wayland tells none): where the system puts it
        if let (Some(x), Some(y), Some(win)) = (w.x, w.y, form.window_mut()) {
            win.placement = saved_placement(x, y, w.dpi);
        }
        height = dy;
    } else if let Some(win) = form.window_mut() {
        // the first start: two thirds of the work area, centred (the form keeps its designed
        // size until the window has that)
        win.placement = widget::Placement::WorkArea { num: 2, den: 3 };
    }
    restore_panels(form, w, height, fonts);
}

/// The monitor and input panels of a main window `height` high as high as they were, if that
/// fits.
pub fn restore_panels(form: &mut Control, w: &config::MainWindow, height: i32, fonts: &Fonts) {
    // A panel grows upwards, and the panels above it move up with it, so
    // that the bottom-aligned panels keep their order: input, channel bar, monitor.
    let grow = |form: &mut Control, panel: &str, new: i32, above: &[&str]| {
        let Some(old) = form.find(panel).map(|p| p.rect.h) else {
            return;
        };
        let n = old - new;
        for name in std::iter::once(panel).chain(above.iter().copied()) {
            if let Some(p) = form.find_mut(name) {
                p.rect.y += n;
            }
        }
        if let Some(p) = form.find_mut(panel) {
            p.rect.h = new;
        }
    };
    if w.monitor_height >= 4 && w.monitor_height < height {
        grow(
            form,
            main_win::MONITOR,
            w.monitor_height,
            &[main_win::CHANNEL_SPLITTER, main_win::INPUT, main_win::INPUT_SPLITTER],
        );
    }
    let monitor = form.find(main_win::MONITOR).map(|p| p.rect.h).unwrap_or(0);
    if w.input_height >= 4 && w.input_height < height - monitor {
        grow(form, main_win::INPUT, w.input_height, &[main_win::INPUT_SPLITTER]);
    }
    form.layout(fonts);
}

/// The gutter of the input line, 13 pixels wide, almost
/// white with a light grey line instead of the designed dark grey.
pub fn editor_gutter(form: &mut Control, fonts: &Fonts) {
    use widgets::color::{BTN_FACE, BTN_HIGHLIGHT, BTN_SHADOW};
    let mix = |a: widgets::Rgb, b: widgets::Rgb, f: f64| {
        let c = |x: u8, y: u8| (f64::from(x) * f + f64::from(y) * (1.0 - f)) as u8;
        widgets::Rgb::new(c(a.r(), b.r()), c(a.g(), b.g()), c(a.b(), b.b()))
    };
    if let Some(p) = form.find_mut(main_win::GUTTER) {
        p.rect.w = 13;
        p.color = mix(BTN_HIGHLIGHT, BTN_FACE, 0.8);
    }
    if let Some(Kind::Shape(l)) = form.find_mut(main_win::GUTTER_LINE).map(|c| &mut c.kind) {
        l.pen = mix(BTN_SHADOW, BTN_FACE, 0.6);
    }
    form.layout(fonts);
}

/// Where the main window was when it closed and the heights of the monitor and input panels.
#[cfg(not(target_family = "wasm"))]
pub fn store_placement(form: &Control, w: &mut config::MainWindow) {
    if let Some(win) = form.window() {
        w.state = match win.state {
            widget::WindowState::Maximized => config::WindowState::Maximized,
            widget::WindowState::Minimized => config::WindowState::Minimized,
            widget::WindowState::Normal => config::WindowState::Normal,
        };
        // the bounds only as the window gave them; the size alone where the system tells no
        // position (Wayland)
        if let Some((dx, dy)) = win.outer_size {
            let at = win.placement.saved();
            w.x = at.map(|(x, _)| x);
            w.y = at.map(|(_, y)| y);
            w.dpi = win.placement.saved_scale().map(widgets::Scale::dpi);
            w.width = Some(dx);
            w.height = Some(dy);
        }
    }
    store_panels(form, w);
}

/// The heights of the monitor and input panels.
pub fn store_panels(form: &Control, w: &mut config::MainWindow) {
    if let Some(p) = form.find(main_win::MONITOR) {
        w.monitor_height = p.rect.h;
    }
    if let Some(p) = form.find(main_win::INPUT) {
        w.input_height = p.rect.h;
    }
}

/// The console that has the keyboard focus, if one has.
pub(super) fn focused_console(c: &Control) -> Option<String> {
    if c.console().is_some() && c.ui.focused {
        return Some(c.name.clone());
    }
    c.children.iter().find_map(focused_console)
}

/// The backgrounds and text colours of the consoles
/// and input lines.
pub fn apply_colors(form: &mut Control, config: &Config) {
    let colors = &config.display.colors;
    let channels = config.general.channels as usize;
    let monitor = |c: &mut Control| {
        c.color = rgb(colors.monitor_background);
        if let Some(buf) = c.console_mut() {
            buf.palette[1] = rgb(colors.monitor_header_sent);
            buf.palette[5] = rgb(colors.monitor_data);
            buf.palette[6] = rgb(colors.monitor_local);
            buf.palette[10] = rgb(colors.monitor_header_received);
        }
    };
    for name in [console_name(0), MONITOR_VIEW.to_string()] {
        if let Some(c) = form.find_mut(&name) {
            monitor(c);
        }
    }
    for no in 1..=channels {
        if let Some(c) = form.find_mut(&console_name(no)) {
            output_colors(c, colors);
        }
    }
    for no in 0..=channels {
        if let Some(c) = form.find_mut(&input_name(no)) {
            c.color = rgb(colors.input_background);
            if let Some(il) = c.input_line_mut() {
                il.background = rgb(colors.input_background);
                il.set_colors(rgb(colors.input_new), rgb(colors.input_sent));
            }
        }
    }
}

/// The colours of the console of a channel.
pub(super) fn output_colors(c: &mut Control, colors: &config::Colors) {
    c.color = rgb(colors.output_background);
    if let Some(buf) = c.console_mut() {
        buf.palette[1] = rgb(colors.output_sent);
        buf.palette[8] = rgb(colors.output_local);
        buf.palette[10] = rgb(colors.output_received);
        buf.palette[15] = rgb(colors.output_status);
    }
}

/// The caption of a channel button without a connection: blanks beside the symbol (`shown`:
/// the program shows images); without the images the number.
pub(super) fn free_caption(no: usize, shown: bool) -> String {
    if no == 0 {
        i18n::channel::MONITOR_CAPTION.text().into()
    } else if shown {
        " ".repeat(9)
    } else {
        no.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_start_takes_two_thirds_of_the_work_area() {
        let fonts = Fonts::new(None, &[]);
        let mut form = crate::forms::main::build(i18n::Language::German, &fonts);
        let designed = form.rect;
        restore_placement(&mut form, &config::MainWindow::default(), &fonts);
        let placement = form.window().map(|w| w.placement);
        assert_eq!(placement, Some(widget::Placement::WorkArea { num: 2, den: 3 }));
        // drawn (--render) at the designed size
        assert_eq!((form.rect.w, form.rect.h), (designed.w, designed.h));
    }
}
