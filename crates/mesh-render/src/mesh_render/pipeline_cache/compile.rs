//! Compiling a scene's render pipelines on worker threads while its build goes on.
//!
//! A cold race build is mostly the driver compiling pipelines, one after another on the thread
//! that asks (`docs/architecture/load-time.md`, "Thirteenth round"). The driver compiles each
//! pipeline on the calling thread and takes no lock that would serialise two of them, and wgpu
//! holds none across the call either, so a pipeline handed to a [`Pool`] compiles beside the
//! others and beside the build's own work. What the scene gets back is a [`Pipeline`], resolved
//! when it is first used; [`Pool::finish`] waits for every compile, so a scene that waits there
//! never draws with one still compiling (`docs/architecture/load-time.md`, "Fourteenth round").
//!
//! The pipelines are the same either way: one [`Request`] describes one descriptor, and the
//! sequential path and a worker create it through the same [`Request::create`].

use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};

/// Everything one of `build`'s render pipelines is created from. Every pipeline `mesh.wesl`
/// builds has one vertex stage, `vs_main`, with no constants, and a fragment stage whose
/// constants are `constants`.
pub(crate) struct Request<'a> {
    pub device: &'a wgpu::Device,
    pub layout: &'a wgpu::PipelineLayout,
    pub label: &'a str,
    pub shader: &'a wgpu::ShaderModule,
    pub vertex_entry: &'static str,
    pub vertex_buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    pub fragment_entry: &'static str,
    pub targets: &'a [Option<wgpu::ColorTargetState>],
    pub primitive: wgpu::PrimitiveState,
    pub depth_stencil: Option<wgpu::DepthStencilState>,
    pub multisample: wgpu::MultisampleState,
    pub constants: &'a [(&'static str, f64)],
}

impl Request<'_> {
    /// Creates the pipeline on the calling thread.
    pub(crate) fn create(&self) -> wgpu::RenderPipeline {
        self.device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(self.label),
                layout: Some(self.layout),
                vertex: wgpu::VertexState {
                    module: self.shader,
                    entry_point: Some(self.vertex_entry),
                    buffers: self.vertex_buffers,
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: self.shader,
                    entry_point: Some(self.fragment_entry),
                    targets: self.targets,
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: self.constants,
                        ..Default::default()
                    },
                }),
                primitive: self.primitive,
                depth_stencil: self.depth_stencil.clone(),
                multisample: self.multisample,
                multiview_mask: None,
                cache: oag_gpu::driver_cache::handle(self.device).as_ref(),
            })
    }

    /// The vertex buffers' layouts, owned: stride, step and attributes.
    pub(super) fn owned_vertex_buffers(&self) -> Vec<Option<OwnedLayout>> {
        self.vertex_buffers
            .iter()
            .map(|layout| {
                layout
                    .as_ref()
                    .map(|l| (l.array_stride, l.step_mode, l.attributes.to_vec()))
            })
            .collect()
    }

    /// Every field but the device, the layout and the module, for comparing two requests.
    #[cfg(test)]
    fn described(&self) -> String {
        format!(
            "{} {} {:?} {} {:?} {:?} {:?} {:?} {:?}",
            self.label,
            self.vertex_entry,
            self.owned_vertex_buffers(),
            self.fragment_entry,
            self.targets,
            self.primitive,
            self.depth_stencil,
            self.multisample,
            self.constants
        )
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn owned(&self) -> Owned {
        Owned {
            device: self.device.clone(),
            layout: self.layout.clone(),
            label: self.label.to_string(),
            shader: self.shader.clone(),
            vertex_entry: self.vertex_entry,
            vertex_buffers: self.owned_vertex_buffers(),
            fragment_entry: self.fragment_entry,
            targets: self.targets.to_vec(),
            primitive: self.primitive,
            depth_stencil: self.depth_stencil.clone(),
            multisample: self.multisample,
            constants: self.constants.to_vec(),
        }
    }
}

/// A vertex buffer layout that owns its attributes.
pub(super) type OwnedLayout = (u64, wgpu::VertexStepMode, Vec<wgpu::VertexAttribute>);

/// A [`Request`] that owns what it names, to be created on a worker.
#[cfg(not(target_arch = "wasm32"))]
pub(super) struct Owned {
    pub(super) device: wgpu::Device,
    pub(super) layout: wgpu::PipelineLayout,
    pub(super) label: String,
    pub(super) shader: wgpu::ShaderModule,
    pub(super) vertex_entry: &'static str,
    pub(super) vertex_buffers: Vec<Option<OwnedLayout>>,
    pub(super) fragment_entry: &'static str,
    pub(super) targets: Vec<Option<wgpu::ColorTargetState>>,
    pub(super) primitive: wgpu::PrimitiveState,
    pub(super) depth_stencil: Option<wgpu::DepthStencilState>,
    pub(super) multisample: wgpu::MultisampleState,
    pub(super) constants: Vec<(&'static str, f64)>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Owned {
    /// `with` given the [`Request`] this was made from.
    pub(super) fn as_request<R>(&self, with: impl FnOnce(&Request<'_>) -> R) -> R {
        let vertex_buffers: Vec<Option<wgpu::VertexBufferLayout<'_>>> = self
            .vertex_buffers
            .iter()
            .map(|layout| {
                layout
                    .as_ref()
                    .map(
                        |(array_stride, step_mode, attributes)| wgpu::VertexBufferLayout {
                            array_stride: *array_stride,
                            step_mode: *step_mode,
                            attributes,
                        },
                    )
            })
            .collect();
        with(&Request {
            device: &self.device,
            layout: &self.layout,
            label: &self.label,
            shader: &self.shader,
            vertex_entry: self.vertex_entry,
            vertex_buffers: &vertex_buffers,
            fragment_entry: self.fragment_entry,
            targets: &self.targets,
            primitive: self.primitive,
            depth_stencil: self.depth_stencil.clone(),
            multisample: self.multisample,
            constants: &self.constants,
        })
    }

    pub(super) fn create(&self) -> wgpu::RenderPipeline {
        self.as_request(|request| request.create())
    }
}

/// One of `build`'s render pipelines, created already or compiling on a [`Pool`]'s worker.
///
/// It reads as the `wgpu::RenderPipeline` it stands for; the first read of one still compiling
/// waits for it. Two handles are equal when they are clones of one request, which is what two
/// equal `wgpu::RenderPipeline`s are too: the same pipeline object.
#[derive(Clone)]
pub struct Pipeline(Arc<Slot>);

/// Where one pipeline lands, and whether somebody has taken on creating it. A pipeline planned
/// ahead ([`super::ahead`]) waits here unclaimed: whoever claims it first, a worker of the plan or
/// a scene that asks for it, is the only one that compiles it.
struct Slot {
    created: OnceLock<Option<wgpu::RenderPipeline>>,
    claimed: AtomicU8,
}

/// Who creates a pipeline.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Claim {
    Nobody,
    /// The scene that asked for it, or its workers.
    Scene,
    /// A pass in the menus ([`super::ahead`]).
    #[cfg_attr(
        target_arch = "wasm32",
        allow(dead_code, reason = "no pass on the web")
    )]
    Ahead,
}

/// Reads of a [`Pipeline`] that had to wait for its worker, since the last [`Pool::finish`]
/// took the count: a scene build that reads its pipelines early serialises on them again.
static WAITED: AtomicU32 = AtomicU32::new(0);

impl Pipeline {
    /// A pipeline created already.
    pub(crate) fn ready(pipeline: wgpu::RenderPipeline) -> Self {
        Self(Arc::new(Slot {
            created: OnceLock::from(Some(pipeline)),
            claimed: AtomicU8::new(Claim::Scene as u8),
        }))
    }

    /// A pipeline nobody has taken on creating yet.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn planned() -> Self {
        Self(Arc::new(Slot {
            created: OnceLock::new(),
            claimed: AtomicU8::new(Claim::Nobody as u8),
        }))
    }

    /// Takes on creating the pipeline: `true` for the one caller that must now do it.
    pub(super) fn claim(&self, by: Claim) -> bool {
        self.0
            .claimed
            .compare_exchange(
                Claim::Nobody as u8,
                by as u8,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
    }

    /// Whether somebody created or is creating the pipeline.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn is_claimed(&self) -> bool {
        self.0.claimed.load(Ordering::Acquire) != Claim::Nobody as u8
    }

    /// Whether a pass in the menus is creating the pipeline now.
    pub(super) fn is_compiling_ahead(&self) -> bool {
        self.0.claimed.load(Ordering::Acquire) == Claim::Ahead as u8 && !self.is_ready()
    }

    /// Whether its worker ended without a pipeline.
    pub(super) fn gave_up(&self) -> bool {
        matches!(self.0.created.get(), Some(None))
    }

    /// Lands what the claimer created; `None` where it gave up.
    pub(super) fn land(&self, created: Option<wgpu::RenderPipeline>) {
        let _ = self.0.created.set(created);
    }

    /// Waits until the pipeline has landed.
    pub(super) fn wait(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.0.created.wait();
    }

    /// Whether the pipeline has been created (or its worker gave up on it).
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.0.created.get().is_some()
    }

    /// Whether the pipeline exists: created, not given up on.
    #[cfg(test)]
    pub(crate) fn created(&self) -> bool {
        matches!(self.0.created.get(), Some(Some(_)))
    }
}

impl std::ops::Deref for Pipeline {
    type Target = wgpu::RenderPipeline;

    fn deref(&self) -> &wgpu::RenderPipeline {
        let created = match self.0.created.get() {
            Some(created) => created,
            None => {
                WAITED.fetch_add(1, Ordering::Relaxed);
                self.0.created.wait()
            }
        };
        created
            .as_ref()
            .expect("a pipeline worker panicked creating this pipeline")
    }
}

impl PartialEq for Pipeline {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Pipeline {}

impl std::fmt::Debug for Pipeline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Pipeline")
            .field(&if self.is_ready() {
                "ready"
            } else {
                "compiling"
            })
            .finish()
    }
}

/// Worker threads that create the pipelines handed to them, in the order they were asked for.
/// Native only: in the browser wgpu's objects stay on the thread that made them.
pub(super) struct Pool {
    #[cfg(not(target_arch = "wasm32"))]
    jobs: Option<std::sync::mpsc::Sender<Job>>,
    #[cfg(not(target_arch = "wasm32"))]
    workers: Vec<std::thread::JoinHandle<()>>,
    /// Pipelines handed out to the workers.
    pub(super) queued: u32,
}

#[cfg(not(target_arch = "wasm32"))]
type Job = (Owned, Pipeline);

impl Pool {
    /// `workers` threads, or `None` where none can start (the browser, one thread asked for
    /// none, or the system refusing the first): the caller then creates every pipeline inline.
    pub(super) fn start(workers: usize) -> Option<Self> {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = workers;
            None
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if workers == 0 {
                return None;
            }
            let (send, receive) = std::sync::mpsc::channel::<Job>();
            let receive = Arc::new(std::sync::Mutex::new(receive));
            let mut handles = Vec::with_capacity(workers);
            for _ in 0..workers {
                let receive = Arc::clone(&receive);
                let guard = oag_thread::gpu_workers::Guard::enter("pipeline-compile");
                let spawned = std::thread::Builder::new()
                    .name("pipeline-compile".into())
                    .spawn(move || {
                        guard.hold_to_thread_end();
                        loop {
                            let job = match receive.lock() {
                                Ok(jobs) => jobs.recv(),
                                Err(_) => return,
                            };
                            let Ok((request, slot)) = job else { return };
                            // A process on its way out compiles nothing more for a scene nobody
                            // will see: the slot is filled empty, and only exit reads it.
                            if oag_thread::gpu_workers::stopping() {
                                slot.land(None);
                                continue;
                            }
                            let created =
                                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                    request.create()
                                }))
                                .ok();
                            slot.land(created);
                        }
                    });
                match spawned {
                    Ok(handle) => handles.push(handle),
                    Err(error) => log::debug!("pipeline compile: no worker ({error})"),
                }
            }
            (!handles.is_empty()).then(|| Self {
                jobs: Some(send),
                workers: handles,
                queued: 0,
            })
        }
    }

    /// Hands `request` to a worker and returns its handle at once.
    pub(super) fn submit(&mut self, request: &Request<'_>) -> Pipeline {
        #[cfg(target_arch = "wasm32")]
        {
            Pipeline::ready(request.create())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let slot = Pipeline::planned();
            slot.claim(Claim::Scene);
            self.submit_into(request, &slot);
            slot
        }
    }

    /// Hands `request` to a worker, to land in `slot`, which the caller has claimed.
    pub(super) fn submit_into(&mut self, request: &Request<'_>, slot: &Pipeline) {
        #[cfg(not(target_arch = "wasm32"))]
        if self
            .jobs
            .as_ref()
            .is_some_and(|jobs| jobs.send((request.owned(), slot.clone())).is_ok())
        {
            self.queued += 1;
            return;
        }
        slot.land(Some(request.create()));
    }

    /// Waits until every pipeline handed out is created and the workers have ended. Returns
    /// how many reads of a pipeline waited for a worker since the last call.
    pub(super) fn finish(&mut self) -> u32 {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.jobs = None;
            for worker in self.workers.drain(..) {
                let _ = worker.join();
            }
        }
        WAITED.swap(0, Ordering::Relaxed)
    }
}

impl Pool {
    /// Stops taking work and lets the workers finish their queue without waiting for them: they
    /// exit once it is empty, and the process waits for them at exit (`oag_thread::gpu_workers`).
    pub(super) fn release(self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut pool = self;
            pool.jobs = None;
            pool.workers.clear();
        }
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        self.finish();
    }
}

/// How many workers a scene build compiles its pipelines on: half the hardware threads the
/// system reports, at most 6, none below 4 threads. `OAG_PIPELINE_WORKERS` sets the number
/// (0 creates every pipeline on the building thread).
pub(crate) fn default_workers() -> usize {
    if let Some(workers) = std::env::var("OAG_PIPELINE_WORKERS")
        .ok()
        .and_then(|value| value.parse().ok())
    {
        return workers;
    }
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    if threads < 4 { 0 } else { (threads / 2).min(6) }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    /// What a worker creates is the request it was handed, every field of it: the pixel test
    /// in `pipeline_cache::tests` cannot see a constant or a second vertex buffer lost on the
    /// way, since its triangle draws the same without them.
    #[test]
    fn a_request_made_owned_for_a_worker_keeps_every_field() {
        let Some((device, _queue)) = super::super::tests::device() else {
            eprintln!("no GPU adapter: skipping");
            return;
        };
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(
                "@vertex fn vs() -> @builtin(position) vec4f { return vec4f(); }".into(),
            ),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor::default());
        let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Uint32];
        let second = wgpu::vertex_attr_array![2 => Float32x2];
        let vertex_buffers = [
            Some(wgpu::VertexBufferLayout {
                array_stride: 16,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attributes,
            }),
            None,
            Some(wgpu::VertexBufferLayout {
                array_stride: 8,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &second,
            }),
        ];
        let targets = [Some(wgpu::ColorTargetState {
            format: wgpu::TextureFormat::Rgba8Unorm,
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALPHA,
        })];
        let request = Request {
            device: &device,
            layout: &layout,
            label: "a request",
            shader: &shader,
            vertex_entry: "vs",
            vertex_buffers: &vertex_buffers,
            fragment_entry: "fs",
            targets: &targets,
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: 4,
                ..Default::default()
            },
            constants: &[("alpha_test_ref", 0.5), ("slots_present", 2_147_483_864.0)],
        };
        let owned = request.owned();
        assert_eq!(
            owned.as_request(|again| again.described()),
            request.described()
        );
    }
}
