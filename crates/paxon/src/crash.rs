//! Program errors: a panic while an event is handled is caught there, one in another thread is
//! passed to the thread of the windows; both are shown in the error dialog and the program goes
//! on. Its buttons go on, end the program
//! at once (exit code 1) or copy the report to the clipboard. The same report again within
//! 2 s is not shown (an error passing several handlers), nor any while the dialog is open.
//! Without the windows (before the event loop, or when the dialog cannot be shown) the report
//! goes to a plain message box and stderr. Every report goes to the error log (`crate::log`).

use portable::time::{Duration, Instant};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::panic::AssertUnwindSafe;
use std::sync::{Mutex, OnceLock};
use std::thread::ThreadId;

use widgets::input::Event;
use widgets::window::{AppEvent, Context, Flow, FormId};

use crate::form_set::Forms;
use crate::forms::unhandled_exception::id as error_dlg;

/// A report repeated within this time is not shown again.
const REPEAT: Duration = Duration::from_secs(2);

/// The caption of the dialog and the line before the report, for the plain message box (in
/// the language of the program, set again when it changes).
static TEXTS: Mutex<Option<(String, String)>> = Mutex::new(None);
/// The thread of the windows.
static UI_THREAD: OnceLock<ThreadId> = OnceLock::new();
/// Wakes the event loop (false once it has ended).
type Wake = Box<dyn Fn() -> bool + Send + Sync>;
static WAKE: OnceLock<Wake> = OnceLock::new();
/// Reports of other threads, for the thread of the windows.
static PENDING: Mutex<Vec<String>> = Mutex::new(Vec::new());

thread_local! {
    /// In `guard`: a panic is caught there and reported by its caller.
    static GUARDED: Cell<bool> = const { Cell::new(false) };
    /// The report of the panic `guard` caught.
    static CAUGHT: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The text of a panic's payload.
fn payload_text(payload: &(dyn Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "(no message)".to_string()
    }
}

/// The report: where, in which thread, then the message (the class and context, then the
/// message of the exception).
fn report_text(thread: &str, location: &str, message: &str) -> String {
    let message = if message.is_empty() { "(no message)" } else { message };
    format!("{location} ({thread})\n{message}")
}

/// Installs the panic hook; `caption` and `intro` are the texts of
/// the dialog for the plain message box. Called on the thread of the windows.
pub fn install(caption: String, intro: String) {
    set_texts(caption, intro);
    let _ = UI_THREAD.set(std::thread::current().id());
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        default(info);
        let thread = std::thread::current();
        let location = info.location().map_or_else(String::new, |l| l.to_string());
        let text =
            report_text(thread.name().unwrap_or("?"), &location, &payload_text(info.payload()));
        // stderr has it from the default hook; the log keeps it for a program without console
        crate::log::write(&text);
        if GUARDED.with(Cell::get) {
            CAUGHT.with(|c| *c.borrow_mut() = Some(text));
            return;
        }
        if UI_THREAD.get() != Some(&thread.id())
            && let Some(wake) = WAKE.get()
        {
            PENDING.lock().unwrap_or_else(|e| e.into_inner()).push(text.clone());
            if wake() {
                return;
            }
        }
        show_plain(&text);
    }));
}

/// From now on reports of other threads wake the event loop with `wake`.
pub fn set_waker(wake: impl Fn() -> bool + Send + Sync + 'static) {
    let _ = WAKE.set(Box::new(wake));
}

/// Runs `f`; a panic in it is caught and comes back as its report.
pub fn guard<R>(f: impl FnOnce() -> R) -> Result<R, String> {
    let was = GUARDED.with(|g| g.replace(true));
    let result = std::panic::catch_unwind(AssertUnwindSafe(f));
    GUARDED.with(|g| g.set(was));
    result.map_err(|payload| {
        CAUGHT.with(|c| c.borrow_mut().take()).unwrap_or_else(|| payload_text(payload.as_ref()))
    })
}

/// The reports other threads have passed on since the last call.
pub fn take_reports() -> Vec<String> {
    std::mem::take(&mut *PENDING.lock().unwrap_or_else(|e| e.into_inner()))
}

/// The texts of the plain message box: those of the error dialog in the language of `forms`.
pub fn set_texts_of(forms: &Forms, fonts: &widgets::Fonts) {
    if let Ok(dlg) = forms.load(error_dlg::FORM, fonts) {
        let caption = dlg.caption();
        let caption = if caption.is_empty() { "Paxon" } else { caption }.to_string();
        let intro = dlg.find(error_dlg::INTRO).map(|l| l.caption().to_string()).unwrap_or_default();
        set_texts(caption, intro);
    }
}

fn set_texts(caption: String, intro: String) {
    *TEXTS.lock().unwrap_or_else(|e| e.into_inner()) = Some((caption, intro));
}

/// The report in a message box of the system (stderr has it already).
fn show_plain(text: &str) {
    let texts = TEXTS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let (caption, intro) = texts.unwrap_or_else(|| ("Paxon".into(), String::new()));
    show_error(&caption, &format!("{intro}\n\n{text}"));
}

#[cfg(windows)]
fn show_error(caption: &str, text: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(owner: isize, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }
    const MB_ICONERROR: u32 = 0x10;
    const MB_TASKMODAL: u32 = 0x2000;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (t, c) = (wide(text), wide(caption));
    // SAFETY: NUL-terminated strings that live across the call
    unsafe {
        MessageBoxW(0, t.as_ptr(), c.as_ptr(), MB_ICONERROR | MB_TASKMODAL);
    }
}

#[cfg(not(windows))]
fn show_error(_caption: &str, _text: &str) {}

/// The error dialog on the thread of the windows.
#[derive(Default)]
pub struct Reporter {
    /// The dialog while it is open.
    open: Option<FormId>,
    /// The last report and when it was shown (or its dialog closed).
    last: Option<(String, Instant)>,
    /// Kept: on some systems the clipboard holds the text only while it exists.
    clipboard: Option<widgets::edit::SystemClipboard>,
}

impl Reporter {
    /// Whether `text` is shown now: not again within 2 s, not while the dialog is open.
    fn admit(&mut self, text: &str, now: Instant, open: bool) -> bool {
        if self.last.as_ref().is_some_and(|(t, at)| t == text && now - *at < REPEAT) {
            crate::log::error("(already reported)");
            return false;
        }
        self.last = Some((text.to_string(), now));
        if open {
            crate::log::error("(not shown, the error dialog is open)");
            return false;
        }
        true
    }

    /// Shows the report in the error dialog over the form of the event.
    pub fn report(&mut self, forms: &Forms, cx: &mut Context, text: &str) {
        if !self.admit(text, Instant::now(), self.open.is_some()) {
            return;
        }
        match forms.load(error_dlg::FORM, cx.fonts()) {
            Ok(mut d) => {
                if let Some(l) = d.find_mut(error_dlg::ERROR) {
                    l.set_caption(text);
                }
                self.open = Some(cx.show_modal(d));
            }
            Err(_) => show_plain(text),
        }
    }

    /// The reports of other threads (at a wake of the event loop).
    pub fn report_pending(&mut self, forms: &Forms, cx: &mut Context) {
        for text in take_reports() {
            self.report(forms, cx, &text);
        }
    }

    /// The dialog's own events: its buttons, and its closing reported to its owner.
    pub fn event(&mut self, cx: &mut Context, event: &AppEvent) -> Option<Flow> {
        match event {
            AppEvent::Closed { form, .. } if Some(*form) == self.open => {
                self.open = None;
                // the dialog may have been open for long: a repeat counts from now
                if let Some((_, at)) = &mut self.last {
                    *at = Instant::now();
                }
                Some(Flow::Continue)
            }
            _ if Some(cx.form()) != self.open => None,
            AppEvent::Control(Event::Click(b)) if b == error_dlg::IGNORE => {
                Some(Flow::Close(widgets::widget::DialogResult::Cancel))
            }
            // exit code 1: at once, nothing written
            AppEvent::Control(Event::Click(b)) if b == error_dlg::QUIT => std::process::exit(1),
            AppEvent::Control(Event::Click(b)) if b == error_dlg::COPY => {
                let text = cx.root().find(error_dlg::ERROR).map(|l| l.caption().to_string());
                if let Some(t) = text {
                    use widgets::edit::Clipboard;
                    let board = self.clipboard.get_or_insert_with(Default::default);
                    board.set(&copy_text(&t));
                }
                Some(Flow::Continue)
            }
            _ => None,
        }
    }
}

/// The report to copy: CR LF line ends and one at the end.
fn copy_text(report: &str) -> String {
    let mut s = report.replace("\r\n", "\n").replace('\r', "\n").replace('\n', "\r\n");
    s.push_str("\r\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caught_panics_come_back_as_reports() {
        assert_eq!(guard(|| 5), Ok(5));
        let r = guard(|| -> u8 { panic!("kaputt {}", 1) });
        // the hook of the tests is the default one: the payload is the report
        assert_eq!(r, Err("kaputt 1".to_string()));
        assert_eq!(report_text("main", "a.rs:1:2", ""), "a.rs:1:2 (main)\n(no message)");
    }

    #[test]
    fn repeats_and_a_second_dialog_are_not_shown() {
        let mut r = Reporter::default();
        let t0 = Instant::now();
        assert!(r.admit("x", t0, false));
        assert!(!r.admit("x", t0 + Duration::from_millis(500), false));
        assert!(r.admit("x", t0 + Duration::from_millis(2600), false));
        assert!(r.admit("y", t0 + Duration::from_millis(2700), false));
        assert!(!r.admit("z", t0 + Duration::from_millis(2800), true));
    }

    #[test]
    fn copied_with_crlf() {
        assert_eq!(copy_text("a\nb"), "a\r\nb\r\n");
        assert_eq!(copy_text("a\r\nb"), "a\r\nb\r\n");
    }
}
