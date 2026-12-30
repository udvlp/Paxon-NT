//! The program in a page of a desktop browser: the window alone, on a core on another computer
//! that it reaches with WebSockets, at its address or through its relay. The settings of the
//! window are in the browser's local storage ([`portable::fs`]).
//!
//! What a page does not have is not there: a core of its own, the service, updates (the page is
//! always the newest), backups, PGP, a second window.
//!
//! The crate `paxon-web` calls [`run`]; the page around it (`packaging/web`) loads the program,
//! gives it the keyboard and says so when it has ended.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use i18n::Language;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use widgets::Fonts;
use widgets::window::{AppEvent, Context, Flow, Waker};

use crate::forms::main::id as main_win;
use crate::{Forms, app, resources};

/// The settings of the window, in the browser's storage.
fn settings() -> PathBuf {
    std::path::Path::new(portable::fs::KEPT).join("paxon.toml")
}

/// The language of the browser, if the program has it, else English.
fn language() -> Language {
    let wanted = web_sys::window().and_then(|w| w.navigator().language()).unwrap_or_default();
    let primary = wanted.split('-').next().unwrap_or_default().to_ascii_uppercase();
    Language::from_code(&primary).unwrap_or(Language::English)
}

/// The access line that stood behind the `#` of the address: `boot.js` has taken it out of there,
/// as it holds a key, and put it into the tab's storage, from where it goes with this.
fn access() -> Option<String> {
    const NAME: &str = "paxon-access";
    let storage = web_sys::window()?.session_storage().ok()??;
    let line = storage.get_item(NAME).ok()??;
    let _ = storage.remove_item(NAME);
    // (its values are encoded themselves: decoded as a whole only where all of it is)
    let line = if line.starts_with("paxon://") {
        line
    } else {
        js_sys::decode_uri_component(&line).ok()?.into()
    };
    Some(line.trim().to_string()).filter(|l| l.starts_with("paxon://"))
}

/// The page for cores of protocol version `version`, beside this one (`/v2/`): each core works
/// only with a window that speaks as it does. The settings are the same there. `before` it goes
/// there, if there is one.
pub(crate) fn open_version(version: u16, before: impl FnOnce() + 'static) {
    let Some(window) = web_sys::window() else { return };
    let location = window.location();
    let path = location.pathname().unwrap_or_default();
    let own = format!("/v{}/", proto::VERSION);
    // (nowhere else than where the pages of the versions lie beside each other)
    let Some(at) = path.rfind(&own) else { return };
    let page = format!("{}/v{version}/", &path[..at]);
    portable::spawn(async move {
        let there = wasm_bindgen_futures::JsFuture::from(window.fetch_with_str(&page)).await;
        let there = there.ok().and_then(|r| r.dyn_into::<web_sys::Response>().ok());
        if there.is_some_and(|r| r.ok()) {
            before();
            let _ = location.set_href(&page);
        }
    });
}

/// What went wrong for good goes to the console, and the page is told (its event
/// `paxon-stopped`): nothing of the program runs from then on.
fn report_panics() {
    std::panic::set_hook(Box::new(|info| {
        crate::log::to_stderr(info);
        if let (Some(w), Ok(e)) = (web_sys::window(), web_sys::Event::new("paxon-stopped")) {
            let _ = w.dispatch_event(&e);
        }
    }));
}

/// Calls `f` with every event `name` of `target`, as long as the page is there.
fn listen(target: &web_sys::EventTarget, name: &str, f: impl Fn() + 'static) {
    let c = Closure::<dyn Fn()>::new(f);
    let _ = target.add_event_listener_with_callback(name, c.as_ref().unchecked_ref());
    c.forget();
}

/// The browser asks the user before the page goes while a file is written that would be lost
/// with it.
fn ask_before_leaving(window: &web_sys::Window) {
    let c = Closure::<dyn Fn(web_sys::Event)>::new(|e: web_sys::Event| {
        if app::page_writes() {
            e.prevent_default();
        }
    });
    let _ = window.add_event_listener_with_callback("beforeunload", c.as_ref().unchecked_ref());
    c.forget();
}

/// The program: its window opens in the page and runs with the page's events once this returns.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    report_panics();
    let path = settings();
    let crate::setup::Loaded { mut config, note, .. } =
        crate::setup::load_config(Some(path.clone()), None);
    config.run.state.started(crate::version::PRODUCT);
    config.run.state.force_database_check = false;
    let chosen = Language::from_code(config.window_language());
    i18n::set_language(chosen.unwrap_or_else(language));
    i18n::set_separator_source(|| locale::current().number_separators());
    widgets::smoothing::set(widgets::smoothing::Smoothing::system());
    // (as long as the page)
    let fonts: &'static Fonts = Box::leak(Box::new(resources::fonts()));
    resources::register_glyphs(fonts);
    let forms: &'static Forms = Box::leak(Box::default());
    app::image_list_init(fonts);
    let mut form = forms.load(main_win::FORM, fonts)?;
    app::restore_columns(&mut form, &config.run.windows.columns);
    app::editor_gutter(&mut form, fonts);
    form.set_caption(&format!("Paxon NT {}", crate::version::release()));
    app::build_main_window(&mut form, fonts, &config);
    let height = form.rect.h;
    app::restore_panels(&mut form, &config.run.windows.main, height, fonts);
    app::page_items(&mut form);
    widgets::window::run_in_page(form, fonts, move |waker: Waker| {
        let wake: paxcore::Waker = {
            let w = waker.clone();
            Arc::new(move || {
                w.wake();
            })
        };
        // the page seen again, the network back: the connection is looked after at once
        let back = Arc::new(AtomicBool::new(false));
        let told = {
            let (back, wake) = (back.clone(), wake.clone());
            move || {
                back.store(true, Ordering::Relaxed);
                wake();
            }
        };
        let given = Arc::new(AtomicBool::new(false));
        let _ = crate::link::OTHER_VERSION.set(|version| open_version(version, || {}));
        if let Some(w) = web_sys::window() {
            ask_before_leaving(&w);
            let (told_access, wake) = (given.clone(), wake.clone());
            listen(&w, "paxon-access", move || {
                told_access.store(true, Ordering::Relaxed);
                wake();
            });
            listen(&w, "online", told.clone());
            if let Some(d) = w.document() {
                listen(&d.clone(), "visibilitychange", move || {
                    if !d.hidden() {
                        told();
                    }
                });
            }
        }
        let start = RefCell::new(Some((config, path, note)));
        let running: Rc<RefCell<Option<app::App>>> = Rc::default();
        move |cx: &mut Context, event: AppEvent| {
            let mut slot = running.borrow_mut();
            let Some(a) = slot.as_mut() else {
                match event {
                    AppEvent::Starting => {
                        if let Some((config, ..)) = &*start.borrow() {
                            cx.set_appearance(app::appearance(config.display.appearance));
                        }
                    }
                    AppEvent::Preparing => {
                        if let Some((config, path, note)) = start.take() {
                            let deps = app::Deps::page();
                            let wake = wake.clone();
                            let mut a = app::App::start_with(
                                config,
                                Some(path),
                                wake.clone(),
                                deps,
                                &mut |_| {},
                            );
                            a.started(cx, app::Splash::Off, wake.clone());
                            if let Some(note) = note {
                                a.report_at_start(note);
                            }
                            *slot = Some(a);
                            // (the main window has to be there first)
                            wake();
                        }
                    }
                    _ => {}
                }
                return Flow::Continue;
            };
            if matches!(event, AppEvent::Wake) {
                a.page_wake(forms, cx, access);
                if given.swap(false, Ordering::Relaxed)
                    && let Some(line) = access()
                {
                    a.page_access(forms, cx, line);
                }
                if back.swap(false, Ordering::Relaxed) {
                    a.page_back();
                }
            }
            let flow = a.on_event(forms, cx, event);
            a.page_state(cx);
            a.persist();
            a.save_input_lines(cx);
            flow
        }
    })?;
    Ok(())
}
