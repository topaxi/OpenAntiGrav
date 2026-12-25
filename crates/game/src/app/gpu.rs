//! The surface, the device and the queue: one window's worth of wgpu.

use std::sync::Arc;

use anyhow::{Context, Result};
use log::{debug, info, warn};

use crate::{adapter, settings};

use oag_present::perf;
use oag_ui::strings;

use oag_display::display;

use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

use crate::app::device_loss;
use crate::app::hints;
use crate::app::window::{Look, attributes, choose_monitor, frame_latency, present_modes};

/// One window and the surface drawn onto it: everything about a screen that is
/// not the device. Window 1 owns one inside [`Gpu`]; each further window of a
/// multi-window race (`crate::app::windows`) owns one beside the same device.
pub(crate) struct Output {
    pub(crate) window: Host,
    /// The swapchain image this frame acquired ahead of its ticks, until the
    /// draw takes it. See [`Output::acquire`]. **Declared before
    /// [`Self::surface`]** because fields drop in declaration order, and an
    /// image must not outlive the surface it came from.
    held: Option<Frame>,
    /// `None` in a headless session (`Gpu::headless`), which draws into
    /// [`Self::offscreen`] instead and only on a frame that asked for it.
    surface: Option<wgpu::Surface<'static>>,
    /// A headless session's stand-in for the swapchain image: the picture a
    /// `screenshot` step reads back. Always `Some` exactly when [`Self::surface`] is `None`.
    offscreen: Option<wgpu::Texture>,
    /// Whether the next [`Self::acquire`] of a headless session hands out the
    /// offscreen target. Off by default, so a headless run draws nothing it
    /// was not asked to.
    pub(crate) draw_next: bool,
    pub(crate) config: wgpu::SurfaceConfiguration,
    /// The present modes this surface actually has. See [`Output::present_mode`].
    offered: Vec<wgpu::PresentMode>,
    /// The frames the present mode asks to queue in a window
    /// ([`crate::app::window::frame_latency`]); [`Self::configure`] raises it while the window is
    /// fullscreen ([`crate::app::window::queued_frames`]).
    latency: u32,
    /// The queue depth and fullscreen state the last configure logged, so the decision is said
    /// once per change rather than on every resize.
    logged: Option<(wgpu::PresentMode, u32, bool)>,
    /// How many times the surface has been configured, so a reader that holds state about the
    /// swapchain (`oag_present::refresh`) can tell it was rebuilt without every call site saying so.
    pub(crate) configures: u64,
    /// What a frame waits for besides a swapchain image: a desktop-background surface's
    /// compositor frame callback ([`Pace`]). `None` for a window.
    pace: Option<Box<dyn Pace>>,
    /// What the surface was made over, when the surface does not own it: a raw target's
    /// platform objects ([`RawTarget::keep`]). **Declared after [`Self::surface`]**, so it
    /// outlives it.
    keep: Option<Box<dyn std::any::Any>>,
}

/// Whether an output may draw a frame now, beyond having a swapchain image: a background
/// surface the compositor stopped asking frames of (hidden, or on an output that is off) is
/// left alone.
pub(crate) trait Pace {
    /// Whether to draw now; a yes is a frame the output then expects to present.
    fn ready(&mut self) -> bool;
}

/// A surface made over raw platform handles rather than a winit window: a desktop-background
/// layer surface (`crate::app::wallpaper`).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) struct RawTarget {
    pub(crate) display: winit::raw_window_handle::RawDisplayHandle,
    pub(crate) window: winit::raw_window_handle::RawWindowHandle,
    /// The surface's size in pixels.
    pub(crate) size: winit::dpi::PhysicalSize<u32>,
    /// Owns what both handles point at, kept until the wgpu surface is gone.
    pub(crate) keep: Box<dyn std::any::Any>,
    pub(crate) pace: Box<dyn Pace>,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
impl RawTarget {
    /// A surface over the raw handles, on `instance`.
    fn surface(&self, instance: &wgpu::Instance) -> Result<wgpu::Surface<'static>> {
        // SAFETY: `keep` owns the objects both handles point at (the display connection and
        // the platform surface), and the `Output` this surface goes into drops its `surface`
        // before its `keep`. The one unsafe of a raw target: wgpu makes no surface over
        // objects winit did not create without it.
        #[allow(unsafe_code)]
        let surface = unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: Some(self.display),
                raw_window_handle: self.window,
            })
        };
        surface.context("creating a surface over raw handles")
    }
}

/// The window of an [`Output`], or nothing in a headless session.
///
/// It derefs to the winit window, so every call site that never meets a
/// headless session is unchanged. The methods below are the ones a headless
/// session can reach (the menus read the monitor, the title and the size
/// while they open); each answers what a window with no monitor and no
/// compositor would. Any other method panics with a message that says so,
/// which is the loud failure for a path nobody has taught to run headless.
pub(crate) struct Host {
    window: Option<Arc<Window>>,
    /// The X server's own answer for the window's output, where winit's monitor report goes
    /// stale after window creation.
    #[cfg(target_os = "linux")]
    live: Option<crate::app::x11_refresh::LiveRefresh>,
    /// Android's answer for the activity's display, where winit reports no rate at all.
    #[cfg(target_os = "android")]
    live: Option<oag_mobile::refresh::LiveRefresh>,
    /// A headless session's size, which no window reports; a background surface's, which
    /// the compositor configures.
    size: winit::dpi::PhysicalSize<u32>,
    /// A surface that covers its whole output (a desktop background): fullscreen to every
    /// reader, with no window to ask.
    fills_output: bool,
}

impl Host {
    pub(crate) fn window(window: Arc<Window>) -> Self {
        Self {
            #[cfg(target_os = "linux")]
            live: crate::app::x11_refresh::LiveRefresh::start(&window),
            #[cfg(target_os = "android")]
            live: oag_mobile::refresh::LiveRefresh::start(),
            window: Some(window),
            size: winit::dpi::PhysicalSize::new(0, 0),
            fills_output: false,
        }
    }

    /// The refresh rate of the window's output in millihertz, as live as the platform lets it
    /// be: on X11 the server's answer through RandR and on Android the display's through JNI,
    /// elsewhere (and before a first answer) winit's monitor report.
    pub(crate) fn refresh_millihertz(&self) -> Option<u32> {
        #[cfg(any(target_os = "linux", target_os = "android"))]
        if let Some(mhz) = self.live.as_ref().and_then(|live| live.millihertz()) {
            return Some(mhz);
        }
        self.current_monitor()
            .and_then(|monitor| monitor.refresh_rate_millihertz())
    }

    /// A seat's extra window: nothing reads its refresh, so it starts no X reader.
    fn seat_window(window: Arc<Window>) -> Self {
        Self {
            #[cfg(any(target_os = "linux", target_os = "android"))]
            live: None,
            window: Some(window),
            size: winit::dpi::PhysicalSize::new(0, 0),
            fills_output: false,
        }
    }

    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    fn headless(size: winit::dpi::PhysicalSize<u32>) -> Self {
        Self {
            window: None,
            #[cfg(any(target_os = "linux", target_os = "android"))]
            live: None,
            size,
            fills_output: false,
        }
    }

    /// A desktop-background surface of `size` pixels, covering its output.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    fn background(size: winit::dpi::PhysicalSize<u32>) -> Self {
        Self {
            window: None,
            #[cfg(any(target_os = "linux", target_os = "android"))]
            live: None,
            size,
            fills_output: true,
        }
    }

    /// Whether this covers its whole output with no window (a desktop background).
    pub(crate) fn fills_output(&self) -> bool {
        self.fills_output
    }

    /// A background surface's new size, from its compositor.
    pub(crate) fn set_size(&mut self, size: winit::dpi::PhysicalSize<u32>) {
        self.size = size;
    }

    pub(crate) fn current_monitor(&self) -> Option<winit::monitor::MonitorHandle> {
        self.window
            .as_ref()
            .and_then(|window| window.current_monitor())
    }

    pub(crate) fn available_monitors(&self) -> std::vec::IntoIter<winit::monitor::MonitorHandle> {
        self.window
            .as_ref()
            .map_or_else(Vec::new, |window| window.available_monitors().collect())
            .into_iter()
    }

    pub(crate) fn inner_size(&self) -> winit::dpi::PhysicalSize<u32> {
        self.window
            .as_ref()
            .map_or(self.size, |window| window.inner_size())
    }

    pub(crate) fn id(&self) -> winit::window::WindowId {
        self.window
            .as_ref()
            .map_or(winit::window::WindowId::dummy(), |window| window.id())
    }

    pub(crate) fn set_title(&self, title: &str) {
        if let Some(window) = &self.window {
            window.set_title(title);
        }
    }

    pub(crate) fn request_redraw(&self) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// The winit window, when there is one.
    pub(crate) fn get(&self) -> Option<&Window> {
        self.window.as_deref()
    }

    /// A headless session's own size, which [`crate::app::window::native_size`] answers with.
    pub(crate) fn headless_size(&self) -> winit::dpi::PhysicalSize<u32> {
        self.size
    }
}

impl std::ops::Deref for Host {
    type Target = Window;

    fn deref(&self) -> &Window {
        self.window
            .as_deref()
            .expect("a headless session has no window: this path needs one taught to run without")
    }
}

/// What a frame is drawn into: a swapchain image, or a headless session's
/// offscreen target.
pub(crate) enum Frame {
    Surface(wgpu::SurfaceTexture),
    Offscreen(wgpu::Texture),
}

impl Frame {
    pub(crate) fn texture(&self) -> &wgpu::Texture {
        match self {
            Self::Surface(frame) => &frame.texture,
            Self::Offscreen(texture) => texture,
        }
    }

    /// Hands the finished frame over: a swapchain image is presented, an
    /// offscreen target is left for the driver to read back.
    pub(crate) fn present(self, queue: &wgpu::Queue) {
        if let Self::Surface(frame) = self {
            queue.present(frame);
        }
    }
}

/// The window and the GPU objects, which both stages draw through.
///
/// One device for the whole process: the front end reaching `Launch Game`
/// swaps what is drawn, not what it is drawn with. One window until a race
/// asks for more (`--windows`), and then the others share this device.
pub(crate) struct Gpu {
    pub(crate) output: Output,
    /// The instance the surface came from: a surface is only valid with the
    /// adapter and device of its own instance, so [`Gpu::recreate_surface`] and
    /// [`Gpu::open_output`] need this one and not a fresh `adapter::instance()`.
    instance: wgpu::Instance,
    /// The adapter the device came from, which a further window's surface is
    /// configured against. Cheap to clone and kept for that.
    #[cfg_attr(
        any(target_arch = "wasm32", target_os = "android", target_os = "ios"),
        allow(dead_code)
    )]
    adapter: wgpu::Adapter,
    /// Reclaims finished submissions off the frame thread, where this machine gains from it.
    /// Holds a clone of the device; dropped with this struct, it stops its thread.
    pub(crate) reaper: Option<oag_gpu::reaper::Reaper>,
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    /// Whether the device has been lost, and why (`crate::app::device_loss`).
    pub(crate) loss: device_loss::DeviceLoss,
    /// What the RENDERER row offers. See [`adapter::Chosen::offered`].
    pub(crate) adapters: Vec<String>,
    /// What the RENDERER row would have to say to describe this run, which is
    /// not necessarily what the settings file says: a named adapter that would
    /// not make a device fell back to the default, and the default is drawing
    /// with something in particular. See [`adapter::Chosen::in_use`] and the
    /// row's restart note.
    pub(crate) in_use: Vec<String>,
    /// Whether this adapter can run the temporal upscaler at all.
    ///
    /// **Asked once, here, because this is the only place the adapter exists.**
    /// [ADR-0012](../../../../docs/architecture/adr/0012-wgsl-upscalers-not-native-fidelityfx.md)
    /// requires that a missing capability *degrade* rather than fail to boot,
    /// and the degrade happens in `upscale::Framebuffer::resolve_scene` - which
    /// has a device and no adapter. Carrying the answer is cheaper than
    /// re-requesting an adapter to ask it a second time, which is the same
    /// argument `offered` above already makes.
    pub(crate) temporal: bool,
    /// The menu previews' shader and pipelines, kept between one selection and the next so a
    /// step in a picker compiles nothing it compiled before - see
    /// `oag_mesh_render::mesh_render::KeptBuildCache`. Built for [`Self::device`] and gone with it.
    pub(crate) preview_pipelines: crate::app::picker_stage::SharedPipelines,
    /// The race scenes' shader and pipelines, kept from one race to the next on this device
    /// (`crate::app::race_cache`). Gone with the device.
    pub(crate) race_pipelines: crate::app::race_cache::RacePipelines,
    /// The device's persisted driver pipeline cache (`crate::pipeline_cache`), saved when this
    /// is dropped.
    _pipeline_cache: Option<oag_gpu::driver_cache::Installed>,
}

impl Gpu {
    /// The adapter this session draws with, as wgpu describes it.
    pub(crate) fn adapter_info(&self) -> wgpu::AdapterInfo {
        self.adapter.get_info()
    }

    /// The adapter this session draws with, as a screenshot's text names it.
    pub(crate) fn describe(&self) -> crate::shot_meta::Gpu {
        let info = self.adapter.get_info();
        crate::shot_meta::Gpu {
            adapter: info.name,
            backend: format!("{:?}", info.backend),
            driver: info.driver,
            driver_info: info.driver_info,
        }
    }
}

/// What one adapter has to hand over before it can be drawn with.
///
/// A struct rather than four statements inline because **all four have to
/// succeed or none of them count**: a named adapter that enumerates fine can
/// still refuse the device or the surface config, and the recovery for that is
/// to run the whole sequence again on a different adapter. See
/// [`Gpu::bring_up`].
pub(crate) struct BroughtUp {
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    offered: Vec<wgpu::PresentMode>,
    adapters: Vec<String>,
    in_use: Vec<String>,
    temporal: bool,
    loss: device_loss::DeviceLoss,
    pipeline_cache: Option<oag_gpu::driver_cache::Installed>,
}

impl Gpu {
    /// Whether this device has no window or surface: a `--drive` run. Such a run
    /// is non-interactive, so it must not open the host's gamepad
    /// (`crate::app::handler::controls_for`).
    pub(crate) fn is_headless(&self) -> bool {
        self.output.surface.is_none()
    }

    /// Ends the device the way a driver reset would, for `--script` and `--drive`'s
    /// `lose-device`: destroyed, then polled so the loss callback runs now and not at some later
    /// submit.
    pub(crate) fn lose_device(&self) {
        self.device.destroy();
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    }

    /// Everything downstream of picking an adapter, so it can be *re*-run.
    ///
    /// Split out because `apply_setting` saves on every keypress: the moment a
    /// player nudges the RENDERER row, that adapter is in their settings file,
    /// and if it then cannot make a device the game would not start again. A
    /// setting you can change from inside the game must not be able to lock you
    /// out of it, which is the same promise `choose_monitor` makes about a
    /// screen that has been unplugged - one step further down, where the
    /// adapter is found but will not serve.
    fn bring_up(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'static>>,
        size: winit::dpi::PhysicalSize<u32>,
        renderer: &display::Renderer,
    ) -> Result<BroughtUp> {
        #[cfg(target_arch = "wasm32")]
        let (chosen, device, queue) = {
            let _ = (instance, renderer);
            web::take()?
        };
        #[cfg(not(target_arch = "wasm32"))]
        let chosen = adapter::choose(instance, surface, renderer)?;
        #[cfg(not(target_arch = "wasm32"))]
        let (device, queue) =
            pollster::block_on(chosen.adapter.request_device(&wgpu::DeviceDescriptor {
                // **Not the default, which is `MemoryHints::Performance`.**
                // `gpu-allocator` suballocates from device blocks rather than
                // allocating per resource, and `Performance` asks for blocks of
                // 128-256 MiB: on a heap with 200 MiB free that request fails
                // outright while a 4 MiB texture would have fitted many times
                // over. `MemoryUsage` asks for 8-64 MiB instead, which costs
                // some allocator churn and nothing anyone would see.
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..oag_mesh_render::mesh_render::device_descriptor("oag-game", &chosen.adapter)
            }))
            .context("requesting the device")?;
        #[cfg(not(target_arch = "wasm32"))]
        let loss = device_loss::DeviceLoss::install(&device);
        #[cfg(target_arch = "wasm32")]
        let loss = device_loss::DeviceLoss::default();
        // Before the first pipeline, so all of them go through it.
        let pipeline_cache =
            crate::pipeline_cache::install(&device, &chosen.adapter, surface.is_some());
        let mut config = match surface {
            Some(surface) => surface
                .get_default_config(&chosen.adapter, size.width.max(1), size.height.max(1))
                .context("surface is not supported by this adapter")?,
            // A headless session has no surface to ask: the same pipeline
            // format the window ends up with, at the size it was told.
            None => wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                width: size.width.max(1),
                height: size.height.max(1),
                present_mode: wgpu::PresentMode::Fifo,
                desired_maximum_frame_latency: 1,
                alpha_mode: wgpu::CompositeAlphaMode::Auto,
                color_space: wgpu::SurfaceColorSpace::Auto,
                view_formats: Vec::new(),
            },
        };
        config.format = config.format.remove_srgb_suffix();
        config.view_formats = vec![config.format];
        // Kept because the adapter is not: every later change of the vsync row
        // has to be checked against this same list, and re-requesting an
        // adapter to ask would be a second answer to the same question.
        let offered = surface.map_or_else(
            || vec![wgpu::PresentMode::Fifo],
            |surface| surface.get_capabilities(&chosen.adapter).present_modes,
        );
        let temporal = oag_post::fsr3::supported(&chosen.adapter);
        if !temporal {
            warn!("no compute shaders on this adapter; UPSCALER fsr3 will run as fsr1");
        }
        // Said here, after the device and the surface config, so the line is
        // about an adapter that *worked*: an attempt that dies at either of them
        // prints its own failure and falls back, and one line naming the loser
        // and another naming the winner would leave a bug report to guess which
        // one drew the picture. It also has to be said at all - `default` names
        // nothing a player could look up, and a name this machine no longer has
        // silently becomes the default. The driver comes with it because "which
        // llvmpipe" and "which Mesa" are the next questions.
        let info = chosen.adapter.get_info();
        info!(
            "renderer: {} (setting: {renderer}, driver: {} {})",
            adapter::label(info.backend, &info.name, info.device_type),
            if info.driver.is_empty() {
                "unnamed"
            } else {
                &info.driver
            },
            if info.driver_info.is_empty() {
                "-"
            } else {
                &info.driver_info
            },
        );
        Ok(BroughtUp {
            pipeline_cache,
            loss,
            temporal,
            adapter: chosen.adapter,
            device,
            queue,
            config,
            offered,
            adapters: chosen.offered,
            in_use: chosen.in_use,
        })
    }

    pub(crate) fn new(
        event_loop: &ActiveEventLoop,
        settings: &settings::Display,
        renderer: &display::Renderer,
        // The player's chosen language, so the window's own title can be
        // overridden the same way the loading screen's prose is - see
        // `crate::app::hints`. Its own parameter rather than folded into
        // `settings` above: that is `settings::Display`, one field of the
        // whole `Settings`, and `language` is a sibling field of it, not a
        // display preference.
        language: Option<&str>,
    ) -> Result<Self> {
        // **A windowed window is fixed size, and that is a measurement.** Setting
        // the minimum and maximum to the same thing is the signal a tiling
        // compositor floats a window on rather than squeezing it into a column -
        // measured under niri, which tiles it to a portrait slot without this and
        // honours the requested size with it. Borderless has to be resizable,
        // because the compositor is about to resize it to the monitor.
        //
        // The renderer does not depend on either: `RaceView::projection` fits the
        // field of view to whatever viewport it is given, and `display::viewport`
        // shapes that viewport, so any window still frames the track correctly.
        let monitor = choose_monitor(event_loop.available_monitors().collect(), &settings.monitor);
        let title_strings = strings::project_table(language);
        #[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
        let size =
            crate::app::window::first_size(event_loop, monitor.as_ref(), settings.window_size);
        #[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))]
        let size = settings.window_size;
        #[cfg_attr(not(target_arch = "wasm32"), allow(unused_mut))]
        let mut attributes = attributes(Look {
            title: &hints::title(&title_strings),
            size,
            mode: settings.window_mode,
            sized_for: monitor
                .clone()
                .or_else(|| event_loop.primary_monitor())
                .or_else(|| event_loop.available_monitors().next()),
            monitor,
            position: None,
        });
        #[cfg(target_arch = "wasm32")]
        {
            attributes = web::canvas(attributes);
        }
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .context("creating the window")?,
        );
        crate::app::window::log_geometry(
            "window",
            &window,
            &event_loop.available_monitors().collect::<Vec<_>>(),
            size,
        );
        // The window system's own cursor is never shown over the game. The
        // menus answer a pointer, and draw their own in the title's own
        // palette - `crate::cursor`, painted by `Session::draw` - because
        // a compositor's cursor over a borderless game is whatever that
        // compositor feels like showing, which on a handheld is nothing.
        // Racing reads no pointer at all, and there the drawn one is left
        // out too.
        window.set_cursor_visible(false);

        #[cfg(target_arch = "wasm32")]
        let instance = web::instance()?;
        #[cfg(not(target_arch = "wasm32"))]
        let instance = adapter::instance();
        let surface = instance
            .create_surface(window.clone())
            .context("creating the surface")?;
        let size = crate::app::window::surface_size(&window);
        let mut gpu = Self::assemble(instance, surface, size, renderer, Host::window(window))?;
        gpu.output.apply_vsync(settings.vsync);
        gpu.output.configure(&gpu.device);
        Ok(gpu)
    }

    /// The device on a desktop-background surface over raw handles (`crate::app::wallpaper`): window
    /// 1 of a wallpaper. Its present mode is a further window's, one that does not block
    /// ([`crate::app::window::seat_present_modes`]): the compositor's frame callbacks pace it
    /// ([`Pace`]), and a blocking mode on a surface the compositor stopped showing would hold
    /// every output's frame.
    #[cfg(target_os = "linux")]
    pub(crate) fn on_raw(target: RawTarget, renderer: &display::Renderer) -> Result<Self> {
        let instance = adapter::instance();
        let surface = target.surface(&instance)?;
        let mut gpu = Self::assemble(
            instance,
            surface,
            target.size,
            renderer,
            Host::background(target.size),
        )?;
        gpu.output.pace = Some(target.pace);
        gpu.output.keep = Some(target.keep);
        gpu.output
            .apply_modes(crate::app::window::seat_present_modes(), 1);
        gpu.output.configure(&gpu.device);
        Ok(gpu)
    }

    /// A further desktop-background surface on this device: a wallpaper's next output.
    #[cfg(target_os = "linux")]
    pub(crate) fn open_raw_output(&self, target: RawTarget) -> Result<Output> {
        let surface = target.surface(&self.instance)?;
        let mut output = self.output_on(surface, target.size, Host::background(target.size))?;
        output.pace = Some(target.pace);
        output.keep = Some(target.keep);
        output.apply_modes(crate::app::window::seat_present_modes(), 1);
        output.configure(&self.device);
        Ok(output)
    }

    /// Brings the device up on `surface` (falling back to the default renderer when a named one
    /// will not serve) and puts the surface, unconfigured, in window 1's [`Output`].
    fn assemble(
        instance: wgpu::Instance,
        surface: wgpu::Surface<'static>,
        size: winit::dpi::PhysicalSize<u32>,
        renderer: &display::Renderer,
        host: Host,
    ) -> Result<Self> {
        let brought = match Self::bring_up(&instance, Some(&surface), size, renderer) {
            Ok(brought) => brought,
            // A *named* adapter that will not serve is recoverable, and the
            // recovery has to happen here rather than being left to the player:
            // the settings file is the only other way back, and a player who
            // cannot start the game cannot be told that from inside it.
            Err(e) if !renderer.is_default() => {
                warn!("renderer {renderer} could not be brought up: {e:#}");
                warn!(
                    "falling back to the default; set graphics.renderer = \"{}\" to keep it there",
                    display::Renderer::DEFAULT
                );
                Self::bring_up(
                    &instance,
                    Some(&surface),
                    size,
                    &display::Renderer::default_renderer(),
                )
                .context("the default renderer would not start either")?
            }
            Err(e) => return Err(e),
        };
        let BroughtUp {
            adapter,
            device,
            queue,
            config,
            offered,
            adapters,
            in_use,
            temporal,
            loss,
            pipeline_cache,
        } = brought;

        Ok(Self {
            temporal,
            preview_pipelines: Default::default(),
            race_pipelines: crate::app::race_cache::RacePipelines::default(),
            reaper: oag_gpu::reaper::Reaper::begin(&device),
            output: Output {
                window: host,
                held: None,
                surface: Some(surface),
                offscreen: None,
                draw_next: false,
                config,
                offered,
                latency: 1,
                logged: None,
                configures: 0,
                pace: None,
                keep: None,
            },
            instance,
            adapter,
            device,
            queue,
            loss,
            adapters,
            in_use,
            _pipeline_cache: pipeline_cache,
        })
    }

    /// The device and queue with no window, no surface and no event loop: what a
    /// headless session (`crate::app::drive`) runs the real [`Session`](crate::app::session::Session)
    /// on. The picture goes to [`Output::offscreen`] on a frame that asks for
    /// one, never to a swapchain.
    ///
    /// # Errors
    ///
    /// No usable adapter, or one that will not make a device.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn headless(
        size: winit::dpi::PhysicalSize<u32>,
        renderer: &display::Renderer,
    ) -> Result<Self> {
        let instance = adapter::instance();
        let BroughtUp {
            adapter,
            device,
            queue,
            config,
            offered,
            adapters,
            in_use,
            temporal,
            loss,
            pipeline_cache,
        } = Self::bring_up(&instance, None, size, renderer)?;
        let mut gpu = Self {
            temporal,
            preview_pipelines: Default::default(),
            race_pipelines: crate::app::race_cache::RacePipelines::default(),
            reaper: oag_gpu::reaper::Reaper::begin(&device),
            output: Output {
                window: Host::headless(size),
                held: None,
                surface: None,
                offscreen: None,
                draw_next: false,
                config,
                offered,
                latency: 1,
                logged: None,
                configures: 0,
                pace: None,
                keep: None,
            },
            instance,
            adapter,
            device,
            queue,
            loss,
            adapters,
            in_use,
            _pipeline_cache: pipeline_cache,
        };
        gpu.output.configure(&gpu.device);
        Ok(gpu)
    }

    /// A new window and surface on the same device, after the platform took
    /// the old ones away.
    ///
    /// Android destroys the native window on every `Suspended` (the app left
    /// the foreground, or the screen turned off) and hands out a new one on
    /// the next `Resumed`; a surface over the old one is dead. Desktop never
    /// calls this: winit only raises those events on mobile and the web.
    pub(crate) fn recreate_surface(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        // Before the old surface is replaced below: an image of it must not
        // outlive it.
        self.output.held = None;
        let window = Arc::new(
            event_loop
                .create_window(Window::default_attributes())
                .context("recreating the window")?,
        );
        window.set_cursor_visible(false);
        let surface = self
            .instance
            .create_surface(window.clone())
            .context("recreating the surface")?;
        let size = crate::app::window::surface_size(&window);
        self.output.window = Host::window(window);
        self.output.surface = Some(surface);
        self.output.config.width = size.width.max(1);
        self.output.config.height = size.height.max(1);
        self.output.configure(&self.device);
        Ok(())
    }

    /// A further window of a multi-window race, on this device: the window, a surface
    /// over it configured against the same adapter, and the present modes it offers.
    ///
    /// `modes` is the chain [`Output::apply_modes`] walks, the first one the surface
    /// offers. A seat window asks for a mode that does not block
    /// ([`window::seat_present_modes`]) so that only window 1 paces the loop. The window is built
    /// by [`attributes`], the one function window 1 is built by too.
    #[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
    pub(crate) fn open_output(
        &self,
        event_loop: &ActiveEventLoop,
        look: Look<'_>,
        modes: &[wgpu::PresentMode],
    ) -> Result<Output> {
        let attributes = attributes(look);
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .context("creating a further window")?,
        );
        window.set_cursor_visible(false);
        let surface = self
            .instance
            .create_surface(window.clone())
            .context("creating a further surface")?;
        let inner = crate::app::window::surface_size(&window);
        let mut output = self.output_on(surface, inner, Host::seat_window(window))?;
        output.apply_modes(modes, 1);
        output.configure(&self.device);
        Ok(output)
    }

    /// A further [`Output`] over `surface` of `size` pixels, configured against this adapter's
    /// defaults with window 1's format rule, its present mode not yet chosen.
    #[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
    fn output_on(
        &self,
        surface: wgpu::Surface<'static>,
        size: winit::dpi::PhysicalSize<u32>,
        host: Host,
    ) -> Result<Output> {
        let mut config = surface
            .get_default_config(&self.adapter, size.width.max(1), size.height.max(1))
            .context("the surface is not supported by this adapter")?;
        // The same format rule as window 1's: see `Gpu::bring_up`.
        config.format = config.format.remove_srgb_suffix();
        config.view_formats = vec![config.format];
        let offered = surface.get_capabilities(&self.adapter).present_modes;
        Ok(Output {
            window: host,
            held: None,
            surface: Some(surface),
            offscreen: None,
            draw_next: false,
            config,
            offered,
            latency: 1,
            logged: None,
            configures: 0,
            pace: None,
            keep: None,
        })
    }
}

impl Output {
    /// Acquires the next swapchain image and holds it for this frame's draw,
    /// answering whether there is one.
    ///
    /// **Called at the top of the frame, before the clock is read** (see
    /// `Session::frame`): under a blocking present mode this is where the
    /// loop waits for a free image, and waiting before the ticks means the
    /// ticks, the input they sample and the draw alpha all describe the moment
    /// after the wait rather than a frame before it.
    ///
    /// An image still held from a frame that never drew is let go first. A
    /// surface that is `Outdated` or `Lost` is reconfigured and the frame
    /// draws nothing; any other refusal (a timeout, an occluded or minimised
    /// window) skips the frame the same way.
    pub(crate) fn acquire(&mut self, device: &wgpu::Device) -> bool {
        self.held = None;
        let Some(surface) = &self.surface else {
            // Headless: a picture only on the frame that was asked for one.
            if std::mem::take(&mut self.draw_next)
                && let Some(texture) = &self.offscreen
            {
                self.held = Some(Frame::Offscreen(texture.clone()));
                return true;
            }
            return false;
        };
        if let Some(pace) = &mut self.pace
            && !pace.ready()
        {
            return false;
        }
        match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                self.held = Some(Frame::Surface(frame));
                true
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.configure(device);
                false
            }
            other => {
                debug!("skipping frame: {other:?}");
                false
            }
        }
    }

    /// The platform surface under this output is gone (its monitor was unplugged): the
    /// swapchain goes first, then what it was made over, and the output draws nothing.
    pub(crate) fn lose(&mut self) {
        self.held = None;
        self.surface = None;
        self.pace = None;
        self.keep = None;
    }

    /// The image [`Self::acquire`] took for this frame, `None` when it got
    /// none or a reconfigure since let it go.
    pub(crate) fn take_acquired(&mut self) -> Option<Frame> {
        self.held.take()
    }

    /// Configures the surface with [`Self::config`], letting go of any image
    /// still held first: a surface cannot be configured with an image of its
    /// old swapchain outstanding. Every configure goes through here - a
    /// settings change that reconfigures mid-frame (vsync) costs that frame its
    /// draw, which the caller already counts as a stall.
    pub(crate) fn configure(&mut self, device: &wgpu::Device) {
        self.held = None;
        self.configures += 1;
        let max = device.limits().max_texture_dimension_2d;
        let (width, height) = clamp_extent(self.config.width, self.config.height, max);
        if (width, height) != (self.config.width, self.config.height) {
            warn!(
                "surface {}x{} is past the device's {max} texel limit; configured {width}x{height}",
                self.config.width, self.config.height
            );
            (self.config.width, self.config.height) = (width, height);
        }
        let Some(surface) = &self.surface else {
            self.offscreen = Some(device.create_texture(&wgpu::TextureDescriptor {
                label: Some("headless frame"),
                size: wgpu::Extent3d {
                    width: self.config.width,
                    height: self.config.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.config.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            }));
            return;
        };
        let fullscreen = crate::app::window::is_fullscreen(&self.window);
        self.config.desired_maximum_frame_latency =
            crate::app::window::queued_frames(self.latency, fullscreen);
        let decision = (
            self.config.present_mode,
            self.config.desired_maximum_frame_latency,
            fullscreen,
        );
        if self.logged != Some(decision) {
            self.logged = Some(decision);
            debug!(
                "surface: present mode {:?} (offered {:?}), {} frame(s) queued, {}",
                decision.0,
                self.offered,
                decision.1,
                if fullscreen { "fullscreen" } else { "windowed" },
            );
        }
        surface.configure(device, &self.config);
    }

    /// The best present mode this surface offers out of `wanted`, best first.
    ///
    /// Falls back to `Fifo`, which Vulkan requires every device to have, and
    /// says so once rather than silently: "vsync off did nothing" is otherwise
    /// a bug report about this build rather than a fact about the driver.
    fn present_mode(
        &self,
        wanted: &[wgpu::PresentMode],
        what: &dyn std::fmt::Display,
    ) -> wgpu::PresentMode {
        for wanted in wanted {
            if self.offered.contains(wanted) {
                return *wanted;
            }
        }
        warn!(
            "this surface offers {:?}, so {what} falls back to Fifo",
            self.offered
        );
        wgpu::PresentMode::Fifo
    }

    /// Puts `vsync` into effect.
    pub(crate) fn set_vsync(&mut self, device: &wgpu::Device, vsync: perf::Vsync) {
        self.apply_vsync(vsync);
        self.configure(device);
    }

    /// The present mode and queue depth `vsync` asks for, into the config.
    fn apply_vsync(&mut self, vsync: perf::Vsync) {
        self.config.present_mode =
            self.present_mode(present_modes(vsync), &format_args!("vsync {vsync}"));
        self.latency = frame_latency(vsync, self.config.present_mode);
    }

    /// The first of `modes` this surface offers, with `latency` frames queued,
    /// into the config: a further window's counterpart of [`Self::apply_vsync`],
    /// which does not follow the VSYNC row.
    #[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
    fn apply_modes(&mut self, modes: &[wgpu::PresentMode], latency: u32) {
        self.config.present_mode = self.present_mode(modes, &"a further window's present mode");
        self.latency = latency;
    }

    /// A headless session's last drawn frame, for a `screenshot` step to read back.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn offscreen(&self) -> Option<&wgpu::Texture> {
        self.offscreen.as_ref()
    }

    /// The viewport, which every stage draws into.
    pub(crate) fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }
}

/// The three things a scene is built and drawn with: the device, the queue
/// and the surface format.
///
/// **A trait so a scene can be built off the frame thread.** [`Gpu`] also owns
/// the window and the surface, which stay with the event loop; a race scene
/// needs neither, so [`crate::app::race_build`] hands a worker a [`Handles`] - three
/// cheap clones - and the same functions the frame loop calls with a `&Gpu`
/// take it unchanged.
pub(crate) trait GpuContext {
    fn device(&self) -> &wgpu::Device;
    fn queue(&self) -> &wgpu::Queue;
    fn format(&self) -> wgpu::TextureFormat;
}

impl GpuContext for Gpu {
    fn device(&self) -> &wgpu::Device {
        &self.device
    }
    fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }
    fn format(&self) -> wgpu::TextureFormat {
        self.output.config.format
    }
}

/// [`Gpu`] without the window and the surface: what a worker thread may hold.
///
/// `wgpu::Device` and `wgpu::Queue` are reference-counted and `Send + Sync`,
/// so these are the frame loop's own device and queue, not a second pair.
#[derive(Clone)]
pub(crate) struct Handles {
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    pub(crate) format: wgpu::TextureFormat,
}

impl Gpu {
    /// This window's [`Handles`].
    pub(crate) fn handles(&self) -> Handles {
        Handles {
            device: self.device.clone(),
            queue: self.queue.clone(),
            format: self.output.config.format,
        }
    }
}

impl GpuContext for Handles {
    fn device(&self) -> &wgpu::Device {
        &self.device
    }
    fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }
    fn format(&self) -> wgpu::TextureFormat {
        self.format
    }
}

/// The browser's half of [`Gpu::new`]: WebGPU hands out its adapter and device
/// through promises, and the page's main thread may not block on one, so the
/// web entry point awaits [`web::prepare`] before the event loop starts and
/// [`Gpu::new`] takes what it left. There is no adapter to choose between on
/// the web (the browser picks one), so the RENDERER row offers nothing. See
/// docs/tools/web.md.
#[cfg(target_arch = "wasm32")]
pub(crate) mod web {
    use std::cell::{Cell, RefCell};

    use crate::adapter;
    use crate::web_fault::{self, Failure, Kind};
    use anyhow::{Context, Result};

    /// The id of the `<canvas>` the page draws into.
    pub(crate) const CANVAS_ID: &str = "oag-canvas";

    struct Prepared {
        instance: wgpu::Instance,
        adapter: wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
    }

    #[cfg(feature = "fault-test")]
    thread_local! {
        /// The device the fault hook (`fault_test`) aims a real validation
        /// error at; `PREPARED` is emptied once the renderer takes it.
        pub(crate) static TEST_DEVICE: RefCell<Option<wgpu::Device>> = const { RefCell::new(None) };
    }

    thread_local! {
        static PREPARED: RefCell<Option<Prepared>> = const { RefCell::new(None) };
        /// Validation errors seen so far: the first is logged as an error, the
        /// rest at debug, because one bad pipeline repeats every frame.
        static VALIDATION_ERRORS: Cell<u32> = const { Cell::new(0) };
    }

    /// Stops the page and shows `kind` on it, through the `oagFatal` function
    /// `web/fault.js` defines, instead of leaving a white canvas. A missing
    /// function (a page that is not ours) is ignored and reported as `false`,
    /// for a caller that must still put the line on the console.
    pub(crate) fn fatal(kind: Kind, detail: &str) -> bool {
        call("oagFatal", &[kind.tag().into(), detail.into()]).is_some()
    }

    /// Tells the page about a failure the game survives (a validation error),
    /// through `oagNotice`: shown once, dismissable, nothing stopped.
    pub(crate) fn notice(kind: Kind, detail: &str) {
        call("oagNotice", &[kind.tag().into(), detail.into()]);
    }

    /// Tells the page the player quit, through the `oagQuit` function
    /// `web/main.js` defines: the page reloads itself and so shows the image
    /// picker again. A missing function (a page that is not ours) is ignored.
    pub(crate) fn quit() {
        use wasm_bindgen::JsCast;
        let global = js_sys::global();
        if let Ok(done) = js_sys::Reflect::get(&global, &"oagQuit".into()) {
            if let Ok(done) = done.dyn_into::<js_sys::Function>() {
                let _ = done.call0(&global);
            }
        }
    }

    /// Calls the page's global function `name` with `args`, returning its
    /// result; `None` for a page that does not define it (not ours).
    fn call(name: &str, args: &[wasm_bindgen::JsValue]) -> Option<wasm_bindgen::JsValue> {
        use wasm_bindgen::JsCast;
        let global = js_sys::global();
        let function = js_sys::Reflect::get(&global, &name.into())
            .ok()?
            .dyn_into::<js_sys::Function>()
            .ok()?;
        let array = js_sys::Array::new();
        for arg in args {
            array.push(arg);
        }
        function.apply(&global, &array).ok()
    }

    /// Enters or leaves browser fullscreen, through the page's `oagFullscreen`.
    /// A browser only honours it inside a user gesture; the menu press that
    /// changed the row is one, as long as this runs on the same event.
    pub(crate) fn set_fullscreen(on: bool) {
        call("oagFullscreen", &[on.into()]);
    }

    /// Whether the player left fullscreen on their own (Escape, F11) since
    /// this last asked; the page records it on `fullscreenchange`.
    pub(crate) fn take_fullscreen_exit() -> bool {
        call("oagTakeFullscreenExit", &[])
            .and_then(|value| value.as_bool())
            .unwrap_or(false)
    }

    /// Sizes the canvas through the page's `oagCanvasSize`: `fit` or `WxH` in
    /// CSS pixels. Done on the page, in the stylesheet's terms, because
    /// winit's own request writes a CSS size that cropped the canvas.
    pub(crate) fn set_canvas_size(size: &str) {
        call("oagCanvasSize", &[size.into()]);
    }

    /// Requests the adapter and the device, as [`super::Gpu::bring_up`] does
    /// on native with the same descriptor.
    pub(crate) async fn prepare() -> Result<()> {
        let instance = adapter::instance();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                ..Default::default()
            })
            .await
            .context(Failure::new(
                Kind::NoAdapter,
                "no WebGPU adapter (does this browser have WebGPU enabled?)",
            ))?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..oag_mesh_render::mesh_render::device_descriptor("oag-game", &adapter)
            })
            .await
            .context(Failure::new(
                Kind::DeviceRequest,
                "the adapter would not give the device the game asks for",
            ))?;
        oag_gpu::init_buffer::set_web_queue(queue.clone());
        let info = adapter.get_info();
        log::info!("web: adapter {:?} ({:?})", info.name, info.device_type);
        call(
            "oagAdapter",
            &[
                format!(
                    "{:?} ({:?}, {:?}, driver {:?})",
                    info.name, info.device_type, info.backend, info.driver
                )
                .into(),
                (info.device_type == wgpu::DeviceType::Cpu).into(),
            ],
        );
        // After `oagAdapter`, so the notice's details name the adapter.
        if let Some(kind) = web_fault::adapter_notice(info.device_type) {
            log::warn!("web: the WebGPU adapter is a software one, which may draw nothing");
            notice(
                kind,
                "the browser gave WebGPU a software (CPU) adapter at start",
            );
        }
        device.set_device_lost_callback(|reason, message| device_lost(reason, &message));
        device.on_uncaptured_error(std::sync::Arc::new(|error: wgpu::Error| {
            uncaptured_error(&error);
        }));
        #[cfg(feature = "fault-test")]
        TEST_DEVICE.with(|cell| *cell.borrow_mut() = Some(device.clone()));
        PREPARED.with(|cell| {
            *cell.borrow_mut() = Some(Prepared {
                instance,
                adapter,
                device,
                queue,
            });
        });
        Ok(())
    }

    /// What the device-lost callback does: the page shows it and stops the game.
    pub(crate) fn device_lost(reason: wgpu::DeviceLostReason, message: &str) {
        log::warn!("web: the WebGPU device was lost ({reason:?}): {message}");
        fatal(
            web_fault::device_lost(reason),
            &format!("device lost ({reason:?}): {message}"),
        );
    }

    /// What the uncaptured-error callback does. A validation error is shown
    /// once and the game runs on, and only the first is logged above debug (one
    /// bad pipeline repeats every frame); any other kind stops the page. The
    /// page's report is the console's one error line.
    pub(crate) fn uncaptured_error(error: &wgpu::Error) {
        let kind = web_fault::gpu_error(error);
        if kind == Kind::GpuValidation {
            let seen = VALIDATION_ERRORS.with(|count| {
                count.set(count.get().saturating_add(1));
                count.get()
            });
            if seen == 1 {
                log::warn!("web: WebGPU validation: {error}");
            } else {
                log::debug!("web: WebGPU validation (#{seen}): {error}");
            }
            notice(kind, &format!("{error}"));
        } else {
            log::debug!("web: WebGPU error: {error}");
            fatal(kind, &format!("{error}"));
        }
    }

    /// The instance [`prepare`] made the adapter from: a surface must come
    /// from the same one.
    pub(crate) fn instance() -> Result<wgpu::Instance> {
        PREPARED.with(|cell| {
            cell.borrow()
                .as_ref()
                .map(|prepared| prepared.instance.clone())
                .context("the WebGPU device was not prepared before the window opened")
        })
    }

    /// The prepared adapter and device, once.
    pub(crate) fn take() -> Result<(adapter::Chosen, wgpu::Device, wgpu::Queue)> {
        let prepared = PREPARED
            .with(|cell| cell.borrow_mut().take())
            .context("the WebGPU device was not prepared, or was already taken")?;
        Ok((
            adapter::Chosen {
                adapter: prepared.adapter,
                offered: Vec::new(),
                in_use: Vec::new(),
            },
            prepared.device,
            prepared.queue,
        ))
    }

    /// Draws into the page's own canvas rather than one winit would make.
    ///
    /// **The page's stylesheet sizes it, not the settings file.** winit's web
    /// backend writes a requested inner size into the canvas's CSS, which
    /// made a 1920x1080 window size a canvas larger than the tab, drawn
    /// cropped to its top-left corner; and a fullscreen request outside a
    /// click is refused by every browser. Both are dropped here.
    pub(crate) fn canvas(
        mut attributes: winit::window::WindowAttributes,
    ) -> winit::window::WindowAttributes {
        attributes.inner_size = None;
        attributes.fullscreen = None;
        use wasm_bindgen::JsCast;
        use winit::platform::web::WindowAttributesExtWebSys;
        let canvas = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.get_element_by_id(CANVAS_ID))
            .and_then(|element| element.dyn_into::<web_sys::HtmlCanvasElement>().ok());
        attributes
            .with_canvas(canvas)
            .with_focusable(true)
            .with_prevent_default(true)
    }
}

/// A surface extent held to the device's texture limit, which wgpu panics past (a 6x scaled
/// 3840x2160 window asked for 23040x12960 on a Steam Deck under gamescope).
fn clamp_extent(width: u32, height: u32, max: u32) -> (u32, u32) {
    (width.clamp(1, max), height.clamp(1, max))
}

#[cfg(test)]
mod clamp_tests {
    use super::clamp_extent;

    #[test]
    fn an_extent_past_the_device_limit_is_held_to_it() {
        assert_eq!(clamp_extent(23040, 12960, 16384), (16384, 12960));
        assert_eq!(clamp_extent(3840, 2160, 16384), (3840, 2160));
        assert_eq!(clamp_extent(0, 0, 16384), (1, 1));
    }
}
