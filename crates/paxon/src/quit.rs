//! macOS: Quit (⌘Q, the app menu, the Dock) ends Paxon as closing its main window does, with
//! everything the normal end writes (the window's place and size, the panels, the history).
//!
//! winit's app menu quits with `terminate:`, and AppKit then ends the process from within the
//! event loop: `run_app` never returns, and nothing was written. The program's own delegate
//! cancels that and asks the event loop to end instead (`session::end`). At the end of the
//! session (logout, restart, shutdown) it lets AppKit go on as before: cancelled, the logout
//! would stop.

use crate::session;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSApplicationDelegate, NSApplicationTerminateReply};
use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager, NSObject, NSObjectProtocol};

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PaxonAppDelegate"]
    struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl NSApplicationDelegate for AppDelegate {
        #[unsafe(method(applicationShouldTerminate:))]
        fn application_should_terminate(
            &self,
            _app: &NSApplication,
        ) -> NSApplicationTerminateReply {
            if session_ends() {
                return NSApplicationTerminateReply::TerminateNow;
            }
            session::end();
            NSApplicationTerminateReply::TerminateCancel
        }
    }
);

/// Makes the program's delegate the application's (after winit has made its event loop, which
/// registers none). Once; it lives as long as the program.
pub fn take_over() {
    let Some(mtm) = MainThreadMarker::new() else { return };
    // SAFETY: `init` of NSObject on a newly allocated object of our class without fields
    let delegate: Retained<AppDelegate> = unsafe { msg_send![AppDelegate::alloc(mtm), init] };
    let app = NSApplication::sharedApplication(mtm);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // the application keeps its delegate only weakly
    std::mem::forget(delegate);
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
