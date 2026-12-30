//! The forms are drawn in WebAssembly as on every other system: the hashes of
//! `paxon/tests/renders.txt` (recorded by the test `renders` there, never here), under Node:
//!
//! `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner \
//!  cargo test -p paxon-web --release --target wasm32-unknown-unknown --test renders`
//!
//! The runner is the one of the wasm-bindgen in Cargo.lock.
#![cfg(target_family = "wasm")]

#[path = "../../paxon/tests/drawn/mod.rs"]
mod drawn;

use wasm_bindgen_test::wasm_bindgen_test;

#[wasm_bindgen_test]
fn the_forms_are_drawn_as_recorded() {
    // a page has no fonts but the built-in ones
    let now = drawn::draw_all(|_, _, _, _| {});
    let wrong = drawn::differences(&now, include_str!("../../paxon/tests/renders.txt"));
    assert!(
        wrong.is_empty(),
        "{} of {} forms are drawn otherwise than on the other systems:\n  {}",
        wrong.len(),
        now.len(),
        wrong.join("\n  ")
    );
}
