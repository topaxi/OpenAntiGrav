//! The browser entry: `start(canvas, onMode)` races on `canvas` until the page goes away.
//!
//! A pad button press hands the player's craft to the pad; Escape, or [`crate::IDLE_SECONDS`]
//! with the pad at rest, gives it back. `onMode` is called with `"playing"` or `"attract"`
//! whenever that changes, so the page can bring the canvas forward or send it back.

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use crate::camera::Camera;
use crate::draw::Wire;
use crate::{Mode, Site, TICK_SECONDS, wire};

struct App {
    site: Site,
    controls: oag_input::Controls,
    camera: Camera,
    wire: Wire,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    canvas: web_sys::HtmlCanvasElement,
    on_mode: Option<js_sys::Function>,
    escape: Rc<RefCell<bool>>,
    last: f64,
    owed: f64,
    pads: usize,
    shown: Mode,
}

/// `log` lines to the browser console, `warn` and above.
struct Console;

impl log::Log for Console {
    fn enabled(&self, m: &log::Metadata<'_>) -> bool {
        m.level() <= log::Level::Warn
    }

    fn log(&self, r: &log::Record<'_>) {
        if self.enabled(r.metadata()) {
            let line = format!("{} {}: {}", r.level(), r.target(), r.args()).into();
            web_sys::console::warn_1(&line);
        }
    }

    fn flush(&self) {}
}

fn js(e: impl std::fmt::Debug) -> JsValue {
    JsValue::from_str(&format!("{e:?}"))
}

/// Starts the site's race on `canvas`. Resolves once the first frame is set up.
#[wasm_bindgen]
pub async fn start(
    canvas: web_sys::HtmlCanvasElement,
    on_mode: Option<js_sys::Function>,
) -> Result<(), JsValue> {
    if log::set_logger(&Console).is_ok() {
        log::set_max_level(log::LevelFilter::Warn);
    }
    let instance = wgpu::Instance::default();
    let surface = instance
        .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
        .map_err(js)?;
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        })
        .await
        .map_err(js)?;
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor::default())
        .await
        .map_err(js)?;
    let (width, height) = canvas_size(&canvas);
    let mut config = surface
        .get_default_config(&adapter, width, height)
        .ok_or_else(|| JsValue::from_str("surface not supported"))?;
    config.format = config.format.remove_srgb_suffix();
    config.view_formats = vec![config.format];
    surface.configure(&device, &config);

    let site = Site::new(7);
    let wire = Wire::new(
        &device,
        config.format,
        &wire::track(&site.track, None),
        &wire::track(&site.track, Some(crate::FINE_CELL)),
    );
    let escape = Rc::new(RefCell::new(false));
    {
        let escape = escape.clone();
        let on_key =
            Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |e: web_sys::KeyboardEvent| {
                if e.key() == "Escape" {
                    *escape.borrow_mut() = true;
                }
            });
        web_sys::window()
            .ok_or("no window")?
            .add_event_listener_with_callback("keydown", on_key.as_ref().unchecked_ref())?;
        on_key.forget();
    }
    let app = Rc::new(RefCell::new(App {
        site,
        controls: oag_input::Controls::new(),
        camera: Camera::default(),
        wire,
        device,
        queue,
        surface,
        config,
        canvas,
        on_mode,
        escape,
        last: now(),
        owed: 0.0,
        pads: 0,
        shown: Mode::Attract,
    }));

    let frame: FrameLoop = Rc::new(RefCell::new(None));
    let again = frame.clone();
    *frame.borrow_mut() = Some(Closure::new(move || {
        app.borrow_mut().frame();
        request_frame(again.borrow().as_ref().expect("set below"));
    }));
    request_frame(frame.borrow().as_ref().expect("just set"));
    Ok(())
}

/// The animation-frame callback, which re-arms itself.
type FrameLoop = Rc<RefCell<Option<Closure<dyn FnMut()>>>>;

fn now() -> f64 {
    web_sys::window()
        .and_then(|w| w.performance())
        .map_or(0.0, |p| p.now() / 1000.0)
}

fn request_frame(f: &Closure<dyn FnMut()>) {
    if let Some(w) = web_sys::window() {
        let _ = w.request_animation_frame(f.as_ref().unchecked_ref());
    }
}

fn canvas_size(canvas: &web_sys::HtmlCanvasElement) -> (u32, u32) {
    let ratio = web_sys::window().map_or(1.0, |w| w.device_pixel_ratio());
    let w = (f64::from(canvas.client_width()) * ratio).round().max(1.0) as u32;
    let h = (f64::from(canvas.client_height()) * ratio).round().max(1.0) as u32;
    (w, h)
}

impl App {
    fn frame(&mut self) {
        let t = now();
        // A tab in the background gets no frames; do not run the missed time all at once.
        self.owed = (self.owed + (t - self.last)).min(TICK_SECONDS * 6.0);
        self.last = t;
        while self.owed >= TICK_SECONDS {
            self.owed -= TICK_SECONDS;
            self.tick();
        }
        if self.shown != self.site.mode {
            let was_attract = self.shown == Mode::Attract;
            let is_attract = self.site.mode == Mode::Attract;
            self.shown = self.site.mode;
            if was_attract != is_attract {
                self.camera.cut();
                if let Some(f) = &self.on_mode {
                    let name = if is_attract { "attract" } else { "playing" };
                    let _ = f.call1(&JsValue::NULL, &JsValue::from_str(name));
                }
            }
        }
        self.draw();
    }

    fn tick(&mut self) {
        let inputs = self.controls.player_snapshots();
        let pressed = !self.controls.device_presses().is_empty();
        let pads = self.controls.connected_pads().len();
        if pads != self.pads {
            self.pads = pads;
            web_sys::console::log_1(&format!("oag-site: {pads} pad(s)").into());
        }
        if std::mem::take(&mut *self.escape.borrow_mut()) {
            self.site.release();
        } else if pressed && self.site.mode == Mode::Attract {
            self.site.take_over();
        }
        self.site.tick(*inputs.get(crate::PLAYER_SLOT));
    }

    fn draw(&mut self) {
        let (width, height) = canvas_size(&self.canvas);
        if (width, height) != (self.config.width, self.config.height) {
            self.canvas.set_width(width);
            self.canvas.set_height(height);
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
        }
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            _ => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let (f, craft) = self.site.frame(&mut self.camera, width, height, 0.08);
        self.wire.prepare(&self.queue, &f, &craft);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        self.wire.draw(&mut encoder, &view);
        self.queue.submit(Some(encoder.finish()));
        self.queue.present(frame);
    }
}
