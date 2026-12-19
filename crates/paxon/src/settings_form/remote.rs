//! The remote page: which remote commands others may use.

use super::Page;
use crate::forms::remote_commands::id as remote_cmds;
use config::Config;
use widgets::Control;
use widgets::lists::{Row, RowCheck};

#[derive(Clone, Debug, Default)]
pub(super) struct RemotePage;

impl Page for RemotePage {
    fn key(&self) -> &'static str {
        remote_cmds::COMMANDS
    }

    /// Every command with its help, checked if allowed (by the settings or by default).
    fn fill(&mut self, form: &mut Control, c: &Config) {
        let Some(lv) = form.find_list_mut(remote_cmds::COMMANDS) else { return };
        lv.rows = services::remote::command_list()
            .into_iter()
            .map(|name| {
                let cmd = services::remote::find(&name);
                let help = cmd.map(crate::remote::help).unwrap_or("");
                let on = c
                    .remote_commands
                    .get(&name.to_lowercase())
                    .copied()
                    .or_else(|| cmd.map(|c| c.def().default_enabled))
                    .unwrap_or(false);
                let mut row = Row::new([name, help.to_string()]);
                row.check = RowCheck::checked(on);
                row
            })
            .collect();
    }

    fn apply(&mut self, form: &mut Control, c: &mut Config) {
        let Some(lv) = form.find_list(remote_cmds::COMMANDS) else { return };
        for r in &lv.rows {
            if let Some(name) = r.cells.first()
                && !r.check.is_inherited()
            {
                c.remote_commands.insert(name.to_lowercase(), r.check.is_checked());
            }
        }
    }
}
