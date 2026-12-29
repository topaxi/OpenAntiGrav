//! [`Scene::render_viewports`]: split screen, one scene draw per local player.
//!
//! One target, `N` rectangles of it ([`oag_render::viewport::layout`]), each drawn
//! by an ordinary [`Scene::render`] from its own camera
//! ([`crate::RaceView::set_viewpoint`]). Five things make that more than a loop, and each
//! is a way to get a plausible picture that is wrong:
//!
//! - **One encoder per view, and each view's writes ahead of its commands.**
//!   `Scene::render` writes every drawable's uniforms with `queue.write_buffer`, and a
//!   queue write lands before the *submission's* commands, not at its place in the
//!   encoder. Two views recorded into one encoder would both draw with the last view's
//!   matrices: every rectangle the same camera. [`super::Recording::Interleaved`] submits
//!   per view. A batched [`super::Recording`] keeps a later view's writes in a log of its
//!   own and makes them copies just ahead of that view's commands, all in one submission
//!   (`split_record`, "One submission").
//! - **Only the first view clears.** The scene pass clears the whole attachment
//!   whatever the viewport is, so the later views load what is there
//!   ([`Layer::Next`]). Depth is cleared each time; the views do not
//!   overlap and nothing reads one view's depth in another. Under MSAA the
//!   resolve rewrites the whole target from the multisampled attachment, which
//!   is why the colour attachment's load is switched, not only the resolve's.
//! - **What does not depend on the camera is done once, by the first view.** The
//!   two shadow maps, the shadow geometry's gather (`Scene::upload_shadow_geometry`
//!   keeps the lists; each view uploads them with its own matrix), the scenery's
//!   animation clocks, the advert cards and the craft shine passes' environment-mapped
//!   vertices (`Scene::write_shine`) are functions of the craft and the race
//!   clock, so a later view ([`Layer::Next`]) reads what the first left in the
//!   buffers and textures. Measured on Pulse, the gather alone was half of a view's
//!   CPU, and a split is CPU-bound (`docs/rendering/split-screen.md`, "Cost"). The
//!   picture of every view is byte-identical to drawing it all per view. **One
//!   exception: the `mapped` tier's depth map is fitted on the craft its view
//!   follows, so each later view redraws it** in its own encoder
//!   (`Scene::render_shadow_passes`).
//! - **Pulse's bloom runs once per view, after the last one.** A view's composite
//!   cannot land on the resolved target as the view is drawn, because the next
//!   view's multisample resolve rewrites the whole target from the multisampled
//!   colour. So every view is drawn first, and then [`Scene::prepare_split_bloom`]
//!   reads each view's own rectangle of the finished picture (`oag_post::bloom`
//!   honours the frame's origin, so a view anywhere glows from its own pixels)
//!   into a scratch lane of its own. [`Scene::composite_bloom`] adds each back after
//!   the HUD, as a single view's is. **Chosen, not measured**: each lane's size
//!   keeps the glow's reach in proportion to the view (`oag_post::bloom::lane_extent`).
//! - **Motion blur runs once per view, after the last one** (`split_blur`). Each view
//!   measures its velocity against a camera history of its own ([`motion::split_history`]),
//!   writes it into its rectangle of the velocity and depth attachments (a later view
//!   *loads* them, as it loads the colour), and [`Scene::blur_split_views`] then runs the
//!   blur over each rectangle, its writes ahead of its commands. **Camera jitter and the temporal
//!   upscaler per view too**: each view jitters on its seat's own sequence and
//!   records its frame in its seat's history, and [`Scene::temporal`] answers a frame per view
//!   so the upscaler resolves each with a chain of its own; the window's own record is kept
//!   cleared. **Chosen, not measured.**
//! - **HD's and Omega's post chains run once per view, after the last one**
//!   ([`Scene::run_split_post`], `split_exposure`). Both draw the scene into a linear
//!   float target and then encode it into `view` with a pass that *clears* `view`
//!   (HD's). Run as each view drew, each encode wiped every earlier view (a black
//!   top view in a two-player HD race) and every later view was graded from the first
//!   view's pixels. The views now only fill the linear target, and the chain then
//!   runs over each view's own rectangle of it, with an adaptation per seat: a view in
//!   a dark tunnel and one in daylight each have their own exposure, and HD's glow
//!   stops at the view's edge. **Chosen, not measured.** The borrowed boost zoom streak (Pulse and Pure) draws in each view from that
//!   seat's own pulse; HD's own ring, inside its chain, and Omega's distortion offsets are
//!   not drawn under a split: the chain runs after the last view, and the offsets are
//!   read from the depth attachment, which since the blur (a later view loads it) holds
//!   every view's and could be wired. Both open.

use super::frame::ViewSettings;
use super::frame_plan::{AfterPass, PassKind, note_recorded};
use super::split_record::{Folded, SplitViews, folds};
use super::*;

/// Which split-screen view a [`Scene::render`] call is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Layer {
    /// No split: the one view, clearing the target and blooming as always.
    Whole,
    /// The first view of a split: clears the target.
    First,
    /// A later view: loads what the earlier ones drew.
    Next,
    /// A view that fills a target of its own (a window): clears like [`Layer::First`] and
    /// does all the camera-independent work itself, but runs the post chains as
    /// [`Layer::Whole`] does, because it starts at the origin and fills the target.
    Window,
}

/// What a view is drawn into: the device and queue every view of a frame draws with, and
/// the target they draw into.
#[derive(Clone, Copy)]
pub struct Gpu<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub view: &'a wgpu::TextureView,
}

impl std::fmt::Debug for Gpu<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Gpu").finish_non_exhaustive()
    }
}

/// What a pass is built with once a race is known (`Scene::attach_wakes` and the like).
#[derive(Clone, Copy)]
pub struct Build<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub format: wgpu::TextureFormat,
}

impl std::fmt::Debug for Build<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Build").finish_non_exhaustive()
    }
}

/// A [`Gpu`] and the caller's encoder: a window's scene is recorded into it and the caller
/// submits it.
pub struct Encoding<'a> {
    pub gpu: Gpu<'a>,
    pub encoder: &'a mut wgpu::CommandEncoder,
}

impl std::fmt::Debug for Encoding<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Encoding").finish_non_exhaustive()
    }
}

/// Where a view or a window is drawn and what it shares with the window drawn before it.
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    /// The window; picks the camera history ([`Scene::history`]).
    pub window: usize,
    /// The rectangle of the target the view or the window's views are cut from.
    pub area: (f32, f32, f32, f32),
    /// Whether an earlier window of this frame already did the camera-independent work
    /// ([`Scene::render_window`]).
    pub shared: bool,
}

/// What a window draws on top of the scene itself, read fresh off the settings each
/// frame as [`Scene::render`]'s arguments are: the motion blur and the timestamp pairs a
/// dynamic-resolution timer is read from. A one-seat
/// window uses all of them on the window's own history ([`Scene::render_window`]). A split
/// (several views in one target) times each view's scene pass into `view_timers`, and the
/// blur's and HD's bloom chain's pairs bracket the whole run of views
/// ([`Scene::blur_split_views`]); `timestamps` is one camera's and a split ignores it.
#[derive(Default)]
pub struct WindowEffects<'a> {
    /// The blur's strength; `Off` encodes nothing.
    pub motion_blur: oag_display::display::MotionBlur,
    /// Brackets each of the window's seats' scene passes, one claimed timer per view, in place
    /// of `timestamps` for a split. A view past the slice's end, or whose timer holds no
    /// claim, is untimed.
    pub view_timers: &'a mut [Option<oag_gpu::timing::PassTimer>],
    /// Brackets the window's scene pass.
    pub timestamps: Option<wgpu::RenderPassTimestampWrites<'a>>,
    /// Brackets the motion-blur chain.
    pub blur_timestamps: Option<oag_post::motion_blur::ChainTimestamps<'a>>,
    /// Brackets HD's bloom chain.
    pub hd_bloom_timestamps: Option<oag_post::hd_bloom::ChainTimestamps<'a>>,
}

impl std::fmt::Debug for WindowEffects<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowEffects")
            .field("motion_blur", &self.motion_blur)
            .finish_non_exhaustive()
    }
}

/// The views [`Scene::render_slots`] draws: `slots[i]` into `rects[i]`.
pub(super) struct Cut<'a> {
    pub(super) slots: &'a [usize],
    pub(super) rects: &'a [(f32, f32, f32, f32)],
    pub(super) with_frame: bool,
}

impl Scene {
    /// Whether the view being drawn does the frame's camera-independent work itself: the two
    /// shadow maps, the shadow gather, the scenery clocks and the advert cards. **Not a later
    /// view of a split** ([`Layer::Next`]), and not a window drawing after another window of
    /// the same frame ([`Scene::render_window`]'s `shared`): both read what the view that
    /// did it left in the buffers and textures.
    pub(super) fn does_frame_work(&self) -> bool {
        self.layer.get() != Layer::Next && !self.reuse_frame_work.get()
    }

    /// Draws slot `slot`'s view into the whole of `area` of `view`, recorded into
    /// `encoder`: one window of a multi-window race. The caller submits `encoder`
    /// before it draws another window, **one submission per window for the whole
    /// chain** (scene, resolve, HUD, composite), for the reason the module doc gives.
    ///
    /// Everything [`Scene::render`] draws is drawn: the bloom, HD's and Omega's chains,
    /// the shadows, and what `effects` asks for (the motion blur and the camera jitter).
    /// **Each window has a camera history of its own** (`window` picks it,
    /// [`Scene::history`]): the previous tick's matrices the blur measures against, the
    /// jitter phase and the temporal upscaler's frame record, and the cut watch, so the
    /// windows alternating cameras within a frame never read each other's. The viewpoint is
    /// put back to the player's own before returning.
    pub fn render_view(
        &self,
        recording: Encoding<'_>,
        race: &Race,
        slot: usize,
        place: Placement,
        settings: ViewSettings<'_>,
        effects: WindowEffects<'_>,
    ) -> SceneStats {
        let Encoding { gpu, encoder } = recording;
        let Placement {
            window,
            area,
            shared,
        } = place;
        race.view.set_viewpoint(&race.core, slot);
        self.layer.set(Layer::Window);
        self.reuse_frame_work.set(shared);
        self.begin_split_frame(shared);
        self.note_split_views(window, &[]);
        self.history.set(window);
        let stats = self.render(Encoding { gpu, encoder }, race, area, settings, effects);
        self.layer.set(Layer::Whole);
        self.reuse_frame_work.set(false);
        self.history.set(0);
        race.view.reset_viewpoint();
        stats
    }

    /// Draws `race` into the rectangles `race.views_drawn()` cuts `area` into,
    /// and returns the sum of what each drew. **That is one view once the race is
    /// over**: the end screens sit over the spectator camera, and it is drawn
    /// here, with no blur, jitter or upscaler history, rather than by
    /// [`Scene::render`], whose history this path never wrote. Its commands reach the queue on
    /// their own or, with an open [`oag_gpu::split_finish::Frame`], at that frame's submit, so
    /// everything the caller has already encoded must be submitted before this, the caller's
    /// own encoder after it, and nothing it writes after this may be what the views read.
    ///
    /// `view_timers` brackets each view's scene pass, one claimed timer per view
    /// (the caller `begin`s them). A view past the slice's end is untimed.
    ///
    /// For a race that was never split ([`crate::RaceView::viewport_count`] of one) this is
    /// not the call to make: use [`Scene::render`], which is what keeps a race
    /// without a split exactly as it was.
    pub fn render_viewports(
        &self,
        gpu: Gpu<'_>,
        race: &Race,
        area: (f32, f32, f32, f32),
        settings: ViewSettings<'_>,
        effects: WindowEffects<'_>,
    ) -> SceneStats {
        let rects = race.view_rects(area);
        let slots: Vec<usize> = (0..rects.len()).collect();
        self.render_slots(
            gpu,
            race,
            Cut {
                slots: &slots,
                rects: &rects,
                with_frame: true,
            },
            Placement {
                window: 0,
                area,
                shared: false,
            },
            settings,
            effects,
        )
    }

    /// Window `window` of a multi-window race, whatever it holds: nothing for a window with
    /// no seat, [`Scene::render_view`] for one seat (recorded into `encoder`, which the caller
    /// submits before it draws another window) and [`Scene::render_window_views`] for several
    /// (which submits its own buffers, so `encoder` keeps only what the caller records after
    /// it). The one place that choice is made; the window's frame loop and the headless
    /// capture both draw through it.
    ///
    /// `effects` is the window's blur, jitter and timers; a window of several seats is a
    /// split and draws the blur once per view ([`Scene::blur_split_views`]) and the jitter on
    /// each seat's own sequence (**chosen, not measured**). `view_timers` brackets each of
    /// the window's seats' scene passes, as [`Scene::render_viewports`]'s does: empty
    /// everywhere but the render bench, where it stands in for `effects.timestamps`.
    ///
    /// **`shared` is whether an earlier window of this same frame already drew**, and with
    /// it did the camera-independent work (the shadow maps and their gather, the scenery
    /// clocks, the advert cards): this window reads what that one left, as a later view of
    /// a split does, so a frame does it once however many windows draw. The earlier window's
    /// encoder must be submitted before this window's (the maps are textures it wrote). The
    /// `mapped` tier's depth map is fitted on the craft each view follows, so every window
    /// still redraws that one. The caller says it: `false` for the first window that draws a
    /// frame (window 1 can draw nothing, and then window 2 is the first).
    pub fn render_window(
        &self,
        recording: Encoding<'_>,
        race: &Race,
        place: Placement,
        settings: ViewSettings<'_>,
        mut effects: WindowEffects<'_>,
    ) -> SceneStats {
        match race.window_drawn(place.window).as_slice() {
            [] => SceneStats::default(),
            &[slot] => {
                let view_timers = std::mem::take(&mut effects.view_timers);
                let timer = view_timers.first_mut().and_then(Option::as_mut);
                let effects = WindowEffects {
                    timestamps: effects.timestamps.or_else(|| {
                        timer
                            .as_deref()
                            .and_then(oag_gpu::timing::PassTimer::writes)
                    }),
                    ..effects
                };
                let Encoding { gpu, encoder } = recording;
                let stats = self.render_view(
                    Encoding {
                        gpu,
                        encoder: &mut *encoder,
                    },
                    race,
                    slot,
                    place,
                    settings,
                    effects,
                );
                if let Some(timer) = timer {
                    timer.resolve(encoder);
                }
                stats
            }
            _ => self.render_window_views(recording.gpu, race, place, settings, effects),
        }
    }

    /// Draws window `window`'s views ([`Race::window_drawn`]) into the rectangles its cut
    /// divides `area` into ([`Race::window_rects`]): a window that holds several seats, cut
    /// up the way a split screen cuts its views. The same sequence as
    /// [`Scene::render_viewports`] - it submits its own command buffers, so the caller's
    /// encoder goes after it - for the slots the window holds instead of `0..n`. A window
    /// of one seat is [`Scene::render_view`] instead.
    pub fn render_window_views(
        &self,
        gpu: Gpu<'_>,
        race: &Race,
        place: Placement,
        settings: ViewSettings<'_>,
        effects: WindowEffects<'_>,
    ) -> SceneStats {
        let slots = race.window_drawn(place.window);
        let rects = race.window_rects(place.window, place.area);
        self.render_slots(
            gpu,
            race,
            Cut {
                slots: &slots,
                rects: &rects,
                with_frame: false,
            },
            place,
            settings,
            effects,
        )
    }

    /// `cut.slots[i]`'s view drawn into `cut.rects[i]` of `place.area`, then the post chains once per view: what [`Scene::render_viewports`] and [`Scene::render_window_views`] are.
    /// `cut.with_frame` lets the commands wait for the frame's own submission; a window's may
    /// not, since the caller submits what follows them on its own.
    pub(super) fn render_slots(
        &self,
        gpu: Gpu<'_>,
        race: &Race,
        cut: Cut<'_>,
        place: Placement,
        settings: ViewSettings<'_>,
        mut effects: WindowEffects<'_>,
    ) -> SceneStats {
        let Gpu {
            device,
            queue,
            view,
        } = gpu;
        let Cut {
            slots,
            rects,
            with_frame,
        } = cut;
        let Placement {
            window,
            area,
            shared,
        } = place;
        if slots.len() > 1 {
            self.attachment_views.keep_msaa(device);
            self.effects_after.set(self.attachment_views.msaa.is_some());
        }
        let view_timers = std::mem::take(&mut effects.view_timers);
        let mut hd_bloom_timestamps = effects.hd_bloom_timestamps.take();
        let mut stats = SceneStats::default();
        self.reuse_frame_work.set(shared);
        let camera_jitter = settings.camera_jitter;
        let plan =
            self.plan_split_frame(race, slots, rects, &settings, effects.motion_blur, shared);
        let views: Vec<_> = slots.iter().copied().zip(rects.iter().copied()).collect();
        self.record_before(&plan.before, gpu, race, &views, &settings);
        // The blur of a split runs after its last view, so its strength opens the velocity
        // gate for every view (`Scene::render` is told `Off` for each).
        self.split_blur_reads
            .set(effects.motion_blur.shutter() > 0.0);
        self.gate_velocity(self.velocity_readers(effects.motion_blur, camera_jitter));
        // Each view jitters and records its frame in its seat's history, and the upscaler
        // resolves each view from that (`Scene::temporal`); the window's own record is not
        // one of them, so it is cleared.
        self.histories[window.min(motion::MAX_HISTORIES - 1)]
            .last_frame
            .set(None);
        let noted: Vec<motion::SplitView> = slots
            .iter()
            .zip(rects)
            .map(|(&slot, rect)| {
                (
                    slot,
                    (rect.0 as u32, rect.1 as u32, rect.2 as u32, rect.3 as u32),
                )
            })
            .collect();
        self.note_split_views(window, &noted);
        self.split_live.set(true);
        self.begin_split_frame(shared);
        for &slot in slots {
            self.keep_split_seat(slot);
        }
        // One view is drawn as one view always was, whatever a split would record with.
        let recording = if slots.len() > 1 {
            self.split_recording()
        } else {
            super::Recording::Interleaved
        };
        let mut folded = None;
        if recording == super::Recording::Interleaved {
            for (index, &slot) in slots.iter().enumerate() {
                self.enter_view(race, index, slot, slots.len());
                let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("race viewport"),
                });
                let timer = view_timers.get_mut(index).and_then(Option::as_mut);
                stats.add(
                    self.render_steps(
                        Encoding {
                            gpu: Gpu {
                                device,
                                queue,
                                view,
                            },
                            encoder: &mut encoder,
                        },
                        race,
                        plan.view(index),
                        settings,
                        WindowEffects {
                            // The blur runs after the last view: `Scene::blur_split_views`.
                            motion_blur: oag_display::display::MotionBlur::Off,
                            timestamps: timer
                                .as_deref()
                                .and_then(oag_gpu::timing::PassTimer::writes),
                            ..Default::default()
                        },
                    ),
                );
                if let Some(timer) = timer {
                    timer.resolve(&mut encoder);
                }
                let commands = encoder.finish();
                oag_gpu::perfprobe::mark("encoder-finish");
                // Behind the view's own scene pass, which an open frame split off: the flare,
                // the glow and the blur that follow read what that pass drew.
                oag_gpu::split_finish::submit_with_closed(queue, commands);
                oag_gpu::perfprobe::mark("submit");
            }
        } else {
            folded = folds(recording).then(|| Folded::begin(self));
            stats = self.render_slots_batched(
                gpu,
                SplitViews {
                    race,
                    slots,
                    rects,
                    settings: &settings,
                    plan: &plan,
                },
                view_timers,
                recording,
                folded.as_mut(),
            );
        }
        if self.effects_after.replace(false) {
            let split = Cut {
                slots,
                rects,
                with_frame,
            };
            let gpu = Gpu {
                device,
                queue,
                view,
            };
            self.draw_split_effects(gpu, race, &split, folded.as_mut());
        }
        self.layer.set(Layer::Whole);
        self.view_resolves.set(true);
        self.reuse_frame_work.set(false);
        self.history.set(0);
        race.view.reset_viewpoint();
        // What runs over every view's rectangle after the last one, in the plan's order.
        let mut post_ran = false;
        stats.blur_encoded = false;
        while let Some(pass) = plan.after.next_after() {
            match pass {
                // HD's and Omega's chains, one run per view with its own adaptation
                // (`split_exposure`).
                AfterPass::Post => {
                    post_ran = self.run_split_post(
                        device,
                        queue,
                        view,
                        slots,
                        rects,
                        area,
                        hd_bloom_timestamps.take(),
                        folded.as_mut(),
                    );
                    note_recorded(PassKind::SplitPost);
                }
                // Pulse's glow, one lane per view, read from the finished picture: every
                // view is in `view` now, and the composite waits for the HUD as a single
                // view's does.
                AfterPass::Bloom => {
                    self.post_stage(
                        device,
                        queue,
                        folded.as_mut(),
                        "race viewports post",
                        |writes, encoder| {
                            self.prepare_split_bloom(
                                device,
                                writes,
                                encoder,
                                view,
                                super::bloom::Lanes {
                                    // A stereo frame's eyes are recorded before either is
                                    // composited: the right eye's lanes follow the left's.
                                    first: usize::from(self.is_second_eye()) * rects.len(),
                                    rects,
                                    area,
                                },
                            )
                        },
                    );
                    note_recorded(PassKind::SplitBloom);
                }
                // Motion blur, last, as a single view's is: after the glow's bright pass
                // (which the composite adds back over the blurred frame after the HUD) and
                // after HD's and Omega's chain, before the HUD. See `split_blur`.
                AfterPass::Blur => {
                    stats.blur_encoded = self.blur_split_views(
                        device,
                        queue,
                        view,
                        slots,
                        rects,
                        effects.motion_blur,
                        effects.blur_timestamps.take(),
                        folded.as_mut(),
                    );
                    note_recorded(PassKind::SplitBlur);
                }
            }
        }
        stats.hd_bloom_encoded = post_ran && self.hd.is_some();
        if let Some(folded) = folded {
            folded.submit(self, queue, with_frame);
        }
        self.keep_closing(&plan.after.passes);
        plan.finish();
        self.split_blur_reads.set(false);
        stats
    }
}
