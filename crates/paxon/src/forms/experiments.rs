//! The features on trial, each with a switch (Settings › Advanced › Experiments).

use super::dsl::{cancel, check, label, ok, window};
use config::Experiment;
use i18n::Language;
use i18n::form::axudp_device as common;
use i18n::form::experiments as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "experiments";
    pub const HINT: &str = "hint";
    pub const LEND_PORTS: &str = "lend_ports";
    pub const LEND_PORTS_TEXT: &str = "lend_ports_text";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
}

/// The check box of `experiment`.
pub fn switch(experiment: Experiment) -> &'static str {
    match experiment {
        Experiment::LendPorts => id::LEND_PORTS,
    }
}

/// The name of `experiment`, what it does and the control for that.
fn texts(experiment: Experiment) -> (i18n::Id, i18n::Id, &'static str) {
    match experiment {
        Experiment::LendPorts => (t::LEND_PORTS, t::LEND_PORTS_TEXT, id::LEND_PORTS_TEXT),
    }
}

/// The label below the check box of `experiment`: what it does, or why it is grey.
pub fn text(experiment: Experiment) -> &'static str {
    texts(experiment).2
}

/// Why the switch of an experiment the core does not have is grey; `computer`: where the core
/// runs, None for this computer.
pub fn why_grey(computer: Option<&str>) -> String {
    match computer {
        Some(name) => i18n::tr!(t::NOT_THERE, name),
        None => i18n::tr!(t::NOT_HERE).to_string(),
    }
}

/// The height of an experiment in the list.
const ENTRY: i32 = 116;

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let entries = Experiment::ALL.into_iter().enumerate().flat_map(|(i, e)| {
        let (y, (name, text, text_id)) = (78 + ENTRY * i as i32, texts(e));
        [
            check(switch(e), tr(name)).bold().at(12, y, 356, 17).tab(i as i32),
            // (under the caption of the check box)
            label(text_id, tr(text)).wrap().at(29, y + 21, 339, 80),
        ]
    });
    let bottom = 78 + ENTRY * Experiment::ALL.len() as i32;
    let tabs = Experiment::ALL.len() as i32;
    window(
        id::FORM,
        380,
        bottom + 35,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            ..Default::default()
        },
    )
    .children([label(id::HINT, tr(t::HINT)).wrap().at(12, 12, 356, 48)])
    .children(entries)
    .children([
        ok(id::OK, tr(common::OK)).at(204, bottom, 79, 23).tab(tabs),
        cancel(id::CANCEL, tr(common::CANCEL)).at(289, bottom, 79, 23).tab(tabs + 1),
    ])
    .finish(fonts)
}
