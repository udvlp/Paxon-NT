//! The window of Paxon in a page: the entry the page calls once it has loaded the program
//! (`packaging/web/boot.js`). Everything else is `paxon::web`.
#![cfg(target_family = "wasm")]

use wasm_bindgen::prelude::*;

/// Opens the window; it runs on with the page's events.
#[wasm_bindgen]
pub fn run() -> Result<(), JsError> {
    paxon::web::run().map_err(|e| JsError::new(&e.to_string()))
}

/// The version of the program.
#[wasm_bindgen]
pub fn version() -> String {
    paxon::version::release()
}
