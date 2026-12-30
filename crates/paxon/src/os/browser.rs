//! What the window asks of the browser in place of a system: a page opened, files chosen and
//! saved, a beep.
//!
//! A browser's file chooser answers later. So the first question opens it and says that nothing
//! was chosen; with the answer the event that asked comes again, and then the question is
//! answered at once ([`widgets::window::again`]).

use std::cell::RefCell;
use std::io;
use std::path::{Path, PathBuf};

use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

/// A file chooser of the page, with what it calls.
type Chooser = (web_sys::HtmlInputElement, Closure<dyn Fn()>);

thread_local! {
    /// The files chosen for the question with this title.
    static ANSWER: RefCell<Option<(String, Vec<PathBuf>)>> = const { RefCell::new(None) };
    /// The chooser last opened.
    static CHOOSER: RefCell<Option<Chooser>> = const { RefCell::new(None) };
}

fn unsupported<E>(_: E) -> io::Error {
    io::ErrorKind::Unsupported.into()
}

/// Opens a web page in a tab of its own.
pub fn open_url(url: &str) -> io::Result<()> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a web address"));
    }
    let window = web_sys::window().ok_or(io::ErrorKind::Unsupported)?;
    window
        .open_with_url_and_target_and_features(url, "_blank", "noopener")
        .map(drop)
        .map_err(unsupported)
}

/// A short tone.
pub fn beep() {
    services::sounds::Sounds::new().beep();
}

/// The files chosen for `title`, or the chooser for them: `several`, with the extensions of
/// `filter`.
fn choose(title: &str, filter: &str, several: bool) -> Vec<PathBuf> {
    // (an answer whose event was dropped, its dialog closed meanwhile, is for no later question)
    if let Some((asked, files)) = ANSWER.take()
        && asked == title
        && widgets::window::repeated()
    {
        return files;
    }
    let _ = open(title, filter, several);
    Vec::new()
}

fn open(title: &str, filter: &str, several: bool) -> Option<()> {
    let again = widgets::window::again()?;
    let input: web_sys::HtmlInputElement =
        web_sys::window()?.document()?.create_element("input").ok()?.unchecked_into();
    input.set_type("file");
    input.set_multiple(several);
    let extensions: Vec<String> = super::delphi_filter(filter)
        .into_iter()
        .flat_map(|(_, exts)| exts)
        .map(|e| if e == "*" { e } else { format!(".{e}") })
        .collect();
    if !extensions.iter().any(|e| e == "*") {
        input.set_accept(&extensions.join(","));
    }
    let (title, asked, again) = (title.to_string(), input.clone(), std::rc::Rc::new(again));
    let chosen = Closure::<dyn Fn()>::new(move || {
        let Some(files) = asked.files() else { return };
        let (title, again) = (title.clone(), again.clone());
        portable::take_in(&files, move |paths| {
            if !paths.is_empty() {
                ANSWER.set(Some((title, paths)));
                again();
            }
        });
    });
    input.set_onchange(Some(chosen.as_ref().unchecked_ref()));
    input.click();
    CHOOSER.set(Some((input, chosen)));
    Some(())
}

pub fn pick_files(title: &str, _dir: &Path) -> Vec<PathBuf> {
    choose(title, "", true)
}

pub fn pick_file(title: &str, _dir: &Path, filter: &str) -> Option<PathBuf> {
    choose(title, filter, false).into_iter().next()
}

/// A page has no folders to choose from.
pub fn pick_folder(_title: &str, _dir: &Path) -> Option<PathBuf> {
    None
}

/// The file `name` of the browser's downloads: it goes there once it is written.
pub fn pick_save(_title: &str, _dir: &Path, name: &str, _filter: &str) -> Option<PathBuf> {
    let name = match name {
        "" => "Paxon".to_string(),
        n => n.replace(['/', '\\', ':'], "_"),
    };
    let path = Path::new(portable::fs::DOWNLOADS).join(name);
    // (the one saved before has been handed over)
    let _ = portable::fs::remove_file(&path);
    Some(path)
}
