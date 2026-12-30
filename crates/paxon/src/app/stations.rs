//! The station database dialog with its dialogs for a new station and a password, on the
//! program's station database. The pages Texte, Fernsteuerung and Klänge are in station_pages.rs.

use std::cell::RefCell;
use std::rc::Rc;

use crate::settings_form::Reply;
use paxcore::Command;
use stationdb::{
    Entry, GeneralFields, IncomingConnect, PasswordKey, PasswordKind, PasswordMethod, Repository,
    StationType,
};
use widgets::Control;
use widgets::input::{Event, Key, Mods};
use widgets::lists::{self, Row};
use widgets::widget::DialogResult;
use widgets::window::{Context, Flow, FormId};

use i18n::{stations as D, tr};

use super::App;
use super::actions::{LANGUAGES, no_answer};
use super::dialogs::Dialog;
use super::station_pages::{self, StationPages};
use super::ui::{self, Button};
use crate::Forms;
use crate::forms::main::id as main_win;
use crate::forms::sounds::id as sounds;
use crate::forms::station_edit::id as station_edit;
use crate::forms::station_password::id as station_pw;
use crate::forms::stations::id as stations_win;

const STATION_TYPES: [StationType; 6] = StationType::ALL;
const INCOMING: [(IncomingConnect, i18n::Id); 3] = [
    (IncomingConnect::Accept, i18n::my_calls::INCOMING_CONNECT_ACCEPT),
    (IncomingConnect::Ignore, i18n::my_calls::INCOMING_CONNECT_IGNORE),
    (IncomingConnect::Busy, i18n::my_calls::INCOMING_CONNECT_BUSY),
];

/// The station database dialog.
pub(super) struct StationsDialog {
    form: FormId,
    /// The calls of the list, in its order.
    calls: Vec<String>,
    /// The station shown and its fields as they were loaded.
    current: Option<(String, GeneralFields)>,
    /// The texts, remote commands and sounds of the station shown.
    pages: StationPages,
    /// What checking "Firewall" shows in the combo box: the station's own setting as stored,
    /// or as chosen before the box was unchecked; None: the global one.
    own_incoming: Option<IncomingConnect>,
}

/// The dialog for a new station.
struct NewStationDialog;

/// The dialog for a new password or for the password of `key`.
struct PasswordDialog {
    key: Option<PasswordKey>,
}

/// `c` and all controls in it enabled or not.
fn enable_all(c: &mut Control, on: bool) {
    c.enabled = on;
    c.children.iter_mut().for_each(|c| enable_all(c, on));
}

/// The header over the pages of station `call`.
fn station_header(call: Option<&str>) -> String {
    call.map(|c| tr!(D::PROPERTIES_OF, c)).unwrap_or_else(|| "·".into())
}

fn set_combo<S: AsRef<str>>(root: &mut Control, name: &str, items: &[S], index: Option<usize>) {
    if let Some(c) = root.find_mut(name) {
        c.set_items(items, index);
    }
}

/// The place of the language `code` in the combo box: first that of the program, then
/// [`LANGUAGES`].
fn language_index(code: &str) -> usize {
    LANGUAGES.iter().position(|(c, _)| c.eq_ignore_ascii_case(code)).map_or(0, |i| i + 1)
}

/// The language chosen in the combo box; one that this window does not know stays while the
/// choice is not changed.
fn chosen_language(index: Option<usize>, loaded: &str) -> String {
    let index = index.unwrap_or(0);
    if index == language_index(loaded) {
        return loaded.to_string();
    }
    index.checked_sub(1).and_then(|i| LANGUAGES.get(i)).map_or("", |(c, _)| c).to_string()
}

/// Selects row `index` of the calls and has it in view, with a few above it (the list keeps its
/// place within its rows when it is drawn).
fn select_call(lv: &mut lists::ListViewState, index: Option<usize>) {
    lists::select_row(lv, index);
    if let Some(i) = index {
        lv.top = i.saturating_sub(3);
    }
}

fn combo_index(root: &Control, name: &str) -> Option<usize> {
    root.find(name).and_then(Control::selected)
}

impl Dialog for StationsDialog {
    fn event(&mut self, app: &mut App, forms: &Forms, cx: &mut Context, event: &Event) -> Flow {
        let s = self;
        match event {
            Event::Change(n) if n == stations_win::CALLSIGNS => {
                app.store_station(s, cx.root());
                let call = cx
                    .root()
                    .find_list(stations_win::CALLSIGNS)
                    .and_then(lists::selected_row)
                    .and_then(|i| s.calls.get(i).cloned());
                app.show_station(cx, s, call);
            }
            Event::Change(n) if n == stations_win::PASSWORDS => {
                let sel = cx
                    .root()
                    .find_list(stations_win::PASSWORDS)
                    .and_then(lists::selected_row)
                    .is_some();
                ui::set_enabled(cx.root(), stations_win::REMOVE_PASSWORD, sel);
                ui::set_enabled(cx.root(), stations_win::EDIT_PASSWORD, sel);
            }
            // a double click edits the password selected, else adds one
            Event::DoubleClick(n) if n == stations_win::PASSWORDS => {
                if !app.edit_password(forms, cx, s) {
                    app.open_password(forms, cx, s, None);
                }
            }
            Event::Change(n) if n == stations_win::STATION_TYPE => {
                app.store_station_type(s, cx.root())
            }
            Event::Change(n) => {
                let entry = s.current.as_ref().and_then(|(c, _)| app.station(c));
                s.pages.change(cx.root(), n, entry.as_ref(), &app.config);
            }
            Event::Click(n) if s.pages.click(cx.root(), n, &app.config) => {}
            Event::Click(n) => match n.as_str() {
                stations_win::CLOSE => {
                    app.store_station(s, cx.root());
                    return Flow::Close(DialogResult::Cancel);
                }
                sounds::WAVE_PLAY => {
                    let t = ui::text(cx.root(), sounds::WAVE_FILE);
                    if !t.is_empty() {
                        app.settings_reply(cx, None, Reply::PlayWav(t));
                    }
                }
                sounds::WAVE_BROWSE => {
                    if let Some(f) = app.pick_wav() {
                        ui::set_text(cx.root(), sounds::WAVE_FILE, &f);
                    }
                }
                sounds::SCHEME_LOAD => {
                    if let Some(scheme) = app.pick_scheme_to_load() {
                        let entry = s.current.as_ref().and_then(|(c, _)| app.station(c));
                        s.pages.scheme_loaded(cx.root(), &scheme, entry.as_ref(), &app.config);
                    }
                }
                sounds::SCHEME_SAVE => {
                    if let Some(path) = app.pick_scheme_to_save() {
                        let entry = s.current.as_ref().and_then(|(c, _)| app.station(c));
                        let sounds = s.pages.scheme_sounds(cx.root(), entry.as_ref(), &app.config);
                        app.write_scheme(&path, &sounds);
                    }
                }
                // checked: the station's own setting (the global one if it has none);
                // unchecked: the choice is kept for checking again, the global one shown
                stations_win::FIREWALL => {
                    let root = cx.root();
                    let on = ui::checked(root, stations_win::FIREWALL);
                    let global = app.config.general.incoming_connects;
                    let shown = combo_index(root, stations_win::INCOMING)
                        .and_then(|i| INCOMING.get(i))
                        .map(|(c, _)| *c);
                    let show = if on {
                        s.own_incoming.unwrap_or(global)
                    } else {
                        if s.current.is_some() {
                            s.own_incoming = shown;
                        }
                        global
                    };
                    if let Some(c) = root.find_mut(stations_win::INCOMING) {
                        c.set_selected(INCOMING.iter().position(|(i, _)| *i == show));
                    }
                    ui::set_enabled(root, stations_win::INCOMING, on);
                    ui::set_enabled(root, stations_win::INCOMING_LABEL, on);
                }
                stations_win::ADD_CALLSIGN => {
                    let call = app.connection_without_station().unwrap_or_default();
                    app.open_new_station(forms, cx, &call);
                }
                stations_win::REMOVE_CALLSIGN => app.ask_remove_station(forms, cx, s),
                stations_win::ADD_PASSWORD => app.open_password(forms, cx, s, None),
                stations_win::EDIT_PASSWORD => {
                    app.edit_password(forms, cx, s);
                }
                stations_win::REMOVE_PASSWORD => {
                    let i =
                        cx.root().find_list(stations_win::PASSWORDS).and_then(lists::selected_row);
                    if let (Some(k), Some((call, _))) =
                        (i.and_then(|i| app.password_keys(s).get(i).cloned()), s.current.clone())
                    {
                        app.update_station(&call, |e| e.delete_password(&k));
                        app.store_station(s, cx.root());
                        app.show_station(cx, s, Some(call));
                    }
                }
                _ => {}
            },
            _ => {}
        }
        Flow::Continue
    }

    /// Del removes the station, Ins adds one (while the list has the focus).
    fn key(
        &mut self,
        app: &mut App,
        forms: &Forms,
        cx: &mut Context,
        key: Key,
        mods: Mods,
    ) -> Option<Flow> {
        if mods != Mods::default() || cx.focused().as_deref() != Some(stations_win::CALLSIGNS) {
            return None;
        }
        match key {
            Key::Delete => app.ask_remove_station(forms, cx, self),
            Key::Insert => {
                let call = app.connection_without_station().unwrap_or_default();
                app.open_new_station(forms, cx, &call);
            }
            // renaming a station is not possible: a beep (with a station selected)
            Key::F(2) => {
                let selected = cx
                    .root()
                    .find_list(stations_win::CALLSIGNS)
                    .is_some_and(|lv| lists::selected_row(lv).is_some());
                if selected {
                    app.ui.host.beep();
                }
            }
            _ => return None,
        }
        Some(Flow::UsedUp)
    }

    /// The station shown is stored also when closed with [X] or Alt+F4.
    fn closed(
        mut self: Box<Self>,
        app: &mut App,
        _: &Forms,
        _: &mut Context,
        _: DialogResult,
        root: &mut Control,
    ) {
        app.store_station(&mut self, root);
    }
}

impl Dialog for NewStationDialog {
    fn closed(
        self: Box<Self>,
        app: &mut App,
        forms: &Forms,
        cx: &mut Context,
        result: DialogResult,
        root: &mut Control,
    ) {
        if result == DialogResult::Ok {
            app.add_station(forms, cx, &ui::text(root, station_edit::CALL));
        }
    }
}

impl Dialog for PasswordDialog {
    fn event(&mut self, _: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        if matches!(event, Event::Change(_)) {
            let root = cx.root();
            let ok = stationdb::password_dialog_ok(
                &ui::text(root, station_pw::MY_CALL),
                &ui::text(root, station_pw::PASSWORD),
            );
            ui::set_enabled(root, station_pw::OK, ok);
        }
        Flow::Continue
    }

    fn closed(
        self: Box<Self>,
        app: &mut App,
        _: &Forms,
        cx: &mut Context,
        result: DialogResult,
        root: &mut Control,
    ) {
        if result != DialogResult::Ok {
            return;
        }
        let old = self.key;
        app.with_dialog_of::<StationsDialog, _>(|app, s| {
            let Some((call, _)) = s.current.clone() else { return };
            // as typed (the combo box has upper case only), blanks included
            let my_call = ui::text(root, station_pw::MY_CALL).to_uppercase();
            let kind = combo_index(root, station_pw::KIND)
                .and_then(|i| PasswordKind::ALL.get(i).copied())
                .unwrap_or(PasswordKind::User);
            let method = combo_index(root, station_pw::METHOD)
                .and_then(|i| PasswordMethod::ALL.get(i).copied())
                .unwrap_or(PasswordMethod::Baycom);
            let value = ui::text(root, station_pw::PASSWORD);
            if stationdb::password_dialog_ok(&my_call, &value) {
                app.update_station(&call, |e| {
                    e.replace_password(
                        old.as_ref(),
                        PasswordKey::new(&my_call, kind, method),
                        &value,
                    )
                });
            }
            if let Some(r) = cx.get(s.form) {
                app.store_station(s, r);
            }
            app.show_station(cx, s, Some(call));
        });
    }
}

/// The program's copy of the station database. The core holds the database; it sends all
/// stations at its start ([`paxcore::Event::Stations`]) and every change after that
/// ([`paxcore::Event::Station`]). A change made here is made in the copy at once and sent to
/// the core, which sends it back.
pub(super) type StationCopy = Rc<RefCell<Repository>>;

/// The change of the station `call` to `station` (None: deleted), made from the station at
/// the revision `base`: the core refuses it if the station has changed since
/// ([`paxcore::Event::StationRefused`]).
fn change(call: &str, station: Option<Entry>, base: u64) -> Command {
    // (no answer is waited for: a refusal names the station)
    let request = paxcore::RequestId::default();
    Command::ChangeStation { request, call: call.to_string(), station, base }
}

/// Lets `f` change the station `call` in `stations`; with the change for the core if it
/// differs afterwards ([`App::send_station_change`]).
fn update_station<R>(
    stations: &StationCopy,
    call: &str,
    f: impl FnOnce(&mut Entry) -> R,
) -> Option<(R, Option<Command>)> {
    let mut db = stations.borrow_mut();
    let before = db.revision();
    let base = Entry::revision_of(db.get(call));
    let r = db.update(call, f)?;
    let changed = (db.revision() != before)
        .then(|| db.get(call).map(|e| change(call, Some(e.clone()), base)))
        .flatten();
    Some((r, changed))
}

impl App {
    /// The station with exactly this callsign, from the copy.
    pub(super) fn station(&self, call: &str) -> Option<Entry> {
        self.stations.borrow().get(call).cloned()
    }

    /// The name of the station that stands for `call` (`Repository::lookup`).
    pub(super) fn station_name(&self, call: &str) -> Option<String> {
        self.stations.borrow().lookup(call, true).map(|e| e.name.clone())
    }

    /// Lets `f` change the station `call` ([`update_station`]).
    fn update_station<R>(&mut self, call: &str, f: impl FnOnce(&mut Entry) -> R) -> Option<R> {
        let (r, changed) = update_station(&self.stations, call, f)?;
        if let Some(c) = changed {
            self.send_station_change(c);
        }
        Some(r)
    }

    /// Sends a change of a station to the core; its echo ([`App::station_told`]) is known
    /// by the revision of the station sent.
    fn send_station_change(&mut self, command: Command) {
        let mine = match &command {
            Command::ChangeStation { call, station, .. } => {
                Some((call.clone(), Entry::revision_of(station.as_ref())))
            }
            _ => None,
        };
        let sent = self.core.send(command);
        if sent && let Some((call, revision)) = mine {
            self.own_station_changes.entry(call).or_default().push(revision);
        }
        self.change_sent(sent);
    }

    /// Creates a station, in the copy and in the core; an existing one is not overwritten.
    fn add_new_station(&mut self, call: &str) -> Result<(), stationdb::AddError> {
        let e = self.stations.borrow_mut().add(call)?.clone();
        self.send_station_change(change(&e.call.clone(), Some(e), 0));
        Ok(())
    }

    /// Deletes a station, in the copy and in the core; false if the copy has none.
    fn delete_station(&mut self, call: &str) -> bool {
        let base = Entry::revision_of(self.stations.borrow().get(call));
        let deleted = self.stations.borrow_mut().delete(call);
        if deleted {
            self.send_station_change(change(call, None, base));
        }
        deleted
    }

    /// A change of this window came after another one (another window, a remote command):
    /// the station as it is now, and a message.
    pub(super) fn station_refused(&mut self, call: &str, station: Option<Entry>) {
        // the changes sent after the one refused are refused as well: the station as it is
        self.own_station_changes.remove(call);
        self.station_told(call, station);
        self.ui.add_report(i18n::tr!(i18n::main::STATION_REFUSED, call));
    }

    /// The core tells all stations.
    pub(super) fn stations_told(&mut self, all: Vec<Entry>) {
        self.own_station_changes.clear();
        *self.stations.borrow_mut() = Repository::from_entries(all);
    }

    /// The core tells a station as it is now (None: deleted).
    /// The echo of a change of this window leaves the copy alone: it has that change, or one
    /// made after it, which the echo would take back (CC-20).
    pub(super) fn station_told(&mut self, call: &str, station: Option<Entry>) {
        let revision = Entry::revision_of(station.as_ref());
        if let Some(own) = self.own_station_changes.get_mut(call)
            && let Some(i) = own.iter().position(|r| *r == revision)
        {
            own.drain(..=i);
            if own.is_empty() {
                self.own_station_changes.remove(call);
            }
            return;
        }
        let mut db = self.stations.borrow_mut();
        match station {
            Some(e) => {
                db.put(e);
            }
            None => {
                db.delete(call);
            }
        }
        // the changes of the copy go nowhere
        db.take_changes();
    }

    /// The other station of the active channel's connection.
    fn connected_call(&self) -> Option<String> {
        let no = self.model.active;
        self.model.info(no).filter(|_| self.has_connection(no)).map(|i| i.call.clone())
    }

    /// The station that stands for the other one of the active channel's connection
    /// (`Repository::resolve`).
    fn connected_station(&self) -> Option<String> {
        self.stations.borrow().resolve(&self.connected_call()?, true)
    }

    /// The callsign of the active channel's connection if no station stands for it: the one
    /// that a new station is likely for.
    fn connection_without_station(&self) -> Option<String> {
        let call = stationdb::validate_new_call(&self.connected_call()?)?;
        self.stations.borrow().resolve(&call, true).is_none().then_some(call)
    }

    /// The dialog, modeless and owned by the main window (also when the links of the settings
    /// pages open it), with the station of the active channel's connection selected.
    pub(super) fn open_stations(&mut self, forms: &Forms, cx: &mut Context) {
        let connected = self.connected_station();
        // open already: it comes to the front
        if let Some((form, _)) = self.dialogs.find_mut::<StationsDialog>() {
            self.with_dialog_of::<StationsDialog, _>(|app, s| {
                let shown = s.current.as_ref().map(|(c, _)| c);
                if connected.is_some() && connected.as_ref() != shown {
                    app.reload_stations(cx, s, connected);
                    app.show_selected(cx, s);
                }
            });
            cx.bring_to_front(form);
            return;
        }
        let fonts = cx.fonts();
        let Ok(mut f) = forms.load(stations_win::FORM, fonts) else { return };
        station_pages::insert_forms(forms, &mut f, fonts);
        let pages = StationPages::init(&mut f, &self.config);
        let types: Vec<&str> =
            STATION_TYPES.iter().map(|t| crate::station_texts::station_type(*t)).collect();
        set_combo(&mut f, stations_win::STATION_TYPE, &types, Some(0));
        let incoming: Vec<&str> = INCOMING.iter().map(|(_, t)| t.text()).collect();
        set_combo(&mut f, stations_win::INCOMING, &incoming, Some(0));
        let languages: Vec<&str> = std::iter::once(tr!(D::LANGUAGE_DEFAULT))
            .chain(LANGUAGES.iter().map(|(_, n)| *n))
            .collect();
        set_combo(&mut f, stations_win::LANGUAGE, &languages, Some(0));
        let calls = self.stations.borrow().calls();
        let shown = connected.or_else(|| calls.first().cloned());
        if let Some(lv) = f.find_list_mut(stations_win::CALLSIGNS) {
            lv.rows = calls.iter().map(|c| Row::new([c.as_str()])).collect();
            select_call(lv, calls.iter().position(|c| Some(c) == shown.as_ref()));
        }
        super::restore_columns(&mut f, &self.dialogs.columns);
        let form = match cx.find(main_win::FORM) {
            Some(main) => cx.show_owned(main, f),
            None => cx.show(f),
        };
        let mut s = StationsDialog { form, calls, current: None, pages, own_incoming: None };
        self.show_station(cx, &mut s, shown);
        self.dialogs.add(form, s);
    }

    /// The fields of the station shown go back to the database: the general page and the
    /// other pages. The database changes only if a value did.
    fn store_station(&mut self, s: &mut StationsDialog, root: &mut Control) {
        let Some((call, loaded)) = s.current.take() else { return };
        let incoming = combo_index(root, stations_win::INCOMING)
            .and_then(|i| INCOMING.get(i))
            .map(|(c, _)| *c);
        let fields = GeneralFields {
            name: ui::text(root, stations_win::NAME),
            notes: ui::text(root, stations_win::NOTES),
            station_type: combo_index(root, stations_win::STATION_TYPE)
                .and_then(|i| STATION_TYPES.get(i).copied())
                .unwrap_or_default(),
            language: chosen_language(combo_index(root, stations_win::LANGUAGE), &loaded.language),
            own_incoming: ui::checked(root, stations_win::FIREWALL) && incoming.is_some(),
            incoming: incoming.unwrap_or_default(),
        };
        // the database counts as changed only if the station differs afterwards
        let config = &self.config;
        let changed = update_station(&self.stations, &call, |e| {
            fields.apply(&loaded, e);
            s.pages.save(root, e, config);
        });
        if let Some((_, Some(c))) = changed {
            self.send_station_change(c);
        }
    }

    /// The type chosen goes to the database at once: it counts for a connection there is.
    fn store_station_type(&mut self, s: &mut StationsDialog, root: &Control) {
        let chosen =
            combo_index(root, stations_win::STATION_TYPE).and_then(|i| STATION_TYPES.get(i));
        if let (Some(t), Some((call, loaded))) = (chosen, &mut s.current) {
            loaded.station_type = *t;
            let call = call.clone();
            self.update_station(&call, |e| e.station_type = *t);
        }
    }

    /// What is typed in the open dialog goes to the core the window still has; its `closed`,
    /// which comes later, then finds no station to store.
    pub(super) fn store_open_station(&mut self, cx: &mut Context) {
        self.with_dialog_of::<StationsDialog, _>(|app, s| {
            if let Some(root) = cx.get(s.form) {
                app.store_station(s, root);
            }
        });
    }

    /// The header of the station shown again, in the language of the program now.
    pub(super) fn station_header_again(&mut self, cx: &mut Context) {
        let Some((form, s)) = self.dialogs.find_mut::<StationsDialog>() else { return };
        let header = station_header(s.current.as_ref().map(|(c, _)| c.as_str()));
        if let Some(root) = cx.get(form) {
            ui::set_caption(root, stations_win::HEADER, &header);
        }
    }

    /// Shows station `call` (none: the pages empty).
    fn show_station(&mut self, cx: &mut Context, s: &mut StationsDialog, call: Option<String>) {
        let global = self.config.general.incoming_connects;
        let entry = call.as_deref().and_then(|c| self.station(c));
        let languages = entry.is_some() && self.core.has_station_languages();
        let Some(root) = cx.get(s.form) else { return };
        let fields = entry.as_ref().map(|e| GeneralFields::from_entry(e, global));
        ui::set_caption(root, stations_win::HEADER, &station_header(call.as_deref()));
        let f = fields.clone().unwrap_or(GeneralFields {
            name: String::new(),
            notes: String::new(),
            station_type: StationType::Unknown,
            language: String::new(),
            own_incoming: false,
            incoming: global,
        });
        ui::set_text(root, stations_win::NAME, &f.name);
        ui::set_text(root, stations_win::NOTES, &f.notes);
        if let Some(c) = root.find_mut(stations_win::STATION_TYPE) {
            c.set_selected(STATION_TYPES.iter().position(|t| *t == f.station_type));
        }
        if let Some(c) = root.find_mut(stations_win::LANGUAGE) {
            c.set_selected(Some(language_index(&f.language)));
        }
        ui::set_enabled(root, stations_win::LANGUAGE, languages);
        ui::set_enabled(root, stations_win::LANGUAGE_LABEL, languages);
        ui::set_checked(root, stations_win::FIREWALL, f.own_incoming);
        if let Some(c) = root.find_mut(stations_win::INCOMING) {
            c.set_selected(INCOMING.iter().position(|(i, _)| *i == f.incoming));
        }
        ui::set_enabled(root, stations_win::INCOMING, f.own_incoming);
        ui::set_enabled(root, stations_win::INCOMING_LABEL, f.own_incoming);
        let rows: Vec<Row> = entry
            .as_ref()
            .map(|e| {
                crate::station_texts::password_rows(e)
                    .into_iter()
                    .map(|(c, k, m, _)| Row::new([c, k.to_string(), m.to_string()]))
                    .collect()
            })
            .unwrap_or_default();
        if let Some(lv) = root.find_list_mut(stations_win::PASSWORDS) {
            lv.rows = rows;
        }
        for n in [
            stations_win::NAME,
            stations_win::NOTES,
            stations_win::STATION_TYPE,
            stations_win::FIREWALL,
            stations_win::ADD_PASSWORD,
            stations_win::REMOVE_CALLSIGN,
        ] {
            ui::set_enabled(root, n, entry.is_some());
        }
        ui::set_enabled(root, stations_win::REMOVE_PASSWORD, false);
        ui::set_enabled(root, stations_win::EDIT_PASSWORD, false);
        // the texts, sounds and remote commands are a station's: without one, none can be
        // set; with one, the pages enable what depends on their own controls again
        for page in [stations_win::TEXTS_PAGE, stations_win::SOUNDS_PAGE, stations_win::REMOTE_PAGE]
        {
            if let Some(p) = root.find_mut(page) {
                p.children.iter_mut().for_each(|c| enable_all(c, entry.is_some()));
            }
        }
        if entry.is_some() {
            s.pages.set_new_call(root, entry.as_ref(), &self.config);
        }
        s.current = call.zip(fields);
        s.own_incoming = entry.as_ref().and_then(|e| e.incoming_connect);
    }

    /// The password keys of the station shown, in the list's order.
    fn password_keys(&self, s: &StationsDialog) -> Vec<PasswordKey> {
        let Some((call, _)) = s.current.as_ref() else { return Vec::new() };
        self.station(call)
            .map(|e| {
                crate::station_texts::password_rows(&e).into_iter().map(|(_, _, _, k)| k).collect()
            })
            .unwrap_or_default()
    }

    /// The dialog for a new station, with `text`: the callsign of the connection, or the input
    /// after an invalid callsign.
    fn open_new_station(&mut self, forms: &Forms, cx: &mut Context, text: &str) {
        let Ok(mut f) = forms.load(station_edit::FORM, cx.fonts()) else { return };
        if !text.is_empty() {
            ui::set_text(&mut f, station_edit::CALL, text);
        }
        let form = self.dialogs.show_modal(cx, f, NewStationDialog);
        // the text is selected: typing replaces it
        cx.set_focus(form, station_edit::CALL);
    }

    /// Asks before the station shown is removed.
    fn ask_remove_station(&mut self, forms: &Forms, cx: &mut Context, s: &StationsDialog) {
        if let Some((call, _)) = s.current.clone() {
            self.ask(
                forms,
                cx,
                tr!(D::REMOVE_CAPTION),
                tr!(D::REMOVE),
                &[Button::Yes, Button::No],
                move |app: &mut App, _: &Forms, cx: &mut Context, r| {
                    if r == DialogResult::Yes {
                        app.remove_station(cx, &call)
                    }
                },
            );
        }
    }

    /// Edits the password selected in the dialog; false without a selection.
    fn edit_password(&mut self, forms: &Forms, cx: &mut Context, s: &StationsDialog) -> bool {
        let i = cx.root().find_list(stations_win::PASSWORDS).and_then(lists::selected_row);
        let Some(k) = i.and_then(|i| self.password_keys(s).get(i).cloned()) else { return false };
        self.open_password(forms, cx, s, Some(k));
        true
    }

    /// The password dialog for a new password or the one of `key`.
    fn open_password(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        s: &StationsDialog,
        key: Option<PasswordKey>,
    ) {
        let Ok(mut f) = forms.load(station_pw::FORM, cx.fonts()) else { return };
        let calls: Vec<String> = self.config.my_calls.iter().map(|m| m.call.clone()).collect();
        set_combo(&mut f, station_pw::MY_CALL, &calls, None);
        let kinds: Vec<&str> =
            PasswordKind::ALL.iter().map(|k| crate::station_texts::password_kind(*k)).collect();
        set_combo(&mut f, station_pw::KIND, &kinds, Some(0));
        // (Winlink is the last one, so the others keep their places without it)
        let winlink = self.core.has_winlink_passwords();
        let known = |m: &&PasswordMethod| winlink || **m != PasswordMethod::Winlink;
        let methods: Vec<&str> =
            PasswordMethod::ALL.iter().filter(known).map(|m| m.text()).collect();
        set_combo(&mut f, station_pw::METHOD, &methods, Some(0));
        if let Some(k) = &key {
            ui::set_text(&mut f, station_pw::MY_CALL, &k.my_call);
            if let Some(c) = f.find_mut(station_pw::KIND) {
                c.set_selected(PasswordKind::ALL.iter().position(|x| *x == k.kind));
            }
            if let Some(c) = f.find_mut(station_pw::METHOD) {
                c.set_selected(PasswordMethod::ALL.iter().position(|x| *x == k.method));
            }
            let call = s.current.as_ref().map(|(c, _)| c.clone()).unwrap_or_default();
            let value = self
                .station(&call)
                .map(|e| e.password(&k.my_call, k.kind, k.method).to_string())
                .unwrap_or_default();
            ui::set_text(&mut f, station_pw::PASSWORD, &value);
        } else if let Some(c) = calls.first() {
            ui::set_text(&mut f, station_pw::MY_CALL, c);
        }
        let ok = stationdb::password_dialog_ok(
            &ui::text(&f, station_pw::MY_CALL),
            &ui::text(&f, station_pw::PASSWORD),
        );
        ui::set_enabled(&mut f, station_pw::OK, ok);
        // the caption; the own call of a password is not changed
        use i18n::station_password as P;
        let caption = if key.is_some() { P::EDIT_PASSWORD } else { P::ADD_PASSWORD };
        f.set_caption(caption.text());
        ui::set_enabled(&mut f, station_pw::MY_CALL, key.is_none());
        self.dialogs.show_modal(cx, f, PasswordDialog { key });
    }

    /// A new station, selected; a station of the list is only selected. An invalid callsign is
    /// reported and the dialog opens again with the input.
    fn add_station(&mut self, forms: &Forms, cx: &mut Context, input: &str) {
        // a blank anywhere, leading and trailing ones too, makes the callsign invalid
        let Some(call) = stationdb::validate_new_call(input) else {
            let input = input.to_string();
            let again = move |app: &mut App, forms: &Forms, cx: &mut Context, _| {
                app.open_new_station(forms, cx, &input)
            };
            self.ask(forms, cx, "Paxon", tr!(D::INVALID_CALLSIGN), &[Button::Ok], again);
            return;
        };
        self.with_dialog_of::<StationsDialog, _>(|app, s| {
            let listed = s.calls.contains(&call);
            // adding does not overwrite an existing station; one created meanwhile elsewhere
            // (a remote command) is reported and shown
            if !listed && app.add_new_station(&call).is_err() {
                app.ask(forms, cx, "Paxon", tr!(D::STATION_EXISTS), &[Button::Ok], no_answer);
            }
            app.reload_stations(cx, s, Some(call));
            app.show_selected(cx, s);
            cx.set_focus(s.form, stations_win::CALLSIGNS);
        });
    }

    /// Removes the station after "Ja".
    fn remove_station(&mut self, cx: &mut Context, call: &str) {
        self.with_dialog_of::<StationsDialog, _>(|app, s| {
            let i = s.calls.iter().position(|c| c == call).unwrap_or(0);
            let left: Vec<&String> = s.calls.iter().filter(|c| *c != call).collect();
            let next = left.get(i.min(left.len().saturating_sub(1))).map(|c| (*c).clone());
            let deleted = app.delete_station(call);
            // not deleted: a beep, the station stays shown (and its changes are kept)
            if !deleted {
                app.ui.host.beep();
                return;
            }
            s.current = None;
            app.reload_stations(cx, s, next);
        });
    }

    /// Has the station selected in view.
    fn show_selected(&self, cx: &mut Context, s: &StationsDialog) {
        if let Some(lv) = cx.get(s.form).and_then(|r| r.find_list_mut(stations_win::CALLSIGNS)) {
            select_call(lv, lists::selected_row(lv));
        }
    }

    /// The list of calls again, `select` shown.
    fn reload_stations(
        &mut self,
        cx: &mut Context,
        s: &mut StationsDialog,
        select: Option<String>,
    ) {
        if let Some(r) = cx.get(s.form) {
            self.store_station(s, r);
        }
        let calls = self.stations.borrow().calls();
        let index = select.as_ref().and_then(|c| calls.iter().position(|x| x == c));
        if let Some(lv) = cx.get(s.form).and_then(|r| r.find_list_mut(stations_win::CALLSIGNS)) {
            lv.rows = calls.iter().map(|c| Row::new([c.as_str()])).collect();
            lists::select_row(lv, index);
        }
        s.calls = calls;
        self.show_station(cx, s, select);
    }
}
