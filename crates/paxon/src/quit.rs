//! macOS: Quit (⌘Q, the app menu, the Dock) and the end of the session (logout, restart,
//! shutdown) end Paxon as closing its main window does, with everything the normal end writes
//! (the window's place and size, the panels, the history).
//!
//! winit's app menu quits with `terminate:`, and AppKit then ends the process from within the
//! event loop: `run_app` never returns, and nothing was written. The program's own delegate
//! cancels a quit by the user and asks the event loop to end instead (`session::end`). The end
//! of the session must not be cancelled (the logout would stop): the delegate answers
//! "later", AppKit runs the event loop (in its modal mode) until the program has written what
//! it keeps ([`session_waits`], then [`let_session_end`]), and then ends the process. Since
//! `run_app` does not return before that, the window finishes in its event handler. Whatever
//! keeps the window from it (no main window yet, a hanging core), the session ends after
//! [`WAIT_AT_MOST`] all the same.

use crate::session;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSApplication, NSApplicationDelegate, NSApplicationTerminateReply};
use objc2_foundation::{
    NSAppleEventDescriptor, NSAppleEventManager, NSArray, NSObject, NSObjectNSDelayedPerforming,
    NSObjectProtocol, NSRunLoopCommonModes,
};
use std::cell::{Cell, OnceCell};

/// The longest the end of the session waits for the program (seconds).
const WAIT_AT_MOST: f64 = 30.0;

thread_local! {
    /// The program's delegate (the application keeps it only weakly).
    static DELEGATE: OnceCell<Retained<AppDelegate>> = const { OnceCell::new() };
    /// The session ends and waits for the program's answer.
    static WAITING: Cell<bool> = const { Cell::new(false) };
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PaxonAppDelegate"]
    struct AppDelegate;

    impl AppDelegate {
        /// Lets the session end (once): AppKit ends the process.
        #[unsafe(method(paxonLetSessionEnd:))]
        fn let_session_end_now(&self, _sender: Option<&AnyObject>) {
            if WAITING.with(|w| w.replace(false)) {
                NSApplication::sharedApplication(self.mtm()).replyToApplicationShouldTerminate(true);
            }
        }
    }

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl NSApplicationDelegate for AppDelegate {
        #[unsafe(method(applicationShouldTerminate:))]
        fn application_should_terminate(
            &self,
            _app: &NSApplication,
        ) -> NSApplicationTerminateReply {
            session::end();
            if !session_ends() {
                return NSApplicationTerminateReply::TerminateCancel;
            }
            if !WAITING.with(|w| w.replace(true)) {
                after(self, WAIT_AT_MOST);
            }
            NSApplicationTerminateReply::TerminateLater
        }
    }
);

/// Makes the program's delegate the application's (after winit has made its event loop, which
/// registers none). Once; it lives as long as the program.
pub fn take_over() {
    let Some(mtm) = MainThreadMarker::new() else { return };
    DELEGATE.with(|d| {
        if d.get().is_some() {
            return;
        }
        // SAFETY: `init` of NSObject on a newly allocated object of our class without fields
        let delegate: Retained<AppDelegate> = unsafe { msg_send![AppDelegate::alloc(mtm), init] };
        let app = NSApplication::sharedApplication(mtm);
        app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        let _ = d.set(delegate);
    });
}

/// Whether the session ends and waits until the program has written what it keeps: the
/// window finishes in its event handler, then calls [`let_session_end`].
pub fn session_waits() -> bool {
    WAITING.with(Cell::get)
}

/// The program has written what it keeps: the session may end, once the event handler has
/// returned (AppKit ends the process; winit must not be inside the handler then).
pub fn let_session_end() {
    DELEGATE.with(|d| {
        if let Some(delegate) = d.get() {
            after(delegate, 0.0);
        }
    });
}

/// Lets the session end after `seconds`, from the run loop in any of its common modes (AppKit
/// waits in its modal one).
fn after(delegate: &AppDelegate, seconds: f64) {
    // SAFETY: the mode is a constant of Foundation
    let modes = NSArray::from_slice(&[unsafe { NSRunLoopCommonModes }]);
    // SAFETY: the selector is the delegate's own method, which takes one object (nil here)
    unsafe {
        delegate.performSelector_withObject_afterDelay_inModes(
            sel!(paxonLetSessionEnd:),
            None,
            seconds,
            &modes,
        );
    }
}

/// Whether the quit comes from the end of the session: its Apple event gives the reason
/// (`kAEQuitReason`), a quit by the user none.
fn session_ends() -> bool {
    const QUIT_REASON: u32 = u32::from_be_bytes(*b"why?");
    // kAELogOut, kAEReallyLogOut, kAEShowRestartDialog, kAEShowShutdownDialog, kAERestart,
    // kAEShutDown
    const ENDS: [&[u8; 4]; 6] = [b"logo", b"rlgo", b"rrst", b"rsdn", b"rest", b"shut"];
    let Some(event) = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent() else {
        return false;
    };
    // SAFETY: `attributeDescriptorForKeyword:` takes an AEKeyword (a four-character code) and
    // gives a descriptor or nil
    let reason: Option<Retained<NSAppleEventDescriptor>> =
        unsafe { msg_send![&*event, attributeDescriptorForKeyword: QUIT_REASON] };
    reason.is_some_and(|r| {
        let code = r.enumCodeValue();
        ENDS.iter().any(|e| u32::from_be_bytes(**e) == code)
    })
}
