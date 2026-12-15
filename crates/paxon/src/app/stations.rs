//! The station database dialog with its dialogs for a new station and a password, on the
//! program's station database. The pages Texte, Fernsteuerung and Klänge are in station_pages.rs.

use paxon::settings_form::Reply;
use stationdb::{
    GeneralFields, IncomingConnect, PasswordKey, PasswordKind, PasswordMethod, StationType,
};
use widgets::Control;
use widgets::input::{Event, Key, Mods};
use widgets::lists::{self, Row};
use widgets::widget::DialogResult;
use widgets::window::{Context, Flow, FormId};

use i18n::{stations as D, tr};

use super::App;
use super::actions::Pending;
use super::station_pages::{self, StationPages};
use super::ui::{self, Button};
use crate::Forms;
use paxon::forms::main::id as main_win;
use paxon::forms::sounds::id as sounds;
use paxon::forms::station_edit::id as station_edit;
use paxon::forms::station_password::id as station_pw;
use paxon::forms::stations::id as stations_win;

const STATION_TYPES: [StationType; 6] = [
    StationType::Unknown,
    StationType::Digi,
    StationType::Box,
    StationType::Convers,
    StationType::Terminal,
    StationType::Cluster,
];
const INCOMING: [(IncomingConnect, i18n::Id); 3] = [
    (IncomingConnect::Accept, i18n::my_calls::INCOMING_CONNECT_ACCEPT),
    (IncomingConnect::Ignore, i18n::my_calls::INCOMING_CONNECT_IGNORE),
    (IncomingConnect::Busy, i18n::my_calls::INCOMING_CONNECT_BUSY),
];

/// The station database dialog while it is open.
pub(super) struct StationsDialog {
    form: FormId,
    /// The calls of the list, in its order.
    calls: Vec<String>,
    /// The station shown and its fields as they were loaded.
    current: Option<(String, GeneralFields)>,
    /// The dialog for a new station or a password while open (the password edited).
    new_station: Option<FormId>,
    password: Option<(FormId, Option<PasswordKey>)>,
    /// The texts, remote commands and sounds of the station shown.
    pages: StationPages,
    /// What checking "Firewall" shows in the combo box: the station's own setting as stored,
    /// or as chosen before the box was unchecked; None: the global one.
    own_incoming: Option<IncomingConnect>,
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

fn global_incoming(c: config::IncomingConnect) -> IncomingConnect {
    match c {
        config::IncomingConnect::Accept => IncomingConnect::Accept,
        config::IncomingConnect::Ignore => IncomingConnect::Ignore,
        config::IncomingConnect::Busy => IncomingConnect::Busy,
    }
}

fn set_combo<S: AsRef<str>>(root: &mut Control, name: &str, items: &[S], index: Option<usize>) {
    if let Some(c) = root.find_mut(name) {
        c.set_items(items, index);
    }
}

fn combo_index(root: &Control, name: &str) -> Option<usize> {
    root.find(name).and_then(Control::selected)
}

impl App {
    /// The dialog, modeless and owned by the main window (also when the links of the settings
    /// pages open it).
    pub(super) fn open_stations(&mut self, forms: &Forms, cx: &mut Context) {
        // open already: it comes to the front
        if let Some(s) = &self.ui.stations {
            cx.bring_to_front(s.form);
            return;
        }
        let fonts = cx.fonts();
        let Ok(mut f) = forms.load(stations_win::FORM, fonts) else { return };
        station_pages::insert_forms(forms, &mut f, fonts);
        let pages = StationPages::init(&mut f, fonts, &self.config);
        let types: Vec<&str> =
            STATION_TYPES.iter().map(|t| paxon::station_texts::station_type(*t)).collect();
        set_combo(&mut f, stations_win::STATION_TYPE, &types, Some(0));
        let incoming: Vec<&str> = INCOMING.iter().map(|(_, t)| t.text()).collect();
        set_combo(&mut f, stations_win::INCOMING, &incoming, Some(0));
        let calls: Vec<String> = self.shared.db().sorted().iter().map(|e| e.call.clone()).collect();
        if let Some(lv) = f.find_mut(stations_win::CALLSIGNS) {
            lv.list.rows = calls.iter().map(|c| Row::new([c.as_str()])).collect();
        }
        let form = match cx.find(main_win::FORM) {
            Some(main) => cx.show_owned(main, f),
            None => cx.show(f),
        };
        self.ui.stations = Some(StationsDialog {
            form,
            calls,
            current: None,
            new_station: None,
            password: None,
            pages,
            own_incoming: None,
        });
        let first = self.ui.stations.as_ref().and_then(|s| s.calls.first().cloned());
        self.show_station(cx, first);
    }

    /// The fields of the station shown go back to the database: the general page and the
    /// other pages. The database changes only if a value did.
    fn store_station(&mut self, root: &mut Control) {
        let Some(s) = self.ui.stations.as_mut() else { return };
        let Some((call, loaded)) = s.current.take() else { return };
        let fields = GeneralFields {
            name: ui::text(root, stations_win::NAME),
            notes: ui::text(root, stations_win::NOTES),
            station_type: combo_index(root, stations_win::STATION_TYPE)
                .and_then(|i| STATION_TYPES.get(i).copied())
                .unwrap_or_default(),
            own_incoming: ui::checked(root, stations_win::FIREWALL),
            incoming: combo_index(root, stations_win::INCOMING)
                .and_then(|i| INCOMING.get(i))
                .map(|(c, _)| *c)
                .unwrap_or(IncomingConnect::Default),
        };
        let mut db = self.shared.db();
        // the database counts as changed only if the station differs afterwards
        db.update(&call, |e| {
            fields.apply(&loaded, e);
            s.pages.save(root, e, &self.config);
        });
    }

    /// The header of the station shown again, in the language of the program now.
    pub(super) fn station_header_again(&self, cx: &mut Context) {
        let Some(s) = self.ui.stations.as_ref() else { return };
        let header = station_header(s.current.as_ref().map(|(c, _)| c.as_str()));
        if let Some(root) = cx.get(s.form) {
            ui::set_caption(root, stations_win::HEADER, &header);
        }
    }

    /// Shows station `call` (none: the pages empty).
    fn show_station(&mut self, cx: &mut Context, call: Option<String>) {
        let Some(form) = self.ui.stations.as_ref().map(|s| s.form) else { return };
        let global = global_incoming(self.config.general.incoming_connects);
        let entry = call.as_deref().and_then(|c| self.shared.db().get(c).cloned());
        let Some(root) = cx.get(form) else { return };
        let fields = entry.as_ref().map(|e| GeneralFields::from_entry(e, global));
        ui::set_caption(root, stations_win::HEADER, &station_header(call.as_deref()));
        let f = fields.clone().unwrap_or(GeneralFields {
            name: String::new(),
            notes: String::new(),
            station_type: StationType::Unknown,
            own_incoming: false,
            incoming: global,
        });
        ui::set_text(root, stations_win::NAME, &f.name);
        ui::set_text(root, stations_win::NOTES, &f.notes);
        if let Some(c) = root.find_mut(stations_win::STATION_TYPE) {
            c.set_selected(STATION_TYPES.iter().position(|t| *t == f.station_type));
        }
        ui::set_checked(root, stations_win::FIREWALL, f.own_incoming);
        if let Some(c) = root.find_mut(stations_win::INCOMING) {
            c.set_selected(INCOMING.iter().position(|(i, _)| *i == f.incoming));
        }
        ui::set_enabled(root, stations_win::INCOMING, f.own_incoming);
        ui::set_enabled(root, stations_win::INCOMING_LABEL, f.own_incoming);
        let rows: Vec<Row> = entry
            .as_ref()
            .map(|e| {
                paxon::station_texts::password_rows(e)
                    .into_iter()
                    .map(|(c, k, m, _)| Row::new([c, k.to_string(), m.to_string()]))
                    .collect()
            })
            .unwrap_or_default();
        if let Some(lv) = root.find_mut(stations_win::PASSWORDS) {
            lv.list.rows = rows;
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
        if let Some(s) = self.ui.stations.as_mut() {
            if entry.is_some() {
                s.pages.set_new_call(root, entry.as_ref(), &self.config);
            }
            s.current = call.zip(fields);
            s.own_incoming = entry
                .as_ref()
                .map(|e| e.incoming_connect)
                .filter(|&i| i != IncomingConnect::Default);
        }
    }

    /// The password keys of the station shown, in the list's order.
    fn password_keys(&self) -> Vec<PasswordKey> {
        let Some((call, _)) = self.ui.stations.as_ref().and_then(|s| s.current.as_ref()) else {
            return Vec::new();
        };
        self.shared
            .db()
            .get(call)
            .map(|e| {
                paxon::station_texts::password_rows(e).into_iter().map(|(_, _, _, k)| k).collect()
            })
            .unwrap_or_default()
    }

    /// Events of the station dialogs.
    pub(super) fn stations_event(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        form: &str,
        event: &Event,
    ) -> Option<Flow> {
        let s = self.ui.stations.as_ref()?;
        let id = cx.form();
        if form == station_edit::FORM || form == station_pw::FORM {
            if form == station_pw::FORM && matches!(event, Event::Change(_)) {
                let root = cx.root();
                let ok = stationdb::password_dialog_ok(
                    &ui::text(root, station_pw::MY_CALL),
                    &ui::text(root, station_pw::PASSWORD),
                );
                ui::set_enabled(root, station_pw::OK, ok);
            }
            return Some(Flow::Continue);
        }
        if id != s.form {
            return None;
        }
        match event {
            Event::Change(n) if n == stations_win::CALLSIGNS => {
                self.store_station(cx.root());
                let call = cx
                    .root()
                    .find(stations_win::CALLSIGNS)
                    .and_then(|lv| lists::selected_row(&lv.list))
                    .and_then(|i| self.ui.stations.as_ref().and_then(|s| s.calls.get(i).cloned()));
                self.show_station(cx, call);
            }
            Event::Change(n) if n == stations_win::PASSWORDS => {
                let sel = cx
                    .root()
                    .find(stations_win::PASSWORDS)
                    .and_then(|lv| lists::selected_row(&lv.list))
                    .is_some();
                ui::set_enabled(cx.root(), stations_win::REMOVE_PASSWORD, sel);
                ui::set_enabled(cx.root(), stations_win::EDIT_PASSWORD, sel);
            }
            // a double click edits the password selected, else adds one
            Event::DoubleClick(n) if n == stations_win::PASSWORDS => {
                if !self.edit_password(forms, cx) {
                    self.open_password(forms, cx, None);
                }
            }
            Event::Change(n) => {
                let entry = self
                    .ui
                    .stations
                    .as_ref()
                    .and_then(|s| s.current.as_ref())
                    .and_then(|(c, _)| self.shared.db().get(c).cloned());
                if let Some(s) = self.ui.stations.as_mut() {
                    s.pages.change(cx.root(), n, entry.as_ref(), &self.config);
                }
            }
            Event::Click(n)
                if self
                    .ui
                    .stations
                    .as_mut()
                    .is_some_and(|s| s.pages.click(cx.root(), n, &self.config)) => {}
            Event::Click(n) => match n.as_str() {
                stations_win::CLOSE => {
                    self.store_station(cx.root());
                    return Some(Flow::Close(DialogResult::Cancel));
                }
                sounds::WAVE_PLAY => {
                    let t = ui::text(cx.root(), sounds::WAVE_FILE);
                    if !t.is_empty() {
                        self.settings_reply(cx, Reply::PlayWav(t));
                    }
                }
                sounds::WAVE_BROWSE => {
                    if let Some(f) = self.pick_wav() {
                        ui::set_text(cx.root(), sounds::WAVE_FILE, &f);
                    }
                }
                sounds::SCHEME_LOAD => {
                    if let Some(scheme) = self.pick_scheme_to_load() {
                        let entry = self
                            .ui
                            .stations
                            .as_ref()
                            .and_then(|s| s.current.as_ref())
                            .and_then(|(c, _)| self.shared.db().get(c).cloned());
                        if let Some(s) = self.ui.stations.as_mut() {
                            s.pages.scheme_loaded(cx.root(), &scheme, entry.as_ref(), &self.config);
                        }
                    }
                }
                sounds::SCHEME_SAVE => {
                    if let Some(path) = self.pick_scheme_to_save() {
                        let entry = self
                            .ui
                            .stations
                            .as_ref()
                            .and_then(|s| s.current.as_ref())
                            .and_then(|(c, _)| self.shared.db().get(c).cloned());
                        let sounds = self
                            .ui
                            .stations
                            .as_mut()
                            .map(|s| s.pages.scheme_sounds(cx.root(), entry.as_ref(), &self.config))
                            .unwrap_or_default();
                        self.write_scheme(&path, &sounds);
                    }
                }
                // checked: the station's own setting (the global one if it has none);
                // unchecked: the choice is kept for checking again, the global one shown
                stations_win::FIREWALL => {
                    let root = cx.root();
                    let on = ui::checked(root, stations_win::FIREWALL);
                    let global = global_incoming(self.config.general.incoming_connects);
                    let shown = combo_index(root, stations_win::INCOMING)
                        .and_then(|i| INCOMING.get(i))
                        .map(|(c, _)| *c);
                    let show = match self.ui.stations.as_mut() {
                        Some(s) if on => s.own_incoming.unwrap_or(global),
                        Some(s) => {
                            if s.current.is_some() {
                                s.own_incoming = shown;
                            }
                            global
                        }
                        None => global,
                    };
                    if let Some(c) = root.find_mut(stations_win::INCOMING) {
                        c.set_selected(INCOMING.iter().position(|(i, _)| *i == show));
                    }
                    ui::set_enabled(root, stations_win::INCOMING, on);
                    ui::set_enabled(root, stations_win::INCOMING_LABEL, on);
                }
                stations_win::ADD_CALLSIGN => self.open_new_station(forms, cx, ""),
                stations_win::REMOVE_CALLSIGN => self.ask_remove_station(forms, cx),
                stations_win::ADD_PASSWORD => self.open_password(forms, cx, None),
                stations_win::EDIT_PASSWORD => {
                    self.edit_password(forms, cx);
                }
                stations_win::REMOVE_PASSWORD => {
                    let i = cx
                        .root()
                        .find(stations_win::PASSWORDS)
                        .and_then(|lv| lists::selected_row(&lv.list));
                    if let (Some(k), Some((call, _))) = (
                        i.and_then(|i| self.password_keys().get(i).cloned()),
                        self.ui.stations.as_ref().and_then(|s| s.current.clone()),
                    ) {
                        self.shared.db().update(&call, |e| e.delete_password(&k));
                        self.store_station(cx.root());
                        self.show_station(cx, Some(call));
                    }
                }
                _ => {}
            },
            _ => {}
        }
        Some(Flow::Continue)
    }

    /// Del removes the station, Ins adds one (while the list has the focus).
    pub(super) fn stations_key(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        key: Key,
        mods: Mods,
    ) -> Option<Flow> {
        let s = self.ui.stations.as_ref()?;
        if cx.form() != s.form
            || mods != Mods::default()
            || cx.focused().as_deref() != Some(stations_win::CALLSIGNS)
        {
            return None;
        }
        match key {
            Key::Delete => self.ask_remove_station(forms, cx),
            Key::Insert => self.open_new_station(forms, cx, ""),
            // renaming a station is not possible: a beep (with a station selected)
            Key::F(2) => {
                let selected = cx
                    .root()
                    .find(stations_win::CALLSIGNS)
                    .is_some_and(|lv| lists::selected_row(&lv.list).is_some());
                if selected {
                    self.ui.host.beep();
                }
            }
            _ => return None,
        }
        Some(Flow::Handled)
    }

    /// The dialog for a new station, with `text` after an invalid callsign.
    pub(super) fn open_new_station(&mut self, forms: &Forms, cx: &mut Context, text: &str) {
        let Ok(mut f) = forms.load(station_edit::FORM, cx.fonts()) else { return };
        if !text.is_empty() {
            ui::set_text(&mut f, station_edit::CALL, text);
        }
        let d = cx.show_modal(f);
        if let Some(s) = self.ui.stations.as_mut() {
            s.new_station = Some(d);
        }
    }

    /// Asks before the station shown is removed.
    fn ask_remove_station(&mut self, forms: &Forms, cx: &mut Context) {
        if let Some((call, _)) = self.ui.stations.as_ref().and_then(|s| s.current.clone()) {
            self.ask(
                forms,
                cx,
                tr!(D::REMOVE_CAPTION),
                tr!(D::REMOVE),
                &[Button::Yes, Button::No],
                Pending::RemoveStation(call),
            );
        }
    }

    /// Edits the password selected in the dialog; false without a selection.
    fn edit_password(&mut self, forms: &Forms, cx: &mut Context) -> bool {
        let i =
            cx.root().find(stations_win::PASSWORDS).and_then(|lv| lists::selected_row(&lv.list));
        let Some(k) = i.and_then(|i| self.password_keys().get(i).cloned()) else { return false };
        self.open_password(forms, cx, Some(k));
        true
    }

    /// The password dialog for a new password or the one of `key`.
    fn open_password(&mut self, forms: &Forms, cx: &mut Context, key: Option<PasswordKey>) {
        let Ok(mut f) = forms.load(station_pw::FORM, cx.fonts()) else { return };
        let calls: Vec<String> = self.config.my_calls.iter().map(|m| m.call.clone()).collect();
        set_combo(&mut f, station_pw::MY_CALL, &calls, None);
        let kinds: Vec<&str> =
            PasswordKind::ALL.iter().map(|k| paxon::station_texts::password_kind(*k)).collect();
        set_combo(&mut f, station_pw::KIND, &kinds, Some(0));
        let methods: Vec<&str> = PasswordMethod::ALL.iter().map(|m| m.text()).collect();
        set_combo(&mut f, station_pw::METHOD, &methods, Some(0));
        if let Some(k) = &key {
            ui::set_text(&mut f, station_pw::MY_CALL, &k.my_call);
            if let Some(c) = f.find_mut(station_pw::KIND) {
                c.set_selected(PasswordKind::ALL.iter().position(|x| *x == k.kind));
            }
            if let Some(c) = f.find_mut(station_pw::METHOD) {
                c.set_selected(PasswordMethod::ALL.iter().position(|x| *x == k.method));
            }
            let call = self
                .ui
                .stations
                .as_ref()
                .and_then(|s| s.current.as_ref())
                .map(|(c, _)| c.clone())
                .unwrap_or_default();
            let value = self
                .shared
                .db()
                .get(&call)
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
        let d = cx.show_modal(f);
        if let Some(s) = self.ui.stations.as_mut() {
            s.password = Some((d, key));
        }
    }

    /// A form of the station dialogs has closed. Returns whether it was one.
    pub(super) fn stations_closed(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        closed: FormId,
        result: DialogResult,
        root: &Control,
    ) -> bool {
        let Some(s) = self.ui.stations.as_mut() else { return false };
        if s.form == closed {
            // the station shown is stored also when closed with [X] or Alt+F4
            let mut r = root.clone();
            self.store_station(&mut r);
            self.ui.stations = None;
            return true;
        }
        if s.new_station == Some(closed) {
            s.new_station = None;
            if result == DialogResult::Ok {
                self.add_station(forms, cx, &ui::text(root, station_edit::CALL));
            }
            return true;
        }
        if s.password.as_ref().is_some_and(|(f, _)| *f == closed) {
            let (_, old) = s.password.take().unwrap_or((closed, None));
            let Some((call, _)) = s.current.clone() else { return true };
            if result == DialogResult::Ok {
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
                    self.shared.db().update(&call, |e| {
                        e.replace_password(
                            old.as_ref(),
                            PasswordKey::new(&my_call, kind, method),
                            &value,
                        )
                    });
                }
                if let Some(r) = cx.get(self.ui.stations.as_ref().map(|s| s.form).unwrap_or(closed))
                {
                    self.store_station(r);
                }
                self.show_station(cx, Some(call));
            }
            return true;
        }
        false
    }

    /// A new station, selected; a station of the list is only selected. An invalid callsign is
    /// reported and the dialog opens again with the input.
    fn add_station(&mut self, forms: &Forms, cx: &mut Context, input: &str) {
        // a blank anywhere, leading and trailing ones too, makes the callsign invalid
        let Some(call) = stationdb::validate_new_call(input) else {
            let again = Pending::NewStation(input.to_string());
            self.ask(forms, cx, "Paxon", tr!(D::INVALID_CALLSIGN), &[Button::Ok], again);
            return;
        };
        let listed = self.ui.stations.as_ref().is_some_and(|s| s.calls.contains(&call));
        // adding does not overwrite an existing station; one created meanwhile elsewhere (a
        // remote command) is reported and shown
        if !listed && self.shared.db().add(&call).is_err() {
            self.ask(forms, cx, "Paxon", tr!(D::STATION_EXISTS), &[Button::Ok], Pending::Info);
        }
        self.reload_stations(cx, Some(call));
        if let Some(form) = self.ui.stations.as_ref().map(|s| s.form) {
            cx.set_focus(form, stations_win::CALLSIGNS);
        }
    }

    /// Removes the station after "Ja".
    pub(super) fn remove_station(&mut self, cx: &mut Context, call: &str) {
        let Some(s) = self.ui.stations.as_ref() else { return };
        let i = s.calls.iter().position(|c| c == call).unwrap_or(0);
        let left: Vec<&String> = s.calls.iter().filter(|c| *c != call).collect();
        let next = left.get(i.min(left.len().saturating_sub(1))).map(|c| (*c).clone());
        let deleted = self.shared.db().delete(call);
        // not deleted: a beep, the station stays shown (and its changes are kept)
        if !deleted {
            self.ui.host.beep();
            return;
        }
        if let Some(s) = self.ui.stations.as_mut() {
            s.current = None;
        }
        self.reload_stations(cx, next);
    }

    /// The list of calls again, `select` shown.
    fn reload_stations(&mut self, cx: &mut Context, select: Option<String>) {
        let Some(form) = self.ui.stations.as_ref().map(|s| s.form) else { return };
        if let Some(r) = cx.get(form) {
            self.store_station(r);
        }
        let calls: Vec<String> = self.shared.db().sorted().iter().map(|e| e.call.clone()).collect();
        let index = select.as_ref().and_then(|c| calls.iter().position(|x| x == c));
        if let Some(lv) = cx.get(form).and_then(|r| r.find_mut(stations_win::CALLSIGNS)) {
            lv.list.rows = calls.iter().map(|c| Row::new([c.as_str()])).collect();
            lists::select_row(&mut lv.list, index);
        }
        if let Some(s) = self.ui.stations.as_mut() {
            s.calls = calls;
        }
        self.show_station(cx, select);
    }
}
