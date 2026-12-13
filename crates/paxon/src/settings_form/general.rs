//! The general page: the own calls, incoming connects, channels, console rows, local echo,
//! timestamp.

use super::bind::{self, Bind};
use super::{Page, set_text, ssids_text};
use crate::dialogs;
use crate::forms::general::id as general;
use config::{Config, IncomingConnect, MyCall};
use widgets::Control;
use widgets::lists::{self, Row};
use widgets::widget::Kind;

/// The items of the box for incoming connects, in the order of their index.
fn incoming_items() -> Vec<String> {
    use i18n::my_calls as M;
    [M::INCOMING_CONNECT_ACCEPT, M::INCOMING_CONNECT_IGNORE, M::INCOMING_CONNECT_BUSY]
        .iter()
        .map(|t| t.text().to_string())
        .collect()
}

static BINDS: [Bind; 5] = [
    Bind::Choice {
        id: general::INCOMING,
        items: incoming_items,
        get: |c| {
            Some(match c.general.incoming_connects {
                IncomingConnect::Accept => 0,
                IncomingConnect::Ignore => 1,
                IncomingConnect::Busy => 2,
            })
        },
        set: |c, i| {
            c.general.incoming_connects = match i {
                1 => IncomingConnect::Ignore,
                2 => IncomingConnect::Busy,
                _ => IncomingConnect::Accept,
            }
        },
    },
    Bind::Number {
        edit: general::CHANNELS,
        updown: general::CHANNELS_UPDOWN,
        get: |c| c.general.channels,
        set: |c, n| c.general.channels = n,
    },
    Bind::Check {
        id: general::LOCAL_ECHO,
        get: |c| c.general.local_echo,
        set: |c, on| c.general.local_echo = on,
    },
    Bind::Check {
        id: general::TIMESTAMP,
        get: |c| c.general.timestamp,
        set: |c, on| c.general.timestamp = on,
    },
    Bind::Number {
        edit: general::LINES,
        updown: general::LINES_UPDOWN,
        get: |c| c.general.console_rows,
        set: |c, n| c.general.console_rows = n,
    },
];

/// The own calls as the page shows them.
#[derive(Clone, Debug)]
pub(super) struct GeneralPage {
    my_calls: Vec<MyCall>,
}

impl GeneralPage {
    pub(super) fn new(c: &Config) -> GeneralPage {
        GeneralPage { my_calls: c.my_calls.clone() }
    }

    /// "Entfernen": the selected call goes.
    pub(super) fn remove(&mut self, form: &mut Control) {
        let Some(lv) = form.find_mut(general::CALLSIGNS) else { return };
        if let Some(i) = lists::selected_row(&lv.list) {
            lv.list.rows.remove(i);
            self.my_calls.remove(i);
            lists::select_row(&mut lv.list, None);
        }
    }

    /// The row of the call to edit: `None` for a new one ("Hinzufügen"), else the selected
    /// row; `Err` if none is selected.
    pub(super) fn row(&self, form: &Control, add: bool) -> Result<Option<usize>, ()> {
        if add {
            return Ok(None);
        }
        match form.find(general::CALLSIGNS).and_then(|lv| lists::selected_row(&lv.list)) {
            Some(i) if i < self.my_calls.len() => Ok(Some(i)),
            _ => Err(()),
        }
    }

    /// The dialog of the call of `row` (a new one for `None`), filled.
    pub(super) fn dialog(&self, row: Option<usize>, mut dialog: Control) -> Control {
        let call = match row {
            Some(i) => self.my_calls[i].clone(),
            // a new call with all SSIDs: each connection can get one of its own
            None => MyCall { call: String::new(), ssids: (0..16).collect() },
        };
        dialogs::callsign_fill(&mut dialog, &call);
        dialog
    }

    /// The call dialog of `row` closed with OK: the call is taken (a new one selected).
    pub(super) fn closed(&mut self, form: &mut Control, row: Option<usize>, dialog: &Control) {
        let call = dialogs::callsign_read(dialog);
        let cells = [call.call.clone(), ssids_text(&call.ssids)];
        let Some(lv) = form.find_mut(general::CALLSIGNS) else { return };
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

    /// The console rows entered, if they differ from the settings.
    pub(super) fn rows_changed(form: &Control, c: &Config) -> Option<u32> {
        bind::number(form, general::LINES, general::LINES_UPDOWN)
            .filter(|&n| n != c.general.console_rows)
    }

    /// The rows of the settings again.
    pub(super) fn keep_rows(form: &mut Control, c: &Config) {
        bind::set_number(form, general::LINES, general::LINES_UPDOWN, c.general.console_rows);
    }
}

impl Page for GeneralPage {
    fn key(&self) -> &'static str {
        general::CALLSIGNS
    }

    fn binds(&self) -> &'static [Bind] {
        &BINDS
    }

    fn fill(&mut self, form: &mut Control, _c: &Config) {
        // numbers only in the dialog (the form alone takes any text, see tests/interact.rs)
        for name in [general::CHANNELS, general::LINES] {
            if let Some(Kind::Edit(e)) = form.find_mut(name).map(|c| &mut c.kind) {
                e.numbers_only = true;
            }
        }
        if let Some(lv) = form.find_mut(general::CALLSIGNS) {
            lv.list.rows = self
                .my_calls
                .iter()
                .map(|m| Row::new([m.call.clone(), ssids_text(&m.ssids)]))
                .collect();
        }
    }

    fn apply(&mut self, form: &mut Control, c: &mut Config) {
        c.my_calls = self.my_calls.clone();
        // the fields show the numbers taken (limited to their range)
        set_text(form, general::LINES, &c.general.console_rows.to_string());
        set_text(form, general::CHANNELS, &c.general.channels.to_string());
    }
}
