//! In a browser: its timers, and files in memory.

use std::time::Duration;

use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

pub mod fs;

/// The folder for temporary files.
pub fn temp_dir() -> std::path::PathBuf {
    "/tmp".into()
}

/// A page is no process with a number.
pub fn process_id() -> u32 {
    0
}

/// Runs `job` once the event at hand is over: a page has one thread.
pub fn work(_name: &str, job: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
    later(job)
}

/// Runs `job` after `time`, on the page's thread; without a window never.
pub fn after(time: Duration, job: impl FnOnce() + 'static) {
    let _ = timer(time, job);
}

fn later(job: impl FnOnce() + 'static) -> std::io::Result<()> {
    timer(Duration::ZERO, job)
}

fn timer(time: Duration, job: impl FnOnce() + 'static) -> std::io::Result<()> {
    let window = web_sys::window().ok_or(std::io::ErrorKind::Unsupported)?;
    let ms = i32::try_from(time.as_millis()).unwrap_or(i32::MAX);
    let job = Closure::once_into_js(job);
    window
        .set_timeout_with_callback_and_timeout_and_arguments_0(job.unchecked_ref(), ms)
        .map(drop)
        .map_err(|_| std::io::ErrorKind::Unsupported.into())
}

/// Something done again and again until this is dropped.
///
/// A browser holds the timers of a page not seen back, to one a minute at worst.
pub struct Every {
    id: i32,
    /// Its closure, which only the page's thread may touch, by its number in [`TICKS`].
    ticks: usize,
}

/// The closures by their numbers, and the last number given.
type Ticks = (usize, std::collections::BTreeMap<usize, Closure<dyn Fn()>>);

thread_local! {
    static TICKS: std::cell::RefCell<Ticks> =
        const { std::cell::RefCell::new((0, std::collections::BTreeMap::new())) };
}

impl Every {
    pub fn start(
        _name: &str,
        interval: Duration,
        tick: impl Fn() + Send + 'static,
    ) -> Option<Every> {
        let tick = Closure::<dyn Fn()>::new(tick);
        let ms = i32::try_from(interval.as_millis()).unwrap_or(i32::MAX);
        let id = web_sys::window()?
            .set_interval_with_callback_and_timeout_and_arguments_0(
                tick.as_ref().unchecked_ref(),
                ms,
            )
            .ok()?;
        let ticks = TICKS.with_borrow_mut(|(next, all)| {
            *next += 1;
            all.insert(*next, tick);
            *next
        });
        Some(Every { id, ticks })
    }
}

impl Drop for Every {
    fn drop(&mut self) {
        if let Some(w) = web_sys::window() {
            w.clear_interval_with_handle(self.id);
        }
        // (dropped from within its own call: the closure has to outlive that)
        let tick = TICKS.with_borrow_mut(|(_, all)| all.remove(&self.ticks));
        let _ = later(move || drop(tick));
    }
}

/// Runs `work` along with the page's events: what waits for the browser.
pub fn spawn(work: impl Future<Output = ()> + 'static) {
    wasm_bindgen_futures::spawn_local(work);
}

/// Runs `f` with the next key or click of the user: what a browser allows a page only then.
pub fn on_gesture(f: impl FnOnce() + 'static) {
    type Waiting = Vec<Box<dyn FnOnce()>>;
    thread_local! {
        static WAITING: std::cell::RefCell<Waiting> = const { std::cell::RefCell::new(Vec::new()) };
        static LISTENING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    WAITING.with_borrow_mut(|w| w.push(Box::new(f)));
    if LISTENING.replace(true) {
        return;
    }
    let Some(window) = web_sys::window() else { return };
    let c = Closure::<dyn Fn()>::new(|| WAITING.take().into_iter().for_each(|f| f()));
    for name in ["keydown", "mousedown", "pointerup"] {
        let listener = c.as_ref().unchecked_ref();
        let _ = window.add_event_listener_with_callback_and_bool(name, listener, true);
    }
    // (as long as the page)
    c.forget();
}

/// Whether the user has done something in the page yet (assumed where a browser does not tell).
pub fn was_used() -> bool {
    let get = |of: &wasm_bindgen::JsValue, name: &str| js_sys::Reflect::get(of, &name.into()).ok();
    web_sys::window()
        .and_then(|w| get(&w, "navigator"))
        .and_then(|n| get(&n, "userActivation"))
        .filter(|a| a.is_object())
        .and_then(|a| get(&a, "hasBeenActive"))
        .and_then(|b| b.as_bool())
        .unwrap_or(true)
}

/// Hands `data` to the browser's downloads as a file `name`.
fn download(name: &str, data: &[u8]) -> Result<(), wasm_bindgen::JsValue> {
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(data));
    let blob = web_sys::Blob::new_with_u8_array_sequence(&parts)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)?;
    let document = web_sys::window().and_then(|w| w.document()).ok_or("no page")?;
    let a: web_sys::HtmlElement = document.create_element("a")?.unchecked_into();
    a.set_attribute("href", &url)?;
    a.set_attribute("download", name)?;
    a.click();
    // (the browser has begun by then)
    after(Duration::from_secs(60), move || drop(web_sys::Url::revoke_object_url(&url)));
    Ok(())
}

/// The folder of the files the user gives the page, each in one of its own.
const GIVEN: &str = "/tmp/given";

/// Reads `files`, which the user chose or dropped on the page, into files the program can open
/// by their paths, and tells `done` where; one that cannot be read is left out.
pub fn take_in(files: &web_sys::FileList, done: impl FnOnce(Vec<std::path::PathBuf>) + 'static) {
    let files: Vec<web_sys::File> = (0..files.length()).filter_map(|i| files.get(i)).collect();
    spawn(async move {
        let mut paths = Vec::new();
        for file in files {
            let Ok(data) = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await else {
                continue;
            };
            let bytes = js_sys::Uint8Array::new(&data).to_vec();
            // (two of the same name, from different folders)
            let folder = TICKS.with_borrow_mut(|(next, _)| {
                *next += 1;
                std::path::Path::new(GIVEN).join(next.to_string())
            });
            let path = folder.join(file.name().replace(['/', '\\'], "_"));
            if fs::create_dir_all(&folder).and_then(|()| fs::write(&path, bytes)).is_ok() {
                paths.push(path);
            }
        }
        done(paths);
    });
}
