//! Tables that the settings (`config`, the file format) and the services (the logic) both
//! hold: neither crate knows the other, so this checks that they agree. (The sound events and
//! the default sounds are one table in `paxtypes`.)

use services::remote::COMMANDS;

#[test]
fn remote_commands_agree() {
    let settings: Vec<(&str, bool)> = config::REMOTE_COMMANDS.to_vec();
    let services: Vec<(&str, bool)> =
        COMMANDS.iter().map(|d| (d.name, d.default_enabled)).collect();
    assert_eq!(settings, services);
}
