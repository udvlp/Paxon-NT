//! The program's forms: the layout and the texts of each window, dialog and settings
//! page. `build` makes a form with the texts of a language, laid out.

use i18n::Language;
use widgets::{Control, Fonts};

pub mod add_device;
pub mod addon_device;
pub mod agwpe_device;
pub mod allow_client;
pub mod axip_device;
pub mod axudp_device;
pub mod axudp_users_device;
pub mod backup;
pub mod backup_restore;
pub mod beacon;
pub mod beacons;
pub mod callsign;
pub mod color_dialog;
pub mod command;
pub mod connect;
pub mod core_connection;
pub mod core_favorites;
pub mod core_files;
pub mod devices;
pub mod display;
pub mod dsl;
pub mod experiments;
pub mod extended;
pub mod files;
pub mod find;
pub mod flexnet_device;
pub mod follow;
pub mod general;
pub mod hostmode_device;
pub mod info;
pub mod ipkiss_device;
pub mod languages;
pub mod link_inspector;
pub mod main;
pub mod message_box;
pub mod modem_view;
pub mod monitor;
pub mod node_device;
pub mod node_view;
pub mod overwrite_append;
pub mod pactor_device;
pub mod paxon_device;
pub mod ping;
pub mod port_check;
pub mod pr430_device;
pub mod radio_memory;
pub mod radio_view;
pub mod remote_access;
pub mod remote_commands;
pub mod remote_settings;
pub mod send_file;
pub mod send_file_parts;
pub mod send_file_picture;
pub mod send_file_templates;
pub mod settings;
pub mod shared;
pub mod sound_settings;
pub mod soundmodem_device;
pub mod sounds;
pub mod splash;
pub mod station_edit;
pub mod station_password;
pub mod station_progress;
pub mod stations;
pub mod text_settings;
pub mod texts;
pub mod tnc7multi_device;
pub mod tnc_device;
pub mod unhandled_exception;
pub mod waterfall;

/// Names of the controls for the name of a device, which all device forms have.
pub mod device_name {
    pub const NAME_LABEL: &str = "name_label";
    pub const NAME: &str = "name";
}

/// Names of the controls of the AX.25 page, which the AXUDP, AXIP and TNC device forms share.
pub mod ax25_page {
    pub const AX25_PAGE: &str = "ax25_page";
    pub const MAX_FRAME_LABEL: &str = "max_frame_label";
    pub const RTT_LABEL: &str = "rtt_label";
    pub const TRIES_LABEL: &str = "tries_label";
    pub const MIN_OUTAGE_LABEL: &str = "min_outage_label";
    pub const T2_LABEL: &str = "t2_label";
    pub const T3_LABEL: &str = "t3_label";
    pub const I_POLL_LABEL: &str = "i_poll_label";
    pub const MAX_LINKS_LABEL: &str = "max_links_label";
    pub const MAX_FRAME: &str = "max_frame";
    pub const RTT: &str = "rtt";
    pub const TRIES: &str = "tries";
    pub const MIN_OUTAGE: &str = "min_outage";
    pub const T2: &str = "t2";
    pub const T3: &str = "t3";
    pub const I_POLL: &str = "i_poll";
    pub const MAX_LINKS: &str = "max_links";
    pub const VERSION_LABEL: &str = "version_label";
    pub const VERSION: &str = "version";
    pub const MAX_FRAME_EXT_LABEL: &str = "max_frame_ext_label";
    pub const MAX_FRAME_EXT: &str = "max_frame_ext";
    pub const DIGIPEAT: &str = "digipeat";
    pub const UI_POLL: &str = "ui_poll";
}

/// Makes a form with the texts of a language, laid out.
pub type Build = fn(Language, &Fonts) -> Control;

/// All forms by name.
pub const ALL: &[(&str, Build)] = &[
    (add_device::id::FORM, add_device::build),
    (agwpe_device::id::FORM, agwpe_device::build),
    (node_device::id::FORM, node_device::build),
    (node_view::id::FORM, node_view::build),
    (radio_view::id::FORM, radio_view::build),
    (modem_view::id::FORM, modem_view::build),
    (waterfall::id::FORM, waterfall::build),
    (ping::id::FORM, ping::build),
    (port_check::id::FORM, port_check::build),
    (radio_memory::id::FORM, radio_memory::build),
    (axip_device::id::FORM, axip_device::build),
    (axudp_device::id::FORM, axudp_device::build),
    (axudp_users_device::id::FORM, axudp_users_device::build),
    (ipkiss_device::id::FORM, ipkiss_device::build),
    (pactor_device::id::FORM, pactor_device::build),
    (paxon_device::id::FORM, paxon_device::build),
    (callsign::id::FORM, callsign::build),
    (color_dialog::id::FORM, color_dialog::build),
    (command::id::FORM, command::build),
    (connect::id::FORM, connect::build),
    (core_connection::id::FORM, core_connection::build),
    (core_favorites::id::FORM, core_favorites::build),
    (core_files::id::FORM, core_files::build),
    (remote_access::id::FORM, remote_access::build),
    (allow_client::id::FORM, allow_client::build),
    (devices::id::FORM, devices::build),
    (display::id::FORM, display::build),
    (experiments::id::FORM, experiments::build),
    (extended::id::FORM, extended::build),
    (files::id::FORM, files::build),
    (find::id::FORM, find::build),
    (flexnet_device::id::FORM, flexnet_device::build),
    (follow::id::FORM, follow::build),
    (beacon::id::FORM, beacon::build),
    (beacons::id::FORM, beacons::build),
    (backup::id::FORM, backup::build),
    (backup_restore::id::FORM, backup_restore::build),
    (send_file_picture::id::FORM, send_file_picture::build),
    (general::id::FORM, general::build),
    (hostmode_device::id::FORM, hostmode_device::build),
    (info::id::FORM, info::build),
    (languages::id::FORM, languages::build),
    (link_inspector::id::FORM, link_inspector::build),
    (main::id::FORM, main::build),
    (message_box::id::FORM, message_box::build),
    (monitor::id::FORM, monitor::build),
    (overwrite_append::id::FORM, overwrite_append::build),
    (pr430_device::id::FORM, pr430_device::build),
    (remote_settings::id::FORM, remote_settings::build),
    (remote_commands::id::FORM, remote_commands::build),
    (send_file::id::FORM, send_file::build),
    (send_file_parts::id::FORM, send_file_parts::build),
    (send_file_templates::id::FORM, send_file_templates::build),
    (settings::id::FORM, settings::build),
    (sound_settings::id::FORM, sound_settings::build),
    (soundmodem_device::id::FORM, soundmodem_device::build),
    (addon_device::id::FORM, addon_device::build),
    (sounds::id::FORM, sounds::build),
    (splash::id::FORM, splash::build),
    (stations::id::FORM, stations::build),
    (station_edit::id::FORM, station_edit::build),
    (station_password::id::FORM, station_password::build),
    (station_progress::id::FORM, station_progress::build),
    (text_settings::id::FORM, text_settings::build),
    (texts::id::FORM, texts::build),
    (tnc7multi_device::id::FORM, tnc7multi_device::build),
    (tnc_device::id::FORM, tnc_device::build),
    (unhandled_exception::id::FORM, unhandled_exception::build),
];

/// The form `name` of [`ALL`].
pub fn by_name(name: &str) -> Option<Build> {
    ALL.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, b)| *b)
}
