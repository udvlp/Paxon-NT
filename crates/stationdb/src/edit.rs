//! Logic of the station database dialogs without UI.

use crate::model::{Entry, IncomingConnect, MAX_NOTES_CHARS, StationType};

/// Checks the callsign of a new station: upper case, not empty, only
/// `0-9`, `A-Z` and `-`. `None` means "Ungültiges Rufzeichen".
pub fn validate_new_call(input: &str) -> Option<String> {
    // a blank anywhere, leading and trailing ones too, makes the callsign invalid
    if input.trim() != input {
        return None;
    }
    crate::model::call_key(input)
}

/// The OK button of the password dialog: own call and password must not be empty.
pub fn password_dialog_ok(my_call: &str, password: &str) -> bool {
    !my_call.is_empty() && !password.is_empty()
}

/// Values of the page "Allgemein". The dialog keeps the values shown when the station was
/// selected and writes back only fields changed in the dialog, so that values changed
/// meanwhile by others (the name via `//name`) are not overwritten with old ones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneralFields {
    pub name: String,
    pub notes: String,
    pub station_type: StationType,
    /// The language of the texts to the station; empty: that of the program.
    pub language: String,
    /// `false`: the checkbox "Firewall" is off, the global setting applies.
    pub own_incoming: bool,
    /// Shown in the combo box; with `own_incoming` off this is the global setting.
    pub incoming: IncomingConnect,
}

impl GeneralFields {
    /// The fields as the dialog shows the entry; `global` fills the disabled combo box.
    pub fn from_entry(entry: &Entry, global: IncomingConnect) -> GeneralFields {
        GeneralFields {
            name: entry.name.clone(),
            notes: truncate_notes(&entry.notes),
            station_type: entry.station_type,
            language: entry.language.clone(),
            own_incoming: entry.incoming_connect.is_some(),
            incoming: entry.incoming_connect.unwrap_or(global),
        }
    }

    /// Writes the fields that differ from `loaded`. The incoming
    /// connect is compared with the stored value. Returns whether anything changed.
    pub fn apply(&self, loaded: &GeneralFields, entry: &mut Entry) -> bool {
        let mut changed = false;
        if self.name != loaded.name {
            entry.name = self.name.clone();
            changed = true;
        }
        let notes = truncate_notes(&self.notes);
        if notes != loaded.notes {
            entry.notes = notes;
            changed = true;
        }
        if self.station_type != loaded.station_type {
            entry.station_type = self.station_type;
            changed = true;
        }
        if self.language != loaded.language {
            entry.language = self.language.clone();
            changed = true;
        }
        let ic = self.incoming_connect();
        if ic != entry.incoming_connect {
            entry.incoming_connect = ic;
            changed = true;
        }
        changed
    }

    /// The value to store: none with the checkbox off.
    pub fn incoming_connect(&self) -> Option<IncomingConnect> {
        self.own_incoming.then_some(self.incoming)
    }
}

/// Notes as the dialog stores them: at most [`MAX_NOTES_CHARS`] characters.
pub fn truncate_notes(notes: &str) -> String {
    notes.chars().take(MAX_NOTES_CHARS).collect()
}
