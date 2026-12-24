//! Correction files for files sent with 7Plus: the core has written one for the error report of
//! the other station (`Event::CorrectionFile`), and the window asks whether to send it. Nothing
//! goes out without that answer, and Enter says No: the question comes while text is typed.

use std::path::PathBuf;

use crate::forms::main::id as main_win;
use crate::forms::message_box::id as msg_box;
use i18n::tr;
use paxcore::{ChannelNo, Command, SendFile, SendProtocol, SendSource};
use widgets::widget::{DialogResult, Kind};
use widgets::window::Context;

use super::App;
use super::ui;
use crate::Forms;
use crate::dialogs::MsgButton as Button;

/// A correction file to ask about.
pub(super) struct Correction {
    channel: ChannelNo,
    /// The station of the channel when its report came.
    call: String,
    /// The file it did not receive completely.
    name: String,
    lines: u32,
    /// On the core's computer.
    file: String,
}

impl App {
    /// The core has written the correction file `file`: asked about once no message is open.
    pub(super) fn correction_told(
        &mut self,
        channel: ChannelNo,
        name: String,
        lines: u32,
        file: String,
    ) {
        let Some(info) = self.model.info(channel.get()) else { return };
        let call = info.call.clone();
        self.ui.corrections.push(Correction { channel, call, name, lines, file });
    }

    /// Whether the station that asked for the correction is still connected.
    fn wants_correction(&self, c: &Correction) -> bool {
        let no = c.channel.get();
        self.model.connected(no) && self.model.info(no).is_some_and(|i| i.call == c.call)
    }

    /// After the messages of the Wake: the next correction, once no other message is open.
    pub(super) fn corrections_ask(&mut self, forms: &Forms, cx: &mut Context) {
        if self.questions_open() {
            return;
        }
        let mut waiting = std::mem::take(&mut self.ui.corrections);
        // (the console has told of all of them)
        waiting.retain(|c| self.wants_correction(c));
        let next = (!waiting.is_empty()).then(|| waiting.remove(0));
        self.ui.corrections = waiting;
        let (Some(c), Some(main)) = (next, cx.find(main_win::FORM)) else { return };
        let text = tr!(
            i18n::seven_plus_receive::SEND_CORRECTION,
            c.call.as_str(),
            c.name.as_str(),
            c.lines,
            c.file.as_str()
        );
        let buttons = [Button::Yes, Button::No];
        let Some(mut f) = ui::message_box(forms, cx.fonts(), "Paxon", &text, &buttons) else {
            return;
        };
        for (i, no) in [false, true].into_iter().enumerate() {
            if let Some(Kind::Button(b)) = f.find_mut(&msg_box::button(i)).map(|b| &mut b.kind) {
                b.default = no;
            }
        }
        if let Some(w) = f.window_mut() {
            w.active_control = Some(msg_box::button(1));
        }
        self.ask_with(cx, main, f, move |app: &mut App, _: &Forms, _: &mut Context, result| {
            if result == DialogResult::Yes && app.wants_correction(&c) {
                let file = SendFile {
                    source: SendSource::File { path: PathBuf::from(c.file), parts: None },
                    protocol: SendProtocol::Text,
                    text_before: None,
                    text_after: None,
                    part_kb: None,
                };
                app.core.send(Command::SendFile { channel: c.channel, file });
            }
        });
    }
}
