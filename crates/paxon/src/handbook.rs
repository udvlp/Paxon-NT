//! The handbook on paxon.app as the program refers to it: Info › Handbook, F1 in the dialogs
//! and the help of a failed start. The program never fetches a page itself, it opens the
//! browser. The website leads from the fixed addresses `/hb/<language>/<page>` to the page,
//! to the English one where there is none in the language (its anchors are the same).
//!
//! `tests/handbook.rs` checks that every form is in one of the two tables here and that
//! every page and anchor is in the handbook.

use widgets::Control;

use crate::device_page::DeviceClass;
use crate::forms as f;
use crate::forms::ax25_page::AX25_PAGE;

/// The table of contents.
pub const INDEX: &str = "index";
/// What to do when the program does not start.
pub const START: &str = "help#start";
/// The same for a service this user may not work with.
pub const START_SERVICE: &str = "without-window#trouble";
/// The same for a newer version on this computer or another one.
pub const START_VERSION: &str = "updates#trouble";

/// The page F1 opens: the form, the page of its tabs (empty: any other) and the page of the
/// handbook with its anchor. The dialogs of the devices: [`page_of`].
#[rustfmt::skip]
pub const HELP: &[(&str, &str, &str)] = &[
    (f::settings::id::FORM, f::settings::id::GENERAL_PAGE, "first-start#callsign"),
    (f::settings::id::FORM, f::settings::id::DEVICES_PAGE, "devices"),
    (f::settings::id::FORM, f::settings::id::FILES_PAGE, "receive-files#folder"),
    (f::settings::id::FORM, f::settings::id::DISPLAY_PAGE, "look-sound#display"),
    (f::settings::id::FORM, f::settings::id::MONITOR_PAGE, "monitor#filter"),
    (f::settings::id::FORM, f::settings::id::TEXTS_PAGE, "texts"),
    (f::settings::id::FORM, f::settings::id::REMOTE_PAGE, "remote-commands#allow"),
    (f::settings::id::FORM, f::settings::id::SOUNDS_PAGE, "look-sound#sounds"),
    (f::settings::id::FORM, f::settings::id::EXTENDED_PAGE, "updates#automatic"),
    (f::callsign::id::FORM, "", "first-start#callsign"),
    (f::experiments::id::FORM, "", "reference#experiments"),
    (f::add_device::id::FORM, "", "choose-device"),
    (f::agwpe_device::id::FORM, "", "agwpe#settings"),
    (f::agwpe_device::id::FORM, AX25_PAGE, "ax25#page"),
    (f::axip_device::id::FORM, "", "axip#setup"),
    (f::axip_device::id::FORM, AX25_PAGE, "ax25#page"),
    (f::axudp_device::id::FORM, "", "axudp#settings"),
    (f::axudp_device::id::FORM, AX25_PAGE, "ax25#page"),
    (f::axudp_users_device::id::FORM, "", "axudp-users#settings"),
    (f::axudp_users_device::id::FORM, f::axudp_users_device::id::LOGIN_PAGE, "paxnet-ports#login"),
    (f::axudp_users_device::id::FORM, AX25_PAGE, "ax25#page"),
    (f::flexnet_device::id::FORM, "", "flexnet#settings"),
    (f::hostmode_device::id::FORM, "", "hostmode#setup"),
    (f::ipkiss_device::id::FORM, "", "ipkiss#settings"),
    (f::ipkiss_device::id::FORM, AX25_PAGE, "ax25#page"),
    (f::pactor_device::id::FORM, "", "pactor#settings"),
    (f::paxon_device::id::FORM, "", "reference#experiments"),
    (f::addon_device::id::FORM, "", "devices#extensions"),
    (f::paxon_device::id::FORM, AX25_PAGE, "ax25#page"),
    (f::pr430_device::id::FORM, "", "pr430#settings"),
    (f::pr430_device::id::FORM, AX25_PAGE, "ax25#page"),
    (f::soundmodem_device::id::FORM, "", "soundmodem#settings"),
    (f::soundmodem_device::id::FORM, f::soundmodem_device::id::SIGNAL_PAGE, "soundmodem#receive-level"),
    (f::soundmodem_device::id::FORM, AX25_PAGE, "ax25#page"),
    (f::tnc7multi_device::id::FORM, "", "tnc7multi#settings"),
    (f::tnc7multi_device::id::FORM, AX25_PAGE, "ax25#page"),
    (f::tnc_device::id::FORM, "", "kiss#settings"),
    (f::tnc_device::id::FORM, f::tnc_device::id::KISS_PAGE, "kiss#kiss-mode"),
    (f::tnc_device::id::FORM, AX25_PAGE, "ax25#page"),
    (f::stations::id::FORM, f::stations::id::GENERAL_PAGE, "stations#general"),
    (f::stations::id::FORM, f::stations::id::PASSWORDS_PAGE, "passwords#add"),
    (f::stations::id::FORM, "", "stations#own"),
    (f::station_edit::id::FORM, "", "stations#add"),
    (f::station_password::id::FORM, "", "passwords#add"),
    (f::send_file_parts::id::FORM, "", "seven-plus#correction"),
    (f::send_file_picture::id::FORM, "", "send-files#picture"),
    (f::send_file_templates::id::FORM, "", "send-files#steps"),
    (f::beacon::id::FORM, "", "beacon-aprs"),
    (f::beacons::id::FORM, "", "beacon-aprs#repeat"),
    (f::command::id::FORM, "", "connecting#keys"),
    (f::find::id::FORM, "", "reading-writing#find"),
    (f::follow::id::FORM, "", "heard-follow#follow"),
    (f::link_inspector::id::FORM, "", "ax25#inspector"),
    (f::languages::id::FORM, "", "first-start#language"),
    (f::backup::id::FORM, "", "backup#make"),
    (f::backup_restore::id::FORM, "", "backup#restore"),
    (f::info::id::FORM, "", INDEX),
    (f::remote_access::id::FORM, f::remote_access::id::ACCESS_PAGE, "lan#radio-computer"),
    (f::remote_access::id::FORM, f::remote_access::id::BACKGROUND_PAGE, "without-window#modes"),
    (f::remote_access::id::FORM, "", "other-programs#switch-on"),
    (f::allow_client::id::FORM, "", "lan#radio-computer"),
    (f::core_connection::id::FORM, "", "lan#laptop"),
    (f::core_favorites::id::FORM, "", "manage-access#list"),
    (f::core_files::id::FORM, "", "working-remotely#fetch"),
    (f::node_device::id::FORM, f::node_device::id::NODE_PAGE, "paxnet-setup#settings"),
    (f::node_device::id::FORM, f::node_device::id::CHANNELS_PAGE, "paxnet-ports"),
    (f::node_device::id::FORM, f::node_device::id::LINKS_PAGE, "paxnet-neighbours#add"),
    (f::node_device::id::FORM, f::node_device::id::NET_PAGE, "paxnet-neighbours#settings"),
    (f::node_device::id::FORM, f::node_device::id::CONVERS_PAGE, "convers-partners#add"),
    (f::node_device::id::FORM, f::node_device::id::MAILBOX_PAGE, "paxnet-mailbox#setup"),
    (f::node_device::id::FORM, f::node_device::id::TEXTS_PAGE, "paxnet-setup#texts"),
    (f::node_device::id::FORM, f::node_device::id::COMMANDS_PAGE, "paxnet-setup#commands"),
    (f::node_device::id::FORM, f::node_device::id::BLOCKED_PAGE, "paxnet-operation#blocked"),
    (f::node_view::id::FORM, "", "paxnet-operation#status"),
    (f::radio_view::id::FORM, "", "pr430#window"),
    (f::modem_view::id::FORM, "", "reference#experiments"),
    (f::waterfall::id::FORM, "", "soundmodem#waterfall"),
    (f::ping::id::FORM, "", "heard-follow#ping"),
    (f::port_check::id::FORM, "", "devices#check"),
    (f::radio_memory::id::FORM, "", "pr430#memories"),
];

/// The forms without a page of their own.
#[rustfmt::skip]
pub const WITHOUT: &[&str] = &[
    // F1 is a channel or a radio port there
    f::main::id::FORM,
    f::connect::id::FORM,
    f::send_file::id::FORM,
    // pages of the settings and of the station database
    f::general::id::FORM,
    f::devices::id::FORM,
    f::files::id::FORM,
    f::display::id::FORM,
    f::monitor::id::FORM,
    f::text_settings::id::FORM,
    f::remote_settings::id::FORM,
    f::sound_settings::id::FORM,
    f::extended::id::FORM,
    f::texts::id::FORM,
    f::sounds::id::FORM,
    f::remote_commands::id::FORM,
    // questions, colours, progress
    f::message_box::id::FORM,
    f::overwrite_append::id::FORM,
    f::color_dialog::id::FORM,
    f::station_progress::id::FORM,
    f::splash::id::FORM,
    f::unhandled_exception::id::FORM,
];

/// The page of a kind of device; none for PaxNet, which is no device to choose.
pub fn page_of(class: DeviceClass) -> Option<&'static str> {
    Some(match class {
        DeviceClass::Sixpack => "sixpack",
        DeviceClass::Aatis => "aatis",
        DeviceClass::Agwpe => "agwpe",
        DeviceClass::Axip => "axip",
        DeviceClass::Axudp => "axudp",
        DeviceClass::AxudpUsers => "axudp-users",
        DeviceClass::Direwolf => "direwolf",
        DeviceClass::Hostmode => "hostmode",
        DeviceClass::Ipkiss => "ipkiss",
        DeviceClass::Kiss => "kiss",
        // (an experiment has no page)
        DeviceClass::Node | DeviceClass::Paxon | DeviceClass::Addon => return None,
        DeviceClass::Flexnet => "flexnet",
        DeviceClass::Pactor => "pactor",
        DeviceClass::Pr430 => "pr430",
        DeviceClass::Soundmodem => "soundmodem",
        DeviceClass::Srp => "srp",
        DeviceClass::Tnc7multi => "tnc7multi",
    })
}

/// The page for the form `root` as it is shown, `device` the kind of device whose settings
/// it has (several kinds share a form); None for a form without one.
pub fn page_for(root: &Control, device: Option<DeviceClass>) -> Option<&'static str> {
    let rows = || HELP.iter().filter(|(form, ..)| *form == root.name);
    let shown = rows().find(|(_, tab, _)| !tab.is_empty() && is_shown(root, tab));
    if let Some((.., page)) = shown {
        return Some(page);
    }
    let any = rows().find(|(_, tab, _)| tab.is_empty()).map(|(.., page)| *page);
    match device.and_then(page_of) {
        // the shared form names the page of one of its kinds
        Some(page) if !any.is_some_and(|a| a.split('#').next() == Some(page)) => Some(page),
        _ => any,
    }
}

/// Whether `tab` is the page shown of tabs in `c`.
fn is_shown(c: &Control, tab: &str) -> bool {
    c.active_page().is_some_and(|i| c.children[i].name == tab)
        || c.children.iter().any(|c| is_shown(c, tab))
}

/// The address of `page` (with its anchor) in the program's language.
pub fn address(page: &str) -> String {
    format!("https://paxon.app/hb/{}/{page}", i18n::language().code().to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    use i18n::Language;

    #[test]
    fn f1_opens_the_page_of_the_tab_and_of_the_device() {
        let fonts = crate::resources::fonts();
        let mut settings = crate::settings_form::compose(Language::German, &fonts);
        assert_eq!(page_for(&settings, None), Some("first-start#callsign"));
        let tabs = settings.find_mut(f::settings::id::PAGES).unwrap();
        tabs.set_active_page(f::settings::id::MONITOR_PAGE);
        assert_eq!(page_for(&settings, None), Some("monitor#filter"));

        let mut tnc = f::tnc_device::build(Language::German, &fonts);
        assert_eq!(page_for(&tnc, Some(DeviceClass::Kiss)), Some("kiss#settings"));
        assert_eq!(page_for(&tnc, Some(DeviceClass::Sixpack)), Some("sixpack"));
        assert_eq!(page_for(&tnc, Some(DeviceClass::Direwolf)), Some("direwolf"));
        tnc.find_mut(f::tnc_device::id::PAGES).unwrap().set_active_page(AX25_PAGE);
        assert_eq!(page_for(&tnc, Some(DeviceClass::Sixpack)), Some("ax25#page"));

        let main = f::main::build(Language::German, &fonts);
        assert_eq!(page_for(&main, None), None);
    }

    #[test]
    fn addresses_are_in_the_language_of_the_program() {
        i18n::isolate_thread();
        i18n::set_language(Language::French);
        assert_eq!(address("help#start"), "https://paxon.app/hb/fr/help#start");
    }
}
