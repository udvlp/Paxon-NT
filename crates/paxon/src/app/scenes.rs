//! The pictures of the handbook (`handbook/`, on the website as `scene:<id>`): the program in
//! states a reader meets, on the fake core of the tests, drawn without windows. The same on
//! every system: nothing of the computer (its name, clock, fonts, regional settings) is in them.
//! The developer tool draws them (`paxon-dev --handbook`).
//!
//! The stations, names, addresses and keys are made up.

use paxcore::{LineMark, OutputKind, RemoteClient};
use widgets::interact::{find_path, origin};
use widgets::{Bitmap, Rect, Scale};

use super::testing::*;
use i18n::Language;

/// The size of the main window in the pictures: what a screen of the website's column shows
/// without the console's text getting too small.
const MAIN_SIZE: (i32, i32) = (820, 560);
/// The computer of the pictures.
const COMPUTER: &str = "funkpc";
const MY_CALL: &str = "DL1ABC";
/// The computer it is worked from.
const LAPTOP: &str = "laptop";
/// A relay ID and a key nobody has.
const CORE_ID: &str = "k5tq2mzx7rn4wd3hj6vbyfae2p";
const KEY: &str = "92df58de-c4b7bece-82e1c320-5e6ec795-d2cbda74-8ed08230-2a21c6a3-86ba3e1e";

/// A numbered mark on a picture: the handbook's list under it says what is there.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub number: u32,
    /// The mark's middle, in percent of the picture's width and height.
    pub x: f32,
    pub y: f32,
}

/// A picture of the handbook.
pub struct Picture {
    pub bitmap: Bitmap,
    /// The caption of the window; its frame is the system's and not in the picture.
    pub title: String,
    pub marks: Vec<Mark>,
}

/// A scene: its name in the handbook and what draws it.
pub struct Scene {
    pub id: &'static str,
    draw: fn(&Fonts, Scale) -> Picture,
}

/// All scenes.
pub const ALL: [Scene; 53] = [
    Scene { id: "connect", draw: connect_dialog },
    Scene { id: "main-connected", draw: main_connected },
    Scene { id: "update-question", draw: update_question },
    Scene { id: "own-callsign", draw: own_callsign },
    Scene { id: "incoming", draw: incoming },
    Scene { id: "mailbox-list", draw: mailbox_list },
    Scene { id: "stations", draw: stations },
    Scene { id: "station-password", draw: station_password },
    Scene { id: "send", draw: send_start },
    Scene { id: "shrink-picture", draw: shrink_picture },
    Scene { id: "transfer", draw: transfer },
    Scene { id: "monitor", draw: monitor },
    Scene { id: "heard", draw: heard },
    Scene { id: "follow", draw: follow_connection },
    Scene { id: "ping", draw: ping },
    Scene { id: "beacon", draw: beacon_dialog },
    Scene { id: "remote-commands", draw: remote_commands },
    Scene { id: "display", draw: display_page },
    Scene { id: "sounds", draw: sounds_page },
    Scene { id: "backup", draw: backup },
    Scene { id: "devices", draw: device_list },
    Scene { id: "port-check", draw: port_check },
    Scene { id: "soundmodem", draw: soundmodem },
    Scene { id: "soundmodem-reception", draw: soundmodem_reception },
    Scene { id: "waterfall", draw: waterfall },
    Scene { id: "kiss-mode", draw: kiss_mode },
    Scene { id: "axudp", draw: axudp },
    Scene { id: "pr430", draw: pr430 },
    Scene { id: "transceiver", draw: transceiver },
    Scene { id: "radio-memory", draw: radio_memory },
    Scene { id: "tnc7multi", draw: tnc7multi },
    Scene { id: "pactor", draw: pactor },
    Scene { id: "direwolf", draw: direwolf },
    Scene { id: "ax25", draw: ax25_page },
    Scene { id: "link-inspector", draw: link_inspector },
    Scene { id: "remote-access", draw: remote_access },
    Scene { id: "kiss-server", draw: kiss_server },
    Scene { id: "allow-computer", draw: allow_computer },
    Scene { id: "add-computer", draw: add_computer },
    Scene { id: "without-window", draw: without_window },
    Scene { id: "relay", draw: relay },
    Scene { id: "computers", draw: computers },
    Scene { id: "computer-files", draw: computer_files },
    Scene { id: "link-lost", draw: link_lost },
    Scene { id: "manage-computers", draw: manage_computers },
    Scene { id: "paxnet", draw: paxnet_dialog },
    Scene { id: "paxnet-channels", draw: paxnet_channels },
    Scene { id: "paxnet-prompt", draw: paxnet_prompt },
    Scene { id: "paxnet-neighbours", draw: paxnet_neighbours },
    Scene { id: "paxnet-status", draw: paxnet_status },
    Scene { id: "convers", draw: convers },
    Scene { id: "convers-partners", draw: convers_partners },
    Scene { id: "mailbox-settings", draw: paxnet_mailbox },
];

impl Scene {
    /// Draws the scene in `lang` at `scale`. `fonts`: the built-in ones, with their images
    /// ([`fonts`]).
    pub fn draw(&self, lang: Language, fonts: &Fonts, scale: Scale) -> Picture {
        i18n::isolate_thread();
        i18n::set_language(lang);
        locale::set_current(Some(locale::Locale::posix(match lang {
            Language::German => "de_DE",
            Language::English => "en_GB",
            Language::French => "fr_FR",
            Language::Spanish => "es_ES",
            Language::Italian => "it_IT",
            Language::Portuguese => "pt_PT",
            Language::Dutch => "nl_NL",
        })));
        let picture = (self.draw)(fonts, scale);
        locale::set_current(None);
        picture
    }
}

/// The fonts of the pictures: with the images of the program.
pub fn fonts() -> Fonts {
    let fonts = crate::resources::fonts();
    crate::resources::register_glyphs(&fonts);
    super::image_list_init(&fonts);
    fonts
}

/// The settings of the pictures: a callsign, a soundmodem and an AXUDP partner.
fn config() -> config::Config {
    use config::{AxudpSettings, Device, DeviceKind, MruStation, SoundmodemSettings};
    let mut c = config::Config::default();
    c.general.channels = 6;
    c.my_calls = vec![config::MyCall { call: MY_CALL.into(), ssids: vec![0, 1, 2] }];
    let axudp =
        AxudpSettings { host: "192.0.2.10".into(), name: "DB0ABC".into(), ..Default::default() };
    c.devices = vec![
        Device::new(DeviceKind::Soundmodem(SoundmodemSettings::default())),
        Device::new(DeviceKind::Axudp(axudp)),
    ];
    let station = |call: &str| MruStation { call: call.into(), ..Default::default() };
    c.run.history.stations = vec![station("DB0XYZ"), station("DB0ABC")];
    let w = &mut c.run.windows.main;
    (w.width, w.height) = (Some(MAIN_SIZE.0), Some(MAIN_SIZE.1));
    (w.monitor_height, w.input_height) = (110, 48);
    c
}

/// The program as it runs with [`config`], its devices ready.
fn program(fonts: &Fonts) -> Rig<'_> {
    program_with(fonts, config())
}

/// The program with the settings `config`.
fn program_with(fonts: &Fonts, config: config::Config) -> Rig<'_> {
    let mut form = Forms::default().load(main_win::FORM, fonts).unwrap();
    super::restore_placement(&mut form, &config.run.windows.main, fonts);
    super::editor_gutter(&mut form, fonts);
    form.set_caption("Paxon NT");
    build_main_window(&mut form, fonts, &config);
    let info = |d: &config::Device| match &d.kind {
        config::DeviceKind::Node(_) => paxcore::PortInfo {
            name: "PaxNet".into(),
            id: paxcore::NODE_RADIO_ID.into(),
            ..Default::default()
        },
        // (it tells its radio channels itself)
        kind if kind.hostmode().is_some() => paxcore::PortInfo::default(),
        kind => crate::specs::device_spec(kind).expect("a device of its own").info(),
    };
    let infos: Vec<_> = config.devices.iter().map(info).collect();
    let mut r = Rig::on_window(fonts, form, config, None);
    let main = r.main;
    r.h.event(main, AppEvent::Wake, &mut |cx, _| {
        r.app.started(cx, super::splash::Splash::Off, std::sync::Arc::new(|| {}));
        Flow::Continue
    });
    for (port, info) in infos.into_iter().enumerate() {
        r.core(CoreEvent::PortStatus {
            port: PortId(port as u32),
            status: paxcore::DeviceStatus::Ready,
            detail: String::new(),
            info: Some(info),
        });
    }
    r.core.take_sent();
    r
}

/// Form `id` drawn, with `marks` on its controls and items.
fn picture(r: &mut Rig, fonts: &Fonts, id: FormId, scale: Scale, marks: &[MarkAt]) -> Picture {
    // the name of the computer that draws is not in the picture
    let main = r.main;
    let other = r.app.remote_core_name();
    let here = if other.is_some() { LAPTOP } else { COMPUTER };
    let here = i18n::tr!(i18n::main::CORE_LOCAL_NAME, here);
    super::menu_marks::show_core_label(r.root(main), other.as_ref().unwrap_or(&here));
    let bitmap = r.h.render(id, fonts.at(scale)).expect("an open form");
    let root = r.root(id);
    let size = (root.rect.w as f32, root.rect.h as f32);
    let marks = marks
        .iter()
        .zip(1..)
        .map(|(m, number)| {
            let at = rect_of(root, fonts, m.name).unwrap_or_else(|| panic!("no {}", m.name));
            Mark {
                number,
                x: (at.x as f32 + at.w as f32 * m.x) * 100.0 / size.0,
                y: (at.y as f32 + at.h as f32 * m.y) * 100.0 / size.1,
            }
        })
        .collect();
    Picture { bitmap, title: root.caption().to_string(), marks }
}

/// Where a mark is: a control or an item of a bar, and the place in it (0 to 1).
struct MarkAt {
    name: &'static str,
    x: f32,
    y: f32,
}

const fn at(name: &'static str, x: f32, y: f32) -> MarkAt {
    MarkAt { name, x, y }
}

/// Control or bar item `name` in coordinates of the form.
fn rect_of(root: &Control, fonts: &Fonts, name: &str) -> Option<Rect> {
    if let Some(path) = find_path(root, name) {
        let (x, y) = origin(root, &path);
        let c = root.find(name)?;
        return Some(Rect::new(x, y, c.rect.w, c.rect.h));
    }
    root.toolbar_item_rect(fonts, name)
}

fn output(r: &mut Rig, channel: Console, kind: OutputKind, text: &str) {
    r.core(CoreEvent::Output { channel, kind, text: text.into() });
}

/// A connection on channel `no` with its line in the console.
fn connected(r: &mut Rig, no: u8, call: &str, station_type: paxcore::StationType) {
    let info = ChannelInfo {
        channel: ch(no),
        status: ConnStatus::Connected,
        call: call.into(),
        my_call: MY_CALL.into(),
        station_type,
        outgoing: true,
        local_echo: true,
        ..ChannelInfo::default()
    };
    let line = i18n::tr!(i18n::channel::CONNECTED_TO, MY_CALL, call) + "\n";
    r.core(CoreEvent::LineMark { channel: ch(no), mark: LineMark::Connected });
    output(r, ch(no), OutputKind::Status, &line);
    r.core(CoreEvent::Channel { info });
}

/// The text in the language of the picture: German, else English.
fn words<'a>(german: &'a str, english: &'a str) -> &'a str {
    if i18n::language() == Language::German { german } else { english }
}

/// Connection › Connect, with the station DB0XYZ.
fn connect_dialog(fonts: &Fonts, scale: Scale) -> Picture {
    let mut r = program(fonts);
    r.menu(main_win::CONNECT_ITEM);
    let d = r.form(connect::FORM);
    picture(&mut r, fonts, d, scale, &[])
}

/// The main window of a first start: the band that asks whether to look for new versions.
fn update_question(fonts: &Fonts, scale: Scale) -> Picture {
    let mut r = program(fonts);
    r.app.ui.updates = super::updates::Updates::new(true, false);
    let main = r.main;
    r.event(main, AppEvent::Wake);
    picture(&mut r, fonts, main, scale, &[])
}

/// The main window: connected with the digipeater DB0XYZ, a second connection with something
/// new, the monitor below.
fn main_connected(fonts: &Fonts, scale: Scale) -> Picture {
    let mut r = program(fonts);
    connected(&mut r, 2, "DB0ABC", paxcore::StationType::Box);
    output(&mut r, ch(2), OutputKind::Received, "(DB0ABC) DL1ABC de DB0ABC>\n");
    connected(&mut r, 1, "DB0XYZ", paxcore::StationType::Digi);
    let greeting = words(
        "\nWillkommen bei DB0XYZ, Digipeater Musterberg, JO40AA\n\
         Hilfe mit H, gehoerte Stationen mit MH\n\n=>\n",
        "\nWelcome to DB0XYZ, digipeater Example Hill, JO40AA\n\
         H for help, MH for the stations heard\n\n=>\n",
    );
    output(&mut r, ch(1), OutputKind::Received, greeting);
    output(&mut r, ch(1), OutputKind::Sent, "mh\n");
    let heard = words(
        "Zuletzt gehoert auf 438.300 MHz:\n  DL1ABC     vor  0:00\n  DB0ABC     vor  0:02\n  \
         DL2ABC-7   vor  0:14\n=>\n",
        "Last heard on 438.300 MHz:\n  DL1ABC     0:00 ago\n  DB0ABC     0:02 ago\n  \
         DL2ABC-7   0:14 ago\n=>\n",
    );
    output(&mut r, ch(1), OutputKind::Received, heard);
    let line = heard.lines().next().unwrap_or_default();
    for (kind, text) in [
        (OutputKind::MonitorTx, "[000: DL1ABC > DB0XYZ I31^]\n"),
        (OutputKind::MonitorText, "mh\n\n"),
        (OutputKind::MonitorRx, "[000: DB0XYZ > DL1ABC RR2v]\n"),
        (OutputKind::MonitorRx, "[000: DB0XYZ > DL1ABC I23+]\n"),
        (OutputKind::MonitorText, line),
        (OutputKind::MonitorText, "\n\n"),
        (OutputKind::MonitorTx, "[000: DL1ABC > DB0XYZ RR4-]\n"),
    ] {
        output(&mut r, Console::Monitor, kind, text);
    }
    let status = paxcore::LinkStatus {
        frack: Some(3),
        max_frame: Some(7),
        ..paxcore::LinkStatus::default()
    };
    r.core(CoreEvent::LinkStatus { channel: CH1, status });
    let main = r.main;
    picture(
        &mut r,
        fonts,
        main,
        scale,
        &[
            at(main_win::INFO_MENU, 1.4, 0.5),
            at(main_win::CORE_MENU, -0.1, 0.5),
            at(main_win::STATIONS_BUTTON, 1.3, 0.5),
            at(main_win::OUTPUT, 0.93, 0.12),
            at(main_win::INPUT, 0.93, 0.5),
            at(main_win::CHANNEL_DOCK, 0.93, 0.5),
            at(main_win::MONITOR, 0.93, 0.3),
            at(main_win::STATUS_BAR, 0.3, 0.5),
        ],
    )
}

fn computer(name: &str, created: &str, connected: bool) -> RemoteClient {
    RemoteClient { name: name.into(), created: created.into(), connected, ..Default::default() }
}

/// The core's answer to the question of Reachable from other computers.
fn told(r: &mut Rig, clients: Vec<RemoteClient>, key: Option<String>) {
    told_with(r, clients, key, None);
}

/// The same with how its link to a relay stands.
fn told_with(
    r: &mut Rig,
    clients: Vec<RemoteClient>,
    key: Option<String>,
    relay: Option<paxcore::RelayInfo>,
) {
    let request = r
        .core
        .take_sent()
        .iter()
        .rev()
        .find_map(|c| match c {
            Command::ListClients { request } | Command::AddClient { request, .. } => Some(*request),
            _ => None,
        })
        .expect("asked");
    let reach = paxcore::Reach {
        listen: "0.0.0.0:7040".into(),
        listening: true,
        addresses: vec!["192.0.2.34".into()],
        port: 7040,
        ..Default::default()
    };
    r.core(CoreEvent::Clients {
        request,
        clients,
        key,
        error: String::new(),
        relay,
        reach: Some(reach),
    });
}

/// Reachable from other computers, in the local network, opened.
fn open_remote_access(r: &mut Rig) -> FormId {
    r.app.config.general.listen = "0.0.0.0".into();
    r.menu(main_win::REMOTE_ACCESS_ITEM);
    told(r, vec![computer("laptop", "2026-12-18", true)], None);
    r.form(crate::forms::remote_access::id::FORM)
}

/// Reachable from other computers: in the local network, a laptop allowed.
fn remote_access(fonts: &Fonts, scale: Scale) -> Picture {
    let mut r = program(fonts);
    let d = open_remote_access(&mut r);
    picture(&mut r, fonts, d, scale, &[])
}

/// The KISS server switched on, a program connected.
fn kiss_server(fonts: &Fonts, scale: Scale) -> Picture {
    use crate::forms::remote_access::id as remote;
    let mut c = config();
    c.programs.kiss.on = true;
    let mut r = program_with(fonts, c);
    r.menu(main_win::REMOTE_ACCESS_ITEM);
    let d = r.form(remote::FORM);
    show_page(&mut r, d, remote::PAGES, remote::KISS.page);
    let asked = |c: &Command| match c {
        Command::ProgramServers { request } => Some(*request),
        _ => None,
    };
    let request = r.core.take_sent().iter().find_map(asked).expect("asked");
    let radios = r.app.air_channels().into_iter().map(|c| c.name).collect();
    let kiss = paxcore::ProgramServerState {
        listen: "127.0.0.1:8001".into(),
        listening: true,
        programs: vec![paxcore::ConnectedProgram {
            address: "127.0.0.1:50123".into(),
            links: Vec::new(),
        }],
        radios,
        ..Default::default()
    };
    r.core(CoreEvent::ProgramServers { request, kiss, agwpe: Default::default() });
    picture(&mut r, fonts, d, scale, &[])
}

/// Allow a computer: the laptop's access line as a QR code and as text.
fn allow_computer(fonts: &Fonts, scale: Scale) -> Picture {
    use crate::forms::allow_client::id as allow;
    use crate::forms::remote_access::id as remote;
    let mut r = program(fonts);
    let d = open_remote_access(&mut r);
    r.click(d, remote::ALLOW);
    let w = r.form(allow::FORM);
    ui::set_text(r.root(w), allow::NAME, "laptop");
    r.event(w, AppEvent::Control(Event::Change(allow::NAME.into())));
    r.click(w, allow::ALLOW);
    told(&mut r, vec![computer("laptop", "2026-12-18", false)], Some(KEY.into()));
    picture(&mut r, fonts, w, scale, &[])
}

/// The settings file some dialogs need; this one is never there.
fn no_settings() -> PathBuf {
    PathBuf::from("no-such-folder").join("paxon.toml")
}

/// Add another computer: the access line of a computer in the local network taken in, its
/// address typed By hand (without a relay the line has none).
fn add_computer(fonts: &Fonts, scale: Scale) -> Picture {
    use crate::forms::core_connection::id as conn;
    let mut r = program(fonts);
    r.app.config_path = Some(no_settings());
    r.menu(main_win::CORE_CONNECTION_ITEM);
    let d = r.form(conn::FORM);
    let key = KEY.replace('-', "");
    let line =
        paxon_link::access::Access { name: "laptop".into(), key, relay: None, address: None };
    ui::set_text(r.root(d), conn::SHORT_NAME, COMPUTER);
    ui::set_text(r.root(d), conn::ACCESS, &line.to_line());
    r.event(d, AppEvent::Control(Event::Change(conn::ACCESS.into())));
    r.click(d, conn::BY_HAND);
    ui::set_text(r.root(d), conn::ADDRESS, "192.0.2.34");
    r.event(d, AppEvent::Control(Event::Change(conn::ADDRESS.into())));
    picture(&mut r, fonts, d, scale, &[])
}

/// How this computer's core runs: in the background, for three hours, one window.
fn runs_in_background(r: &mut Rig) {
    let link = paxcore::LinkState {
        address: "127.0.0.1:9453".into(),
        local: true,
        connected: true,
        generation: 0,
        program: crate::version::RELEASE.into(),
        refused: false,
    };
    *r.core.link.lock().unwrap() = Some(link);
    r.core(CoreEvent::Message { text: String::new() });
    r.core(CoreEvent::CoreState {
        run: paxcore::CoreRun::Background,
        up: 3 * 3600,
        clients: 1,
        reach: None,
        relay: None,
    });
}

/// Reachable from other computers › Running without a window: on after the window.
fn without_window(fonts: &Fonts, scale: Scale) -> Picture {
    use crate::forms::remote_access::id as remote;
    let mut c = config();
    c.general.core_keep_running = true;
    let mut r = program_with(fonts, c);
    runs_in_background(&mut r);
    let d = open_remote_access(&mut r);
    show_page(&mut r, d, remote::PAGES, remote::BACKGROUND_PAGE);
    // (the computer's service takes over the default settings only, which the picture has not)
    ui::set_enabled(r.root(d), remote::RUN_SYSTEM, true);
    picture(&mut r, fonts, d, scale, &[])
}

/// Reachable from other computers: through the public relay, two computers allowed.
fn relay(fonts: &Fonts, scale: Scale) -> Picture {
    let url = "wss://relay.paxon.app";
    let mut c = config();
    c.general.relay = url.into();
    let mut r = program_with(fonts, c);
    r.menu(main_win::REMOTE_ACCESS_ITEM);
    let relay = paxcore::RelayInfo {
        url: url.into(),
        core_id: CORE_ID.into(),
        online: true,
        ..Default::default()
    };
    let clients = vec![computer(LAPTOP, "2026-12-18", true)];
    told_with(&mut r, clients, None, Some(relay));
    let d = r.form(crate::forms::remote_access::id::FORM);
    picture(&mut r, fonts, d, scale, &[])
}

/// A folder for the files a scene needs, gone with it.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = portable::fs::remove_dir_all(&self.0);
    }
}

/// The window on the laptop, working with the core of the radio computer; another computer is
/// in its list too. The settings file of the lists is in the folder.
fn on_laptop(fonts: &Fonts) -> (Rig<'_>, Folder) {
    use paxon_link::link::{CoreChoice, Favorite, Favorites};
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let no = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let folder = Folder(temp_dir(&format!("scene-{no}")));
    let settings = folder.0.join("paxon.toml");
    let choice = |address: &str, relay: bool| CoreChoice {
        remote: true,
        address: address.into(),
        name: LAPTOP.into(),
        key: KEY.into(),
        relay: if relay { "wss://relay.paxon.app".into() } else { String::new() },
        core: if relay { CORE_ID.into() } else { String::new() },
    };
    let here = choice("192.0.2.34:7040", true);
    let favorites = Favorites {
        cores: vec![
            Favorite::of(&here, COMPUTER),
            Favorite::of(&choice("192.0.2.51:7040", false), "raspi"),
        ],
    };
    favorites.save(&settings).expect("the list written");
    here.save(&settings).expect("the choice written");
    let mut r = program(fonts);
    r.app.config_path = Some(settings);
    far_link(&mut r, true);
    connected(&mut r, 1, "DB0XYZ", paxcore::StationType::Digi);
    let greeting = words(
        "\nWillkommen bei DB0XYZ, Digipeater Musterberg, JO40AA\n\
         Hilfe mit H, gehoerte Stationen mit MH\n\n=>\n",
        "\nWelcome to DB0XYZ, digipeater Example Hill, JO40AA\n\
         H for help, MH for the stations heard\n\n=>\n",
    );
    output(&mut r, ch(1), OutputKind::Received, greeting);
    (r, folder)
}

/// The link to the core of the radio computer, there or lost.
fn far_link(r: &mut Rig, connected: bool) {
    *r.core.link.lock().unwrap() = Some(paxcore::LinkState {
        address: "192.0.2.34:7040".into(),
        local: false,
        connected,
        generation: 0,
        program: crate::version::RELEASE.into(),
        refused: false,
    });
    r.core(CoreEvent::Message { text: String::new() });
    let main = r.main;
    r.event(main, AppEvent::Wake);
}

/// The main window on another computer's core, the list of the computers open.
fn computers(fonts: &Fonts, scale: Scale) -> Picture {
    let (mut r, _folder) = on_laptop(fonts);
    let main = r.main;
    let here = i18n::tr!(i18n::main::CORE_LOCAL_NAME, LAPTOP);
    r.root(main).for_each_item_mut(&mut |i| {
        if i.name == main_win::CORE_LOCAL_ITEM {
            i.caption = here.clone();
        }
    });
    let ctrl = Mods { ctrl: true, ..Mods::default() };
    r.event(main, AppEvent::KeyDown(Key::LeftOfOne, ctrl));
    picture(&mut r, fonts, main, scale, &[])
}

/// File › Files on funkpc: its folder of received files.
fn computer_files(fonts: &Fonts, scale: Scale) -> Picture {
    use crate::forms::core_files::id as files;
    let (mut r, _folder) = on_laptop(fonts);
    r.menu(main_win::CORE_FILES_ITEM);
    let d = r.form(files::FORM);
    let asked = |c: &Command| match c {
        Command::ListFolder { request, .. } => Some(*request),
        _ => None,
    };
    let request = r.core.take_sent().iter().find_map(asked).expect("asked");
    let file = |name: &str, size: u64, modified: &str| paxcore::FolderEntry {
        name: name.into(),
        folder: false,
        size,
        modified: modified.into(),
    };
    let entries = vec![
        file(words("Antenne.jpg", "Antenna.jpg"), 48_210, "2026-12-18 19:42"),
        file(words("Rundspruch.txt", "Bulletin.txt"), 6_130, "2026-12-17 21:05"),
        file(words("Schaltplan.pdf", "Circuit.pdf"), 212_400, "2026-12-14 18:20"),
    ];
    let path = words("/home/anna/Dokumente/Paxon/Empfang", "/home/anna/Documents/Paxon/Received");
    r.core(CoreEvent::Folder { request, path: path.into(), entries, error: String::new() });
    select(&mut r, d, files::LIST, 0);
    picture(&mut r, fonts, d, scale, &[])
}

/// The main window while the link to the other computer is lost: the band over the consoles.
fn link_lost(fonts: &Fonts, scale: Scale) -> Picture {
    let (mut r, _folder) = on_laptop(fonts);
    far_link(&mut r, false);
    let since =
        portable::time::Instant::now().checked_sub(std::time::Duration::from_millis(42_100));
    r.app.ui.link_band.lost = since;
    let main = r.main;
    r.event(main, AppEvent::Wake);
    picture(&mut r, fonts, main, scale, &[])
}

/// Manage computers: the two of the list.
fn manage_computers(fonts: &Fonts, scale: Scale) -> Picture {
    let (mut r, _folder) = on_laptop(fonts);
    r.menu(main_win::CORE_FAVORITES_ITEM);
    let d = r.form(crate::forms::core_favorites::id::FORM);
    picture(&mut r, fonts, d, scale, &[])
}

/// The settings with PaxNet, DB0XYZ: the soundmodem for users, a FlexNet and a NET/ROM
/// neighbour over AXUDP, a mailbox.
fn with_paxnet() -> config::Config {
    use config::{AxudpSettings, Device, DeviceKind, NodeSettings};
    let mut c = config();
    let second = AxudpSettings {
        host: "192.0.2.20".into(),
        name: "DB0NET".into(),
        local_port: 10094,
        ..Default::default()
    };
    c.devices.push(Device::new(DeviceKind::Axudp(second)));
    let name = words("Digipeater Musterberg, JO40AA", "Digipeater Example Hill, JO40AA");
    let mut n = NodeSettings {
        call: "DB0XYZ".into(),
        ssid_high: 9,
        greeting: name.into(),
        alias: "MBERG".into(),
        links: vec!["2 DB0ABC".into(), "3 DB0NET NETROM 192".into(), "1 DB0XYZ-8 LOCAL".into()],
        convers: vec!["DB0ABC".into(), "convers.example.org:3600".into()],
        sysop_password: KEY.into(),
        mailbox: config::MailboxSettings {
            on: true,
            ssid: Some(7),
            greeting: words("Sysop: DL1ABC", "Sysop: DL1ABC").into(),
            boards: vec![
                words("ALL 90 Alles für alle", "ALL 90 Everything for everybody").into(),
                words("SUCHE 30 Suche und biete", "SALE 30 Wanted and for sale").into(),
                words("SYSOP 0 S Vom Sysop", "SYSOP 0 S From the sysop").into(),
            ],
            ..Default::default()
        },
        ..Default::default()
    };
    for (d, number) in c.devices.iter().zip(1..) {
        let id = crate::specs::device_spec(&d.kind).expect("a device of its own").info().node_id();
        n.set_port_number(&id, number);
        if number > 1 {
            n.closed_ports.push(id.clone());
        }
        if number > 2 {
            n.netrom_ports.push(id);
        }
    }
    c.devices.push(Device::new(DeviceKind::Node(n)));
    c
}

/// Tools › PaxNet on `page`.
fn paxnet_page(fonts: &Fonts, scale: Scale, page: &str) -> Picture {
    use crate::forms::node_device::id as node;
    let mut r = program_with(fonts, with_paxnet());
    let status = CoreEvent::PortStatus {
        port: PortId(3),
        status: paxcore::DeviceStatus::Ready,
        detail: "DB0XYZ".into(),
        info: None,
    };
    r.core(status);
    r.menu(main_win::NODE_SETTINGS_ITEM);
    let d = r.form(node::FORM);
    show_page(&mut r, d, node::PAGES, page);
    picture(&mut r, fonts, d, scale, &[])
}

/// Tools › PaxNet: callsign, SSIDs, limits and the sysop's password.
fn paxnet_dialog(fonts: &Fonts, scale: Scale) -> Picture {
    paxnet_page(fonts, scale, crate::forms::node_device::id::NODE_PAGE)
}

/// ... its channels.
fn paxnet_channels(fonts: &Fonts, scale: Scale) -> Picture {
    paxnet_page(fonts, scale, crate::forms::node_device::id::CHANNELS_PAGE)
}

/// ... its neighbours.
fn paxnet_neighbours(fonts: &Fonts, scale: Scale) -> Picture {
    paxnet_page(fonts, scale, crate::forms::node_device::id::LINKS_PAGE)
}

/// ... the partners of its convers.
fn convers_partners(fonts: &Fonts, scale: Scale) -> Picture {
    paxnet_page(fonts, scale, crate::forms::node_device::id::CONVERS_PAGE)
}

/// ... its mailbox.
fn paxnet_mailbox(fonts: &Fonts, scale: Scale) -> Picture {
    paxnet_page(fonts, scale, crate::forms::node_device::id::MAILBOX_PAGE)
}

/// View › PaxNet Status: the neighbours.
fn paxnet_status(fonts: &Fonts, scale: Scale) -> Picture {
    use crate::forms::node_view::id as view;
    use paxcore::{NodeLinkState as Link, NodeNeighbour, NodeNet, NodeState};
    let mut r = program_with(fonts, with_paxnet());
    r.menu(main_win::NODE_VIEW_ITEM);
    let w = r.form(view::FORM);
    let asked = |c: &Command| match c {
        Command::NodeState { request } => Some(*request),
        _ => None,
    };
    let request = r.core.take_sent().iter().find_map(asked).expect("asked");
    let neighbour = |port, call: &str, net, cost| NodeNeighbour {
        port,
        call: call.into(),
        net,
        state: Link::Up,
        cost: Some(cost),
        ..Default::default()
    };
    let neighbours = vec![
        NodeNeighbour {
            own: Some(3),
            other: Some(4),
            destinations: 214,
            ..neighbour(1, "DB0ABC", NodeNet::FlexNet, 4)
        },
        NodeNeighbour { destinations: 31, ..neighbour(2, "DB0NET", NodeNet::NetRom, 192) },
        neighbour(0, "DB0XYZ-8", NodeNet::Local, 20),
    ];
    let mailbox = Some(paxcore::NodeMailbox { messages: 31, unread: 4, bytes: 70_000 });
    let call = "DB0XYZ".into();
    let state = NodeState { call, uptime: 0, neighbours, mailbox, ..Default::default() };
    r.core(CoreEvent::NodeState { request, state: Box::new(state) });
    // the same time wherever the picture is drawn
    let since = i18n::tr!(i18n::form::node_view::RUNNING, "DB0XYZ", "18:20:04");
    let since = i18n::tr!(i18n::form::node_view::MAILBOX, since, 31, 4, 69);
    ui::set_caption(r.root(w), view::STATUS, &since);
    let lv = r.root(w).find_list_mut(view::NEIGHBOURS).expect("the list");
    widgets::lists::select_row(lv, Some(0));
    r.event(w, AppEvent::Control(Event::Change(view::NEIGHBOURS.into())));
    picture(&mut r, fonts, w, scale, &[])
}

/// A visitor at the prompt of PaxNet: its links, onwards to DB0DEF.
fn paxnet_prompt(fonts: &Fonts, scale: Scale) -> Picture {
    let mut r = program(fonts);
    let main = r.main;
    connected(&mut r, 1, "DB0XYZ", paxcore::StationType::Digi);
    let name = words("Digipeater Musterberg, JO40AA", "Digipeater Example Hill, JO40AA");
    let greeting = format!("PaxNet {} {name}\n\n=>\n", env!("CARGO_PKG_VERSION"));
    let links = "\nPort Link to    SSID   Net      Dest  Cost  RTT     State\n   \
                 1 DB0XYZ-8   8-8    Local       0    20  -/-     up\n   \
                 2 DB0ABC     0-7    FlexNet   214     4  3/4     up\n   \
                 3 DB0NET     0      NET/ROM    31   192  -/-     up\n\n=>\n";
    for (kind, text) in [
        (OutputKind::Received, greeting.as_str()),
        (OutputKind::Sent, "l\n"),
        (OutputKind::Received, links),
        (OutputKind::Sent, "c db0def\n"),
        (OutputKind::Received, "link setup...\n*** connected to DB0DEF\n"),
    ] {
        output(&mut r, ch(1), kind, text);
    }
    picture(&mut r, fonts, main, scale, &[])
}

/// The convers of PaxNet: channel 7 with somebody of another node.
fn convers(fonts: &Fonts, scale: Scale) -> Picture {
    let mut r = program(fonts);
    let main = r.main;
    connected(&mut r, 1, "DB0XYZ", paxcore::StationType::Digi);
    let version = crate::version::VERSION;
    let start = format!(
        "\n*** starting convers at db0xyz, pax-{version}\n\
         *** /help shows the commands, /quit leaves\n\
         *** 1 user on 1 channel\n*** you are on channel 7 with 1 user\n\
         *** topic, set by dl2abc:\n    {}\n\n",
        words("Antennen für 70 cm", "Antennas for 70 cm"),
    );
    let ben = words(
        "<dl2abc>: Hallo Anna, die neue Antenne steht.\n",
        "<dl2abc>: Hello Anna, the new antenna is up.\n",
    );
    let more = words(
        "*** (20:17) dl3abc@db0def joined channel 7:\n    Tom, Beispielstadt\n\
         <dl3abc>: Guten Abend zusammen\n<dl2abc>: Moin Tom, 3 S-Stufen mehr als vorher\n",
        "*** (20:17) dl3abc@db0def joined channel 7:\n    Tom, Sample City\n\
         <dl3abc>: Good evening all\n<dl2abc>: Hi Tom, 3 S units more than before\n",
    );
    for (kind, text) in [
        (OutputKind::Received, "=>\n"),
        (OutputKind::Sent, "convers 7\n"),
        (OutputKind::Received, start.as_str()),
        (OutputKind::Received, ben),
        (OutputKind::Sent, words("Gratuliere! Wie hoch?\n", "Congratulations! How high?\n")),
        (OutputKind::Received, more),
    ] {
        output(&mut r, ch(1), kind, text);
    }
    picture(&mut r, fonts, main, scale, &[])
}

/// Something typed into `name`, as the dialog hears of it.
fn typed(r: &mut Rig, form: FormId, name: &str, text: &str) {
    ui::set_text(r.root(form), name, text);
    r.event(form, AppEvent::Control(Event::Change(name.into())));
}

/// Row `row` of the list `name` selected.
fn select(r: &mut Rig, form: FormId, name: &str, row: usize) {
    let lv = r.root(form).find_list_mut(name).expect("a list");
    widgets::lists::select_row(lv, Some(row));
    r.event(form, AppEvent::Control(Event::Change(name.into())));
}

/// Tools › Settings on `page`.
fn settings_page(r: &mut Rig, page: &str) -> FormId {
    r.menu(main_win::SETTINGS_ITEM);
    let s = r.form(settings::FORM);
    show_page(r, s, settings::PAGES, page);
    s
}

fn show_page(r: &mut Rig, form: FormId, pages: &str, page: &str) {
    r.root(form).find_mut(pages).expect("pages").set_active_page(page);
    r.event(form, AppEvent::Control(Event::Change(pages.into())));
}

fn draw_settings_page(fonts: &Fonts, scale: Scale, page: &str) -> Picture {
    let mut r = program(fonts);
    let s = settings_page(&mut r, page);
    picture(&mut r, fonts, s, scale, &[])
}

/// Own callsigns: the callsign with its SSIDs.
fn own_callsign(fonts: &Fonts, scale: Scale) -> Picture {
    let mut r = program(fonts);
    let s = settings_page(&mut r, settings::GENERAL_PAGE);
    select(&mut r, s, general::CALLSIGNS, 0);
    r.click(s, general::EDIT_CALLSIGN);
    let d = r.form(crate::forms::callsign::id::FORM);
    picture(&mut r, fonts, d, scale, &[])
}

/// Settings, General: own callsigns, channels and Paxon's firewall.
fn incoming(fonts: &Fonts, scale: Scale) -> Picture {
    draw_settings_page(fonts, scale, settings::GENERAL_PAGE)
}

/// A mailbox: the list of a board, two messages marked to be read and one to be erased.
fn mailbox_list(fonts: &Fonts, scale: Scale) -> Picture {
    let mut r = program(fonts);
    let main = r.main;
    connected(&mut r, 1, "DB0ABC", paxcore::StationType::Box);
    output(&mut r, ch(1), OutputKind::Received, "(DB0ABC) DL1ABC de DB0ABC>\n");
    output(&mut r, ch(1), OutputKind::Sent, "list paxon\n");
    let subjects = words(
        "Neue Version da|Soundmodem: welcher Pegel?|Re: Soundmodem: welcher Pegel?|\
         Treffen am Samstag|Suche Schaltplan TNC2",
        "New version is out|Soundmodem: which level?|Re: Soundmodem: which level?|\
         Meeting on Saturday|Wanted: diagram of a TNC2",
    );
    output(&mut r, ch(1), OutputKind::Received, "Board PAXON:\n");
    let from = ["DL2ABC", "DL3ABC", "DL2ABC", "DL4ABC", "DL5ABC"];
    let sizes = [1840, 612, 955, 430, 388];
    for (i, subject) in subjects.split('|').enumerate() {
        let (day, no) = (14 + i, 11 + i);
        let line = format!("{no:>3} {:<7} {day}.12.26 18:0{i} {:>5} {subject}", from[i], sizes[i]);
        output(&mut r, ch(1), OutputKind::Received, &format!("{line}\n"));
        assert!(paxcore::boxlist::box_list_line(&line).is_some(), "{line}");
        r.core(CoreEvent::BoxListLine { channel: ch(1) });
    }
    output(&mut r, ch(1), OutputKind::Received, "(DB0ABC) DL1ABC de DB0ABC>\n");
    r.event(main, AppEvent::KeyDown(Key::F(11), Mods::default()));
    for (up, key) in [(4, 'r'), (2, 'r'), (0, 'e')] {
        // (the harness gives the keys to the program only, not to the console)
        let console = r.root(main).find_mut(&console_name(1)).expect("a console");
        let view = console.console_view(fonts);
        let buf = console.console_mut().expect("a console");
        let last = (0..buf.rows).rfind(|&y| buf.line(y).starts_with(" 15 ")).expect("the list");
        buf.move_caret(&view, 0, last as i32 - up);
        r.event(main, AppEvent::KeyDown(Key::Char(key), Mods::default()));
    }
    picture(&mut r, fonts, main, scale, &[])
}

/// The station database with a few stations, DB0XYZ selected.
fn stations_dialog(r: &mut Rig) -> FormId {
    use paxcore::StationType as T;
    let list = [
        ("DB0ABC", words("Mailbox Musterstadt", "BBS Example Town"), T::Box),
        ("DB0XYZ", words("Digi Musterberg", "Digi Example Hill"), T::Digi),
        ("DL2ABC", "Anna", T::Terminal),
        ("DL3ABC", "Ben", T::Terminal),
    ];
    let stations = list
        .map(|(call, name, kind)| {
            let mut e = stationdb::Entry { name: name.into(), ..stationdb::Entry::new(call) };
            e.station_type = kind;
            if call == "DB0XYZ" {
                e.notes = words(
                    "438.300 MHz, 1200 Bd\r\nLink nach DB0ABC\r\nSysop: DL4ABC",
                    "438.300 MHz, 1200 Bd\r\nLink to DB0ABC\r\nSysop: DL4ABC",
                )
                .into();
            }
            e
        })
        .to_vec();
    r.core(CoreEvent::Stations { stations });
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    select(r, s, stations_win::CALLSIGNS, 1);
    s
}

/// Tools › Stations.
fn stations(fonts: &Fonts, scale: Scale) -> Picture {
    let mut r = program(fonts);
    let s = stations_dialog(&mut r);
    picture(&mut r, fonts, s, scale, &[])
}

/// A password for a station.
fn station_password(fonts: &Fonts, scale: Scale) -> Picture {
    let mut r = program(fonts);
    let s = stations_dialog(&mut r);
    show_page(&mut r, s, stations_win::PAGES, stations_win::PASSWORDS_PAGE);
    r.click(s, stations_win::ADD_PASSWORD);
    let p = r.form(station_pw::FORM);
    typed(&mut r, p, station_pw::MY_CALL, MY_CALL);
    typed(&mut r, p, station_pw::PASSWORD, "MusterPasswort");
    picture(&mut r, fonts, p, scale, &[])
}

/// The send dialog for DB0ABC.
fn send_dialog(r: &mut Rig) -> FormId {
    connected(r, 1, "DB0ABC", paxcore::StationType::Box);
    r.menu(main_win::SEND_ITEM);
    r.form(send::FORM)
}

/// The send dialog, its first page.
fn send_start(fonts: &Fonts, scale: Scale) -> Picture {
    let mut r = program(fonts);
    let w = send_dialog(&mut r);
    picture(&mut r, fonts, w, scale, &[])
}

/// A drawn photo: a hill with an antenna in the evening.
fn photo() -> image::RgbImage {
    let (w, h) = (1600u32, 1200u32);
    image::RgbImage::from_fn(w, h, |x, y| {
        let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
        let hill = 0.74 - 0.16 * (-((fx - 0.62) / 0.3).powi(2)).exp() + 0.02 * (fx * 9.0).sin();
        let far = 0.70 - 0.05 * (fx * 5.0 + 1.0).sin();
        let mast = (fx - 0.62).abs() < 0.0035 && fy > 0.2;
        let arms = [(0.24, 0.10), (0.30, 0.075), (0.36, 0.05)];
        let arm =
            arms.iter().any(|&(at, half)| (fy - at).abs() < 0.0035 && (fx - 0.62).abs() < half);
        let sun = (fx - 0.24).powi(2) + ((fy - 0.5) * 0.75).powi(2) < 0.0032;
        if fy > hill {
            let d = ((fy - hill) * 90.0) as u8;
            image::Rgb([34 + d / 2, 52 + d, 38 + d / 2])
        } else if mast || arm {
            image::Rgb([38, 38, 46])
        } else if fy > far {
            image::Rgb([86, 92, 122])
        } else if sun {
            image::Rgb([255, 236, 190])
        } else {
            let t = fy / 0.74;
            let mix = |a: f32, b: f32| (a + (b - a) * t) as u8;
            image::Rgb([mix(70.0, 250.0), mix(104.0, 178.0), mix(168.0, 128.0)])
        }
    })
}

/// Shrink picture: the photo as it will be sent.
fn shrink_picture(fonts: &Fonts, scale: Scale) -> Picture {
    use crate::forms::send_file_picture::id as shrink;
    let mut r = program(fonts);
    let w = send_dialog(&mut r);
    let dir = std::env::temp_dir().join(format!("paxon-scene-{}", std::process::id()));
    portable::fs::create_dir_all(&dir).expect("a folder for the photo");
    let file = dir.join(words("Antenne.png", "Antenna.png"));
    photo().save(&file).expect("the photo");
    r.calls.borrow_mut().files = vec![file];
    r.click(w, send::NEXT);
    r.click(w, send::ADD_FILE);
    if let Kind::ListBox(lb) = &mut r.root(w).find_mut(send::FILES).expect("the files").kind {
        lb.list.marked = [0].into_iter().collect();
    }
    r.event(w, AppEvent::Control(Event::Change(send::FILES.into())));
    r.click(w, send::SHRINK_PICTURE);
    let d = r.form(shrink::FORM);
    let main = r.main;
    let end = portable::time::Instant::now() + std::time::Duration::from_secs(60);
    while !ui::enabled(r.root(d), shrink::OK) {
        assert!(portable::time::Instant::now() < end, "the photo is not ready");
        std::thread::sleep(std::time::Duration::from_millis(5));
        r.event(main, AppEvent::Wake);
    }
    let _ = portable::fs::remove_dir_all(&dir);
    picture(&mut r, fonts, d, scale, &[])
}

/// The main window while a file comes in.
fn transfer(fonts: &Fonts, scale: Scale) -> Picture {
    let mut r = program(fonts);
    let main = r.main;
    let name = words("Antenne.jpg", "Antenna.jpg");
    connected(&mut r, 1, "DL2ABC-7", paxcore::StationType::Terminal);
    let text = words(
        "Hallo, hier kommt das Bild von der Antenne.\n",
        "Hello, here is the picture of the antenna.\n",
    );
    output(&mut r, ch(1), OutputKind::Received, text);
    r.core(CoreEvent::CanCancel { channel: CH1, can: true });
    r.core(CoreEvent::Transfer {
        channel: CH1,
        progress: Some(TransferProgress {
            file_name: name.into(),
            percent: 42.0,
            bytes: 11_760,
            total: 28_000,
            baud: 780,
            preparing: false,
        }),
    });
    picture(&mut r, fonts, main, scale, &[at(main_win::STATUS_BAR, 0.5, 0.5)])
}

/// The monitor's page.
fn monitor(fonts: &Fonts, scale: Scale) -> Picture {
    let mut r = program(fonts);
    let main = r.main;
    r.click(main, &button_name(0));
    stations_heard(&mut r);
    use OutputKind::{MonitorRx, MonitorText, MonitorTx};
    let beacon = words("Digipeater Musterberg, JO40AA\n\n", "Digipeater Example Hill, JO40AA\n\n");
    let info = words("Willkommen bei DB0XYZ\n\n", "Welcome to DB0XYZ\n\n");
    for (kind, text) in [
        (MonitorRx, "[000: DB0XYZ > BEACON UI^]\n"),
        (MonitorText, beacon),
        (MonitorTx, "[000: DL1ABC > DB0XYZ SABM+]\n"),
        (MonitorRx, "[000: DB0XYZ > DL1ABC UA-]\n"),
        (MonitorRx, "[000: DB0XYZ > DL1ABC I00+]\n"),
        (MonitorText, info),
        (MonitorTx, "[000: DL1ABC > DB0XYZ RR1-]\n"),
        (MonitorRx, "[000: DL2ABC-7 > DB0ABC v DB0XYZ* I21^]\n"),
        (MonitorText, "list paxon\n\n"),
        (MonitorRx, "[100: DB0ABC > NODES UI^ NET/ROM]\n"),
    ] {
        output(&mut r, Console::Monitor, kind, text);
    }
    picture(&mut r, fonts, main, scale, &[])
}

/// The list of the stations heard, at a fixed time of day.
fn stations_heard(r: &mut Rig) {
    use paxcore::{HeardSignal, HeardStation};
    let station = |call: &str, port, via: &[&str], frames, signal| HeardStation {
        call: call.into(),
        port: PortId(port),
        radio: 0,
        ago: 0,
        via: via.iter().map(|v| v.to_string()).collect(),
        frames,
        signal,
    };
    let signal = |level, quality| Some(HeardSignal { level, quality });
    let stations = vec![
        station("DB0XYZ", 0, &[], 214, signal(-12, 94)),
        station("DL2ABC-7", 0, &["DB0XYZ"], 31, signal(-12, 93)),
        station("DB0ABC", 1, &[], 87, None),
        station("DL3ABC", 0, &[], 6, signal(-21, 71)),
        station("DL4ABC", 0, &["DB0XYZ"], 2, signal(-13, 90)),
    ];
    r.core(CoreEvent::Heard {
        request: paxcore::RequestId::default(),
        revision: 1,
        stations: Some(stations),
    });
    let main = r.main;
    let times = ["20:15:32", "20:15:07", "20:14:51", "20:09:18", "19:58:40"];
    let lv = r.root(main).find_list_mut(main_win::HEARD).expect("the list");
    for (row, time) in lv.rows.iter_mut().zip(times) {
        row.cells[1] = time.into();
    }
}

/// The monitor's page with much room for the stations heard.
fn heard(fonts: &Fonts, scale: Scale) -> Picture {
    let mut c = config();
    c.run.windows.main.monitor_height = 210;
    let mut r = program_with(fonts, c);
    let main = r.main;
    r.click(main, &button_name(0));
    stations_heard(&mut r);
    for (kind, text) in [
        (OutputKind::MonitorRx, "[000: DB0XYZ > DL2ABC-7 RR3v]\n"),
        (OutputKind::MonitorRx, "[000: DL3ABC > CQ UI^]\n"),
        (OutputKind::MonitorText, words("Wer ist da?\n\n", "Anybody there?\n\n")),
    ] {
        output(&mut r, Console::Monitor, kind, text);
    }
    picture(&mut r, fonts, main, scale, &[])
}

/// Tools › Ping: a series to DB0ABC that is over.
fn ping(fonts: &Fonts, scale: Scale) -> Picture {
    use crate::forms::ping::id as ping;
    let mut r = program(fonts);
    r.menu(main_win::PING_ITEM);
    let w = r.form(ping::FORM);
    crate::controls::set_text(r.root(w), ping::CALL, "DB0ABC");
    r.click(w, ping::START);
    for ms in [Some(1240), Some(1180), None, Some(1910), Some(1220)] {
        let asked = |c: &Command| match c {
            Command::Ping { request, .. } => Some(*request),
            _ => None,
        };
        let request = r.core.take_sent().iter().find_map(asked).expect("a frame");
        r.core(CoreEvent::PingResult { request, ms, error: None });
    }
    picture(&mut r, fonts, w, scale, &[])
}

/// View › Follow connection: DL2ABC-7 at the mailbox DB0ABC.
fn follow_connection(fonts: &Fonts, scale: Scale) -> Picture {
    use crate::forms::follow::id as follow;
    use ax25::{Control as C, Unnumbered as U};
    let mut r = program(fonts);
    r.menu(main_win::FOLLOW_CONNECTION_ITEM);
    let w = r.form(follow::FORM);
    let sent = r.core.take_sent();
    let request = sent.iter().rev().find_map(|c| match c {
        Command::Frames { request, .. } => Some(*request),
        _ => None,
    });
    // the same time of day wherever the picture is drawn
    let begin = jiff::civil::date(2026, 12, 18).at(20, 15, 5, 0);
    let begin = jiff::tz::TimeZone::system().to_timestamp(begin).expect("a time");
    let begin = begin.as_millisecond();
    let (terminal, bbs) = ("DL2ABC-7", "DB0ABC");
    let mut frames = Vec::new();
    let mut frame = |from: &str, to: &str, control, text: &str| {
        let call = |c: &str| ax25::Callsign::parse(c).expect("a callsign");
        let f = ax25::Frame {
            dest: call(to),
            src: call(from),
            control,
            cmd: true,
            v2: true,
            pid: ax25::PID_TEXT,
            info: text.replace('\n', "\r").into_bytes(),
            ..Default::default()
        };
        let at = begin + frames.len() as i64 * 4_000;
        let data = f.encode();
        frames.push(paxcore::RecordedFrame { port: PortId(0), radio: 0, sent: false, at, data });
    };
    frame(terminal, bbs, C::U(U::Sabm), "");
    frame(bbs, terminal, C::U(U::Ua), "");
    let prompt = "(DB0ABC) DL2ABC de DB0ABC>\n";
    let hello = words("Mailbox DB0ABC, Musterstadt\n", "BBS DB0ABC, Example Town\n");
    frame(bbs, terminal, C::I { ns: 0, nr: 0 }, &format!("{hello}{prompt}"));
    frame(terminal, bbs, C::I { ns: 0, nr: 1 }, "read paxon 11\n");
    let mail = words(
        "Neue Version da\n\nHallo zusammen, die neue Version ist fertig.\n73, Anna\n",
        "New version is out\n\nHello all, the new version is ready.\n73, Anna\n",
    );
    frame(bbs, terminal, C::I { ns: 1, nr: 1 }, mail);
    frame(bbs, terminal, C::I { ns: 2, nr: 1 }, prompt);
    let last = frames.len() as u32;
    r.core(CoreEvent::Frames { request: request.expect("asked"), last, frames });
    picture(&mut r, fonts, w, scale, &[])
}

/// Connection › Beacon with an APRS position.
fn beacon_dialog(fonts: &Fonts, scale: Scale) -> Picture {
    use crate::forms::beacon::id as beacon;
    let mut r = program(fonts);
    r.menu(main_win::BEACON_ITEM);
    let l = r.form(crate::forms::beacons::id::FORM);
    r.click(l, crate::forms::beacons::id::NEW);
    let d = r.form(beacon::FORM);
    r.click(d, beacon::APRS_MODE);
    typed(&mut r, d, beacon::PLACE, "50.1100 8.6800");
    typed(&mut r, d, beacon::COMMENT, "Paxon in Frankfurt");
    ui::set_checked(r.root(d), beacon::REPEAT, true);
    r.click(d, beacon::REPEAT);
    picture(&mut r, fonts, d, scale, &[])
}

/// Settings, Remote commands.
fn remote_commands(fonts: &Fonts, scale: Scale) -> Picture {
    draw_settings_page(fonts, scale, settings::REMOTE_PAGE)
}

/// Settings, Display.
fn display_page(fonts: &Fonts, scale: Scale) -> Picture {
    draw_settings_page(fonts, scale, settings::DISPLAY_PAGE)
}

/// Settings, Sounds: that of an incoming connection.
fn sounds_page(fonts: &Fonts, scale: Scale) -> Picture {
    let mut r = program(fonts);
    let s = settings_page(&mut r, settings::SOUNDS_PAGE);
    let events = config::SoundEvent::ALL;
    let incoming = events.iter().position(|&e| e == config::SoundEvent::ConnectedIn);
    crate::controls::set_selected(r.root(s), sounds::EVENT, incoming);
    r.event(s, AppEvent::Control(Event::Change(sounds::EVENT.into())));
    picture(&mut r, fonts, s, scale, &[])
}

/// File › Backup.
fn backup(fonts: &Fonts, scale: Scale) -> Picture {
    let mut r = program(fonts);
    r.app.config_path = Some(no_settings());
    r.menu(main_win::BACKUP_ITEM);
    let d = r.form(crate::forms::backup::id::FORM);
    picture(&mut r, fonts, d, scale, &[])
}

/// The settings with a device of each kind the handbook begins with.
fn with_devices() -> config::Config {
    use config::{Device, DeviceKind, TncSettings};
    let mut c = config();
    let tnc = TncSettings { port: "COM3".into(), ..Default::default() };
    c.devices.push(Device::new(DeviceKind::Kiss(tnc)));
    c
}

/// The sound card of the interface at the radio.
fn sound_input() -> &'static str {
    words("Mikrofon (USB Audio Device)", "Microphone (USB Audio Device)")
}

fn sound_output() -> &'static str {
    words("Lautsprecher (USB Audio Device)", "Speakers (USB Audio Device)")
}

/// What the computer of the pictures has.
fn hardware(r: &mut Rig) {
    let sound = |name: &str| vec![name.to_string()];
    r.core(CoreEvent::Hardware {
        request: paxcore::RequestId::default(),
        hardware: paxcore::Hardware {
            serial_ports: vec!["COM3".into(), "COM4".into()],
            sound_inputs: sound(sound_input()),
            sound_outputs: sound(sound_output()),
            system: "windows".into(),
            civ_ptt: true,
            sound_channels: true,
            sound_emphasis: true,
            robust_packet: true,
            user_login: true,
            ..Default::default()
        },
    });
}

/// Settings, Devices: a soundmodem and an AXUDP partner ready, a TNC that cannot be opened.
fn device_list(fonts: &Fonts, scale: Scale) -> Picture {
    let mut r = program_with(fonts, with_devices());
    let status = |port, status, detail: &str| CoreEvent::PortStatus {
        port: PortId(port),
        status,
        detail: detail.into(),
        info: None,
    };
    use paxcore::DeviceStatus::{Error, Ready};
    r.core(status(0, Ready, words("Standard, 1200 Bd", "Default, 1200 Bd")));
    r.core(status(1, Ready, "192.0.2.10:10093"));
    let gone = words("Das System kann die Datei nicht finden", "The system cannot find the file");
    r.core(status(2, Error, gone));
    let s = settings_page(&mut r, settings::DEVICES_PAGE);
    select(&mut r, s, dev::DEVICE_LIST, 0);
    picture(&mut r, fonts, s, scale, &[])
}

/// Check for the soundmodem: its recording is too strong.
fn port_check(fonts: &Fonts, scale: Scale) -> Picture {
    use paxcore::Verdict::{Bad, Good};
    use paxcore::{PortFinding as F, PortPoint};
    let mut r = program_with(fonts, with_devices());
    let s = settings_page(&mut r, settings::DEVICES_PAGE);
    select(&mut r, s, dev::DEVICE_LIST, 0);
    r.click(s, dev::CHECK);
    let d = r.form(crate::forms::port_check::id::FORM);
    let findings = [
        (Good, F::Works),
        (Bad, F::Overdriven),
        (Good, F::ChannelGood),
        (Good, F::Damaged { percent: 12, frames: 58 }),
        (Good, F::Heard { stations: 7, minutes: 60 }),
        (Good, F::AirTimeGood { rate: 1200, frames: 2, ms: 3733, tx_delay: Some(300) }),
    ];
    let points = findings.map(|(verdict, finding)| PortPoint { verdict, finding }).into();
    r.core(CoreEvent::PortCheck { request: paxcore::RequestId(1), port: PortId(0), points });
    picture(&mut r, fonts, d, scale, &[])
}

/// The dialog `form` of device `row`.
fn device_dialog(r: &mut Rig, row: usize, form: &str) -> FormId {
    let s = settings_page(r, settings::DEVICES_PAGE);
    hardware(r);
    select(r, s, dev::DEVICE_LIST, row);
    r.click(s, dev::PROPERTIES);
    r.form(form)
}

/// The soundmodem's settings.
fn soundmodem(fonts: &Fonts, scale: Scale) -> Picture {
    use crate::forms::soundmodem_device::id as sm;
    let mut c = with_devices();
    // on the interface at the radio, not the system's sound card
    if let config::DeviceKind::Soundmodem(s) = &mut c.devices[0].kind {
        (s.input, s.output) = (sound_input().into(), sound_output().into());
        s.ptt = config::PttMethod::Cm108;
    }
    let mut r = program_with(fonts, c);
    let d = device_dialog(&mut r, 0, sm::FORM);
    picture(&mut r, fonts, d, scale, &[])
}

/// The soundmodem's page Reception while it hears DB0XYZ.
fn soundmodem_reception(fonts: &Fonts, scale: Scale) -> Picture {
    use crate::forms::soundmodem_device::id as sm;
    use paxcore::{HeardFrame, SignalStats};
    let mut r = program_with(fonts, with_devices());
    let d = device_dialog(&mut r, 0, sm::FORM);
    let last = HeardFrame { from: "DB0XYZ".into(), level: -12, quality: 94, ..Default::default() };
    let stats = SignalStats {
        level: -12,
        dcd: true,
        frames: 214,
        damaged: 3,
        last: Some(last),
        ..Default::default()
    };
    show_page(&mut r, d, sm::PAGES, sm::SIGNAL_PAGE);
    r.core(CoreEvent::SignalStats {
        request: paxcore::RequestId::default(),
        port: PortId(0),
        stats: Some(stats),
    });
    picture(&mut r, fonts, d, scale, &[])
}

/// View › Waterfall with packets of Robust Packet: a strong station, one that is 90 Hz too high,
/// and a weak one.
fn waterfall(fonts: &Fonts, scale: Scale) -> Picture {
    use crate::forms::waterfall::id as fall;
    const WIDTH: usize = 256;
    let mut c = with_devices();
    if let config::DeviceKind::Soundmodem(s) = &mut c.devices[0].kind {
        (s.baudrate, s.name, s.input) = (200, "30 m".into(), sound_input().into());
    }
    let mut r = program_with(fonts, c);
    r.menu(main_win::WATERFALL_ITEM);
    let w = r.form(fall::FORM);
    let asked = |c: &Command| match c {
        Command::Waterfall { request, .. } => Some(*request),
        _ => None,
    };
    let request = r.core.take_sent().iter().find_map(asked).expect("asked");
    // from which line to which, by how much too high (Hz), how strong
    let packets = [(8, 72, 0.0, 128.0), (92, 128, 90.0, 104.0), (150, 214, 0.0, 86.0)];
    let mut random = 1u32;
    let mut noise = |spread: u32| {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (random >> 16) % spread
    };
    let mut lines = Vec::new();
    for n in 0..240 {
        for x in 0..WIDTH {
            let hz = (x as f32 + 0.5) * 3000.0 / WIDTH as f32;
            // the filter of the transceiver lets 200 to 2800 Hz pass
            let edge = (hz - 200.0).min(2800.0 - hz).min(0.0) / 5.0;
            let mut v = 72.0 + edge + (noise(12) + noise(12)) as f32;
            for (from, to, high, strength) in packets {
                let carrier = (hz - 1290.0 - high) / 60.0;
                let off = (carrier - carrier.round().clamp(0.0, 7.0)).abs();
                if (from..to).contains(&n) && off < 0.6 {
                    v = v.max(strength - 40.0 * off + noise(14) as f32);
                }
            }
            lines.push(v.clamp(0.0, 255.0) as u8);
        }
    }
    let (next, marks) = (240, vec![1290, 1710]);
    let lines = paxcore::Waterfall { next, top: 3000, width: WIDTH as u16, marks, lines };
    r.core(CoreEvent::Waterfall { request, port: PortId(0), lines: Some(lines) });
    picture(&mut r, fonts, w, scale, &[])
}

/// The KISS TNC's page with the lines into KISS.
fn kiss_mode(fonts: &Fonts, scale: Scale) -> Picture {
    use crate::forms::tnc_device::id as tnc;
    let mut r = program_with(fonts, with_devices());
    let d = device_dialog(&mut r, 2, tnc::FORM);
    show_page(&mut r, d, tnc::PAGES, tnc::KISS_PAGE);
    crate::controls::set_selected(r.root(d), tnc::TEMPLATE, Some(0));
    r.event(d, AppEvent::Control(Event::Change(tnc::TEMPLATE.into())));
    r.click(d, tnc::FILL_IN);
    picture(&mut r, fonts, d, scale, &[])
}

/// The AXUDP partner.
fn axudp(fonts: &Fonts, scale: Scale) -> Picture {
    let mut r = program_with(fonts, with_devices());
    let d = device_dialog(&mut r, 1, crate::forms::axudp_device::id::FORM);
    picture(&mut r, fonts, d, scale, &[])
}

/// The dialog of the only device, ready with `detail` as its status.
fn ready_device<'a>(
    fonts: &'a Fonts,
    kind: config::DeviceKind,
    detail: &str,
    form: &str,
) -> (Rig<'a>, FormId) {
    let mut c = config();
    c.devices = vec![config::Device::new(kind)];
    let mut r = program_with(fonts, c);
    r.core(CoreEvent::PortStatus {
        port: PortId(0),
        status: paxcore::DeviceStatus::Ready,
        detail: detail.into(),
        info: None,
    });
    let d = device_dialog(&mut r, 0, form);
    (r, d)
}

/// A PR430 on the frequency of a digipeater with a shift.
fn pr430(fonts: &Fonts, scale: Scale) -> Picture {
    let settings = config::Pr430Settings {
        port: "COM3".into(),
        frequency: 438_300_000,
        shift: -7_600_000,
        mode: 2,
        power: 2,
        ..Default::default()
    };
    let kind = config::DeviceKind::Pr430(settings);
    let detail = "COM3, 438.300 MHz -7.6, AFSK 1200";
    let (mut r, d) = ready_device(fonts, kind, detail, crate::forms::pr430_device::id::FORM);
    picture(&mut r, fonts, d, scale, &[])
}

/// View › Transceiver: a UV-K5 on a digipeater, with memories.
fn transceiver_window<'a>(fonts: &'a Fonts) -> (Rig<'a>, FormId) {
    use crate::forms::radio_view::id as view;
    use paxcore::{PortRadio, RadioState};
    let radio = |frequency, shift, mode| config::RadioSetting { frequency, shift, mode, power: 2 };
    let memory = |name: &str, radio, station: &str| config::RadioMemory {
        name: name.into(),
        radio,
        station: station.into(),
    };
    let setting = radio(438_300_000, -7_600_000, 2);
    let port = "COM3".into();
    let mut kind = config::DeviceKind::Pr430(config::Pr430Settings { port, ..Default::default() });
    kind.set_radio(&setting);
    let mut c = config();
    c.devices = vec![config::Device::new(kind)];
    c.radio_memories = vec![
        memory("DB0ABC", setting, "DB0ABC"),
        memory("DB0DEF", radio(144_875_000, 0, 2), "DB0DEF"),
        memory("DB0XYZ", radio(438_450_000, -7_600_000, 1), "DB0XYZ-8"),
        memory("APRS", radio(144_800_000, 0, 2), ""),
    ];
    let mut r = program_with(fonts, c);
    let info = paxcore::PortInfo {
        name: "PR430 COM3".into(),
        id: "PR430COM3".into(),
        ..Default::default()
    };
    r.core(CoreEvent::PortStatus {
        port: PortId(0),
        status: paxcore::DeviceStatus::Ready,
        detail: String::new(),
        info: Some(info),
    });
    r.menu(main_win::RADIO_VIEW_ITEM);
    let w = r.form(view::FORM);
    let asked = |c: &Command| match c {
        Command::RadioState { request, .. } => Some(*request),
        _ => None,
    };
    let request = r.core.take_sent().iter().find_map(asked).expect("asked");
    let state = RadioState {
        wanted: setting,
        reported: setting,
        here: true,
        settled: true,
        s_meter: 38,
        dcd: true,
        ..Default::default()
    };
    let radio = PortRadio { setting, state: Some(state), ..Default::default() };
    r.core(CoreEvent::RadioState { request, port: PortId(0), radio: Some(radio) });
    (r, w)
}

fn transceiver(fonts: &Fonts, scale: Scale) -> Picture {
    let (mut r, w) = transceiver_window(fonts);
    picture(&mut r, fonts, w, scale, &[])
}

/// ... one of the memories.
fn radio_memory(fonts: &Fonts, scale: Scale) -> Picture {
    let (mut r, w) = transceiver_window(fonts);
    r.press(w, crate::forms::radio_view::id::EDIT);
    let d = r.form(crate::forms::radio_memory::id::FORM);
    picture(&mut r, fonts, d, scale, &[])
}

/// A TNC7multi with its additional modem on the USB.
fn tnc7multi(fonts: &Fonts, scale: Scale) -> Picture {
    let settings =
        config::Tnc7multiSettings { port: "COM5".into(), rate: 19200, ..Default::default() };
    let kind = config::DeviceKind::Tnc7multi(settings);
    let form = crate::forms::tnc7multi_device::id::FORM;
    let (mut r, d) = ready_device(fonts, kind, "COM5, 460800", form);
    picture(&mut r, fonts, d, scale, &[])
}

/// A DR-9400 in the network, robust packet on its packet port.
fn pactor(fonts: &Fonts, scale: Scale) -> Picture {
    let settings = config::PactorSettings {
        modem: config::HostmodeSerialSettings {
            port: "pxdragon-lan:3000".into(),
            ..Default::default()
        },
        packet_rate: "R600".into(),
        ..Default::default()
    };
    let kind = config::DeviceKind::Pactor(settings);
    let mut c = config();
    c.devices = vec![config::Device::new(kind)];
    let mut r = program_with(fonts, c);
    let radio = |handle, name: &str, id: &str| paxcore::RadioPort {
        handle,
        name: name.into(),
        id: id.into(),
    };
    r.core(CoreEvent::RadioPorts {
        port: PortId(0),
        device_name: "DR-9400".into(),
        version: String::new(),
        ports: vec![
            radio(paxcore::RadioId::Only, "DR-9400 Packet", "HM1"),
            radio(paxcore::RadioId::PACTOR, "DR-9400 PACTOR", "HM255"),
        ],
        pings: false,
        views: false,
    });
    let d = device_dialog(&mut r, 0, crate::forms::pactor_device::id::FORM);
    picture(&mut r, fonts, d, scale, &[])
}

/// Direwolf on this computer, which Paxon starts.
fn direwolf(fonts: &Fonts, scale: Scale) -> Picture {
    let settings = config::DirewolfSettings {
        start: true,
        config_file: r"C:\Direwolf\direwolf.conf".into(),
        ..Default::default()
    };
    let kind = config::DeviceKind::Direwolf(settings);
    let detail = "DIREWOLF 1.7, localhost:8001";
    let (mut r, d) = ready_device(fonts, kind, detail, crate::forms::tnc_device::id::FORM);
    picture(&mut r, fonts, d, scale, &[])
}

/// The page AX.25 of the AXUDP partner, with the defaults.
fn ax25_page(fonts: &Fonts, scale: Scale) -> Picture {
    use crate::forms::axudp_device::id as axudp;
    let mut r = program_with(fonts, with_devices());
    let d = device_dialog(&mut r, 1, axudp::FORM);
    show_page(&mut r, d, axudp::PAGES, axudp::AX25_PAGE);
    picture(&mut r, fonts, d, scale, &[])
}

/// View › Link inspector: a file comes in at 1200 baud, with some repeats on the way.
fn link_inspector(fonts: &Fonts, scale: Scale) -> Picture {
    use crate::forms::link_inspector::id as li;
    use paxcore::{L2Stats, LinkStats, LinkStatus};
    let mut r = program(fonts);
    connected(&mut r, 1, "DB0XYZ", paxcore::StationType::Digi);
    r.menu(main_win::LINK_INSPECTOR_ITEM);
    let w = r.form(li::FORM);
    let l2 = L2Stats {
        srtt: 2_100,
        t1: 6_300,
        i_sent: 41,
        i_resent: 3,
        i_received: 96,
        rejects: 1,
        dama: false,
    };
    let status = LinkStatus { unack: 2, max_frame: Some(7), ..Default::default() };
    let stats = LinkStats { status: Some(status), rx_bytes: 21_840, tx_bytes: 3_260, l2: Some(l2) };
    r.core(CoreEvent::LinkStats {
        request: paxcore::RequestId::default(),
        channel: CH1,
        stats: Some(stats),
    });
    // the rates hang on the clock: the charts get theirs here, a value for each second
    let seconds = 0..crate::forms::link_inspector::SPAN as u32;
    let chart = |f: fn(u32) -> f64| seconds.clone().map(f).collect::<Vec<f64>>();
    let charts = [
        (li::THROUGHPUT, [chart(received), chart(sent)]),
        (li::FRAMES, [chart(|_| 7.0), chart(open_frames)]),
        (li::TIMES, [chart(|t| 3.0 * round_trip(t)), chart(round_trip)]),
        (li::REPEATS, [chart(repeated), chart(tries)]),
    ];
    for (name, values) in charts {
        let Some(Kind::Chart(c)) = r.root(w).find_mut(name).map(|c| &mut c.kind) else {
            panic!("no chart {name}");
        };
        for (series, v) in c.series.iter_mut().zip(values) {
            series.values = v;
        }
    }
    picture(&mut r, fonts, w, scale, &[])
}

/// The signal of the picture's link fades at this second.
fn fades(t: u32) -> bool {
    (138..172).contains(&t)
}

/// Bytes received in second `t`: bursts, none while the signal fades.
fn received(t: u32) -> f64 {
    if fades(t) || t % 14 > 8 { 0.0 } else { f64::from(95 + (t * 37) % 26) }
}

fn sent(t: u32) -> f64 {
    if t % 42 == 11 || t % 42 == 12 { f64::from(48 + (t * 13) % 20) } else { 0.0 }
}

fn open_frames(t: u32) -> f64 {
    if fades(t) {
        return 3.0;
    }
    match t % 42 {
        11 => 2.0,
        12..=15 => 3.0,
        16 | 17 => 1.0,
        _ => 0.0,
    }
}

/// The round trip time in seconds: it grows while the signal fades.
fn round_trip(t: u32) -> f64 {
    let wave = f64::from((t / 14 * 7) % 5) * 0.08;
    match t {
        138..172 => 1.9 + f64::from(t - 138) * 0.05,
        172..240 => 3.6 - f64::from(t - 172) * 0.022 + wave,
        _ => 1.9 + wave,
    }
}

fn repeated(t: u32) -> f64 {
    if matches!(t, 60 | 173 | 174) { 1.0 } else { 0.0 }
}

fn tries(t: u32) -> f64 {
    match t {
        60..=62 => 1.0,
        144..150 => 1.0,
        150..158 => 2.0,
        158..167 => 3.0,
        167..173 => 4.0,
        _ => 0.0,
    }
}
