//! The extended page: PGP, the SID, the update check and the experiments.

use super::bind::Bind;
use super::{Page, Reply};
use crate::controls::{checked, set_caption, set_checked, set_enabled};
use crate::forms::experiments::{switch, text, why_grey};
use crate::forms::extended::id as extended;
use config::{Config, Experiment};
use std::collections::BTreeMap;
use widgets::Control;

static BINDS: [Bind; 6] = [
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
    // unchanged and not answered yet, the question in the main window stays
    Bind::Check {
        id: extended::UPDATE_CHECK,
        get: |c| c.general.update_check == Some(true),
        set: |c, on| {
            if on || c.general.update_check.is_some() {
                c.general.update_check = Some(on)
            }
        },
    },
];

#[derive(Clone, Debug, Default)]
pub(super) struct ExtendedPage {
    /// The experiments as the dialog has them ([`Config::experiments`]).
    experiments: BTreeMap<String, bool>,
}

impl ExtendedPage {
    pub(super) fn new(c: &Config) -> ExtendedPage {
        ExtendedPage { experiments: c.experiments.clone() }
    }

    /// The dialog of the experiments with their switches as they are; grey: the core does not
    /// have it (`lends_ports`: [`paxcore::CoreLink::lends_ports`]), and says so (`computer`: where
    /// it runs).
    pub(super) fn experiments_dialog(
        &self,
        mut dialog: Control,
        lends_ports: bool,
        computer: Option<&str>,
    ) -> Control {
        let c = Config { experiments: self.experiments.clone(), ..Config::default() };
        for e in Experiment::ALL {
            set_checked(&mut dialog, switch(e), c.experiment(e));
            let known = match e {
                Experiment::LendPorts => lends_ports,
            };
            set_enabled(&mut dialog, switch(e), known);
            if !known {
                set_caption(&mut dialog, text(e), &why_grey(computer));
            }
        }
        dialog
    }

    /// The dialog of the experiments was closed with OK. The settings with its switches.
    pub(super) fn experiments_closed(&mut self, dialog: &Control) -> Config {
        let mut c =
            Config { experiments: std::mem::take(&mut self.experiments), ..Config::default() };
        for e in Experiment::ALL {
            c.set_experiment(e, checked(dialog, switch(e)).unwrap_or(false));
        }
        self.experiments.clone_from(&c.experiments);
        c
    }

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

    fn fill(&mut self, form: &mut Control, c: &Config) {
        self.experiments.clone_from(&c.experiments);
        Self::sid_enabled(form);
    }

    fn apply(&mut self, _form: &mut Control, c: &mut Config) {
        c.experiments.clone_from(&self.experiments);
    }

    fn click(&mut self, form: &mut Control, id: &str) -> Option<Reply> {
        match id {
            extended::SEND_SID => Self::sid_enabled(form),
            _ => return None,
        }
        Some(Reply::Done)
    }
}
