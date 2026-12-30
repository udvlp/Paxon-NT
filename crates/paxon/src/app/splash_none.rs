//! [`super::splash`] in a browser: the page itself says that the program is being loaded
//! (`packaging/web/boot.js`).

use paxcore::Waker;
use widgets::window::Context;

#[derive(Debug, Default)]
pub enum Splash {
    /// No splash screen.
    #[default]
    Off,
}

impl Splash {
    pub fn ready(&mut self, _: &mut Context, _: bool, _: Waker) {}

    pub fn wake(&mut self, _: &mut Context) {}
}
