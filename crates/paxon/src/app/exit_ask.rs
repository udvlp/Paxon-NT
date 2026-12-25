//! Closing the main window with connections up, when the core ends with the window (the core
//! of this computer's settings started by the window, not kept running by its settings or by
//! PaxNet): the
//! program asks whether the core is to go on running in the background
//! ([`Command::KeepRunning`]) or to end, which keeps the links in information transfer for the
//! next start as long as the other stations wait. "Do not ask again" with the background sets
//! `general.core_keep_running`, with Exit `general.ask_at_exit` off.

use paxcore::Command;
use widgets::Control;
use widgets::widget::DialogResult;
use widgets::window::{Context, FormId};

use super::App;
use super::dialogs::Dialog;
use crate::Forms;
use crate::forms::main::id as main_win;
use crate::forms::message_box::id as msg_box;

/// The calls of the connections shown in the question; more are counted only.
const NAMED: usize = 5;

/// The question, open.
struct ExitQuestion;

impl Dialog for ExitQuestion {
    fn closed(
        self: Box<Self>,
        app: &mut App,
        _: &Forms,
        cx: &mut Context,
        result: DialogResult,
        root: &mut Control,
    ) {
        let again = !crate::controls::checked(root, msg_box::CHECK).unwrap_or(false);
        match result {
            DialogResult::Yes => {
                app.core.send(Command::KeepRunning {});
                if !again {
                    app.config.general.core_keep_running = true;
                }
            }
            DialogResult::No => {
                if !again {
                    app.config.general.ask_at_exit = false;
                }
            }
            // Cancel, or the box closed: the window stays
            _ => return,
        }
        // the core's setting goes to the core before the window leaves it
        app.persist();
        app.exit_answered = true;
        if let Some(main) = cx.find(main_win::FORM) {
            cx.close(main, DialogResult::None);
        }
    }
}

impl App {
    /// The main window is to close: true if the question is asked first (the window stays
    /// open until it is answered).
    pub(super) fn ask_at_exit(&mut self, forms: &Forms, cx: &mut Context) -> bool {
        let g = &self.config.general;
        let keeps = g.core_keep_running || self.config.runs_paxnet();
        if self.exit_answered || !g.ask_at_exit || keeps {
            return false;
        }
        if !self.core.may_end_with_window() {
            return false;
        }
        let calls: Vec<String> = (1..=self.model.channel_count())
            .filter(|&no| self.has_connection(no))
            .filter_map(|no| self.model.info(no).map(|i| i.call.clone()))
            .collect();
        if calls.is_empty() {
            return false;
        }
        let text = exit_text(&calls);
        let Some(main) = cx.find(main_win::FORM) else { return false };
        let form = match forms.load(msg_box::FORM, cx.fonts()) {
            Ok(f) => f,
            Err(e) => {
                crate::log::error(format_args!("message_box: {e}"));
                return false;
            }
        };
        use crate::dialogs::{Choice, choice_box_checked};
        use i18n::main as t;
        let choices = [
            Choice { caption: t::EXIT_BACKGROUND.text(), result: DialogResult::Yes },
            Choice { caption: t::EXIT_END.text(), result: DialogResult::No },
            Choice { caption: i18n::message_box::CANCEL.text(), result: DialogResult::Cancel },
        ];
        let check = Some(t::EXIT_DONT_ASK.text());
        let f = choice_box_checked(form, "Paxon", &text, &choices, check, cx.fonts());
        let id: FormId = cx.show_modal_owned(main, f);
        self.dialogs.add(id, ExitQuestion);
        true
    }
}

/// The question for the connections to `calls`.
fn exit_text(calls: &[String]) -> String {
    use i18n::main as t;
    let mut named = calls.iter().take(NAMED).cloned().collect::<Vec<_>>().join(", ");
    if calls.len() > NAMED {
        named.push_str(", …");
    }
    let head = if calls.len() == 1 {
        i18n::tr!(t::EXIT_CONNECTION, &named)
    } else {
        i18n::tr!(t::EXIT_CONNECTIONS, calls.len(), &named)
    };
    format!("{head}\r\r{}", t::EXIT_NOTE.text())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question_names_the_connections() {
        i18n::isolate_thread();
        i18n::set_language(i18n::Language::English);
        let one = exit_text(&["DB0ABC".into()]);
        assert!(one.starts_with("There is a connection (DB0ABC)."), "{one}");
        let calls: Vec<String> = (1..=7).map(|i| format!("DL{i}ABC")).collect();
        let many = exit_text(&calls);
        assert!(many.starts_with("There are 7 connections (DL1ABC, "), "{many}");
        assert!(many.contains("DL5ABC, …)"), "{many}");
        assert!(!many.contains("DL6ABC"), "{many}");
    }
}
