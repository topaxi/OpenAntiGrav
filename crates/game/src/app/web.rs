//! The browser entry point's body: what `oag_web`'s `#[wasm_bindgen]` exports
//! (`inspect`, `start`, `fault_test`, [`prepare`]'s) call. The page in `web/` reads the disc
//! image the player picks and hands it to [`start`]. See docs/tools/web.md.

use clap::Parser;

mod image;
pub mod prepare;

/// Where the picked image is registered, and so the path the run is told.
const MOUNT_DIR: &str = "/web";

/// The value a rejected promise or a thrown `Result` carries to the page: an
/// `Error` whose `kind` is the tag of the page's message for it
/// (`crate::web_fault`), so the page does not parse a sentence.
fn rejection(why: &anyhow::Error, kind: crate::web_fault::Kind) -> wasm_bindgen::JsValue {
    let error = js_sys::Error::new(&format!("{why:#}"));
    let _ = js_sys::Reflect::set(&error, &"kind".into(), &kind.tag().into());
    error.into()
}

/// The path a picked file is registered at.
fn mount_path(name: &str) -> String {
    format!("{MOUNT_DIR}/{}", name.replace('/', "_"))
}

/// Registers one of the page's picked files under `/web/<name>`. `image` is
/// either its bytes (a `Uint8Array`, copied into the module's memory once) or a
/// reader object `{ size, read(offset, length) }` that returns a slice of the
/// file synchronously (`web_image`). Every file picked is registered, so a
/// package reader finds its patch among them, and the page registers a file
/// once: an in-memory copy is in the module's memory for good, which never
/// shrinks, and a second one would double what that fallback holds.
///
/// # Errors
/// `image` is neither.
pub fn mount(name: &str, image: &wasm_bindgen::JsValue) -> Result<(), wasm_bindgen::JsValue> {
    use wasm_bindgen::JsCast;
    let path = mount_path(name);
    let blob: std::sync::Arc<dyn oag_disc::mount::Blob> =
        match image.dyn_ref::<js_sys::Uint8Array>() {
            Some(bytes) => {
                log::debug!("web: {path} held in memory ({} bytes)", bytes.length());
                std::sync::Arc::new(bytes.to_vec())
            }
            None => {
                let sliced = image::Sliced::new(name, image.clone())?;
                log::debug!(
                    "web: {path} read in slices ({} bytes)",
                    oag_disc::mount::Blob::size(&sliced)
                );
                std::sync::Arc::new(sliced)
            }
        };
    oag_disc::mount::register(path, blob);
    Ok(())
}

/// Which of the files just picked (`names`, each already registered with
/// [`mount`]) to open, by name. The answer may name a file picked earlier: a
/// PS4 patch picked after its base opens the base
/// (`crate::web_pick::primary_of`).
///
/// # Errors
/// A PS4 package without its partner, or no file at all.
pub fn pick(names: &[String]) -> Result<String, wasm_bindgen::JsValue> {
    use crate::web_pick::{Picked, primary_of};
    let paths: Vec<std::path::PathBuf> = names.iter().map(|name| mount_path(name).into()).collect();
    let refuse = |kind, why: String| rejection(&anyhow::anyhow!(why), kind);
    match primary_of(&paths) {
        Some(Picked::Boot(path)) => Ok(path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())),
        Some(Picked::NeedsPair(path)) => Err(refuse(
            crate::web_fault::Kind::PackagePair,
            format!(
                "{} is a PS4 package without the base it needs: a patch is opened with its \
                 base",
                path.display()
            ),
        )),
        None => Err(refuse(
            crate::web_fault::Kind::DiscUnsupported,
            "no file was picked".to_string(),
        )),
    }
}

/// Whether a picked image can boot, asked before anything does so the page can
/// refuse an encrypted PS3 image by name. `name` is a file [`mount`] registered.
///
/// Resolves to `{ state, serial, message }`: `state` is `"ready"` or
/// `"encrypted"` (this project does not decrypt: `message` is the refusal the
/// player reads), `serial` the disc's serial when it reads.
pub fn inspect(name: String) -> Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue> {
    let path = mount_path(&name);
    let mut disc = oag_disc::DiscImage::open(&path).map_err(|why| {
        let why = anyhow::Error::from(why);
        rejection(&why, crate::web_fault::classify(&why))
    })?;
    let serial = disc.identify().ok().and_then(|info| info.serial);
    let encrypted = disc.ps3_state() == oag_disc::Ps3State::Encrypted;
    let message = encrypted.then(|| {
        let message = oag_assets::Error::EncryptedDisc { looked_in: name }.to_string();
        log::warn!("{message}");
        message
    });
    let out = js_sys::Object::new();
    let set = |field: &str, value: wasm_bindgen::JsValue| {
        let _ = js_sys::Reflect::set(&out, &field.into(), &value);
    };
    set(
        "state",
        if encrypted { "encrypted" } else { "ready" }.into(),
    );
    set(
        "serial",
        serial.map_or(wasm_bindgen::JsValue::NULL, Into::into),
    );
    set(
        "message",
        message.map_or(wasm_bindgen::JsValue::NULL, Into::into),
    );
    Ok(out.into())
}

/// Hands the game one mod as a `.zip` the page fetched (`scripts/pack-web-mods.py`): the web
/// build has no folder to search for the official mods. Called for each before [`start`].
pub fn add_mod(name: &str, bytes: Vec<u8>) {
    oag_mod::register_packaged(name, bytes);
}

/// Boots the game on the image the page picked: `name` is the file's own name,
/// as [`mount`] registered it, `log` the page's `?log=` parameter (`debug`, `trace`; absent is `info` for this project's own lines
/// and `warn` for the rest).
///
/// The promise resolves once the event loop has been handed to the browser,
/// which then drives every frame, and rejects with the reason when there is no
/// WebGPU or the image does not open (a file that is not a disc image, say).
pub fn start(name: String, log: Option<String>) -> js_sys::Promise {
    web_log::install(log.as_deref().and_then(|level| level.parse().ok()));
    let path = mount_path(&name);
    wasm_bindgen_futures::future_to_promise(async move {
        let started = match crate::app::gpu::web::prepare().await {
            Ok(()) => crate::app::run(crate::app::cli::Cli::parse_from(["oag-game", &path])),
            Err(why) => Err(why),
        };
        started
            .map(|()| wasm_bindgen::JsValue::UNDEFINED)
            .map_err(|why| rejection(&why, crate::web_fault::classify(&why)))
    })
}

/// The browser console as the log sink: there is no terminal and no file.
mod web_log {
    use log::{Level, LevelFilter, Log, Metadata, Record};

    struct Console {
        /// How far this project's own lines go; everything else stops at warn.
        ours: LevelFilter,
    }

    impl Log for Console {
        fn enabled(&self, metadata: &Metadata) -> bool {
            metadata.level() <= Level::Warn
                || (metadata.level() <= self.ours && metadata.target().starts_with("oag"))
        }

        fn log(&self, record: &Record) {
            if !self.enabled(record.metadata()) {
                return;
            }
            let line = wasm_bindgen::JsValue::from_str(&format!(
                "{} {}: {}",
                record.level(),
                record.target(),
                record.args()
            ));
            match record.level() {
                Level::Error => web_sys::console::error_1(&line),
                Level::Warn => web_sys::console::warn_1(&line),
                _ => web_sys::console::log_1(&line),
            }
        }

        fn flush(&self) {}
    }

    /// Installs the console logger and a panic hook that puts the panic on the
    /// page.
    pub(super) fn install(ours: Option<LevelFilter>) {
        let ours = ours.unwrap_or(LevelFilter::Info);
        if log::set_logger(Box::leak(Box::new(Console { ours }))).is_ok() {
            log::set_max_level(ours.max(LevelFilter::Warn));
        }
        std::panic::set_hook(Box::new(|info| {
            let text = format!("panic: {info}");
            // The page's report puts the text on the console once; a page
            // that is not ours has no report, so the hook does.
            if !crate::app::gpu::web::fatal(crate::web_fault::Kind::Panic, &text) {
                web_sys::console::error_1(&wasm_bindgen::JsValue::from_str(&text));
            }
        }));
    }
}

/// Raises one failure the page reports, on demand, to look at its message in a
/// browser. Only in a module built with `OAG_WEB_FAULT_TEST=1`
/// (`scripts/build-web.sh`): `panic`, `trap` (an `unreachable`), `stack` (the
/// real overflow of the page's stack), `recursion` (the engine's stack),
/// `worker-stack` (the overflow on a Web Worker), `memory` (the module's whole 4 GiB
/// reserved, then one allocation more), `worker-panic` and `worker-trap` (the
/// same on a Web Worker), `page-wait-hold` then `page-wait` (the page's thread
/// taking a lock a worker keeps), `gpu-validation` (an invalid buffer on the live
/// device), and `gpu-out-of-memory`, `gpu-internal`, `gpu-lost` (the error
/// handed to the callbacks the browser's would reach).
#[cfg(feature = "fault-test")]
pub fn fault_test(what: &str) {
    use crate::app::gpu::web as page;

    fn source() -> wgpu::ErrorSource {
        Box::new(std::fmt::Error)
    }

    /// Never returns: each call keeps `N` bytes live on the module's own stack
    /// (the linear-memory one `-zstack-size` sets) and calls itself again.
    #[allow(unconditional_recursion)]
    fn recurse<const N: usize>(depth: u64) -> u64 {
        let pad = [depth as u8; N];
        std::hint::black_box(&pad);
        recurse::<N>(depth + 1) + u64::from(pad[0])
    }

    /// The lock `page-wait-hold` keeps on a worker.
    static PAGE_WAIT: std::sync::Mutex<()> = std::sync::Mutex::new(());

    match what {
        "panic" => panic!("fault test: a deliberate panic"),
        "trap" => std::process::abort(),
        // 64 KiB a frame: the module's own stack runs out long before the
        // engine's, as the boot's did.
        "stack" => {
            std::hint::black_box(recurse::<65536>(std::hint::black_box(0)));
        }
        // 64 bytes a frame: the engine's call stack runs out first.
        "recursion" => {
            std::hint::black_box(recurse::<64>(std::hint::black_box(0)));
        }
        "worker-stack" => std::mem::forget(oag_thread::Task::spawn("fault-test", || {
            std::hint::black_box(recurse::<65536>(std::hint::black_box(0)));
        })),
        "gpu-validation" => page::TEST_DEVICE.with_borrow(|device| {
            if let Some(device) = device {
                let _ = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("fault test"),
                    size: 4,
                    usage: wgpu::BufferUsages::empty(),
                    mapped_at_creation: false,
                });
            }
        }),
        "memory" => {
            // Reserves 256 MiB at a time, never touched, until the 4 GiB the
            // module may have is spoken for: the allocation that then fails
            // aborts the module.
            let mut held = Vec::new();
            loop {
                held.push(Vec::<u8>::with_capacity(256 << 20));
                std::hint::black_box(&held);
            }
        }
        // A worker takes a lock and keeps it; `page-wait` then has the page's
        // thread take the same one, which it may not wait for.
        "page-wait-hold" => std::mem::forget(oag_thread::Task::spawn("fault-test", || {
            let _held = PAGE_WAIT
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            }
        })),
        "page-wait" => {
            let held = PAGE_WAIT
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            std::hint::black_box(&held);
        }
        "worker-panic" => std::mem::forget(oag_thread::Task::spawn("fault-test", || {
            panic!("fault test: a deliberate panic on a worker");
        })),
        "worker-trap" => {
            std::mem::forget(oag_thread::Task::spawn("fault-test", || {
                std::process::abort()
            }));
        }
        "gpu-out-of-memory" => {
            page::uncaptured_error(&wgpu::Error::OutOfMemory { source: source() });
        }
        "gpu-internal" => page::uncaptured_error(&wgpu::Error::Internal {
            source: source(),
            description: "fault test: an internal error".into(),
        }),
        "gpu-lost" => page::device_lost(wgpu::DeviceLostReason::Unknown, "fault test"),
        other => log::warn!("fault_test: no fault called {other:?}"),
    }
}
