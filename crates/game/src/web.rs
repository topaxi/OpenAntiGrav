//! `oag-game` in the browser: the cdylib `wasm-bindgen` wraps, built for
//! `wasm32-unknown-unknown` (`just web`). The exports are one-line calls into
//! [`oag_game::app::web`], which documents each. See docs/tools/web.md.

use wasm_bindgen::prelude::wasm_bindgen;

// Same allocator as `main.rs`: it has to be the process's own to see anything.
#[cfg(feature = "perf-probe")]
#[global_allocator]
static ALLOCATOR: oag_gpu::perfprobe::Counting = oag_gpu::perfprobe::Counting;

/// Registers one picked file. See `oag_game::app::web::mount`.
#[wasm_bindgen]
pub fn mount(name: String, image: wasm_bindgen::JsValue) -> Result<(), wasm_bindgen::JsValue> {
    oag_game::app::web::mount(&name, &image)
}

/// Which of the picked files to open. See `oag_game::app::web::pick`.
#[wasm_bindgen]
pub fn pick(names: Vec<String>) -> Result<String, wasm_bindgen::JsValue> {
    oag_game::app::web::pick(&names)
}

/// What an encrypted PS3 image is waiting for: resolves to `{ state, serial,
/// keyHex }`. See `oag_game::app::web::inspect`.
#[wasm_bindgen]
pub fn inspect(
    name: String,
    key: Option<Vec<u8>>,
) -> Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue> {
    oag_game::app::web::inspect(name, key)
}

/// Hands the game one official mod as a `.zip`, before `start`. See
/// `oag_game::app::web::add_mod`.
#[wasm_bindgen]
pub fn add_mod(name: String, bytes: Vec<u8>) {
    oag_game::app::web::add_mod(&name, bytes);
}

/// Boots the game on the image the page picked. See `oag_game::app::web::start`.
#[wasm_bindgen]
pub fn start(name: String, log: Option<String>, key: Option<Vec<u8>>) -> js_sys::Promise {
    oag_game::app::web::start(name, log, key)
}

/// The names a compressed `.vpk`'s seek indexes are kept under. See
/// `oag_game::app::web::prepare`, as for the five below.
#[wasm_bindgen]
pub fn index_keys(name: String) -> Vec<String> {
    oag_game::app::web::prepare::index_keys(&name)
}

#[wasm_bindgen]
pub fn import_index(key: String, bytes: Vec<u8>) {
    oag_game::app::web::prepare::import_index(&key, bytes);
}

#[wasm_bindgen]
pub fn export_index(key: String) -> Option<Vec<u8>> {
    oag_game::app::web::prepare::export_index(&key)
}

#[wasm_bindgen]
pub fn prepare(name: String) -> bool {
    oag_game::app::web::prepare::prepare(&name)
}

#[wasm_bindgen]
pub fn prepare_poll() -> Result<Option<u32>, wasm_bindgen::JsValue> {
    oag_game::app::web::prepare::poll()
}

#[wasm_bindgen]
pub fn prepare_cancel() {
    oag_game::app::web::prepare::cancel();
}

/// Raises one failure the page reports, on demand. See
/// `oag_game::app::web::fault_test`.
#[cfg(feature = "fault-test")]
#[wasm_bindgen]
pub fn fault_test(what: &str) {
    oag_game::app::web::fault_test(what);
}
