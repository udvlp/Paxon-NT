//! The settings dialog and its pages: `fill` puts the program's settings into the pages,
//! `apply` takes them back. The dialog keeps its own copy of what the pages hold while it is
//! open (the data of list items, the sound entries, the devices of the device page).
//!
//! The pages' buttons may open dialogs (`Reply::Show`); the program shows them modally and
//! hands their events to `modal_event` and their end to `modal_closed`.

use config::{Announcement, Color, Config, IncomingConnect, MyCall, Signal, Sound};
use services::sounds::SoundEvent;
use widgets::input::Event;
use widgets::lists::{self, Row};
use widgets::widget::{DialogResult, Kind};
use widgets::{Control, Fonts, Rgb};

pub use crate::controls::{checked, selected, set_checked, set_items, set_text, text};
use crate::controls::{set_enabled, set_visible};
use crate::device_page::{DeviceContext, DeviceModal, DeviceOp, DevicePage, PortView};
use crate::dialogs::{self, COLOR_DIALOG, color_id};
use crate::forms::add_device::id as add_dev;
use crate::forms::callsign::id as callsign;
use crate::forms::devices::id as dev;
use crate::forms::display::id as display;
use crate::forms::extended::id as extended;
use crate::forms::files::id as files;
use crate::forms::general::id as general;
use crate::forms::monitor::id as monitor;
use crate::forms::remote_commands::id as remote_cmds;
use crate::forms::settings::id as settings;
use crate::forms::sounds::id as sounds;
use crate::forms::texts::id as texts;
use crate::sound_scheme::{self, SchemeSound};
use std::collections::BTreeMap;

/// The console font sizes of the font box, in percent.
pub const FONT_PERCENTS: [u32; 7] = [75, 100, 125, 150, 200, 250, 300];

/// The pages the logic refers to: their places in `forms::settings::PAGES`, the one table
/// of the dialog's pages and tabs (a test there keeps these numbers in step with it).
pub const PAGE_GENERAL: usize = 0;
pub const PAGE_DEVICES: usize = 1;
pub const PAGE_DISPLAY: usize = 3;
pub const PAGE_MONITOR: usize = 4;
pub const PAGE_TEXTS: usize = 5;
pub const PAGE_REMOTE: usize = 6;
pub const PAGE_SOUNDS: usize = 7;

/// The items of the box for incoming connects, in the order of their index.
fn incoming_items() -> [&'static str; 3] {
    use i18n::my_calls as M;
    [
        M::INCOMING_CONNECT_ACCEPT.text(),
        M::INCOMING_CONNECT_IGNORE.text(),
        M::INCOMING_CONNECT_BUSY.text(),
    ]
}

/// The names of the text kinds, in the order of their ids.
pub fn text_kind_names() -> Vec<String> {
    use i18n::text_names as T;
    let mut names: Vec<String> = [T::TEN_GREETING, T::TEN_END, T::TEN_INFO, T::TEN_NEWS]
        .iter()
        .map(|n| n.text().to_string())
        .collect();
    // te_1..te_0: `TEN_N` with n and n % 10
    names.extend((1..=10).map(|n| i18n::tr!(T::TEN_N, n, n % 10)));
    names
}

/// The colour buttons of the display page and their settings.
fn color_fields(c: &mut config::Colors) -> [(&'static str, &mut Color); 13] {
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

/// A colour of the settings as drawn; system colours resolved by `widgets::color::system`.
pub fn rgb(c: Color) -> Rgb {
    match c {
        Color::Rgb(r, g, b) => Rgb::new(r, g, b),
        Color::System(n) => widgets::color::system(n as usize),
    }
}

/// A drawn colour as a colour of the settings.
pub fn setting_color(c: Rgb) -> Color {
    Color::Rgb(c.r(), c.g(), c.b())
}

/// Runs of SSIDs as "a..b", the others separated by ", ".
pub fn ssids_text(ssids: &[u8]) -> String {
    let mut s = String::new();
    let mut run = false;
    for (i, &n) in ssids.iter().enumerate() {
        let next = ssids.get(i + 1).copied();
        if next.is_some_and(|m| n as u16 + 1 == m as u16) {
            if !run {
                run = true;
                s.push_str(&format!("{n}.."));
            }
        } else {
            run = false;
            s.push_str(&n.to_string());
            if next.is_some() {
                s.push_str(", ");
            }
        }
    }
    s
}

/// The number of an edit with an up-down button: its text if a number, limited to the range
/// of the button.
fn number(form: &Control, edit: &str, updown: &str) -> Option<u32> {
    let Kind::UpDown(ud) = &form.find(updown)?.kind else {
        return None;
    };
    let (min, max) = (ud.min, ud.max);
    let n = text(form, edit).and_then(|t| t.trim().parse::<i64>().ok()).unwrap_or(min);
    Some(n.clamp(min, max) as u32)
}

fn set_number(form: &mut Control, edit: &str, updown: &str, n: u32) {
    if let Some(Kind::UpDown(ud)) = form.find_mut(updown).map(|c| &mut c.kind) {
        ud.position = n as i64;
    }
    set_text(form, edit, &n.to_string());
}

/// The tab of page `index` of the dialog; the form itself if it has no such page (a form
/// with the pages' controls only).
fn page_mut(form: &mut Control, index: usize) -> &mut Control {
    let has = form.find(settings::PAGES).is_some_and(|pc| pc.children.len() > index);
    if has { &mut form.find_mut(settings::PAGES).expect("checked").children[index] } else { form }
}

/// How the program opens a dialog: the form of a unit, and the fonts.
pub struct Loader<'a> {
    pub fonts: &'a Fonts,
    pub load: &'a dyn Fn(&str) -> Option<Control>,
}

/// What the dialog wants after an event.
// One reply per event, never stored in bulk: the size of `Show` does not matter.
#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
pub enum Reply {
    /// Not an event the dialog reacts to.
    Ignored,
    Done,
    /// Show this dialog modally (its end comes to `modal_closed`).
    Show(Control),
    /// Play this sound file.
    PlayWav(String),
    /// Choose a folder for the edit `edit` (with `title`, starting at the edit's text), then put
    /// it into the edit.
    PickFolder {
        edit: &'static str,
        title: String,
    },
    /// Choose a wave file for the wave edit of the sounds page.
    PickWav,
    /// Choose a sound scheme and hand it to `scheme_loaded`.
    LoadScheme,
    /// Choose a file and save `scheme_sounds` to it.
    SaveScheme,
}

/// The dialog of a page that is open, with what it is about.
#[derive(Clone, Debug)]
enum Pending {
    Device(DeviceModal),
    /// The own call of this row, None for a new one.
    Callsign(Option<usize>),
    /// The colour of this colour button.
    Color(String),
}

/// One event of the sounds page.
#[derive(Clone, Debug, Default)]
struct SoundEntry {
    loaded: bool,
    signal_checked: bool,
    signal: Signal,
    wav: String,
    announcement_checked: bool,
    announcement: Announcement,
}

/// The settings key of a sound event.
pub fn sound_key(e: SoundEvent) -> &'static str {
    config::SOUND_EVENTS.iter().find(|(id, _)| *id == e.id()).map(|(_, n)| *n).unwrap_or("")
}

/// The sample lines of the display page: colour and text. The first and the last line are
/// translated texts, put in where the lines are shown.
const OUTPUT_EXAMPLE: [(u8, &str); 13] = [
    (15, "DG1FAZ: Verbunden mit DB0FT\n"),
    (10, "RMNC/FlexNet V3.3h Digi Grosser Feldberg/Taunus JO40FF\n"),
    (10, "(A)ktuell (I)nfo (M)ailbox (H)elp\n"),
    (10, "=>"),
    (1, "links\n"),
    (10, "DB0AIS  0-15    3/4   P6\n"),
    (10, "=>"),
    (1, "quit\n"),
    (10, "73!\n"),
    (15, "DG1FAZ: Getrennt von DB0FT\n"),
    (15, ""),
    (15, ""),
    (15, ""),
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

/// Binary data in the monitor sample, as its bytes.
const BINARY_EXAMPLE: &[u8] = b"\xc7\xc3f\x03\xa8\x8eXP\x01\x89\xa3f\x8f\x02\xbd\x9152z\x9e\x04c)\xad\xa9\xefl\xdc\xb8q\xd3\xc6\x8d\x9f\xee)\xbb\x04x\\\xfa\xf6\xe2ER#\xa5\xa5\xfd\xc3f\x03\xa8\x8eXP";

/// The font of consoles and input lines at `percent`: "Paxon" 8×12 scaled,
/// for 75 % "Paxon Small" 8×9, where scaling would lose rows.
pub fn console_font(percent: i64) -> (&'static str, i64) {
    let percent = if (50..=400).contains(&percent) { percent } else { 100 };
    if percent == 75 { ("Paxon Small", -9) } else { ("Paxon", -((12 * percent + 50) / 100)) }
}

/// The console of a sample: `segments` written into its buffer, the font at `percent`.
fn fill_console(
    c: &mut Control,
    segments: &[(u8, String)],
    percent: u32,
    palette: &[(usize, Rgb)],
    bg: Rgb,
) {
    let lines = segments.iter().filter(|(_, t)| t.ends_with('\n')).count();
    let mut buf = widgets::console::Buffer::new(200, lines + 1);
    for &(i, colour) in palette {
        buf.palette[i] = colour;
    }
    for (colour, t) in segments {
        buf.text_color = *colour;
        buf.write(&t.replace('\n', "\r\n"));
    }
    let (font, height) = console_font(percent as i64);
    c.font.name = font.into();
    c.font.height = height as i32;
    c.color = bg;
    c.console = Some(buf);
}

/// What the dialog keeps while it is open.
#[derive(Clone, Debug)]
pub struct SettingsDialog {
    my_calls: Vec<MyCall>,
    /// The language of the program when the dialog was opened: a greeting or end that is
    /// not set is shown, and told from one typed in, as the program's text in it.
    language: i18n::Language,
    texts: Vec<String>,
    /// The text shown in the memo.
    text_index: Option<usize>,
    devices: DevicePage,
    pending: Option<(String, Pending)>,
    /// The custom colours of the colour dialog (\Colors\Custom), kept when it closes with OK.
    pub custom_colors: Vec<Color>,
    /// The custom colour selected in the open colour dialog.
    color_slot: Option<usize>,
    /// The next custom colour that "Hinzufügen" fills without a selected one.
    color_next: usize,
    /// The monitor colours of the settings (the monitor page's sample uses those).
    monitor_colors: config::Colors,
    sounds: Vec<SoundEntry>,
    sound_index: Option<usize>,
    /// The sounds of the settings.
    stored_sounds: std::collections::BTreeMap<String, Sound>,
    /// The pages shown so far; only those apply.
    visited: std::collections::BTreeSet<usize>,
}

impl SettingsDialog {
    pub fn new(c: &Config, devices: DeviceContext) -> SettingsDialog {
        Self::with_language(c, devices, i18n::language())
    }

    /// [`SettingsDialog::new`] with the program's texts in `language`.
    pub fn with_language(
        c: &Config,
        devices: DeviceContext,
        language: i18n::Language,
    ) -> SettingsDialog {
        // a greeting or end that is not set shows the program's, in its language
        let texts = (0..config::Texts::COUNT)
            .map(|kind| crate::ext::settings_text(&c.texts, kind as u8, language))
            .collect();
        SettingsDialog {
            my_calls: c.my_calls.clone(),
            language,
            texts,
            text_index: None,
            devices: DevicePage::new(&c.devices, devices),
            pending: None,
            custom_colors: c.display.custom_colors.clone(),
            color_slot: None,
            color_next: 0,
            monitor_colors: c.display.colors.clone(),
            sounds: vec![SoundEntry::default(); SoundEvent::ALL.len()],
            sound_index: None,
            stored_sounds: c.sounds.clone(),
            visited: Default::default(),
        }
    }

    /// Notes the page shown now.
    fn note_page(&mut self, form: &Control) {
        if let Some(pc) = form.find(settings::PAGES) {
            self.visited.insert(pc.active_page().unwrap_or(0));
        }
    }

    /// Another page was chosen (`change` of the pages). Shown for the first time, it gives
    /// the control to focus: its first tab stop (Delphi built a page when it was first shown
    /// and focused its first control then).
    pub fn page_change(&mut self, form: &mut Control) -> Option<String> {
        let pc = form.find(settings::PAGES)?;
        let i = pc.active_page().unwrap_or(0);
        let page = pc.children.get(i).map(|p| p.name.clone());
        let first = !self.visited.contains(&i);
        self.change(form, settings::PAGES);
        page.filter(|_| first).and_then(|p| crate::dialogs::first_tab_stop(form, &p))
    }

    /// The device page's state (for the program after applying).
    pub fn devices(&self) -> &DevicePage {
        &self.devices
    }

    /// Puts the settings into the pages.
    pub fn fill(&mut self, form: &mut Control, c: &Config) {
        // General
        if let Some(lv) = form.find_mut(general::CALLSIGNS) {
            lv.list.rows = self
                .my_calls
                .iter()
                .map(|m| Row::new([m.call.clone(), ssids_text(&m.ssids)]))
                .collect();
        }
        let incoming = match c.general.incoming_connects {
            IncomingConnect::Accept => 0,
            IncomingConnect::Ignore => 1,
            IncomingConnect::Busy => 2,
        };
        set_items(form, general::INCOMING, &incoming_items(), Some(incoming));
        set_number(form, general::CHANNELS, general::CHANNELS_UPDOWN, c.general.channels);
        set_checked(form, general::LOCAL_ECHO, c.general.local_echo);
        set_number(form, general::LINES, general::LINES_UPDOWN, c.general.console_rows);
        for name in [general::CHANNELS, general::LINES] {
            if let Some(Kind::Edit(e)) = form.find_mut(name).map(|c| &mut c.kind) {
                e.numbers_only = true;
            }
        }
        // Devices
        self.devices.fill(page_mut(form, PAGE_DEVICES));
        self.note_page(form);
        // Files: the folders in effect, the defaults included
        let folders = crate::ext::Folders::new(&c.files, None);
        set_text(
            form,
            files::RECEIVE_FOLDER,
            folders.reception.to_string_lossy().trim_end_matches(['\\', '/']),
        );
        set_text(
            form,
            files::REMOTE_FOLDER,
            folders.remote.to_string_lossy().trim_end_matches(['\\', '/']),
        );
        // Display: the configured size, 100 % until it comes
        let names: Vec<String> = FONT_PERCENTS.iter().map(|p| format!("{p} %")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let font = FONT_PERCENTS
            .iter()
            .position(|&p| p == c.display.font_percent)
            .or_else(|| FONT_PERCENTS.iter().position(|&p| p == 100));
        set_items(form, display::FONT_SIZE, &names, font);
        let mut colors = c.display.colors.clone();
        self.show_colors(form, &mut colors, |_| true);
        self.display_example(form);
        // Monitor
        let m = &c.monitor;
        for (name, on) in [
            (monitor::STATUS, m.status),
            (monitor::INFORMATION, m.information),
            (monitor::INFORMATION_CONTENT, m.information_content),
            (monitor::INFORMATION_BINARY, m.information_binary),
            (monitor::UNPROTO, m.unproto),
            (monitor::LOCAL, m.local),
            (monitor::PORT_NUMBER, m.port),
        ] {
            set_checked(form, name, on);
        }
        self.monitor_information_click(form);
        // Texts
        let kinds = text_kind_names();
        let kinds: Vec<&str> = kinds.iter().map(String::as_str).collect();
        set_items(form, texts::TEXT_KIND, &kinds, Some(0));
        self.text_index = None;
        self.text_kind_change(form);
        // Remote commands
        if let Some(lv) = form.find_mut(remote_cmds::COMMANDS) {
            if let Kind::ListView(v) = &mut lv.kind {
                v.allow_grayed = false;
            }
            lv.list.rows = services::remote::command_list()
                .into_iter()
                .map(|name| {
                    let cmd = services::remote::find(&name);
                    let help = cmd.map(|c| c.help()).unwrap_or("");
                    let key = name.to_lowercase();
                    let on = c
                        .remote_commands
                        .get(&key)
                        .copied()
                        .or_else(|| cmd.map(|c| c.def().default_enabled))
                        .unwrap_or(false);
                    let mut row = Row::new([name, help.to_string()]);
                    row.state = u8::from(on);
                    row
                })
                .collect();
        }
        // Sounds
        self.sounds_init(form);
        // Extended
        let e = &c.extended;
        set_checked(form, extended::PGP_COLLECT_KEYS, e.pgp.collect_public_keys);
        set_checked(form, extended::PGP_SIMPLE_OUTPUT, !e.pgp.detailed_output);
        set_checked(form, extended::SEND_SID, e.sid.send);
        set_checked(form, extended::HIDE_SENT_SID, e.sid.hide_sent);
        set_checked(form, extended::HIDE_RECEIVED_SID, e.sid.hide_received);
        set_checked(form, extended::HIGH_COLOR, e.high_color);
        Self::sid_enabled(form);
    }

    /// The colours of the buttons whose name passes `which`.
    fn show_colors(
        &self,
        form: &mut Control,
        colors: &mut config::Colors,
        which: impl Fn(&str) -> bool,
    ) {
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
    fn display_example(&self, form: &mut Control) {
        let percent = selected(form, display::FONT_SIZE)
            .and_then(|i| FONT_PERCENTS.get(i).copied())
            .unwrap_or(100);
        let page = page_mut(form, PAGE_DISPLAY);
        let button = |name: &str| page.find(name).map(|b| b.color).unwrap_or(Rgb::new(0, 0, 0));
        let tab =
            page.find(display::COLOR_PAGES).map(|pc| pc.active_page().unwrap_or(0)).unwrap_or(0);
        #[allow(clippy::type_complexity)]
        let (lines, palette, bg): (Vec<(u8, String)>, Vec<(usize, Rgb)>, Rgb) = match tab {
            1 => (
                INPUT_EXAMPLE.iter().map(|&(c, t)| (c, t.to_string())).collect(),
                vec![(15, button(display::INPUT_NEW)), (2, button(display::INPUT_SENT))],
                button(display::INPUT_BACKGROUND),
            ),
            2 => (
                MONITOR_EXAMPLE.iter().map(|&(c, t)| (c, t.to_string())).collect(),
                vec![
                    (10, button(display::MONITOR_HEADER_RECEIVED)),
                    (1, button(display::MONITOR_HEADER_SENT)),
                    (5, button(display::MONITOR_DATA)),
                    (6, button(display::MONITOR_LOCAL)),
                ],
                button(display::MONITOR_BACKGROUND),
            ),
            _ => (
                OUTPUT_EXAMPLE
                    .iter()
                    .filter(|(_, t)| !t.is_empty())
                    .map(|&(c, t)| {
                        // the status lines, translated
                        let t = match t {
                            "DG1FAZ: Verbunden mit DB0FT\n" => {
                                format!("{}\n", i18n::display::EXAMPLE_CONNECTED_TO.text())
                            }
                            "DG1FAZ: Getrennt von DB0FT\n" => {
                                format!("{}\n", i18n::display::EXAMPLE_DISCONNECTED_FROM.text())
                            }
                            t => t.to_string(),
                        };
                        (c, t)
                    })
                    .collect(),
                vec![
                    (10, button(display::OUTPUT_RECEIVED)),
                    (1, button(display::OUTPUT_SENT)),
                    (15, button(display::OUTPUT_STATUS)),
                    (8, button(display::OUTPUT_LOCAL)),
                ],
                button(display::OUTPUT_BACKGROUND),
            ),
        };
        if let Some(c) = page.find_mut(display::EXAMPLE) {
            fill_console(c, &lines, percent, &palette, bg);
            // the connect and disconnect images before the status lines
            if tab == 0
                && let Some(buf) = c.console.as_mut()
            {
                let connected = i18n::display::EXAMPLE_CONNECTED_TO.text();
                let disconnected = i18n::display::EXAMPLE_DISCONNECTED_FROM.text();
                for y in 0..buf.rows {
                    let line = buf.line(y);
                    let image = if line == connected {
                        paxcore::GUTTER_CONNECTED
                    } else if line == disconnected {
                        paxcore::GUTTER_DISCONNECTED
                    } else {
                        continue;
                    };
                    buf.set_gutter_image(y as i32, image);
                }
            }
        }
    }

    /// The monitor sample as the switches make it look.
    fn monitor_example(&self, form: &mut Control) {
        let on = |n: &str| checked(form, n).unwrap_or(false);
        let port = if on(monitor::PORT_NUMBER) { "001: " } else { "" };
        let mut s: Vec<(u8, String)> = Vec::new();
        let mut w = |c: u8, t: String| s.push((c, t + "\n"));
        if on(monitor::LOCAL) {
            w(6, "[TNC COM2 38400: Init]".into());
            w(6, "  T15: ok".into());
        }
        if on(monitor::STATUS) {
            w(1, format!("[{port}DG1FAZ-1 > DB0DAR v DB0FT SABM+]"));
            w(10, format!("[{port}DB0DAR > DG1FAZ-1 v DB0FT* UA-]"));
        }
        let info = on(monitor::INFORMATION);
        let content = on(monitor::INFORMATION_CONTENT);
        if info {
            w(10, format!("[{port}DB0DAR > DG1FAZ-1 v DB0FT* I00^]"));
            if content {
                w(5, "RMNC/FlexNet V3.3h * Digipeater Technische Hochschule Darmstadt".into());
            }
        }
        if on(monitor::UNPROTO) {
            w(1, format!("[{port}DB0ZDF-8 > MAILS UI^]"));
            w(5, "DG1FAZ".into());
        }
        if on(monitor::STATUS) {
            w(1, format!("[{port}DG1FAZ-1 > DB0DAR v DB0FT RR1-]"));
        }
        if info {
            if content {
                if on(monitor::INFORMATION_BINARY) {
                    w(1, format!("[{port}DB0ZDF-8 > DG1FAZ v DB0FT* I51^]"));
                    w(5, BINARY_EXAMPLE.iter().map(|&b| b as char).collect());
                } else {
                    w(1, format!("[{port}DB0ZDF-8 > DG1FAZ v DB0FT* I51^ BIN230]"));
                }
            } else {
                w(1, format!("[{port}DB0ZDF-8 > DG1FAZ v DB0FT* I51^]"));
            }
        }
        let m = &self.monitor_colors;
        let palette = [
            (1, rgb(m.monitor_header_sent)),
            (5, rgb(m.monitor_data)),
            (6, rgb(m.monitor_local)),
            (10, rgb(m.monitor_header_received)),
        ];
        let bg = rgb(m.monitor_background);
        if let Some(c) = page_mut(form, PAGE_MONITOR).find_mut(monitor::EXAMPLE) {
            fill_console(c, &s, 75, &palette, bg);
        }
    }

    /// The information switch: enables the switches below it.
    fn monitor_information_click(&self, form: &mut Control) {
        let info = checked(form, monitor::INFORMATION).unwrap_or(false);
        let content = checked(form, monitor::INFORMATION_CONTENT).unwrap_or(false);
        set_enabled(form, monitor::INFORMATION_CONTENT, info);
        set_enabled(form, monitor::INFORMATION_BINARY, info && content);
        self.monitor_example(form);
    }

    /// The information content switch: enables the binary switch.
    fn monitor_content_click(&self, form: &mut Control) {
        let content = checked(form, monitor::INFORMATION_CONTENT).unwrap_or(false);
        set_enabled(form, monitor::INFORMATION_BINARY, content);
        self.monitor_example(form);
    }

    /// Hiding the sent SID only applies while the SID is sent.
    fn sid_enabled(form: &mut Control) {
        let send = checked(form, extended::SEND_SID).unwrap_or(false);
        set_enabled(form, extended::HIDE_SENT_SID, send);
    }

    /// Keeps the text in the memo.
    fn save_current_text(&mut self, form: &Control) {
        if let Some(i) = self.text_index
            && let Some(t) = text(form, texts::TEXT)
        {
            self.texts[i] = t.replace("\r\n", "\n").replace('\r', "\n");
        }
    }

    /// Another text kind: keeps the old text, shows the new one.
    fn text_kind_change(&mut self, form: &mut Control) {
        self.save_current_text(form);
        self.text_index = selected(form, texts::TEXT_KIND).filter(|&i| i < self.texts.len());
        if let Some(i) = self.text_index {
            let t = self.texts[i].clone();
            set_text(form, texts::TEXT, &t);
        }
    }

    // ---------------------------------------------------------------------------------------
    // Sounds

    /// The global setting of the event.
    fn stored_sound(&self, i: usize) -> Sound {
        self.stored_sounds.get(sound_key(SoundEvent::ALL[i])).cloned().unwrap_or_default()
    }

    fn sounds_init(&mut self, form: &mut Control) {
        if form.find(sounds::EVENT).is_none() {
            return;
        }
        set_visible(form, sounds::OWN_SOUND, false);
        set_visible(form, sounds::OWN_ANNOUNCEMENT, false);
        let names: Vec<&str> = SoundEvent::ALL.iter().map(|e| e.info().name).collect();
        set_items(form, sounds::EVENT, &names, Some(0));
        self.sound_index = None;
        self.event_change(form);
    }

    /// Keeps the sound shown for the current event.
    fn save_sound(&mut self, form: &Control) {
        if let Some(e) = self.sound_index.and_then(|i| self.sounds.get_mut(i))
            && e.signal_checked
        {
            e.signal = if checked(form, sounds::SOUND_PC_SPEAKER).unwrap_or(false) {
                Signal::PcSpeaker
            } else if checked(form, sounds::SOUND_WAVE).unwrap_or(false) {
                Signal::Wave
            } else {
                Signal::Silence
            };
            e.wav = text(form, sounds::WAVE_FILE).unwrap_or_default();
        }
    }

    /// Keeps the announcement shown for the current event.
    fn save_announcement(&mut self, form: &Control) {
        if let Some(e) = self.sound_index.and_then(|i| self.sounds.get_mut(i))
            && e.announcement_checked
        {
            e.announcement = if checked(form, sounds::ANNOUNCEMENT_VOICE).unwrap_or(false) {
                Announcement::Voice
            } else if checked(form, sounds::ANNOUNCEMENT_TELEGRAPHY).unwrap_or(false) {
                Announcement::Cw
            } else {
                Announcement::Silence
            };
        }
    }

    /// Loads an entry from the settings if not loaded yet.
    fn load_sound(&mut self, i: usize) {
        if !self.sounds[i].loaded {
            let s = self.stored_sound(i);
            let e = &mut self.sounds[i];
            e.signal = s.signal;
            e.wav = s.wav_file;
            e.announcement = s.announcement;
            e.signal_checked = e.signal != Signal::Undefined;
            e.announcement_checked = e.announcement != Announcement::Undefined;
            e.loaded = true;
        }
    }

    /// A sound scheme was read: an event the scheme has
    /// takes its sound, the others become silent. The announcements stay (a scheme has none).
    pub fn scheme_loaded(&mut self, form: &mut Control, scheme: &BTreeMap<u8, SchemeSound>) {
        // what the page shows for the current event is kept first
        self.event_change(form);
        for i in 0..self.sounds.len() {
            self.load_sound(i);
            let e = &mut self.sounds[i];
            sound_scheme::apply(
                &mut e.signal_checked,
                &mut e.signal,
                &mut e.wav,
                scheme.get(&SoundEvent::ALL[i].id()),
            );
        }
        self.sound_index = None;
        self.event_change(form);
    }

    /// The sounds to save as a scheme, every event in the settings.
    pub fn scheme_sounds(&mut self, form: &mut Control) -> Vec<(u8, SchemeSound)> {
        self.event_change(form);
        (0..self.sounds.len())
            .map(|i| {
                self.load_sound(i);
                let e = &self.sounds[i];
                (SoundEvent::ALL[i].id(), SchemeSound { signal: e.signal, wav_file: e.wav.clone() })
            })
            .collect()
    }

    /// Another event: keeps the old one's sound, shows the new one's.
    fn event_change(&mut self, form: &mut Control) {
        self.save_sound(form);
        self.save_announcement(form);
        self.sound_index = selected(form, sounds::EVENT).filter(|&i| i < self.sounds.len());
        let Some(i) = self.sound_index else {
            return;
        };
        self.load_sound(i);
        set_checked(form, sounds::OWN_SOUND, true);
        self.sound_check_click(form);
        let possible = SoundEvent::ALL[i].info().announcement_possible;
        set_enabled(form, sounds::OWN_ANNOUNCEMENT, possible);
        set_checked(form, sounds::OWN_ANNOUNCEMENT, possible);
        self.announcement_check_click(form);
    }

    pub fn show_signal(form: &mut Control, s: Signal, wav: &str) {
        set_checked(form, sounds::SOUND_PC_SPEAKER, s == Signal::PcSpeaker);
        set_checked(form, sounds::SOUND_WAVE, s == Signal::Wave);
        set_checked(form, sounds::SOUND_NONE, !matches!(s, Signal::PcSpeaker | Signal::Wave));
        set_text(form, sounds::WAVE_FILE, wav);
    }

    pub fn show_announcement(form: &mut Control, a: Announcement) {
        set_checked(form, sounds::ANNOUNCEMENT_VOICE, a == Announcement::Voice);
        set_checked(form, sounds::ANNOUNCEMENT_TELEGRAPHY, a == Announcement::Cw);
        set_checked(
            form,
            sounds::ANNOUNCEMENT_NONE,
            !matches!(a, Announcement::Voice | Announcement::Cw),
        );
    }

    /// The event's own sound switched: its sound or the global one.
    fn sound_check_click(&mut self, form: &mut Control) {
        let b = checked(form, sounds::OWN_SOUND).unwrap_or(false);
        for r in [sounds::SOUND_NONE, sounds::SOUND_PC_SPEAKER, sounds::SOUND_WAVE] {
            set_enabled(form, r, b);
        }
        if let Some(i) = self.sound_index {
            if b {
                if self.sounds[i].signal == Signal::Undefined {
                    let s = self.stored_sound(i);
                    self.sounds[i].signal = s.signal;
                    self.sounds[i].wav = s.wav_file;
                }
                let e = &self.sounds[i];
                Self::show_signal(form, e.signal, &e.wav.clone());
            } else {
                self.save_sound(form);
                let s = self.stored_sound(i);
                Self::show_signal(form, s.signal, &s.wav_file);
            }
            self.sounds[i].signal_checked = b;
        }
        Self::sound_radio_click(form);
    }

    /// The wave file controls are enabled for a wave sound only.
    pub fn sound_radio_click(form: &mut Control) {
        let wave = form.find(sounds::SOUND_WAVE).is_some_and(|c| c.enabled && c.checked());
        for c in [sounds::WAVE_FILE, sounds::WAVE_PLAY, sounds::WAVE_BROWSE] {
            set_enabled(form, c, wave);
        }
        if let Some(e) = form.find_mut(sounds::WAVE_FILE) {
            e.color = if wave { widgets::color::WINDOW } else { widgets::color::BTN_FACE };
        }
    }

    /// The event's own announcement switched; of the announcements only "none" is offered.
    fn announcement_check_click(&mut self, form: &mut Control) {
        let b = form.find(sounds::OWN_ANNOUNCEMENT).is_some_and(|c| c.enabled && c.checked());
        set_enabled(form, sounds::ANNOUNCEMENT_NONE, b);
        set_enabled(form, sounds::ANNOUNCEMENT_VOICE, false);
        set_enabled(form, sounds::ANNOUNCEMENT_TELEGRAPHY, false);
        if let Some(i) = self.sound_index {
            if b {
                if self.sounds[i].announcement == Announcement::Undefined {
                    self.sounds[i].announcement = self.stored_sound(i).announcement;
                }
                Self::show_announcement(form, self.sounds[i].announcement);
            } else {
                self.save_announcement(form);
                Self::show_announcement(form, self.stored_sound(i).announcement);
            }
            self.sounds[i].announcement_checked = b;
        }
    }

    /// Every event looked at is stored, undefined as silence.
    fn sounds_save(&mut self, form: &mut Control, c: &mut Config) {
        if form.find(sounds::EVENT).is_none() {
            return;
        }
        // keeps what the page shows for the current event (`EventComboBoxChange (nil)`)
        self.event_change(form);
        for (i, e) in self.sounds.iter().enumerate() {
            if !e.loaded {
                continue;
            }
            let signal = if e.signal == Signal::Undefined { Signal::Silence } else { e.signal };
            let announcement = if e.announcement == Announcement::Undefined {
                Announcement::Silence
            } else {
                e.announcement
            };
            c.sounds.insert(
                sound_key(SoundEvent::ALL[i]).to_string(),
                Sound { signal, wav_file: e.wav.clone(), announcement },
            );
        }
        self.stored_sounds = c.sounds.clone();
    }

    // ---------------------------------------------------------------------------------------
    // Events

    /// A control changed; true if the dialog reacted.
    pub fn change(&mut self, form: &mut Control, name: &str) -> bool {
        match name {
            texts::TEXT_KIND => self.text_kind_change(form),
            sounds::EVENT => self.event_change(form),
            // the pages, the display page's colours (its own tab control) and the font size
            settings::PAGES | display::COLOR_PAGES | display::FONT_SIZE => {
                self.note_page(form);
                self.display_example(form)
            }
            _ => return false,
        }
        true
    }

    /// A control was double-clicked.
    pub fn double_click(&mut self, form: &mut Control, name: &str, loader: &Loader) -> Reply {
        match name {
            crate::device_page::LIST => self.click(form, dev::PROPERTIES, loader),
            general::CALLSIGNS => self.click(form, general::EDIT_CALLSIGN, loader),
            _ => Reply::Ignored,
        }
    }

    fn open(&mut self, pending: Pending, dialog: Control) -> Reply {
        self.pending = Some((dialog.name.clone(), pending));
        Reply::Show(dialog)
    }

    fn open_device(&mut self, d: Option<(DeviceModal, Control)>) -> Reply {
        match d {
            Some((m, dialog)) => self.open(Pending::Device(m), dialog),
            None => Reply::Done,
        }
    }

    /// A control was clicked.
    pub fn click(&mut self, form: &mut Control, name: &str, loader: &Loader) -> Reply {
        let mut defaults = config::Colors::default();
        // a button of the device page: the page is shown
        if matches!(name, dev::ADD | dev::REMOVE | dev::PROPERTIES | dev::UP | dev::DOWN) {
            self.visited.insert(PAGE_DEVICES);
        }
        match name {
            // General
            general::REMOVE_CALLSIGN => {
                let Some(lv) = form.find_mut(general::CALLSIGNS) else {
                    return Reply::Ignored;
                };
                if let Some(i) = lists::selected_row(&lv.list) {
                    lv.list.rows.remove(i);
                    self.my_calls.remove(i);
                    lists::select_row(&mut lv.list, None);
                }
            }
            general::ADD_CALLSIGN | general::EDIT_CALLSIGN => {
                let row = if name == general::ADD_CALLSIGN {
                    None
                } else {
                    match form.find(general::CALLSIGNS).and_then(|lv| lists::selected_row(&lv.list))
                    {
                        Some(i) if i < self.my_calls.len() => Some(i),
                        _ => return Reply::Done,
                    }
                };
                let call = match row {
                    Some(i) => self.my_calls[i].clone(),
                    None => MyCall { call: String::new(), ssids: vec![0] },
                };
                let Some(mut dialog) = (loader.load)(callsign::FORM) else {
                    return Reply::Done;
                };
                dialogs::callsign_fill(&mut dialog, &call);
                return self.open(Pending::Callsign(row), dialog);
            }
            // Devices
            dev::ADD => {
                let d = self.devices.add_clicked(loader.load, loader.fonts);
                return self.open_device(d);
            }
            dev::REMOVE => {
                let d = self.devices.remove_clicked(
                    page_mut(form, PAGE_DEVICES),
                    loader.load,
                    loader.fonts,
                );
                return self.open_device(d);
            }
            dev::PROPERTIES => {
                let d = self.devices.properties_clicked(page_mut(form, PAGE_DEVICES), loader.load);
                return self.open_device(d);
            }
            dev::UP => self.devices.move_selected(page_mut(form, PAGE_DEVICES), true),
            dev::DOWN => self.devices.move_selected(page_mut(form, PAGE_DEVICES), false),
            // Display
            display::OUTPUT_DEFAULTS => {
                self.show_colors(form, &mut defaults, |n| display::OUTPUT_COLORS.contains(&n));
                self.display_example(form);
            }
            display::INPUT_DEFAULTS => {
                self.show_colors(form, &mut defaults, |n| display::INPUT_COLORS.contains(&n));
                self.display_example(form);
            }
            display::MONITOR_DEFAULTS => {
                self.show_colors(form, &mut defaults, |n| display::MONITOR_COLORS.contains(&n));
                self.display_example(form);
            }
            n if display::OUTPUT_COLORS.contains(&n)
                || display::INPUT_COLORS.contains(&n)
                || display::MONITOR_COLORS.contains(&n) =>
            {
                let Some(b) = form.find(n) else {
                    return Reply::Ignored;
                };
                let custom = dialogs::custom_colors(&self.custom_colors);
                let dialog = dialogs::color_dialog(b.color, &custom, loader.fonts);
                self.color_slot = None;
                return self.open(Pending::Color(n.to_string()), dialog);
            }
            // Monitor
            monitor::INFORMATION => self.monitor_information_click(form),
            monitor::INFORMATION_CONTENT => self.monitor_content_click(form),
            monitor::UNPROTO
            | monitor::INFORMATION_BINARY
            | monitor::LOCAL
            | monitor::STATUS
            | monitor::PORT_NUMBER => self.monitor_example(form),
            // Sounds
            sounds::SOUND_NONE | sounds::SOUND_PC_SPEAKER | sounds::SOUND_WAVE => {
                Self::sound_radio_click(form)
            }
            sounds::OWN_SOUND => self.sound_check_click(form),
            sounds::OWN_ANNOUNCEMENT => self.announcement_check_click(form),
            sounds::WAVE_PLAY => {
                let t = text(form, sounds::WAVE_FILE).unwrap_or_default();
                return if t.is_empty() { Reply::Done } else { Reply::PlayWav(t) };
            }
            sounds::WAVE_BROWSE => return Reply::PickWav,
            sounds::SCHEME_LOAD => return Reply::LoadScheme,
            sounds::SCHEME_SAVE => return Reply::SaveScheme,
            // Files
            files::RECEIVE_BROWSE => {
                return Reply::PickFolder {
                    edit: files::RECEIVE_FOLDER,
                    title: i18n::tr!(i18n::files::FOLDER_FOR_DOWNLOADED_FILES).to_string(),
                };
            }
            files::REMOTE_BROWSE => {
                return Reply::PickFolder {
                    edit: files::REMOTE_FOLDER,
                    title: i18n::tr!(i18n::files::FOLDER_FOR_REMOTE_FILES).to_string(),
                };
            }
            // Extended
            extended::SEND_SID | extended::HIGH_COLOR => Self::sid_enabled(form),
            _ => return Reply::Ignored,
        }
        Reply::Done
    }

    /// Whether `form` is a dialog the settings opened and wait for.
    pub fn owns_modal(&self, form: &str) -> bool {
        self.pending.as_ref().is_some_and(|(n, _)| n.eq_ignore_ascii_case(form))
    }

    /// An event of an open dialog of the settings; `Some(result)` closes it.
    pub fn modal_event(&mut self, dialog: &mut Control, event: &Event) -> Option<DialogResult> {
        match (dialog.name.as_str(), event) {
            // a double click on a device kind adds it
            (add_dev::FORM, Event::DoubleClick(n)) if n == add_dev::KINDS => {
                return Some(DialogResult::Ok);
            }
            (callsign::FORM, Event::Change(n)) if n == callsign::CALL => {
                dialogs::callsign_edit_change(dialog)
            }
            (callsign::FORM, Event::Click(n)) => match n.as_str() {
                callsign::ALL => dialogs::callsign_all(dialog, true),
                callsign::NONE => dialogs::callsign_all(dialog, false),
                n if callsign::SSID_BOXES.contains(&n) => dialogs::callsign_check_ok(dialog),
                _ => {}
            },
            (COLOR_DIALOG, Event::Change(n))
                if [color_id::RED, color_id::GREEN, color_id::BLUE].contains(&n.as_str()) =>
            {
                dialogs::color_dialog_numbers_changed(dialog)
            }
            (COLOR_DIALOG, Event::Click(n)) => {
                if let Some(i) =
                    n.strip_prefix(color_id::CUSTOM_PREFIX).and_then(|i| i.parse().ok())
                {
                    self.color_slot = Some(i);
                }
                if n.starts_with(color_id::BASE_PREFIX) || n.starts_with(color_id::CUSTOM_PREFIX) {
                    if let Some(c) = dialog.find(n).map(|b| b.color) {
                        dialogs::color_dialog_show(dialog, c);
                    }
                } else if n == color_id::ADD_CUSTOM {
                    let slot = self.color_slot.unwrap_or_else(|| {
                        let s = self.color_next;
                        self.color_next = (s + 1) % dialogs::CUSTOM_COLORS;
                        s
                    });
                    let c = dialogs::color_dialog_color(dialog);
                    if let Some(b) = dialog.find_mut(&color_id::custom(slot)) {
                        b.color = c;
                    }
                }
            }
            _ => {}
        }
        None
    }

    /// A dialog of the settings has closed with `result`; `form` is the settings dialog.
    pub fn modal_closed(
        &mut self,
        form: &mut Control,
        dialog: &Control,
        result: DialogResult,
        loader: &Loader,
    ) -> Reply {
        let _ = loader;
        if !self.owns_modal(&dialog.name) {
            return Reply::Ignored;
        }
        let Some((_, pending)) = self.pending.take() else {
            return Reply::Ignored;
        };
        let ok = result == DialogResult::Ok;
        match pending {
            Pending::Device(m) => {
                let page = page_mut(form, PAGE_DEVICES);
                match m {
                    DeviceModal::Add(classes) => {
                        self.devices.add_closed(page, &classes, dialog, ok)
                    }
                    DeviceModal::Remove(i) => self.devices.remove_closed(page, i, result),
                    DeviceModal::Properties(i) => {
                        self.devices.properties_closed(page, i, dialog, ok)
                    }
                    DeviceModal::Message => {}
                }
            }
            Pending::Callsign(row) => {
                if ok {
                    let call = dialogs::callsign_read(dialog);
                    let cells = [call.call.clone(), ssids_text(&call.ssids)];
                    if let Some(lv) = form.find_mut(general::CALLSIGNS) {
                        match row {
                            Some(i) if i < self.my_calls.len() => {
                                self.my_calls[i] = call;
                                if let Some(r) = lv.list.rows.get_mut(i) {
                                    r.cells = cells.to_vec();
                                }
                            }
                            _ => {
                                self.my_calls.push(call);
                                lv.list.rows.push(Row::new(cells));
                                let n = lv.list.rows.len();
                                lists::select_row(&mut lv.list, Some(n - 1));
                            }
                        }
                    }
                }
            }
            Pending::Color(button) => {
                if ok {
                    let c = dialogs::color_dialog_color(dialog);
                    if let Some(b) = form.find_mut(&button) {
                        b.color = c;
                    }
                    self.custom_colors = dialogs::color_dialog_custom(dialog);
                    self.display_example(form);
                }
            }
        }
        Reply::Done
    }

    /// A port's state changed while the dialog is open (the device page shows it).
    pub fn port_status(&mut self, form: &mut Control, port: u32, view: PortView) {
        self.devices.port_status(page_mut(form, PAGE_DEVICES), port, view);
    }

    /// The console rows entered, if they differ from the settings (the program asks before
    /// applying them).
    pub fn rows_changed(&self, form: &Control, c: &Config) -> Option<u32> {
        number(form, general::LINES, general::LINES_UPDOWN).filter(|&n| n != c.general.console_rows)
    }

    /// The new console rows were declined: the rows of the settings again.
    pub fn keep_rows(&self, form: &mut Control, c: &Config) {
        set_number(form, general::LINES, general::LINES_UPDOWN, c.general.console_rows);
    }

    /// Takes the settings as the dialog shows them. Returns what the device page asks of the
    /// core; `devices().ports()` then gives each device's port.
    pub fn apply(&mut self, form: &mut Control, c: &mut Config) -> Vec<DeviceOp> {
        // General
        if form.find(general::CALLSIGNS).is_some() {
            c.my_calls = self.my_calls.clone();
        }
        if let Some(i) = selected(form, general::INCOMING) {
            c.general.incoming_connects = match i {
                1 => IncomingConnect::Ignore,
                2 => IncomingConnect::Busy,
                _ => IncomingConnect::Accept,
            };
        }
        if let Some(n) = number(form, general::CHANNELS, general::CHANNELS_UPDOWN) {
            c.general.channels = n;
        }
        if let Some(on) = checked(form, general::LOCAL_ECHO) {
            c.general.local_echo = on;
        }
        if let Some(n) = number(form, general::LINES, general::LINES_UPDOWN) {
            c.general.console_rows = n;
            set_text(form, general::LINES, &n.to_string());
        }
        // Devices
        // (a device page never shown applies nothing: no device is started anew)
        let ops = if self.visited.contains(&PAGE_DEVICES)
            && page_mut(form, PAGE_DEVICES).find(crate::device_page::LIST).is_some()
        {
            let ops = self.devices.apply(page_mut(form, PAGE_DEVICES));
            c.devices = self.devices.devices();
            ops
        } else {
            Vec::new()
        };
        // Files: only an absolute folder or none (the default); else the old one stays and
        // the field shows it again. The defaults are shown; unchanged they stay "the
        // default" ("").
        let mut kept = Vec::new();
        let defaults = crate::ext::Folders::new(&config::Files::default(), None);
        let defaults = [defaults.reception, defaults.remote];
        for ((name, folder), default) in [
            (files::RECEIVE_FOLDER, &mut c.files.receive),
            (files::REMOTE_FOLDER, &mut c.files.remote),
        ]
        .into_iter()
        .zip(defaults)
        {
            if let Some(t) = text(form, name) {
                let t = t.trim();
                if t.trim_end_matches(['\\', '/'])
                    == default.to_string_lossy().trim_end_matches(['\\', '/'])
                {
                    *folder = String::new();
                } else if t.is_empty() || std::path::Path::new(t).is_absolute() {
                    *folder = t.to_string();
                } else {
                    let shown = if folder.is_empty() {
                        default.to_string_lossy().into_owned()
                    } else {
                        folder.clone()
                    };
                    kept.push((name, shown));
                }
            }
        }
        for (name, shown) in kept {
            set_text(form, name, shown.trim_end_matches(['\\', '/']));
        }
        // Display
        if let Some(i) = selected(form, display::FONT_SIZE)
            && let Some(&p) = FONT_PERCENTS.get(i)
        {
            c.display.font_percent = p;
        }
        for (name, color) in color_fields(&mut c.display.colors) {
            if let Some(b) = form.find(name) {
                // keep system colours that look the same
                if rgb(*color) != b.color {
                    *color = setting_color(b.color);
                }
            }
        }
        self.monitor_colors = c.display.colors.clone();
        // Monitor
        let m = &mut c.monitor;
        for (name, on) in [
            (monitor::STATUS, &mut m.status),
            (monitor::INFORMATION, &mut m.information),
            (monitor::INFORMATION_CONTENT, &mut m.information_content),
            (monitor::INFORMATION_BINARY, &mut m.information_binary),
            (monitor::UNPROTO, &mut m.unproto),
            (monitor::LOCAL, &mut m.local),
            (monitor::PORT_NUMBER, &mut m.port),
        ] {
            if let Some(v) = checked(form, name) {
                *on = v;
            }
        }
        // Texts
        if form.find(texts::TEXT).is_some() {
            self.save_current_text(form);
            // the program's own greeting or end is not kept as the user's: it stays the
            // program's, also in another language (the language is the one the texts were
            // shown in)
            let language = self.language;
            for (kind, t) in self.texts.iter().enumerate() {
                let own = crate::ext::default_text(kind as u8, language).as_ref() != Some(t);
                c.texts.set(kind, own.then(|| t.clone()));
            }
        }
        // Remote commands
        if let Some(lv) = form.find(remote_cmds::COMMANDS) {
            for r in &lv.list.rows {
                if let Some(name) = r.cells.first()
                    && r.state < 2
                {
                    c.remote_commands.insert(name.to_lowercase(), r.state == 1);
                }
            }
        }
        // Sounds
        self.sounds_save(form, c);
        // Extended
        let e = &mut c.extended;
        for (name, on, inverted) in [
            (extended::PGP_COLLECT_KEYS, &mut e.pgp.collect_public_keys, false),
            (extended::PGP_SIMPLE_OUTPUT, &mut e.pgp.detailed_output, true),
            (extended::SEND_SID, &mut e.sid.send, false),
            (extended::HIDE_SENT_SID, &mut e.sid.hide_sent, false),
            (extended::HIDE_RECEIVED_SID, &mut e.sid.hide_received, false),
            (extended::HIGH_COLOR, &mut e.high_color, false),
        ] {
            if let Some(v) = checked(form, name) {
                *on = v != inverted;
            }
        }
        ops
    }
}

/// The controls of the form `sub` go onto the page `tab`, 6 pixels in, the form sized to the
/// page less 12 by `less_h` pixels. Returns the page.
pub fn embed_form<'a>(
    form: &'a mut Control,
    tab: &str,
    mut sub: Control,
    less_h: i32,
    fonts: &Fonts,
) -> Option<&'a mut Control> {
    let page = form.find_mut(tab)?;
    sub.set_size(page.rect.w - 12, page.rect.h - less_h, fonts);
    for mut c in sub.children {
        c.rect.x += 6;
        c.rect.y += 6;
        page.children.push(c);
    }
    Some(page)
}

/// The controls of the texts form go onto the page `tab` (see [`embed_form`], 48 pixels less):
/// a taller memo in the console font, no check box for the default text.
pub fn embed_texts(form: &mut Control, tab: &str, texts: Control, fonts: &Fonts) -> bool {
    let Some(page) = embed_form(form, tab, texts, 48, fonts) else {
        return false;
    };
    if let Some(m) = page.find_mut(texts::TEXT) {
        m.rect.h += 18;
        m.font.name = "Paxon".into();
        m.font.height = -12;
    }
    if let Some(c) = page.find_mut(texts::DEFAULT_TEXT_FIRST) {
        c.visible = false;
    }
    page.layout(fonts);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn console_font_of_each_percentage() {
        let fonts: Vec<_> = [75, 100, 125, 150, 200, 250, 300].map(console_font).into();
        assert_eq!(
            fonts,
            [
                ("Paxon Small", -9),
                ("Paxon", -12),
                ("Paxon", -15),
                ("Paxon", -18),
                ("Paxon", -24),
                ("Paxon", -30),
                ("Paxon", -36)
            ]
        );
        assert_eq!(console_font(0), ("Paxon", -12));
    }

    #[test]
    fn text_kinds_from_the_resourcestrings() {
        let names = text_kind_names();
        assert_eq!(names.len(), 14);
        assert_eq!(names[0], "Begrüßung");
        assert_eq!(names[4], "Textbaustein 1 (Strg+1)");
        // `TEN_N` with 10 and 10 % 10
        assert_eq!(names[13], "Textbaustein 10 (Strg+0)");
    }

    /// The controls of the pages the dialog looks at.
    fn controls() -> Vec<(&'static str, Kind)> {
        use widgets::widget::{self as w, ComboStyle};
        let list = || {
            Kind::ComboBox(w::ComboBox { style: ComboStyle::DropDownList, ..Default::default() })
        };
        let updown = |min, max| Kind::UpDown(w::UpDown { min, max, ..Default::default() });
        let edit = || Kind::Edit(w::Edit::default());
        let check = || Kind::CheckBox(w::CheckBox::default());
        vec![
            (
                general::CALLSIGNS,
                Kind::ListView(w::ListView { report: true, ..Default::default() }),
            ),
            (general::INCOMING, list()),
            (general::CHANNELS_UPDOWN, updown(1, 40)),
            (general::CHANNELS, edit()),
            (general::LINES_UPDOWN, updown(500, 30000)),
            (general::LINES, edit()),
            (general::LOCAL_ECHO, check()),
            (files::RECEIVE_FOLDER, edit()),
            (files::REMOTE_FOLDER, edit()),
            (display::FONT_SIZE, list()),
            (display::OUTPUT_RECEIVED, Kind::ColorButton),
            (display::MONITOR_BACKGROUND, Kind::ColorButton),
            (monitor::STATUS, check()),
            (monitor::INFORMATION, check()),
            (monitor::INFORMATION_CONTENT, check()),
            (texts::TEXT_KIND, list()),
            (
                texts::TEXT,
                Kind::Edit(w::Edit { multiline: true, want_returns: true, ..Default::default() }),
            ),
            (extended::SEND_SID, check()),
            (extended::HIDE_SENT_SID, check()),
            (extended::PGP_SIMPLE_OUTPUT, check()),
            (general::REMOVE_CALLSIGN, Kind::Button(w::Button::default())),
        ]
    }

    fn form() -> Control {
        let window = Kind::Window(widgets::widget::Window::default());
        let mut form = Control::new(settings::FORM, window, widgets::Rect::new(0, 0, 400, 300));
        for (name, kind) in controls() {
            let c = form.new_child(name, kind, widgets::Rect::new(0, 0, 100, 21));
            form.children.push(c);
        }
        form.layout(&Fonts::new(None, &[]));
        form
    }

    fn config() -> Config {
        let mut c = Config {
            my_calls: vec![
                MyCall { call: "DG1FAZ".into(), ssids: vec![0, 1, 2, 3, 7] },
                MyCall { call: "DL0XYZ".into(), ssids: vec![5] },
            ],
            ..Config::default()
        };
        c.general.channels = 6;
        c.general.incoming_connects = IncomingConnect::Busy;
        c.display.font_percent = 150;
        c.files.receive = r"C:\Empfang\".into();
        c.texts.news = "Neu\nZweite Zeile\n".into();
        c.monitor.information = false;
        c
    }

    fn no_forms(_: &str) -> Option<Control> {
        None
    }

    #[test]
    fn ssids_as_in_delphi() {
        assert_eq!(ssids_text(&[0]), "0");
        assert_eq!(ssids_text(&[0, 1, 2, 3, 7]), "0..3, 7");
        assert_eq!(ssids_text(&[1, 3, 4, 9, 10]), "1, 3..4, 9..10");
    }

    #[test]
    fn dialog_shows_the_settings() {
        let c = config();
        let mut f = form();
        let mut d = SettingsDialog::new(&c, DeviceContext::numbered(0));
        d.fill(&mut f, &c);
        let lv = f.find(general::CALLSIGNS).unwrap();
        assert_eq!(lv.list.rows.len(), 2);
        assert_eq!(lv.list.rows[0].cells, ["DG1FAZ", "0..3, 7"]);
        assert_eq!(selected(&f, general::INCOMING), Some(2));
        assert_eq!(text(&f, general::CHANNELS).as_deref(), Some("6"));
        assert_eq!(text(&f, files::RECEIVE_FOLDER).as_deref(), Some(r"C:\Empfang"));
        assert_eq!(selected(&f, display::FONT_SIZE), Some(3));
        assert_eq!(
            f.find(display::OUTPUT_RECEIVED).unwrap().color,
            rgb(c.display.colors.output_received)
        );
        // information off: its content cannot be chosen
        assert!(!f.find(monitor::INFORMATION_CONTENT).unwrap().enabled);
        assert_eq!(text(&f, texts::TEXT).as_deref(), Some("\nHallo %n...\n"));
    }

    #[test]
    fn dialog_changes_the_settings() {
        let mut c = config();
        let mut f = form();
        let mut d = SettingsDialog::new(&c, DeviceContext::numbered(0));
        let fonts = Fonts::new(None, &[]);
        let loader = Loader { fonts: &fonts, load: &no_forms };
        d.fill(&mut f, &c);
        // the second call goes
        let lv = f.find_mut(general::CALLSIGNS).unwrap();
        lists::select_row(&mut lv.list, Some(1));
        assert!(matches!(d.click(&mut f, general::REMOVE_CALLSIGN, &loader), Reply::Done));
        // other values typed in
        set_text(&mut f, general::CHANNELS, "99");
        set_text(&mut f, general::LINES, "abc");
        set_checked(&mut f, general::LOCAL_ECHO, true);
        set_checked(&mut f, extended::PGP_SIMPLE_OUTPUT, false);
        f.find_mut(display::FONT_SIZE).unwrap().set_selected(Some(0));
        f.find_mut(general::INCOMING).unwrap().set_selected(Some(1));
        set_text(&mut f, files::REMOTE_FOLDER, "  ");
        // a relative folder is not taken
        set_text(&mut f, files::RECEIVE_FOLDER, "Empfang");
        // a text changed, then another kind chosen and changed
        set_text(&mut f, texts::TEXT, "Hallo\nWelt\n");
        f.find_mut(texts::TEXT_KIND).unwrap().set_selected(Some(3));
        assert!(d.change(&mut f, texts::TEXT_KIND));
        assert_eq!(text(&f, texts::TEXT).as_deref(), Some("Neu\nZweite Zeile\n"));
        set_text(&mut f, texts::TEXT, "Nichts Neues");
        // the monitor colours back to the defaults
        f.find_mut(display::MONITOR_BACKGROUND).unwrap().color = Rgb::new(1, 2, 3);
        assert!(matches!(d.click(&mut f, display::MONITOR_DEFAULTS, &loader), Reply::Done));
        let receive = c.files.receive.clone();
        assert!(d.apply(&mut f, &mut c).is_empty());
        assert_eq!(c.my_calls.len(), 1);
        assert_eq!(c.general.channels, 40);
        assert_eq!(c.general.console_rows, 500);
        assert!(c.general.local_echo);
        assert!(c.extended.pgp.detailed_output);
        assert_eq!(c.display.font_percent, 75);
        assert_eq!(c.general.incoming_connects, IncomingConnect::Ignore);
        assert_eq!(c.files.remote, "");
        assert_eq!(c.files.receive, receive);
        assert_eq!(c.texts.greeting.as_deref(), Some("Hallo\nWelt\n"));
        // the end was not touched: it stays the program's
        assert_eq!(c.texts.end, None);
        assert_eq!(c.texts.news, "Nichts Neues");
        assert_eq!(c.display.colors, config::Colors::default());
    }

    /// The greeting shown for settings without one is the program's; OK does not make it the
    /// user's, so that it follows the language. A text typed in is kept, also an empty one.
    #[test]
    fn the_programs_greeting_is_not_written_back() {
        let mut c = config();
        let mut f = form();
        let mut d = SettingsDialog::new(&c, DeviceContext::numbered(0));
        d.fill(&mut f, &c);
        assert_eq!(text(&f, texts::TEXT).as_deref(), Some("\nHallo %n...\n"));
        assert!(d.apply(&mut f, &mut c).is_empty());
        assert_eq!((c.texts.greeting.as_deref(), c.texts.end.as_deref()), (None, None));
        assert_eq!(c.texts.news, "Neu\nZweite Zeile\n");

        set_text(&mut f, texts::TEXT, "");
        d.apply(&mut f, &mut c);
        assert_eq!(c.texts.greeting.as_deref(), Some(""));
        set_text(&mut f, texts::TEXT, "Moin %n\n");
        d.apply(&mut f, &mut c);
        assert_eq!(c.texts.greeting.as_deref(), Some("Moin %n\n"));
        // the program's text typed in again is the program's again
        set_text(&mut f, texts::TEXT, "\nHallo %n...\n");
        d.apply(&mut f, &mut c);
        assert_eq!(c.texts.greeting, None);

        // a greeting kept by an earlier version in another language stays as it is
        c.texts.greeting = Some("\nHello %n...\n".into());
        let mut f = form();
        let mut d = SettingsDialog::new(&c, DeviceContext::numbered(0));
        d.fill(&mut f, &c);
        assert_eq!(text(&f, texts::TEXT).as_deref(), Some("\nHello %n...\n"));
        d.apply(&mut f, &mut c);
        assert_eq!(c.texts.greeting.as_deref(), Some("\nHello %n...\n"));
    }

    /// The dialog knows the program's greeting in the language it was opened with: OK takes
    /// the text it showed as the program's, whatever the language is by then.
    #[test]
    fn the_dialog_keeps_the_language_it_was_opened_with() {
        let mut c = config();
        let mut f = form();
        // (the language of the tests is German)
        let english = i18n::Language::English;
        let mut d = SettingsDialog::with_language(&c, DeviceContext::numbered(0), english);
        d.fill(&mut f, &c);
        assert_eq!(text(&f, texts::TEXT).as_deref(), Some("\nHello %n...\n"));
        d.apply(&mut f, &mut c);
        assert_eq!((c.texts.greeting.as_deref(), c.texts.end.as_deref()), (None, None));
        // the greeting of another language is a text of the user's
        set_text(&mut f, texts::TEXT, "\nHallo %n...\n");
        d.apply(&mut f, &mut c);
        assert_eq!(c.texts.greeting.as_deref(), Some("\nHallo %n...\n"));
    }

    /// OK or Apply keeps the sound chosen for the event that is shown, without choosing
    /// another event first.
    #[test]
    fn sound_of_the_shown_event_is_applied() {
        let mut c = Config::default();
        let fonts = Fonts::new(None, &[]);
        let mut f = crate::forms::sounds::build(i18n::Language::German, &fonts);
        let mut d = SettingsDialog::new(&c, DeviceContext::numbered(0));
        d.fill(&mut f, &c);
        assert_eq!(selected(&f, sounds::EVENT), Some(0));
        SettingsDialog::show_signal(&mut f, Signal::Wave, "ring.wav");
        d.apply(&mut f, &mut c);
        let s = &c.sounds[sound_key(SoundEvent::ALL[0])];
        assert_eq!((s.signal, s.wav_file.as_str()), (Signal::Wave, "ring.wav"));
        assert_eq!(checked(&f, sounds::SOUND_WAVE), Some(true));
        assert_eq!(text(&f, sounds::WAVE_FILE).as_deref(), Some("ring.wav"));
        // a second apply changes nothing
        d.apply(&mut f, &mut c);
        assert_eq!(c.sounds[sound_key(SoundEvent::ALL[0])].signal, Signal::Wave);
    }

    /// A scheme keeps what was chosen for the shown event before it was loaded (the
    /// announcement, which a scheme does not have).
    #[test]
    fn loading_a_scheme_keeps_the_shown_announcement() {
        let mut c = Config::default();
        let key = sound_key(SoundEvent::ALL[0]).to_string();
        c.sounds.entry(key.clone()).or_default().announcement = Announcement::Voice;
        let fonts = Fonts::new(None, &[]);
        let mut f = crate::forms::sounds::build(i18n::Language::German, &fonts);
        let mut d = SettingsDialog::new(&c, DeviceContext::numbered(0));
        d.fill(&mut f, &c);
        SettingsDialog::show_announcement(&mut f, Announcement::Silence);
        d.scheme_loaded(&mut f, &BTreeMap::new());
        d.apply(&mut f, &mut c);
        assert_eq!(c.sounds[&key].announcement, Announcement::Silence);
    }

    /// A relative folder is not taken; the field shows the folder in effect again.
    #[test]
    fn relative_folder_is_replaced_by_the_one_in_effect() {
        let mut c = config();
        let mut f = form();
        let mut d = SettingsDialog::new(&c, DeviceContext::numbered(0));
        d.fill(&mut f, &c);
        let shown = text(&f, files::RECEIVE_FOLDER).unwrap();
        let default = text(&f, files::REMOTE_FOLDER).unwrap();
        set_text(&mut f, files::RECEIVE_FOLDER, "Empfang");
        set_text(&mut f, files::REMOTE_FOLDER, r"..\Remote");
        let before = c.files.clone();
        d.apply(&mut f, &mut c);
        assert_eq!(c.files, before);
        assert_eq!(text(&f, files::RECEIVE_FOLDER), Some(shown));
        assert_eq!(text(&f, files::REMOTE_FOLDER), Some(default));
    }
}
