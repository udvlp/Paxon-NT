//! The actions of the main window (its menus, toolbar and console menus) as a type, and
//! which of them are enabled and checked as functions of the state they depend on, apart from
//! the form that shows it.

use crate::forms::main::id as main_win;
use widgets::Control;

use super::ui;

/// What a menu or toolbar item of the main window does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum MainAction {
    Send,
    Save,
    Stop,
    /// File, the frames into a file for Wireshark (not in Paxon 3).
    RecordMonitor,
    /// File, backups and the diagnosis package (not in Paxon 3).
    Backup,
    /// The core switcher, Add another computer (not in Paxon 3).
    CoreConnection,
    /// The core switcher, Reachable from other computers: the core's address for other
    /// computers, the clients' keys (not in Paxon 3).
    RemoteAccess,
    /// The core switcher, Manage: its favourites (not in Paxon 3).
    CoreFavorites,
    /// File › Files on …: the folders of a core on another computer (not in Paxon 3).
    CoreFiles,
    /// The core switcher, Update …: a core on another computer, older than the window (not in
    /// Paxon 3).
    CoreUpdate,
    /// Running without a window, Stop core: the core of its own ends, with all its windows (not
    /// in Paxon 3).
    CoreStop,
    Exit,
    Connect,
    Disconnect,
    /// Connection, a text sent as UI frame, once or again and again (not in Paxon 3).
    Beacon,
    LocalEcho,
    /// Connection, character set (not in Paxon 3).
    CharsetAuto,
    CharsetLatin1,
    CharsetUtf8,
    Changeover,
    Breakin,
    Cut,
    Copy,
    Paste,
    Delete,
    SelectAll,
    /// Edit, find in the console (not in Paxon 3), and find the next match.
    Find,
    FindNext,
    ClearConsole,
    /// The settings on the devices' page (the devices' symbol in the menu bar).
    DeviceSettings,
    /// View, the link inspector (not in Paxon 3).
    LinkInspector,
    /// View, a connection of others read along (not in Paxon 3), and that of the frame at the
    /// caret of the monitor (its menu).
    FollowConnection,
    FollowThis,
    /// View, the window of PaxNet (not in Paxon 3).
    NodeView,
    /// View, the transceiver the settings tune (not in Paxon 3).
    RadioView,
    ModemView,
    /// View, the spectrum of what the soundmodem records (not in Paxon 3).
    Waterfall,
    ToolbarNoText,
    ToolbarTextRight,
    ToolbarTextBottom,
    Settings,
    /// Tools › PaxNet: the settings of the node.
    NodeSettings,
    /// Tools › Ping, and the menu of a station heard (not in Paxon 3).
    Ping,
    /// The menu of a station heard: the connect dialog with it.
    HeardConnect,
    Language,
    Stations,
    /// Info › Handbook: the handbook on paxon.app in the browser (not in Paxon 3).
    Handbook,
    /// Info › Website: paxon.app in the browser (Paxon 3: the help).
    Website,
    Info,
    /// Info, look for a new version (not in Paxon 3).
    CheckUpdates,
    /// The hint of the channel (the menu of a channel button).
    Hint,
    BoxRead,
    BoxErase,
    BoxUncheck,
    BoxRun,
}

impl MainAction {
    pub(crate) const ALL: [MainAction; 55] = [
        MainAction::Send,
        MainAction::Save,
        MainAction::Stop,
        MainAction::RecordMonitor,
        MainAction::Backup,
        MainAction::CoreConnection,
        MainAction::RemoteAccess,
        MainAction::CoreFavorites,
        MainAction::CoreFiles,
        MainAction::CoreUpdate,
        MainAction::CoreStop,
        MainAction::Exit,
        MainAction::Connect,
        MainAction::Disconnect,
        MainAction::Beacon,
        MainAction::LocalEcho,
        MainAction::CharsetAuto,
        MainAction::CharsetLatin1,
        MainAction::CharsetUtf8,
        MainAction::Changeover,
        MainAction::Breakin,
        MainAction::Cut,
        MainAction::Copy,
        MainAction::Paste,
        MainAction::Delete,
        MainAction::SelectAll,
        MainAction::Find,
        MainAction::FindNext,
        MainAction::ClearConsole,
        MainAction::DeviceSettings,
        MainAction::LinkInspector,
        MainAction::FollowConnection,
        MainAction::FollowThis,
        MainAction::NodeView,
        MainAction::RadioView,
        MainAction::ModemView,
        MainAction::Waterfall,
        MainAction::ToolbarNoText,
        MainAction::ToolbarTextRight,
        MainAction::ToolbarTextBottom,
        MainAction::Settings,
        MainAction::NodeSettings,
        MainAction::Ping,
        MainAction::HeardConnect,
        MainAction::Language,
        MainAction::Stations,
        MainAction::Handbook,
        MainAction::Website,
        MainAction::Info,
        MainAction::CheckUpdates,
        MainAction::Hint,
        MainAction::BoxRead,
        MainAction::BoxErase,
        MainAction::BoxUncheck,
        MainAction::BoxRun,
    ];

    /// The name of the action in the form (`Action` of its items, or the name of an item
    /// without one).
    pub(crate) fn name(self) -> &'static str {
        match self {
            MainAction::Send => main_win::SEND,
            MainAction::Save => main_win::SAVE,
            MainAction::Stop => main_win::STOP,
            MainAction::RecordMonitor => main_win::RECORD_MONITOR,
            MainAction::Backup => main_win::BACKUP,
            MainAction::CoreConnection => main_win::CORE_CONNECTION,
            MainAction::RemoteAccess => main_win::REMOTE_ACCESS,
            MainAction::CoreFavorites => main_win::CORE_FAVORITES,
            MainAction::CoreFiles => main_win::CORE_FILES,
            MainAction::CoreUpdate => main_win::CORE_UPDATE,
            MainAction::CoreStop => main_win::CORE_STOP,
            MainAction::Exit => main_win::EXIT,
            MainAction::Connect => main_win::CONNECT,
            MainAction::Disconnect => main_win::DISCONNECT,
            MainAction::Beacon => main_win::BEACON,
            MainAction::LocalEcho => main_win::LOCAL_ECHO,
            MainAction::CharsetAuto => main_win::CHARSET_AUTO,
            MainAction::CharsetLatin1 => main_win::CHARSET_LATIN1,
            MainAction::CharsetUtf8 => main_win::CHARSET_UTF8,
            MainAction::Changeover => main_win::CHANGEOVER,
            MainAction::Breakin => main_win::BREAKIN,
            MainAction::Cut => main_win::CUT,
            MainAction::Copy => main_win::COPY,
            MainAction::Paste => main_win::PASTE,
            MainAction::Delete => main_win::DELETE,
            MainAction::SelectAll => main_win::SELECT_ALL,
            MainAction::Find => main_win::FIND,
            MainAction::FindNext => main_win::FIND_NEXT,
            MainAction::ClearConsole => main_win::CLEAR_CONSOLE,
            MainAction::DeviceSettings => main_win::DEVICE_SETTINGS,
            MainAction::LinkInspector => main_win::LINK_INSPECTOR,
            MainAction::FollowConnection => main_win::FOLLOW_CONNECTION,
            MainAction::FollowThis => main_win::FOLLOW_THIS,
            MainAction::NodeView => main_win::NODE_VIEW,
            MainAction::RadioView => main_win::RADIO_VIEW,
            MainAction::ModemView => main_win::MODEM_VIEW,
            MainAction::Waterfall => main_win::WATERFALL,
            MainAction::ToolbarNoText => main_win::TOOLBAR_NO_TEXT,
            MainAction::ToolbarTextRight => main_win::TOOLBAR_TEXT_RIGHT,
            MainAction::ToolbarTextBottom => main_win::TOOLBAR_TEXT_BOTTOM,
            MainAction::Settings => main_win::SETTINGS,
            MainAction::NodeSettings => main_win::NODE_SETTINGS,
            MainAction::Ping => main_win::PING,
            MainAction::HeardConnect => main_win::HEARD_CONNECT,
            MainAction::Language => main_win::LANGUAGE,
            MainAction::Stations => main_win::STATIONS,
            MainAction::Handbook => main_win::HANDBOOK,
            MainAction::Website => main_win::WEBSITE,
            MainAction::Info => main_win::INFO,
            MainAction::CheckUpdates => main_win::CHECK_UPDATES,
            MainAction::Hint => main_win::HINT,
            MainAction::BoxRead => main_win::BOX_READ,
            MainAction::BoxErase => main_win::BOX_ERASE,
            MainAction::BoxUncheck => main_win::BOX_UNCHECK,
            MainAction::BoxRun => main_win::BOX_RUN,
        }
    }

    /// The action of this name.
    pub(crate) fn from_name(name: &str) -> Option<MainAction> {
        MainAction::ALL.into_iter().find(|a| a.name() == name)
    }

    /// What a click on the menu or toolbar item `item` of the main window `root` runs: the
    /// `Action` of the item, else the action named as the item; None for anything else that
    /// is clicked there.
    pub(crate) fn of(root: &Control, item: &str) -> Option<MainAction> {
        MainAction::from_name(&crate::action_of(root, item))
    }

    /// The command of the edit menu this action gives to an input line or a console.
    pub(crate) fn edit_command(self) -> Option<widgets::edit::MenuCommand> {
        use widgets::edit::MenuCommand as M;
        Some(match self {
            MainAction::Cut => M::Cut,
            MainAction::Copy => M::Copy,
            MainAction::Paste => M::Paste,
            MainAction::Delete => M::Delete,
            MainAction::SelectAll => M::SelectAll,
            _ => return None,
        })
    }
}

/// What the actions of the active channel depend on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ChannelFacts {
    /// The active channel; 0 is the monitor.
    pub channel: usize,
    /// The channel has a connection (from the connect until the link is gone).
    pub connection: bool,
    /// Local echo of that connection.
    pub connection_echo: bool,
    /// The character set of that connection.
    pub charset: paxcore::Charset,
    /// The connection runs over PACTOR.
    pub pactor: bool,
    /// Local echo as set for new connections.
    pub default_echo: bool,
    /// The channel is written to a file ("Mitschreiben").
    pub logging: bool,
    /// The link inspector of the channel is open.
    pub link_inspector: bool,
    /// The window that reads along a connection is open.
    pub follow: bool,
    /// The core can run a node.
    pub node_known: bool,
    /// There is a node; its window is open.
    pub node: bool,
    pub node_view: bool,
    /// There is a transceiver to tune; its window is open.
    pub radio: bool,
    pub radio_view: bool,
    /// There is a modem that tells how it stands; its window is open.
    pub modem: bool,
    pub modem_view: bool,
    /// There is a soundmodem whose spectrum the core tells; its window is open.
    pub soundmodem: bool,
    pub waterfall: bool,
    /// The core sends TEST frames.
    pub pings: bool,
}

/// The state of the actions that follow the active channel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ActionStates {
    /// Disconnect, Send, Stop and the link inspector: on a channel, not on the monitor.
    pub channel_enabled: bool,
    pub save_checked: bool,
    pub local_echo_enabled: bool,
    pub local_echo_checked: bool,
    /// The character set menu and its items: on a connection, with its character set checked
    /// (without one: Automatic, what the next one starts with).
    pub charset_enabled: bool,
    pub charset: paxcore::Charset,
    /// Changeover, break-in and their menu.
    pub pactor_enabled: bool,
    pub link_inspector_checked: bool,
    pub follow_checked: bool,
    /// The settings of PaxNet can be opened.
    pub node_settings_enabled: bool,
    /// PaxNet is among the devices: the item of its window and the button of its settings show.
    pub node_visible: bool,
    pub node_view_checked: bool,
    /// A transceiver the core tunes is among the devices.
    pub radio_enabled: bool,
    pub radio_view_checked: bool,
    /// A modem tells how it stands: the item of its window shows.
    pub modem_visible: bool,
    pub modem_view_checked: bool,
    /// There is a soundmodem: the item of its waterfall shows.
    pub waterfall_visible: bool,
    pub waterfall_checked: bool,
    pub ping_visible: bool,
}

/// The items of the character set menu and what they choose.
pub(crate) const CHARSETS: [(MainAction, paxcore::Charset); 3] = [
    (MainAction::CharsetAuto, paxcore::Charset::Auto),
    (MainAction::CharsetLatin1, paxcore::Charset::Latin1),
    (MainAction::CharsetUtf8, paxcore::Charset::Utf8),
];

/// The state of the actions for the active channel.
pub(crate) fn action_states(f: &ChannelFacts) -> ActionStates {
    ActionStates {
        channel_enabled: f.channel != 0,
        save_checked: f.logging,
        local_echo_enabled: f.connection,
        // without a connection the check mark shows what the next one starts with
        local_echo_checked: if f.connection { f.connection_echo } else { f.default_echo },
        charset_enabled: f.connection,
        charset: if f.connection { f.charset } else { paxcore::Charset::Latin1 },
        pactor_enabled: f.connection && f.pactor,
        link_inspector_checked: f.link_inspector,
        follow_checked: f.follow,
        node_settings_enabled: f.node_known,
        node_visible: f.node,
        node_view_checked: f.node_view,
        radio_enabled: f.radio,
        radio_view_checked: f.radio_view,
        modem_visible: f.modem,
        modem_view_checked: f.modem_view,
        waterfall_visible: f.soundmodem,
        waterfall_checked: f.waterfall,
        ping_visible: f.pings,
    }
}

/// Sets the actions of the main window `root` and the items that run them.
pub(crate) fn apply_action_states(root: &mut Control, s: &ActionStates) {
    use MainAction as A;
    for a in [A::Disconnect, A::Send, A::Stop, A::LinkInspector] {
        ui::set_action_enabled(root, a.name(), s.channel_enabled);
    }
    ui::set_action_checked(root, A::Save.name(), s.save_checked);
    ui::set_action_enabled(root, A::LocalEcho.name(), s.local_echo_enabled);
    ui::set_action_checked(root, A::LocalEcho.name(), s.local_echo_checked);
    ui::set_action_enabled(root, main_win::CHARSET_MENU, s.charset_enabled);
    for (a, c) in CHARSETS {
        ui::set_action_enabled(root, a.name(), s.charset_enabled);
        ui::set_action_checked(root, a.name(), s.charset == c);
    }
    ui::set_action_enabled(root, A::Changeover.name(), s.pactor_enabled);
    ui::set_action_enabled(root, A::Breakin.name(), s.pactor_enabled);
    ui::set_action_enabled(root, main_win::PACTOR_MENU, s.pactor_enabled);
    ui::set_action_checked(root, A::LinkInspector.name(), s.link_inspector_checked);
    ui::set_action_checked(root, A::FollowConnection.name(), s.follow_checked);
    ui::set_action_enabled(root, A::NodeSettings.name(), s.node_settings_enabled);
    ui::set_action_checked(root, A::NodeView.name(), s.node_view_checked);
    ui::set_action_enabled(root, A::RadioView.name(), s.radio_enabled);
    ui::set_action_checked(root, A::RadioView.name(), s.radio_view_checked);
    ui::set_action_checked(root, A::ModemView.name(), s.modem_view_checked);
    ui::set_action_checked(root, A::Waterfall.name(), s.waterfall_checked);
    root.for_each_item_mut(&mut |i| {
        if [main_win::NODE_VIEW_ITEM, main_win::NODE_SETTINGS_BUTTON].contains(&i.name.as_str()) {
            i.visible = s.node_visible;
        } else if i.name == main_win::MODEM_VIEW_ITEM {
            i.visible = s.modem_visible;
        } else if i.name == main_win::WATERFALL_ITEM {
            i.visible = s.waterfall_visible;
        } else if i.name == main_win::PING_ITEM {
            i.visible = s.ping_visible;
        }
    });
}

/// Where the focus of the main window went, as far as the edit actions care.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FocusTarget {
    /// The input line of the active channel.
    Input,
    /// The console of the active channel (the monitor's on channel 0).
    Console,
    /// Any other control.
    Other,
}

/// Cut, Copy, Paste and Delete.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EditStates {
    pub cut: bool,
    pub copy: bool,
    pub paste: bool,
    pub delete: bool,
}

/// The edit actions after the focus went to `focus`: all of them on the input line, Copy
/// only on the console; None: they stay as they are. With `edit_stale` no control has told
/// its state – a connection was set up or ended on the active channel, Delphi's
/// `UpdateActions(nil)` – and all are disabled until the focus moves again.
pub(crate) fn edit_states(focus: FocusTarget, edit_stale: bool) -> Option<EditStates> {
    if edit_stale {
        return Some(EditStates { cut: false, copy: false, paste: false, delete: false });
    }
    let input = match focus {
        FocusTarget::Input => true,
        FocusTarget::Console => false,
        FocusTarget::Other => return None,
    };
    Some(EditStates { cut: input, copy: true, paste: input, delete: input })
}

/// Sets the edit actions of the main window `root` and the items that run them.
pub(crate) fn apply_edit_states(root: &mut Control, s: &EditStates) {
    use MainAction as A;
    for (a, on) in [(A::Cut, s.cut), (A::Copy, s.copy), (A::Paste, s.paste), (A::Delete, s.delete)]
    {
        ui::set_action_enabled(root, a.name(), on);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_has_its_own_name() {
        let names: std::collections::BTreeSet<&str> =
            MainAction::ALL.iter().map(|a| a.name()).collect();
        assert_eq!(names.len(), MainAction::ALL.len());
        for a in MainAction::ALL {
            assert_eq!(MainAction::from_name(a.name()), Some(a));
        }
        assert_eq!(MainAction::from_name(""), None);
        assert_eq!(MainAction::from_name(main_win::PACTOR_MENU), None);
        assert_eq!(MainAction::from_name(&main_win::SEND.to_uppercase()), None);
    }

    /// Every action is in the main window, as an item's action or an item's name, and an
    /// item is found by its own name as well as by its action.
    #[test]
    fn the_actions_are_those_of_the_main_window() {
        let fonts = crate::resources::fonts();
        let forms = crate::Forms::new(i18n::Language::German);
        let form = forms.load(main_win::FORM, &fonts).unwrap();
        for a in MainAction::ALL {
            // (an action without an item has its shortcut only)
            let item = form.item_of_action(a.name());
            assert!(item.is_some() || form.action(a.name()).is_some(), "{a:?} is not in the form");
            if let Some(item) = item {
                assert_eq!(MainAction::of(&form, &item.name), Some(a), "{}", item.name);
            }
        }
        // every action of the window is one of these, but for those the program does not
        // run (yet)
        let unused: Vec<&str> = form
            .window()
            .unwrap()
            .actions
            .iter()
            .map(|a| a.name.as_str())
            .filter(|n| MainAction::from_name(n).is_none())
            .collect();
        assert_eq!(unused, [main_win::MACROS, main_win::ADD_STATIONS]);
        // every item that runs an action runs one of these
        let unknown = std::cell::RefCell::new(Vec::new());
        form.find_item_by(&|i| {
            if let Some(action) = &i.action
                && MainAction::from_name(action).is_none()
            {
                unknown.borrow_mut().push(action.clone());
            }
            false
        });
        assert_eq!(unknown.into_inner(), Vec::<String>::new());
        assert_eq!(MainAction::of(&form, main_win::PACTOR_MENU), None);
        assert_eq!(MainAction::of(&form, main_win::STATUS_BAR), None);
    }

    #[test]
    fn action_states_follow_the_channel() {
        let facts = |channel, connection, connection_echo, pactor, default_echo| ChannelFacts {
            channel,
            connection,
            connection_echo,
            pactor,
            default_echo,
            ..ChannelFacts::default()
        };
        // (facts, channel, echo enabled, echo checked, pactor)
        let table = [
            // the monitor: nothing to disconnect, send or stop
            (facts(0, false, false, false, false), false, false, false, false),
            (facts(0, false, false, false, true), false, false, true, false),
            // a channel without connection: the echo of the settings, shown but disabled
            (facts(1, false, false, false, true), true, false, true, false),
            (facts(1, false, true, true, false), true, false, false, false),
            // connected: the echo of the connection
            (facts(1, true, true, false, false), true, true, true, false),
            (facts(1, true, false, false, true), true, true, false, false),
            // PACTOR counts on a connection only
            (facts(2, true, false, true, false), true, true, false, true),
            (facts(2, false, false, true, false), true, false, false, false),
        ];
        for (f, channel, echo_enabled, echo_checked, pactor) in table {
            let s = action_states(&f);
            assert_eq!(
                (s.channel_enabled, s.local_echo_enabled, s.local_echo_checked, s.pactor_enabled),
                (channel, echo_enabled, echo_checked, pactor),
                "{f:?}"
            );
            assert!(!s.save_checked && !s.link_inspector_checked);
        }
        // the character set: of the connection, else Latin-1 and disabled
        let utf8 = paxcore::Charset::Utf8;
        let f = ChannelFacts { channel: 1, connection: true, charset: utf8, ..Default::default() };
        let s = action_states(&f);
        assert!(s.charset_enabled && s.charset == utf8);
        let s = action_states(&ChannelFacts { connection: false, ..f });
        assert!(!s.charset_enabled && s.charset == paxcore::Charset::Latin1);
        let s = action_states(&ChannelFacts { logging: true, ..ChannelFacts::default() });
        assert!(s.save_checked && !s.link_inspector_checked);
    }

    #[test]
    fn edit_states_follow_the_focus() {
        let all = |on| EditStates { cut: on, copy: on, paste: on, delete: on };
        assert_eq!(edit_states(FocusTarget::Input, false), Some(all(true)));
        assert_eq!(
            edit_states(FocusTarget::Console, false),
            Some(EditStates { copy: true, ..all(false) })
        );
        // another control leaves them as they are
        assert_eq!(edit_states(FocusTarget::Other, false), None);
        // no control has told: all off, wherever the focus is
        for f in [FocusTarget::Input, FocusTarget::Console, FocusTarget::Other] {
            assert_eq!(edit_states(f, true), Some(all(false)));
        }
    }

    #[test]
    fn the_states_reach_the_items() {
        let fonts = crate::resources::fonts();
        let forms = crate::Forms::new(i18n::Language::German);
        let mut form = forms.load(main_win::FORM, &fonts).unwrap();
        let enabled = |f: &Control, a: MainAction| f.item_of_action(a.name()).unwrap().enabled;
        let checked = |f: &Control, a: MainAction| f.item_of_action(a.name()).unwrap().checked;
        let on = ActionStates {
            channel_enabled: true,
            save_checked: true,
            local_echo_enabled: true,
            local_echo_checked: true,
            charset_enabled: true,
            charset: paxcore::Charset::Utf8,
            pactor_enabled: true,
            link_inspector_checked: true,
            follow_checked: true,
            node_settings_enabled: true,
            node_visible: true,
            node_view_checked: true,
            radio_enabled: true,
            radio_view_checked: true,
            modem_visible: true,
            modem_view_checked: true,
            waterfall_visible: true,
            waterfall_checked: true,
            ping_visible: true,
        };
        for s in [on, ActionStates::default()] {
            apply_action_states(&mut form, &s);
            use MainAction as A;
            for a in [A::Disconnect, A::Send, A::Stop, A::LinkInspector] {
                assert_eq!(enabled(&form, a), s.channel_enabled, "{a:?}");
            }
            assert_eq!(checked(&form, MainAction::Save), s.save_checked);
            assert_eq!(enabled(&form, MainAction::LocalEcho), s.local_echo_enabled);
            assert_eq!(checked(&form, MainAction::LocalEcho), s.local_echo_checked);
            assert_eq!(form.find_item(main_win::CHARSET_MENU).unwrap().enabled, s.charset_enabled);
            for (a, c) in CHARSETS {
                assert_eq!(enabled(&form, a), s.charset_enabled, "{a:?}");
                assert_eq!(checked(&form, a), s.charset == c, "{a:?}");
            }
            assert_eq!(enabled(&form, MainAction::Changeover), s.pactor_enabled);
            assert_eq!(enabled(&form, MainAction::Breakin), s.pactor_enabled);
            assert_eq!(form.find_item(main_win::PACTOR_MENU).unwrap().enabled, s.pactor_enabled);
            assert_eq!(checked(&form, MainAction::LinkInspector), s.link_inspector_checked);
            assert_eq!(checked(&form, MainAction::FollowConnection), s.follow_checked);
            assert_eq!(enabled(&form, MainAction::NodeSettings), s.node_settings_enabled);
            assert_eq!(checked(&form, MainAction::NodeView), s.node_view_checked);
            assert_eq!(checked(&form, MainAction::RadioView), s.radio_view_checked);
            assert_eq!(checked(&form, MainAction::ModemView), s.modem_view_checked);
            let modem = form.find_item(main_win::MODEM_VIEW_ITEM).unwrap();
            assert_eq!(modem.visible, s.modem_visible);
            assert_eq!(checked(&form, MainAction::Waterfall), s.waterfall_checked);
            let waterfall = form.find_item(main_win::WATERFALL_ITEM).unwrap();
            assert_eq!(waterfall.visible, s.waterfall_visible);
            assert_eq!(form.find_item(main_win::PING_ITEM).unwrap().visible, s.ping_visible);
            assert_eq!(enabled(&form, MainAction::RadioView), s.radio_enabled);
            for name in [main_win::NODE_VIEW_ITEM, main_win::NODE_SETTINGS_BUTTON] {
                assert_eq!(form.find_item(name).unwrap().visible, s.node_visible, "{name}");
            }
        }
        apply_edit_states(
            &mut form,
            &EditStates { cut: false, copy: true, paste: false, delete: true },
        );
        assert!(!enabled(&form, MainAction::Cut) && enabled(&form, MainAction::Copy));
        assert!(!enabled(&form, MainAction::Paste) && enabled(&form, MainAction::Delete));
    }
}
