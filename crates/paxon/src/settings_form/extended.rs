//! The extended page: PGP, the SID, the colours of the images, the update check and whether
//! the core goes on running.

use super::bind::Bind;
use super::{Page, Reply};
use crate::controls::{checked, set_enabled};
use crate::forms::extended::id as extended;
use config::Config;
use widgets::Control;

static BINDS: [Bind; 8] = [
    Bind::Check {
        id: extended::PGP_COLLECT_KEYS,
        get: |c| c.extended.pgp.collect_public_keys,
        set: |c, on| c.extended.pgp.collect_public_keys = on,
    },
    // "simple output" is the opposite of the detailed output of the settings
    Bind::Check {
        id: extended::PGP_SIMPLE_OUTPUT,
        get: |c| !c.extended.pgp.detailed_output,
        set: |c, on| c.extended.pgp.detailed_output = !on,
    },
    Bind::Check {
        id: extended::SEND_SID,
        get: |c| c.extended.sid.send,
        set: |c, on| c.extended.sid.send = on,
    },
    Bind::Check {
        id: extended::HIDE_SENT_SID,
        get: |c| c.extended.sid.hide_sent,
        set: |c, on| c.extended.sid.hide_sent = on,
    },
    Bind::Check {
        id: extended::HIDE_RECEIVED_SID,
        get: |c| c.extended.sid.hide_received,
        set: |c, on| c.extended.sid.hide_received = on,
    },
    // unchanged and not asked yet, the question at the next start stays
    Bind::Check {
        id: extended::UPDATE_CHECK,
        get: |c| c.general.update_check == Some(true),
        set: |c, on| {
            if on || c.general.update_check.is_some() {
                c.general.update_check = Some(on)
            }
        },
    },
    Bind::Check {
        id: extended::CORE_KEEP_RUNNING,
        get: |c| c.general.core_keep_running,
        set: |c, on| c.general.core_keep_running = on,
    },
    Bind::Check {
        id: extended::MORE_WINDOWS,
        get: |c| c.general.more_windows,
        set: |c, on| c.general.more_windows = on,
    },
];

#[derive(Clone, Debug, Default)]
pub(super) struct ExtendedPage;

impl ExtendedPage {
    /// Hiding the sent SID only applies while the SID is sent.
    fn sid_enabled(form: &mut Control) {
        let send = checked(form, extended::SEND_SID).unwrap_or(false);
        set_enabled(form, extended::HIDE_SENT_SID, send);
    }
}

impl Page for ExtendedPage {
    fn key(&self) -> &'static str {
        extended::SEND_SID
    }

    fn binds(&self) -> &'static [Bind] {
        &BINDS
    }

    fn fill(&mut self, form: &mut Control, _c: &Config) {
        Self::sid_enabled(form);
    }

    fn click(&mut self, form: &mut Control, id: &str) -> Option<Reply> {
        match id {
            extended::SEND_SID => Self::sid_enabled(form),
            _ => return None,
        }
        Some(Reply::Done)
    }
}
