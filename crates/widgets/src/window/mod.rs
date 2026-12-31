//! Native windows (winit + softbuffer). The frame is the system's own; the client area is a
//! framebuffer drawn by our own code.
//!
//! `show` displays a fixed bitmap. `run_app` hosts live forms, each in its own window: it
//! draws them at their display's scale, lays a form out again when its window is resized, and
//! passes mouse and keyboard to its `Interaction`; the events controls report go to the
//! program's callback, which may open modal dialogs and other windows. `run` hosts one form.
//!
//! Modal dialogs do not nest an event loop: `Context::show_modal` opens the dialog and returns
//! at once; its `DialogResult` arrives later as `AppEvent::Closed`.

use crate::bitmap::Bitmap;
use crate::color;
use crate::form::Control;
use crate::input::{Event, Key, Mods, MouseButton};
use crate::widget::DialogResult;
use std::rc::Rc;
use std::time::Duration;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowAttributes, WindowId};

use paint::{new_surface, present};

mod drops;
mod event_loop;
mod forms;
mod host;
mod input;
mod paint;
mod placement;
#[cfg(windows)]
mod sysmenu;
#[cfg(test)]
mod tests;
#[cfg(target_family = "wasm")]
mod web;

#[cfg(target_family = "wasm")]
pub use event_loop::run_in_page;
pub use event_loop::{run_app, run_app_with_waker};
pub use forms::{Context, Harness};
#[cfg(target_family = "wasm")]
pub(crate) use web::paste_into_active;
#[cfg(target_family = "wasm")]
pub use web::{again, repeated};

/// The program's icon as a PNG, set once before the windows open ([`set_icon`]).
static ICON_PNG: std::sync::OnceLock<&'static [u8]> = std::sync::OnceLock::new();

/// The icon of the program's windows on Linux and the BSDs, as a PNG: X11 gets it as
/// `_NET_WM_ICON`, Wayland through `xdg_toplevel_icon` where the compositor has it. Without
/// it the task bar takes the icon of the desktop file the window names, which an AppImage
/// does not install. Windows takes icon resource 1 of the executable, macOS the app's icon;
/// dialogs get none. Only the first call counts.
pub fn set_icon(png: &'static [u8]) {
    let _ = ICON_PNG.set(png);
}

/// The RGBA pixels, width and height of an 8-bit RGB or RGBA PNG; None for another one.
#[cfg(any(test, all(unix, not(target_os = "macos"))))]
fn rgba_of_png(data: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(data)).read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    let buf = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf.to_vec(),
        png::ColorType::Rgb => buf.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        _ => return None,
    };
    Some((rgba, info.width, info.height))
}

/// [`set_icon`]'s icon for winit, decoded once; None without one or if it is no usable PNG.
#[cfg(all(unix, not(target_os = "macos")))]
fn window_icon() -> Option<winit::icon::Icon> {
    static ICON: std::sync::OnceLock<Option<winit::icon::RgbaIcon>> = std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        let (rgba, w, h) = rgba_of_png(ICON_PNG.get()?)?;
        winit::icon::RgbaIcon::new(rgba, w, h).ok()
    })
    .clone()
    .map(Into::into)
}

#[cfg(not(target_family = "wasm"))]
type Surface = softbuffer::Surface<Rc<dyn Window>, Rc<dyn Window>>;
#[cfg(target_family = "wasm")]
use web::Surface;

/// Why the windows of a program could not be shown.
#[derive(Debug)]
pub enum Error {
    /// The event loop could not be created, or it failed.
    EventLoop(winit::error::EventLoopError),
    /// A window could not be created.
    Window(winit::error::CreateWindowError),
    /// A window got no surface to draw on.
    Surface(softbuffer::SoftBufferError),
    /// The main form was no longer there when the event loop ended.
    MainFormLost,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::EventLoop(e) => write!(f, "{e}"),
            Error::Window(e) => write!(f, "{e}"),
            Error::Surface(e) => write!(f, "{e}"),
            Error::MainFormLost => f.write_str("main form lost"),
        }
    }
}

impl std::error::Error for Error {
    // the text is winit's or softbuffer's own
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::EventLoop(e) => e.source(),
            Error::Window(e) => e.source(),
            Error::Surface(e) => e.source(),
            Error::MainFormLost => None,
        }
    }
}

impl From<softbuffer::SoftBufferError> for Error {
    fn from(e: softbuffer::SoftBufferError) -> Self {
        Error::Surface(e)
    }
}

impl From<winit::error::EventLoopError> for Error {
    fn from(e: winit::error::EventLoopError) -> Self {
        Error::EventLoop(e)
    }
}

impl From<winit::error::CreateWindowError> for Error {
    fn from(e: winit::error::CreateWindowError) -> Self {
        Error::Window(e)
    }
}

/// Windows' default caret blink time (`GetCaretBlinkTime`).
pub const CARET_BLINK: Duration = Duration::from_millis(530);
/// Lines per wheel notch (`SPI_GETWHEELSCROLLLINES` default).
const WHEEL_LINES: f64 = 3.0;
/// How often the mouse position is looked at while files are dragged over a window (Linux,
/// macOS).
#[cfg(not(windows))]
const DRAG_POLL: Duration = Duration::from_millis(50);
/// Logical pixels of a pixel-precise wheel (touchpad) that count as one line.
const WHEEL_PIXELS_PER_LINE: f64 = 16.0;
use crate::theme::COMBO_BUTTON;

struct Viewer {
    title: String,
    image: Bitmap,
    window: Option<Rc<dyn Window>>,
    surface: Option<Surface>,
    /// Why there is no window; ends `show`.
    error: Option<Error>,
}

impl Viewer {
    fn open(&mut self, el: &dyn ActiveEventLoop) -> Result<(), Error> {
        let attrs = WindowAttributes::default()
            .with_title(self.title.clone())
            .with_surface_size(PhysicalSize::new(self.image.width(), self.image.height()));
        let window: Rc<dyn Window> = Rc::from(el.create_window(attrs)?);
        self.surface = Some(new_surface(&window)?);
        self.window = Some(window);
        Ok(())
    }
}

impl ApplicationHandler for Viewer {
    fn can_create_surfaces(&mut self, el: &dyn ActiveEventLoop) {
        if self.window.is_some() || self.error.is_some() {
            return;
        }
        if let Err(e) = self.open(el) {
            self.error = Some(e);
            el.exit();
        }
    }

    fn window_event(&mut self, el: &dyn ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => {
                let (Some(window), Some(surface)) = (&self.window, &mut self.surface) else {
                    return;
                };
                // a frame the system does not take is lost; the next redraw tries again
                let _ = present(
                    surface,
                    window.surface_size(),
                    &self.image,
                    0,
                    color::BTN_FACE.0,
                    None,
                );
            }
            _ => {}
        }
    }
}

/// Shows `image` in a window until it is closed.
pub fn show(title: &str, image: Bitmap) -> Result<(), Error> {
    let mut event_loop = EventLoop::new()?;
    let mut viewer =
        Viewer { title: title.to_string(), image, window: None, surface: None, error: None };
    run_on_demand(&mut event_loop, &mut viewer)?;
    viewer.error.map_or(Ok(()), Err)
}

/// Runs `app` on `event_loop` until it exits. winit's `run_app` takes only handlers that live
/// for ever; ours borrow the program's fonts, and the program wants them back afterwards.
fn run_on_demand(
    event_loop: &mut EventLoop,
    app: &mut dyn ApplicationHandler,
) -> Result<(), winit::error::EventLoopError> {
    let Some(run) = event_loop.run_on_demand_ext() else {
        return Err(winit::error::EventLoopError::NotSupported(
            winit::error::NotSupportedError::new("an event loop that returns"),
        ));
    };
    run.run_app_on_demand(app)
}

/// What the program wants after an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Continue,
    /// For `AppEvent::KeyDown` and `AppEvent::ZoomWheel`: used up, the controls do not get it.
    UsedUp,
    /// For `Event::Close` (the frame's close button, Alt+F4, a button with a dialog result): the
    /// form stays open.
    StayOpen,
    /// For `AppEvent::DragOver`: a drop there is taken.
    TakeDrop,
    /// Close the form with this `DialogResult`. Closes asked for by the program are not
    /// queried.
    Close(DialogResult),
}

/// The `DialogResult` the form closes with after the program's answer `flow` to an event;
/// `close`: the event was `Event::Close` with this result.
fn closes(flow: Flow, close: Option<DialogResult>) -> Option<DialogResult> {
    debug_assert!(
        close.is_none() || !matches!(flow, Flow::UsedUp | Flow::TakeDrop),
        "{flow:?} is no answer to closing"
    );
    match flow {
        Flow::Close(r) => Some(r),
        Flow::StayOpen => None,
        _ => close,
    }
}

/// Whether the program's answer to a key or a wheel turn uses it up.
fn used_up(flow: Flow) -> bool {
    debug_assert!(
        !matches!(flow, Flow::StayOpen | Flow::TakeDrop),
        "{flow:?} is no answer to a key"
    );
    flow == Flow::UsedUp
}

/// The scale a window is drawn at on a display whose factor winit reports as `factor`
/// ([`Scale::of_display`]); `d`, the window or the event loop, tells where the factor comes
/// from.
fn display_scale<D>(d: &D, factor: f64) -> crate::scale::Scale
where
    D: winit::raw_window_handle::HasDisplayHandle + ?Sized,
{
    #[cfg(not(windows))]
    let source = crate::desktop::factor_source(d, factor);
    #[cfg(windows)]
    let source = {
        let _ = d;
        crate::scale::FactorSource::Display
    };
    let scale = crate::scale::Scale::of_display(factor, source);
    *LAST_SCALE.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
        Some(DisplayScale { factor, source, scale });
    scale
}

/// How a window's scale was found: winit's factor, where it came from, the scale drawn at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplayScale {
    pub factor: f64,
    pub source: crate::scale::FactorSource,
    pub scale: crate::scale::Scale,
}

impl std::fmt::Display for DisplayScale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let percent = self.scale.dpi() * 100 / crate::scale::Scale::ONE.dpi();
        write!(f, "{percent} % (factor {:.4} from {})", self.factor, self.source)
    }
}

static LAST_SCALE: std::sync::Mutex<Option<DisplayScale>> = std::sync::Mutex::new(None);

/// The scale found last for a window (for the program's log); None before the first.
pub fn last_display_scale() -> Option<DisplayScale> {
    *LAST_SCALE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A form shown by `run_app`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FormId(u32);

/// Whether the program draws light or dark (`Context::set_appearance`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Appearance {
    /// As the system is set (Windows and macOS tell when that changes; on Linux the desktop's
    /// colour scheme is asked once, through the desktop portal).
    #[default]
    System,
    Light,
    Dark,
}

/// When the window of a form flashes in the taskbar (bounces in the Dock, gets the urgency
/// hint) to ask for attention.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flash {
    /// Only while the window is minimized (`Context::flash_if_minimized`).
    Minimized,
    /// Also while none of the program's windows has the focus (`Context::flash_if_inactive`).
    Inactive,
}

/// What the program gets from `run_app`; each is about one form, `Context::form`.
#[derive(Debug)]
pub enum AppEvent {
    /// A control of the form reported an event.
    Control(Event),
    /// A key pressed on a form with `key_preview`, before its controls get it; letters come as
    /// `Key::Char` in lower case. F1 comes to every form. Not while a menu is open.
    KeyDown(Key, Mods),
    /// The mouse wheel turned with Ctrl (Cmd on macOS) held over a form with `key_preview`,
    /// before its controls get it: whole notches, > 0 away from the user (larger). Not while a
    /// menu is open. `Flow::Continue` lets the control under the mouse scroll.
    ZoomWheel(i32),
    /// A form this one opened (`Context::show_modal`, `Context::show`) has closed with
    /// `result`; `root` holds its controls as they were (to read the entries of a dialog).
    Closed { form: FormId, result: DialogResult, root: Box<Control> },
    /// A `Waker` of `run_app_with_waker` was called (from any thread); about the main form.
    /// The forms are repainted afterwards.
    Wake,
    /// A mouse button went down at (x, y) (form coordinates) on a form with `mouse_events`,
    /// after its controls had it.
    MouseDown(MouseButton, i32, i32),
    /// A mouse button was released over a form with `mouse_events`, after its controls had it.
    MouseUp(MouseButton, i32, i32),
    /// Files were dropped on the form (`IDropTarget.Drop`); `target`: the name of the control
    /// or toolbar element under the mouse, if known.
    DroppedFiles { files: Vec<std::path::PathBuf>, target: Option<String> },
    /// Text from another program was dropped on the form (`CF_TEXT`); `target` as for
    /// `DroppedFiles`. Windows only.
    DroppedText { text: String, target: Option<String> },
    /// Files or text are dragged over the form (`IDropTarget.DragOver`), over `target` (as for
    /// `DroppedFiles`). The answer `Flow::TakeDrop` takes a drop there (`DROPEFFECT_COPY`),
    /// anything else refuses it. On Linux (X11) and macOS only files, repeated every 50 ms
    /// while the drag lasts, and every drop is taken whatever the answer; without a mouse
    /// position `target` is None.
    DragOver { target: Option<String> },
    /// The drag has left the form or was cancelled (`IDropTarget.DragLeave`).
    DragLeave,
    /// The window of the form has become the active one; before a click that activated it is
    /// handled.
    Activated,
    /// About the main form, once, before any window exists: forms opened now get their
    /// windows, drawn at once, before the main window appears (the splash screen).
    Starting,
    /// About the main form, once, after the forms opened in `Starting` have their windows and
    /// are drawn, before the main window gets its own: the work of the start can run here and
    /// show its progress on those forms (`Context::update`). Once more after
    /// `Context::prepare_again`, when the forms opened meanwhile have their windows.
    Preparing,
}

/// Wakes the event loop of `run_app_with_waker` from another thread: the program's handler
/// then gets `AppEvent::Wake`.
#[derive(Clone)]
pub struct Waker {
    proxy: EventLoopProxy,
    woken: Woken,
    /// Set when the event loop has ended (winit's `wake_up` does not tell).
    ended: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Waker {
    /// False once the event loop has ended.
    pub fn wake(&self) -> bool {
        if self.ended.load(std::sync::atomic::Ordering::SeqCst) {
            return false;
        }
        self.woken.set();
        self.proxy.wake_up();
        true
    }
}

/// Whether a `Waker::wake` has not reached the handler yet (the program's own drag hands it
/// on while the event loop waits in `DoDragDrop`); shared by the wakers and the host.
#[derive(Clone, Default)]
struct Woken(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl Woken {
    fn set(&self) {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// Whether a wake is pending; it counts as handed on.
    fn take(&self) -> bool {
        self.0.swap(false, std::sync::atomic::Ordering::SeqCst)
    }
}
