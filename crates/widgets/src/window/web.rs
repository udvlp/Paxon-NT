//! The windows in a browser: the main window fills the page, every other one is a canvas in a
//! frame of the page's own (title, close button, edges to size it with). winit draws and hears
//! only the canvas; that the frames move, lie above each other and close is done here.
//!
//! Keys go to a text field in each frame, not to the canvas: only a text field gets what is typed
//! with dead keys and input methods, and what is pasted without a question. Plain keys are
//! handed to the canvas from there, as if it had the focus; composed text comes to the program as
//! winit's input method events do elsewhere.
//!
//! What happens here is told to the host by [`take`], after a wake of the event loop.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{
    ClipboardEvent, CompositionEvent, Document, DragEvent, Element, Event, HtmlCanvasElement,
    HtmlElement, HtmlTextAreaElement, KeyboardEvent, KeyboardEventInit, PointerEvent,
};
use winit::event::{ButtonSource, PointerKind, PointerSource, WindowEvent};
use winit::event_loop::EventLoopProxy;

mod surface;

pub(super) use surface::Surface;

use super::FormId;
use crate::bitmap::Rect;
use crate::widget::{self, Border};

/// What the page asks of a form's window.
pub(super) enum Request {
    /// An event that came before ([`again`]).
    Again(crate::input::Event),
    /// The close button.
    Close,
    /// Text composed in the field, and its cursor in bytes; empty: the composition is over.
    Preedit(String, Option<(usize, usize)>),
    /// Text entered without a key of its own.
    Text(String),
    /// Files dropped at a place of the canvas (CSS pixels).
    Dropped(Vec<PathBuf>, f64, f64),
}

/// A frame of the page.
struct Frame {
    /// The frame; for the main window what fills the page.
    element: HtmlElement,
    /// Its title; the main window's is the page's.
    title: Option<HtmlElement>,
    canvas: HtmlCanvasElement,
    /// What has the focus.
    field: HtmlTextAreaElement,
    owner: Option<FormId>,
    /// What the page calls; gone with the frame.
    _handlers: Vec<Closure<dyn Fn(Event)>>,
}

#[derive(Default)]
struct Page {
    frames: BTreeMap<FormId, Frame>,
    /// The frames from the lowest to the topmost.
    order: Vec<FormId>,
    requests: Vec<(FormId, Request)>,
    proxy: Option<EventLoopProxy>,
    /// The frame with the focus.
    active: Option<FormId>,
    /// The event the program has at hand.
    now: Option<(FormId, crate::input::Event)>,
    /// It comes once more ([`again`]).
    repeated: bool,
}

thread_local! {
    static PAGE: RefCell<Page> = RefCell::default();
}

/// The look of the frames.
const STYLE: &str = include_str!("web.css");
/// How much of a title bar stays in the page, so that a frame can be moved back.
const VISIBLE: f64 = 60.0;

fn document() -> Document {
    web_sys::window().and_then(|w| w.document()).expect("a page")
}

/// The size of the page.
fn page_size() -> (f64, f64) {
    let root = document().document_element();
    root.map_or((0.0, 0.0), |r| (f64::from(r.client_width()), f64::from(r.client_height())))
}

/// Before the first window: the look of the frames, and the event loop to wake.
pub(super) fn begin(proxy: EventLoopProxy) {
    PAGE.with_borrow_mut(|p| p.proxy = Some(proxy));
    crate::edit::paste_later_with(paste_into_active);
    // (a sheet made by the program: the page's Content-Security-Policy allows no <style>)
    if let Ok(sheet) = web_sys::CssStyleSheet::new() {
        let _ = sheet.replace_sync(STYLE);
        document().adopted_style_sheets().push(&sheet);
    }
    if let Some(window) = web_sys::window() {
        let mut handlers = Vec::new();
        listen(&mut handlers, &window, "resize", false, |_: &Event| keep_in_page());
        // (as long as the page)
        handlers.into_iter().for_each(Closure::forget);
    }
}

/// What the page has asked for since the last time.
pub(super) fn take() -> Vec<(FormId, Request)> {
    PAGE.with_borrow_mut(|p| std::mem::take(&mut p.requests))
}

/// `request` comes again with the next [`take`].
pub(super) fn keep(id: FormId, request: Request) {
    PAGE.with_borrow_mut(|p| p.requests.push((id, request)));
}

/// Wakes the event loop if there are requests left ([`keep`]).
pub(super) fn wake() {
    PAGE.with_borrow(|p| {
        if let Some(proxy) = p.proxy.as_ref().filter(|_| !p.requests.is_empty()) {
            proxy.wake_up();
        }
    });
}

/// The page has another size: no frame stays out of reach.
fn keep_in_page() {
    let (w, h) = page_size();
    PAGE.with_borrow(|p| {
        for f in p.frames.values().filter(|f| f.element.class_name() != "paxon-main") {
            let r = f.element.get_bounding_client_rect();
            let (x, y) = (r.x().min(w - VISIBLE).max(VISIBLE - r.width()), r.y());
            let y = y.min(h - VISIBLE / 2.0).max(0.0);
            if (x, y) != (r.x(), r.y()) {
                put(&f.element, x, y);
            }
        }
    });
}

/// The program gets `event` of form `id` now.
pub(super) fn begins(id: FormId, event: &crate::input::Event) {
    PAGE.with_borrow_mut(|p| p.now = Some((id, event.clone())));
}

pub(super) fn ended() {
    PAGE.with_borrow_mut(|p| p.now = None);
}

/// What lets the event the program has at hand come to it once more: for a question the browser
/// answers later. None while it has none of a control.
///
/// [`repeated`] says whether it comes once more.
pub fn again() -> Option<impl Fn() + 'static> {
    let (id, event) = PAGE.with_borrow(|p| p.now.clone())?;
    Some(move || ask(id, Request::Again(event.clone())))
}

/// Whether the event the program has at hand comes to it once more ([`again`]).
pub fn repeated() -> bool {
    PAGE.with_borrow(|p| p.repeated)
}

pub(super) fn repeats(on: bool) {
    PAGE.with_borrow_mut(|p| p.repeated = on);
}

fn ask(id: FormId, request: Request) {
    PAGE.with_borrow_mut(|p| {
        p.requests.push((id, request));
        if let Some(proxy) = &p.proxy {
            proxy.wake_up();
        }
    });
}

/// `event` with a finger or a pen taken for the mouse; None for further fingers.
pub(super) fn as_mouse(mut event: WindowEvent) -> Option<WindowEvent> {
    let first = match &mut event {
        WindowEvent::PointerMoved { primary, source, .. } => {
            *source = PointerSource::Mouse;
            *primary
        }
        WindowEvent::PointerEntered { primary, kind, .. }
        | WindowEvent::PointerLeft { primary, kind, .. } => {
            *kind = PointerKind::Mouse;
            *primary
        }
        WindowEvent::PointerButton { primary, button, .. } => {
            *button = ButtonSource::Mouse(button.clone().mouse_button()?);
            *primary
        }
        _ => true,
    };
    first.then_some(event)
}

fn element<T: JsCast>(d: &Document, tag: &str, class: &str) -> T {
    let e = d.create_element(tag).expect("an element");
    e.set_class_name(class);
    e.unchecked_into()
}

/// Calls `f` with the events `name` of `target`; `capture`: before those within it hear them.
fn listen<E: JsCast>(
    handlers: &mut Vec<Closure<dyn Fn(Event)>>,
    target: &web_sys::EventTarget,
    name: &str,
    capture: bool,
    f: impl Fn(&E) + 'static,
) {
    let c = Closure::<dyn Fn(Event)>::new(move |e: Event| f(e.unchecked_ref()));
    let _ =
        target.add_event_listener_with_callback_and_bool(name, c.as_ref().unchecked_ref(), capture);
    handlers.push(c);
}

/// The canvas for the window of form `id`, in the page: `main` fills it, another one gets a frame
/// for `window`.
pub(super) fn open(
    id: FormId,
    window: &widget::Window,
    main: bool,
    owner: Option<FormId>,
) -> HtmlCanvasElement {
    let d = document();
    let canvas: HtmlCanvasElement = element(&d, "canvas", "paxon-canvas");
    let field: HtmlTextAreaElement = element(&d, "textarea", "paxon-field");
    for (name, value) in
        [("autocomplete", "off"), ("autocapitalize", "off"), ("spellcheck", "false")]
    {
        let _ = field.set_attribute(name, value);
    }
    let _ = field.set_attribute("aria-label", &window.caption);
    let mut handlers = Vec::new();
    let class = match (main, window.border) {
        (true, _) => "paxon-main",
        (_, Border::None) => "paxon-frame paxon-bare",
        _ => "paxon-frame",
    };
    let frame: HtmlElement = element(&d, "div", class);
    let mut title = None;
    if main {
        d.set_title(&window.caption);
    } else if window.border != Border::None {
        let bar: HtmlElement = element(&d, "div", "paxon-title");
        let text: HtmlElement = element(&d, "span", "paxon-caption");
        text.set_text_content(Some(&window.caption));
        let _ = bar.append_child(&text);
        move_with(&mut handlers, &bar, &frame);
        if window.buttons.system_menu {
            let close: HtmlElement = element(&d, "div", "paxon-close");
            // (a press on it does not move the frame)
            listen(&mut handlers, &close, "pointerdown", false, |e: &PointerEvent| {
                e.stop_propagation();
                e.prevent_default();
            });
            listen(&mut handlers, &close, "click", false, move |_: &Event| ask(id, Request::Close));
            let _ = bar.append_child(&close);
        }
        let _ = frame.append_child(&bar);
        if matches!(window.border, Border::Resizable | Border::ResizableToolWindow) {
            for edge in ["n", "s", "w", "e", "nw", "ne", "sw", "se"] {
                let grip: HtmlElement =
                    element(&d, "div", &format!("paxon-grip paxon-grip-{edge}"));
                size_with(&mut handlers, &grip, &frame, &canvas, edge);
                let _ = frame.append_child(&grip);
            }
        }
        title = Some(text);
    }
    let body: HtmlElement = element(&d, "div", "paxon-body");
    let _ = body.append_child(&canvas);
    let _ = frame.append_child(&body);
    let _ = frame.append_child(&field);
    // before the canvas hears of it: the program is told of the focus first
    listen(&mut handlers, &frame, "pointerdown", true, move |_: &Event| focus(id));
    keys(&mut handlers, id, &canvas, &field);
    drops(&mut handlers, id, &canvas);
    if let Some(b) = d.body() {
        let _ = b.append_child(&frame);
    }
    let entry =
        Frame { element: frame, title, canvas: canvas.clone(), field, owner, _handlers: handlers };
    PAGE.with_borrow_mut(|p| {
        p.frames.insert(id, entry);
        p.order.push(id);
        p.stack();
    });
    canvas
}

/// After the window of form `id` has its size: the main one takes the page's, a frame its place
/// in the middle of its owner's (or the page's).
pub(super) fn place(id: FormId, on_owner: bool) {
    PAGE.with_borrow(|p| {
        let Some(f) = p.frames.get(&id) else { return };
        if f.title.is_none() && f.element.class_name() == "paxon-main" {
            let style = f.canvas.style();
            for (name, value) in [("width", "100%"), ("height", "100%")] {
                let _ = style.set_property(name, value);
            }
            return;
        }
        let r = f.element.get_bounding_client_rect();
        let (w, h) = page_size();
        let owner = f.owner.filter(|_| on_owner).and_then(|o| p.frames.get(&o));
        let (cx, cy) = owner.map_or((w / 2.0, h / 2.0), |o| {
            let o = o.element.get_bounding_client_rect();
            (o.x() + o.width() / 2.0, o.y() + o.height() / 2.0)
        });
        let x = (cx - r.width() / 2.0).min(w - r.width()).max(0.0);
        let y = (cy - r.height() / 2.0).min(h - r.height()).max(0.0);
        put(&f.element, x, y);
    });
}

fn put(frame: &HtmlElement, x: f64, y: f64) {
    let style = frame.style();
    let _ = style.set_property("left", &format!("{}px", x.round()));
    let _ = style.set_property("top", &format!("{}px", y.round()));
}

/// The window of form `id` has closed.
pub(super) fn close(id: FormId) {
    let frame = PAGE.with_borrow_mut(|p| {
        p.order.retain(|&o| o != id);
        p.requests.retain(|(r, _)| *r != id);
        if p.active == Some(id) {
            p.active = None;
        }
        p.frames.remove(&id)
    });
    if let Some(f) = frame {
        f.element.remove();
        // (the close may come from one of its own handlers)
        portable::after(std::time::Duration::ZERO, move || drop(f));
    }
}

impl Page {
    /// The frames in the page in their order.
    fn stack(&self) {
        for (i, id) in self.order.iter().enumerate() {
            if let Some(f) = self.frames.get(id) {
                let _ = f.element.style().set_property("z-index", &(i + 1).to_string());
            }
        }
    }

    /// `id` and what it owns above the others.
    fn raise(&mut self, id: FormId) {
        let owned = |p: &Page, mut f: FormId| loop {
            if f == id {
                return true;
            }
            match p.frames.get(&f).and_then(|f| f.owner) {
                Some(o) => f = o,
                None => return false,
            }
        };
        let (mut above, below): (Vec<FormId>, Vec<FormId>) =
            self.order.iter().partition(|&&f| owned(self, f));
        // the window itself below those it owns
        above.sort_by_key(|&f| f != id);
        self.order = below.into_iter().chain(above).collect();
        self.stack();
    }
}

/// The window of form `id` comes to the front of those beside it and gets the keys.
pub(super) fn focus(id: FormId) {
    let field = PAGE.with_borrow_mut(|p| {
        p.raise(id);
        p.frames.get(&id).map(|f| f.field.clone())
    });
    // (the program hears of it now)
    if let Some(field) = field {
        let options = web_sys::FocusOptions::new();
        options.set_prevent_scroll(true);
        let _ = field.focus_with_options(&options);
    }
}

pub(super) fn set_title(id: FormId, title: &str) {
    PAGE.with_borrow(|p| match p.frames.get(&id) {
        Some(Frame { title: Some(t), .. }) => t.set_text_content(Some(title)),
        Some(f) if f.element.class_name() == "paxon-main" => document().set_title(title),
        _ => {}
    });
}

/// The frames in dark colours or in light ones.
pub(super) fn set_dark(dark: bool) {
    if let Some(root) = document().document_element() {
        let _ = root.class_list().toggle_with_force("paxon-dark", dark);
    }
}

/// The caret of form `id` is at `r` (CSS pixels of the canvas): the field goes there, and with it
/// the window of an input method.
pub(super) fn caret(id: FormId, r: Rect) {
    PAGE.with_borrow(|p| {
        let Some(f) = p.frames.get(&id) else { return };
        let (canvas, frame) =
            (f.canvas.get_bounding_client_rect(), f.element.get_bounding_client_rect());
        let style = f.field.style();
        let (x, y) = (canvas.x() - frame.x(), canvas.y() - frame.y());
        for (name, v) in
            [("left", x + f64::from(r.x)), ("top", y + f64::from(r.y)), ("height", f64::from(r.h))]
        {
            let _ = style.set_property(name, &format!("{v}px"));
        }
    });
}

////////////////////////////////////////////////////////////////////////////////////////////////////
// Moving and sizing

/// Follows the pointer pressed on `handle`: `f` gets how far it went from where it was pressed,
/// and what `begin` gave then.
fn follow<T: Copy + 'static>(
    handlers: &mut Vec<Closure<dyn Fn(Event)>>,
    handle: &HtmlElement,
    begin: impl Fn() -> T + 'static,
    f: impl Fn(T, f64, f64) + 'static,
) {
    let from = std::rc::Rc::new(std::cell::Cell::new(None::<(T, i32, i32)>));
    let (pressed, h) = (from.clone(), handle.clone());
    listen(handlers, handle, "pointerdown", false, move |e: &PointerEvent| {
        if e.button() == 0 {
            // (the focus stays with the field)
            e.prevent_default();
            let _ = h.set_pointer_capture(e.pointer_id());
            pressed.set(Some((begin(), e.client_x(), e.client_y())));
        }
    });
    let moving = from.clone();
    listen(handlers, handle, "pointermove", false, move |e: &PointerEvent| {
        if let Some((t, x, y)) = moving.get() {
            f(t, f64::from(e.client_x() - x), f64::from(e.client_y() - y));
        }
    });
    for name in ["pointerup", "pointercancel"] {
        let from = from.clone();
        listen(handlers, handle, name, false, move |_: &Event| from.set(None));
    }
}

fn move_with(handlers: &mut Vec<Closure<dyn Fn(Event)>>, bar: &HtmlElement, frame: &HtmlElement) {
    let (at, moved) = (frame.clone(), frame.clone());
    follow(
        handlers,
        bar,
        move || {
            let r = at.get_bounding_client_rect();
            (r.x(), r.y(), r.width())
        },
        move |(x, y, width), dx, dy| {
            let (w, h) = page_size();
            let x = (x + dx).clamp(VISIBLE - width, (w - VISIBLE).max(VISIBLE - width));
            put(&moved, x, (y + dy).clamp(0.0, (h - VISIBLE / 2.0).max(0.0)));
        },
    );
}

fn size_with(
    handlers: &mut Vec<Closure<dyn Fn(Event)>>,
    grip: &HtmlElement,
    frame: &HtmlElement,
    canvas: &HtmlCanvasElement,
    edge: &'static str,
) {
    let (f, c) = (frame.clone(), canvas.clone());
    let (frame, canvas) = (frame.clone(), canvas.clone());
    follow(
        handlers,
        grip,
        move || {
            let (f, c) = (f.get_bounding_client_rect(), c.get_bounding_client_rect());
            (f.x(), f.y(), c.width(), c.height())
        },
        move |(x, y, w, h), dx, dy| {
            let by = |plus: char, minus: char, d: f64| {
                if edge.contains(plus) {
                    d
                } else if edge.contains(minus) {
                    -d
                } else {
                    0.0
                }
            };
            // (the limits of the canvas's size are in its style, set by winit)
            let style = canvas.style();
            for (name, v) in [("width", w + by('e', 'w', dx)), ("height", h + by('s', 'n', dy))] {
                let _ = style.set_property(name, &format!("{}px", v.max(40.0).round()));
            }
            // the edge across stays where it is, whatever size came of it
            let r = canvas.get_bounding_client_rect();
            put(
                &frame,
                if edge.contains('w') { x + w - r.width() } else { x },
                if edge.contains('n') { (y + h - r.height()).max(0.0) } else { y },
            );
        },
    );
}

////////////////////////////////////////////////////////////////////////////////////////////////////
// Keys, text and the clipboard

/// The canvas hears an event as if it had the focus itself.
fn tell(canvas: &HtmlCanvasElement, name: &str) {
    if let Ok(e) = Event::new(name) {
        let _ = canvas.dispatch_event(&e);
    }
}

/// `e` for the canvas; whether it was used up (winit prevents what it takes).
fn pass_on(canvas: &HtmlCanvasElement, e: &KeyboardEvent) -> bool {
    let init = KeyboardEventInit::new();
    init.set_cancelable(true);
    // on a Mac the program's Ctrl is Cmd, as in its window there
    let command = crate::input::on_mac() && !e.ctrl_key();
    let key = e.key();
    init.set_key(if command && key == "Meta" { "Control" } else { &key });
    init.set_code(&e.code());
    init.set_location(e.location());
    init.set_repeat(e.repeat());
    init.set_ctrl_key(e.ctrl_key() || (command && e.meta_key()));
    init.set_shift_key(e.shift_key());
    init.set_alt_key(e.alt_key());
    init.set_meta_key(e.meta_key() && !command);
    let Ok(copy) = KeyboardEvent::new_with_keyboard_event_init_dict(&e.type_(), &init) else {
        return false;
    };
    !canvas.dispatch_event(&copy).unwrap_or(true)
}

/// Whether a key belongs to an input method or starts a composition.
fn composing(e: &KeyboardEvent) -> bool {
    // (229: Safari's for the Enter that ends a composition, which has ended by then)
    e.is_composing()
        || e.key_code() == 229
        || matches!(e.key().as_str(), "Dead" | "Process" | "Unidentified" | "Compose")
}

/// Ctrl+V (Cmd+V) or Shift+Insert: the browser hands over the text with `paste`.
fn pastes(e: &KeyboardEvent) -> bool {
    let command = (e.ctrl_key() || e.meta_key()) && !e.alt_key();
    (command && e.key().eq_ignore_ascii_case("v"))
        || (e.shift_key() && !e.ctrl_key() && e.key() == "Insert")
}

/// Keys left to the browser, which the program has no use for: Ctrl+R loads the page again,
/// Ctrl+Shift with a letter opens its tools.
fn browsers(e: &KeyboardEvent) -> bool {
    let command = (e.ctrl_key() || e.meta_key()) && !e.alt_key();
    let key = e.key();
    let letter = key.len() == 1 && key.as_bytes()[0].is_ascii_alphabetic();
    command && letter && (e.shift_key() || key.eq_ignore_ascii_case("r"))
}

fn keys(
    handlers: &mut Vec<Closure<dyn Fn(Event)>>,
    id: FormId,
    canvas: &HtmlCanvasElement,
    field: &HtmlTextAreaElement,
) {
    let c = canvas.clone();
    listen(handlers, field, "focus", false, move |_: &Event| {
        PAGE.with_borrow_mut(|p| p.active = Some(id));
        tell(&c, "focus");
    });
    let c = canvas.clone();
    listen(handlers, field, "blur", false, move |_: &Event| tell(&c, "blur"));
    let held = Rc::new(Cell::new(false));
    for name in ["keydown", "keyup"] {
        let (c, held) = (canvas.clone(), held.clone());
        listen(handlers, field, name, false, move |e: &KeyboardEvent| {
            held.set(name == "keydown" && pastes(e) && (e.ctrl_key() || e.meta_key()));
            // (a key of the paste is let through: only the browser may read the clipboard)
            if !composing(e) && !browsers(e) && !(name == "keydown" && pastes(e)) && pass_on(&c, e)
            {
                e.prevent_default();
            }
        });
    }
    for name in ["compositionstart", "compositionupdate"] {
        listen(handlers, field, name, false, move |e: &CompositionEvent| {
            let text = e.data().unwrap_or_default();
            let end = text.len();
            ask(id, Request::Preedit(text, Some((end, end))));
        });
    }
    let f = field.clone();
    listen(handlers, field, "compositionend", false, move |e: &CompositionEvent| {
        f.set_value("");
        ask(id, Request::Preedit(String::new(), None));
        if let Some(text) = e.data().filter(|t| !t.is_empty()) {
            ask(id, Request::Text(text));
        }
    });
    // text that came by no key: from a window of symbols, dictated, or put in by the system
    let f = field.clone();
    listen(handlers, field, "input", false, move |e: &web_sys::InputEvent| {
        if e.is_composing() {
            return;
        }
        let text = f.value();
        f.set_value("");
        // (that of a composition comes with its end)
        let composed =
            matches!(e.input_type().as_str(), "insertCompositionText" | "insertFromComposition");
        if !text.is_empty() && !composed {
            ask(id, Request::Text(text));
        }
    });
    let c = canvas.clone();
    listen(handlers, field, "paste", false, move |e: &ClipboardEvent| {
        e.prevent_default();
        let text = e.clipboard_data().and_then(|d| d.get_data("text/plain").ok());
        if let Some(text) = text.filter(|t| !t.is_empty()) {
            paste(&c, text, held.get());
        }
    });
}

/// `text` is on the clipboard: the program is told to paste it, as by Ctrl+V; `held`: Ctrl is
/// really down and stays so (not with the browser's own menu).
fn paste(canvas: &HtmlCanvasElement, text: String, held: bool) {
    crate::edit::hand_over(text);
    let init = KeyboardEventInit::new();
    init.set_cancelable(true);
    // (winit tells of Ctrl only after the key that comes with it)
    let keys = [
        ("keydown", "Control", "ControlLeft", true),
        ("keydown", "v", "KeyV", true),
        ("keyup", "v", "KeyV", true),
        ("keyup", "Control", "ControlLeft", false),
    ];
    for (name, key, code, ctrl) in &keys[..if held { 3 } else { 4 }] {
        init.set_key(key);
        init.set_code(code);
        init.set_ctrl_key(*ctrl);
        if let Ok(e) = KeyboardEvent::new_with_keyboard_event_init_dict(name, &init) {
            let _ = canvas.dispatch_event(&e);
        }
    }
}

/// Pastes `text` into the window with the focus, which asked for it.
fn paste_into_active(text: String) {
    let canvas =
        PAGE.with_borrow(|p| p.active.and_then(|a| p.frames.get(&a)).map(|f| f.canvas.clone()));
    if let Some(canvas) = canvas {
        paste(&canvas, text, false);
    }
}

////////////////////////////////////////////////////////////////////////////////////////////////////
// Files

fn drops(handlers: &mut Vec<Closure<dyn Fn(Event)>>, id: FormId, canvas: &HtmlCanvasElement) {
    for name in ["dragenter", "dragover"] {
        listen(handlers, canvas, name, false, |e: &DragEvent| {
            let files = e.data_transfer().is_some_and(|d| d.types().includes(&"Files".into(), 0));
            if files {
                // (else the browser would open the file in place of the page)
                e.prevent_default();
            }
        });
    }
    let c = canvas.clone();
    listen(handlers, canvas, "drop", false, move |e: &DragEvent| {
        e.prevent_default();
        let Some(files) = e.data_transfer().and_then(|d| d.files()) else { return };
        let r = c.unchecked_ref::<Element>().get_bounding_client_rect();
        let (x, y) = (f64::from(e.client_x()) - r.x(), f64::from(e.client_y()) - r.y());
        portable::take_in(&files, move |paths| {
            if !paths.is_empty() {
                ask(id, Request::Dropped(paths, x, y));
            }
        });
    });
}
