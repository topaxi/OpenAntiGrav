//! A view's scene pass, split from what decides it: [`Scene::prepare_view`] (in `frame.rs`) makes
//! every write and every choice a view needs - culling inputs, which craft, weapons and effects
//! are live, the effect pipelines' counts - and hands back a [`ViewPass`]; a [`Recorder`] then
//! records the pass from that value and from GPU objects nothing changes during a frame.
//!
//! **Why the split.** A split screen's views can then be recorded at once
//! (`Scene::render_slots`): a `ViewPass` is a value of its view, and the `Recorder` holds only
//! shared references to `Sync` data, so a view's recording reads no `Cell`, no `Race` and no
//! other view's state. The compiler checks the second half (the assertion at the end of this
//! file); the first is what `tests::threaded_views` checks, by recording the views in reverse
//! and comparing the pictures.
//!
//! **What a view keeps for itself**: the draws it decided ([`Draw`]), its culling sets, the
//! counts each effect pipeline's upload left and the handles its draw binds ([`EffectsDrawn`]:
//! a clone of each pipeline's `Drawer`, so no recording holds a pipeline a later view's upload
//! writes, which is what lets a prepare run beside a recording) and the shadow's runs, its
//! depth-prepass order (sorted while recording, from its own eye), and its `LodGroup` choice,
//! which a drawable holds once per view ([`ViewBlock::index`]).

use super::draw_ids::{DrawId, Drawables};
use super::viewports::Layer;
use super::*;
use crate::drawable::TrackCull;
use crate::drawable::draw::{Interleave, Lists};

/// One thing a view's scene pass draws, in the order the pass draws them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Draw {
    /// A `perf-probe` marker over the draws after it.
    Mark(&'static str),
    /// The circuit: its solid lists, the sky, its blended list and its shine pass
    /// ([`Recorder::draw_track`]), under the view's sets and frustum.
    Track,
    /// The circuit's blended list alone, once the pads and the hulls (and, with
    /// [`ViewPass::ribbon_first`], the ribbons) are down ([`ViewPass::blended_after_craft`]).
    TrackBlended,
    /// The craft's ribbons alone ([`Recorder::draw_ribbons`]).
    Ribbon,
    /// Every list of a drawable, culled by the view's frustum.
    Culled(DrawId),
    /// Every list of a drawable, uncull'd.
    Mesh(DrawId),
    /// [`Drawable::draw_additive`].
    Additive(DrawId),
    /// [`Drawable::draw_overlay`].
    Overlay(DrawId),
    /// The flame spikes of a craft, the boost ones too when `boost`.
    Spikes { slot: u8, boost: bool },
    /// The blob and hull shadows, [`ViewPass::shadow_runs`].
    Shadow,
    /// A mod's backdrop fill ([`oag_fx::mod_shader::Drawer::draw_backdrop`]): over the world
    /// drawn so far and before the crafts, hiding what is drawn after it where it stands.
    Backdrop,
    /// The depth range the draws after it land in, of the pass's `0..1`: a craft flown through
    /// a backdrop is drawn in a slice nearer than the backdrop's own depth
    /// ([`NEAR_SLICE`]), every other draw in the whole range.
    Depth(f32, f32),
    /// The blended effects over everything solid ([`Recorder::draw_effects`]).
    Effects,
}

/// The slice of the depth range a craft flown through a backdrop is drawn in: nearer than
/// `mod_shader.wesl`'s `BACKDROP_DEPTH`, so the backdrop does not hide it, and a range of its
/// own, so the hull still hides its own far side.
pub(super) const NEAR_SLICE: (f32, f32) = (0.0, 0.001);

/// The draws one view decided, built by its prepare.
#[derive(Debug, Default)]
pub(super) struct DrawList(pub(super) Vec<Draw>);

impl DrawList {
    pub(super) fn mark(&mut self, label: &'static str) {
        self.0.push(Draw::Mark(label));
    }

    pub(super) fn mesh(&mut self, drawable: DrawId) {
        self.0.push(Draw::Mesh(drawable));
    }

    pub(super) fn culled(&mut self, drawable: DrawId) {
        self.0.push(Draw::Culled(drawable));
    }

    pub(super) fn additive(&mut self, drawable: DrawId) {
        self.0.push(Draw::Additive(drawable));
    }

    pub(super) fn overlay(&mut self, drawable: DrawId) {
        self.0.push(Draw::Overlay(drawable));
    }

    /// The circuit's blended list after the pads and the hulls, over the ribbons where they draw
    /// first: the ribbons then the list when `ribbon_first`, the list alone when only
    /// `blended_after_craft` ([`ViewPass::blended_after_craft`]); nothing otherwise, the circuit
    /// having drawn it whole.
    pub(super) fn blended_after_craft(&mut self, ribbon_first: bool, blended_after_craft: bool) {
        if ribbon_first {
            self.0.push(Draw::Ribbon);
        }
        if blended_after_craft {
            self.0.push(Draw::TrackBlended);
        }
    }

    pub(super) fn push(&mut self, draw: Draw) {
        self.0.push(draw);
    }

    /// `draws` in the near slice when `flown`, the craft being one flown through a backdrop;
    /// as they stand otherwise.
    pub(super) fn flown(&mut self, flown: bool, draws: impl FnOnce(&mut Self)) {
        if flown {
            self.0.push(Draw::Depth(NEAR_SLICE.0, NEAR_SLICE.1));
        }
        draws(self);
        if flown {
            self.0.push(Draw::Depth(0.0, 1.0));
        }
    }
}

/// What each effect pipeline's upload left to draw for one view: plain counts, no handle.
#[derive(Clone, Debug)]
pub(super) struct EffectsDrawn {
    exhaust: exhaust::Drawn,
    sparks: sparks::Drawn,
    /// [`Scene::beams`]' order; `None` where the title builds none.
    beams: [Option<oag_fx::beam::Drawn>; BEAMS],
    clouds: Option<oag_fx::cloud::Drawn>,
    weapon_quads: oag_fx::weapon_quads::Drawn,
    mist: Option<oag_fx::mist::Drawn>,
    mod_shaders: Option<oag_fx::mod_shader::Drawn>,
}

/// The handles that draw [`EffectsDrawn`]: each pipeline's `Drawer`, cloned (a few reference
/// counts) when the view is prepared. The handles never change once a pipeline is built;
/// holding a clone rather than the pipeline is what lets a later view's upload, which needs the
/// pipeline `&mut`, run while this view records ([`super::Recording::Overlapped`]).
#[derive(Clone, Debug)]
pub(super) struct EffectDrawers {
    exhaust: exhaust::Drawer,
    sparks: sparks::Drawer,
    beams: [Option<oag_fx::beam::Drawer>; BEAMS],
    clouds: Option<oag_fx::cloud::Drawer>,
    weapon_quads: oag_fx::weapon_quads::Drawer,
    mist: Option<oag_fx::mist::Drawer>,
    mod_shaders: Option<oag_fx::mod_shader::Drawer>,
    shadow: oag_render::shadow::Drawer,
}

/// Where a view's scene pass draws: the caller's view and, on the window's own frame loop, the
/// timestamps that bracket the pass.
pub(super) struct PassTarget<'a> {
    pub(super) view: &'a wgpu::TextureView,
    pub(super) timestamps: Option<wgpu::RenderPassTimestampWrites<'a>>,
}

/// What a view's scene pass writes to and counts, held beside its [`ViewPass`]: the GPU objects
/// of this one view. The pass names a draw and the recorder finds it here or in its own pools.
pub(super) struct ViewHandles<'a> {
    /// The scene's colour target: the caller's view, or the post chains' linear one.
    pub(super) target: &'a wgpu::TextureView,
    pub(super) timestamps: Option<wgpu::RenderPassTimestampWrites<'a>>,
    pub(super) drawers: EffectDrawers,
}

/// The strip pipelines, in the order the effects draw them: the Leach beam, the magstrip wake's
/// contact quads and arcs, the Missile's ribbons and explosion streaks, the wingtip contrails,
/// the Rocket smoke, HD's Leach strip and the LeachBeam's launch element.
const BEAMS: usize = 9;

/// The strip pipelines of [`BEAMS`], by name, in [`Strip::ALL`]'s order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Strip {
    LeachBeam,
    MagstripContact,
    MagstripArcs,
    MissileRibbons,
    MissileStreaks,
    Wingtip,
    RocketSmoke,
    LeachRibbon,
    LeachLaunch,
}

impl Strip {
    const ALL: [Self; BEAMS] = [
        Self::LeachBeam,
        Self::MagstripContact,
        Self::MagstripArcs,
        Self::MissileRibbons,
        Self::MissileStreaks,
        Self::Wingtip,
        Self::RocketSmoke,
        Self::LeachRibbon,
        Self::LeachLaunch,
    ];

    /// The strips HD's `RibbonEffects_Render` draws (pools 0, 2, 1 and 5, then 3 and 4) go before
    /// every particle quad, so a blast and its screen wash lie over the smoke: read on the ring for
    /// pools 3 and 4, the rest by the one call that draws them all
    /// (`docs/rendering/particle-fill.md`, "The far blast's grey streams are the Rockets' own
    /// ribbons"). The Leach beam, the magstrip wake and the Leach strip stay after the particles,
    /// their order unread.
    fn before_particles(self) -> bool {
        matches!(
            self,
            Self::MissileRibbons | Self::MissileStreaks | Self::Wingtip | Self::RocketSmoke
        )
    }
}

/// One draw of [`Recorder::draw_effects`]' strips-and-particles stretch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EffectStep {
    Strip(Strip),
    Particles,
}

/// The order [`Recorder::draw_effects`] draws the strips and the particles in.
fn effect_steps() -> impl Iterator<Item = EffectStep> {
    let strips = |before: bool| {
        Strip::ALL
            .into_iter()
            .filter(move |strip| strip.before_particles() == before)
            .map(EffectStep::Strip)
    };
    strips(true)
        .chain(std::iter::once(EffectStep::Particles))
        .chain(strips(false))
}

/// One view's scene pass, decided: everything [`Recorder::record`] reads that is not the scene's
/// own GPU objects.
pub(super) struct ViewPass {
    pub(super) layer: Layer,
    pub(super) block: ViewBlock,
    pub(super) viewport: (f32, f32, f32, f32),
    /// Where the camera is: the depth prepass's order is sorted from it.
    pub(super) eye: Vec3,
    /// The fourth row of the unjittered view-projection matrix: `clip.w`, the view
    /// depth the blended list's list-B meshes are put in order by.
    pub(super) depth_plane: [f32; 4],
    /// Whether the circuit's blended foliage lays its own depth down (`ScenerySort::Depth`).
    pub(super) foliage_depth: bool,
    /// The queue key of each craft's engine flare that is drawn among the circuit's blended
    /// list rather than after it (`flare_key`), in the order of the exhaust pipeline's flare
    /// quads. Empty unless [`Self::ribbon_first`].
    pub(super) flare_keys: Vec<u32>,
    pub(super) frustum: Option<Frustum>,
    pub(super) visible_set: Option<VisibleSet>,
    pub(super) chunk_set: Option<ChunkSet>,
    pub(super) draws: DrawList,
    pub(super) effects: EffectsDrawn,
    /// The original's queue order for a `Trail`: the ribbons draw before the circuit's blended
    /// list, which then draws over them where it passes its own depth test. Set where the
    /// title's ribbon is the PSP preset's; see [`Recorder::draw_ribbons`].
    pub(super) ribbon_first: bool,
    /// The circuit's blended list is a draw of its own after the pads and the hulls, not part of
    /// the circuit's draw: the PSP preset's order whichever way the ribbons go
    /// ([`Race::blended_after_craft`]).
    pub(super) blended_after_craft: bool,
    pub(super) shadow_runs: Vec<oag_render::shadow::Run>,
    /// The list the depth prepass's order is sorted into while the view records
    /// ([`opaque_order`]), carried in so a list kept from the last frame is refilled.
    pub(super) opaque_order: std::cell::Cell<Vec<(f32, u32)>>,
    pub(super) ghost: Option<GhostDraw>,
    /// What the prepare already drew (the behind-the-glass target), counted in.
    pub(super) stats: SceneStats,
    /// The camera lens's own screen motion (its shake and its field of view), for the blur
    /// after the pass - see `Race::lens_screen_motion`.
    pub(super) blur_lens: Mat4,
}

/// The ghost craft's draw: whose hull, which of its batches the view shows, how faded.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct GhostDraw {
    /// The grid slot whose hull geometry the ghost borrows.
    pub(super) slot: usize,
    /// Every batch to draw, as an index range and the texture ordinal its material names.
    pub(super) batches: Vec<(std::ops::Range<u32>, Option<usize>)>,
    pub(super) fade: oag_render::ghost::Fade,
}

impl ViewPass {
    /// The pass without what belongs to a screen: a mod's shaded surfaces and the lens mist.
    pub(super) fn without_view_surfaces(mut self) -> Self {
        self.effects.mod_shaders = None;
        self.effects.mist = None;
        self
    }
}
/// A [`ViewPass`]'s lists, kept between frames by the scene.
#[derive(Debug, Default)]
pub(super) struct ViewLists {
    pub(super) shadow_runs: Vec<oag_render::shadow::Run>,
    pub(super) opaque_order: Vec<(f32, u32)>,
}

impl Scene {
    /// The strip pipelines, in [`Strip::ALL`]'s order; `None` where the title builds none.
    fn beams(&self) -> [Option<&std::cell::RefCell<oag_fx::beam::Pipeline>>; BEAMS] {
        let [contact, atlas, fat, streaks, vortex, smoke, leach, launch] = self.ribbons.cells();
        Strip::ALL.map(|strip| match strip {
            Strip::LeachBeam => self.beam.as_ref(),
            Strip::MagstripContact => contact,
            Strip::MagstripArcs => atlas,
            Strip::MissileRibbons => fat,
            Strip::MissileStreaks => streaks,
            Strip::Wingtip => vortex,
            Strip::RocketSmoke => smoke,
            Strip::LeachRibbon => leach,
            Strip::LeachLaunch => launch,
        })
    }

    /// What every effect pipeline's last upload left, and the handles that draw it, for the
    /// view that made them.
    pub(super) fn effects_drawn(&self) -> (EffectsDrawn, EffectDrawers) {
        let exhaust = self.exhaust.borrow();
        let sparks = self.sparks.borrow();
        let weapon_quads = self.weapon_quads.pipeline.borrow();
        let beams = self.beams().map(|beam| {
            beam.map(|beam| {
                let beam = beam.borrow();
                (beam.drawer().clone(), beam.drawn())
            })
        });
        let clouds = self
            .clouds
            .borrow()
            .pipeline()
            .map(|clouds| (clouds.drawer().clone(), clouds.drawn()));
        let mist = self
            .mist
            .borrow()
            .as_ref()
            .map(|mist| (mist.drawer().clone(), mist.drawn()));
        let mod_shaders = self
            .mod_shaders
            .borrow()
            .as_ref()
            .map(|stage| (stage.drawer().clone(), stage.drawn()));
        (
            EffectsDrawn {
                exhaust: exhaust.drawn(),
                sparks: sparks.drawn(),
                beams: beams.each_ref().map(|b| b.as_ref().map(|b| b.1)),
                clouds: clouds.as_ref().map(|c| c.1),
                weapon_quads: weapon_quads.drawn(),
                mist: mist.as_ref().map(|m| m.1),
                mod_shaders: mod_shaders.as_ref().map(|m| m.1.clone()),
            },
            EffectDrawers {
                exhaust: exhaust.drawer().clone(),
                sparks: sparks.drawer().clone(),
                beams: beams.map(|b| b.map(|b| b.0)),
                clouds: clouds.map(|c| c.0),
                weapon_quads: weapon_quads.drawer().clone(),
                mist: mist.map(|m| m.0),
                mod_shaders: mod_shaders.map(|m| m.0),
                shadow: self.shadow.borrow().drawer().clone(),
            },
        )
    }

    /// The lists a recorded [`ViewPass`] carried, kept for the next view's
    /// [`Self::take_view_lists`] so a frame refills them rather than making new ones. A pass
    /// that is dropped instead (a split recorded in a batch) costs only new lists next time.
    pub(super) fn keep_view_lists(&self, pass: ViewPass) {
        *self.view_lists.borrow_mut() = ViewLists {
            shadow_runs: pass.shadow_runs,
            opaque_order: pass.opaque_order.into_inner(),
        };
    }

    /// The lists [`Self::keep_view_lists`] kept, or empty ones.
    pub(super) fn take_view_lists(&self) -> ViewLists {
        std::mem::take(&mut *self.view_lists.borrow_mut())
    }

    /// The shadow pipeline's runs as the view's upload left them.
    pub(super) fn shadow_runs(&self, into: &mut Vec<oag_render::shadow::Run>) {
        into.clear();
        into.extend_from_slice(self.shadow.borrow().runs());
    }

    /// Every pool a view's draws are looked up in.
    fn draw_pools(&self) -> Drawables<'_> {
        Drawables {
            pads: self.pads.as_ref(),
            weapon_pads: self.weapon_pads.as_ref(),
            gantry: self.gantry.as_ref().map(gantry::Gantry::drawable),
            ships: &self.ships,
            wrecks: self.wrecks.hulls(),
            zone_shell: self.zone_end.shell(),
            zone_debris: self.zone_end.debris(),
            ship_debris: self.ship_debris.debris(),
            rockets: &self.rockets,
            mines: &self.mines,
            bombs: &self.bombs,
            detonator: &self.bomb_blast.detonator,
            cannon_rounds: &self.cannon_rounds,
            plasma: &self.plasma_blast,
            bomb_blast: &self.bomb_blast,
            leach_balls: &self.leach_ball,
            flares: &self.flares,
            flare_spikes: &self.flare_spikes,
            boost: &self.boost,
            shield: &self.shield,
            shield_cockpit: self.shield_cockpit.as_ref(),
            absorb_overlay: &self.absorb_overlay,
            absorb_shell: &self.absorb_shell,
            shine: &self.shine,
            collision: self.collision.as_ref(),
        }
    }

    /// What the pools hold, as far as [`plan::plan_draws`] reads it.
    pub(super) fn roster(&self) -> plan::Roster {
        let mut roster = plan::Roster {
            spike_slots: self.flare_spikes.len(),
            ..plan::Roster::default()
        };
        for slot in 0..oag_gameplay::MAX_SHIPS {
            roster.ship_bound[slot] = self.ships.get(slot).map(Drawable::bound);
            roster.wreck[slot] = self.wrecks.hull(slot).is_some();
            roster.flare[slot] = self.flares.get(slot).is_some_and(Option::is_some);
            roster.boost[slot] = self.boost.get(slot).is_some_and(Option::is_some);
            roster.shield[slot] = self.shield.get(slot).is_some_and(Option::is_some);
        }
        roster
    }

    /// What every view's recording reads besides its [`ViewPass`].
    pub(super) fn recorder(&self) -> Recorder<'_> {
        Recorder {
            track: &self.track,
            sky: self.sky.as_ref(),
            track_shine: self.track_shine.as_ref().map(shine::TrackShine::parts),
            track_caustic: self.caustic_frame(),
            sections: self.visibility.as_ref().map(|v| &v.sections),
            ghost: self.ghost.pipeline(),
            attachments: &self.attachment_views,
            drawables: self.draw_pools(),
        }
    }
}

/// The GPU objects a view's scene pass draws with: shared by every view of a frame, and
/// changed by none of them while they record.
pub(super) struct Recorder<'a> {
    track: &'a Drawable,
    sky: Option<&'a Drawable>,
    track_shine: Option<(&'a Drawable, &'a [usize])>,
    /// The caustic pass's frame this frame: its drawable, the circuit draws it redraws, and the
    /// index of its first draw.
    track_caustic: Option<(&'a Drawable, &'a [usize], usize)>,
    sections: Option<&'a DrawSections>,
    ghost: Option<&'a oag_render::ghost::Pipeline>,
    attachments: &'a motion::Attachments,
    drawables: Drawables<'a>,
}

impl<'a> Recorder<'a> {
    /// The recorder, drawing into `attachments`: a target of a size of its own.
    pub(super) fn into_attachments(self, attachments: &'a motion::Attachments) -> Self {
        Self {
            attachments,
            ..self
        }
    }

    /// Records `pass`'s scene pass into `encoder`, and returns what it drew.
    pub(super) fn record(
        &self,
        pass: &ViewPass,
        handles: &ViewHandles<'_>,
        encoder: &mut wgpu::CommandEncoder,
    ) -> SceneStats {
        // MSAA draws into its own multisampled attachment and resolves into
        // the target at the end of this one pass; everything else draws
        // straight into it, exactly as before this setting existed. See
        // `Scene::msaa_color`.
        let (attachment_view, resolve_target) = match self.attachments.msaa.as_ref() {
            Some(msaa_view) => (msaa_view, Some(handles.target)),
            None => (handles.target, None),
        };
        // A split-screen view after the first keeps what the earlier ones drew - see
        // `Scene::render_viewports`.
        let later = pass.layer == Layer::Next;
        let mut render = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("race"),
            color_attachments: &[
                Some(wgpu::RenderPassColorAttachment {
                    view: attachment_view,
                    depth_slice: None,
                    resolve_target,
                    ops: wgpu::Operations {
                        // Black rather than the near-black blue this used to clear
                        // to. The clear covers the whole attachment and the scene is
                        // then drawn into a sub-rectangle, so this colour is what
                        // `Aspect`'s bars are made of - and a bar has to read as a
                        // bar. The old value was 0.03/0.04/0.06, dark enough that
                        // losing it costs nothing inside the viewport either.
                        // Black, and **alpha zero**: alpha is the bloom's glow mask
                        // and a frame starts with nothing glowing.
                        // `wgpu::Color::BLACK` has `a: 1.0`, which would mask the
                        // entire frame in and bloom everything.
                        load: if later {
                            wgpu::LoadOp::Load
                        } else {
                            wgpu::LoadOp::Clear(wgpu::Color {
                                r: 0.0,
                                g: 0.0,
                                b: 0.0,
                                a: 0.0,
                            })
                        },
                        store: wgpu::StoreOp::Store,
                    },
                }),
                // The velocity target, cleared to zero - nothing moved where
                // nothing drew - and never resolved: under MSAA the blur's
                // prepare stage reads sample 0 instead, because averaging
                // velocity across a silhouette edge produces a vector that
                // describes neither surface. See `Scene::velocity`.
                Some(wgpu::RenderPassColorAttachment {
                    view: &self.attachments.velocity,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        // A later view of a split loads, as the colour does: the first view
                        // cleared the whole attachment and each view draws inside its own
                        // rectangle, so clearing again would wipe the views before it and
                        // leave the blur only the last view's motion.
                        load: if later {
                            wgpu::LoadOp::Load
                        } else {
                            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                        },
                        store: wgpu::StoreOp::Store,
                    },
                }),
            ],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.attachments.depth,
                depth_ops: Some(wgpu::Operations {
                    // Loaded by a later view of a split for the velocity's reason above.
                    load: if later {
                        wgpu::LoadOp::Load
                    } else {
                        wgpu::LoadOp::Clear(1.0)
                    },
                    // `Store`, not `Discard`: the motion blur's reconstruction
                    // weighs its taps by depth ordering after this pass
                    // closes, and a discarded attachment is undefined memory
                    // by then. This is also the depth half of
                    // `docs/overview/modern-features.md`'s FSR 3.1
                    // prerequisite table.
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            // The one pass whose cost falls with the render extent, and so the
            // one a resolution controller will be driven by - see
            // `oag_gpu::timing::PassTimer` and `Scene::render`'s own doc.
            // `None` on every path that is not the window's frame loop: a
            // capture measures nothing, because a capture has to be
            // reproducible rather than fast.
            timestamp_writes: handles.timestamps.clone(),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        oag_gpu::perfprobe::mark("pass-open");
        let (x, y, w, h) = pass.viewport;
        render.set_viewport(x, y, w, h, 0.0, 1.0);
        let block = pass.block;
        let mut stats = pass.stats;
        let drawables = &self.drawables;
        let spikes = |slot: u8, boost: bool| drawables.spikes(usize::from(slot), boost);
        for draw in &pass.draws.0 {
            match *draw {
                Draw::Mark(label) => oag_gpu::perfprobe::marks::mark(&mut render, label),
                Draw::Track => stats.add(self.draw_track(
                    &mut render,
                    pass,
                    handles,
                    BlendedList::after_craft(pass.blended_after_craft),
                )),
                Draw::TrackBlended => {
                    stats.add(self.draw_track(&mut render, pass, handles, BlendedList::Only));
                }
                Draw::Ribbon => self.draw_ribbons(&mut render, pass, handles),
                Draw::Culled(id) => {
                    if let Some(drawable) = drawables.get(id) {
                        stats.add(drawable.draw(
                            &mut render,
                            block,
                            None,
                            None,
                            None,
                            pass.frustum.as_ref(),
                        ));
                    }
                }
                Draw::Mesh(id) => {
                    if let Some(drawable) = drawables.get(id) {
                        stats.add(drawable.draw(&mut render, block, None, None, None, None));
                    }
                }
                Draw::Additive(id) => {
                    if let Some(drawable) = drawables.get(id) {
                        stats.add(drawable.draw_additive(&mut render, block));
                    }
                }
                Draw::Overlay(id) => {
                    if let Some(drawable) = drawables.get(id) {
                        stats.add(drawable.draw_overlay(&mut render, block));
                    }
                }
                Draw::Spikes { slot, boost } => {
                    for spike in spikes(slot, boost) {
                        stats.add(spike.draw(&mut render, block, None, None, None, None));
                    }
                }
                Draw::Shadow => handles.drawers.shadow.draw(&mut render, &pass.shadow_runs),
                Draw::Backdrop => {
                    if let (Some(stage), Some(drawn)) =
                        (&handles.drawers.mod_shaders, &pass.effects.mod_shaders)
                    {
                        stage.draw_backdrop(&mut render, drawn);
                    }
                }
                Draw::Depth(near, far) => render.set_viewport(x, y, w, h, near, far),
                Draw::Effects => self.draw_effects(&mut render, pass, handles, &mut stats),
            }
        }
        oag_gpu::perfprobe::marks::close(&mut render);
        stats
    }

    /// Draws the circuit's solid lists, the sky, the circuit's extra pass, then its
    /// blended list ([`TRACK_STAGES`]): the extra pass is tested against the circuit's
    /// depth, so it follows the solid lists, and it precedes the blended list because
    /// the original queues it at the mesh's list-A key (`0x45`/`0x4a`) and every list-B mesh after
    /// them (`0x4d`) - a tree drawn after it is not veiled by it.
    ///
    /// **The sky goes behind the solid circuit rather than first.** It writes
    /// no depth, so it used to be drawn first comparing `Always`, filling the
    /// whole viewport for the circuit to cover - every covered sample shaded
    /// for nothing, the full frame's worth: 5.1 ms of HD's 47 ms race pass at
    /// 3200x1800 on an integrated GPU, and the largest single span in Pulse's.
    /// Drawn here with its depth range pinned to the far plane, it compares
    /// `LessEqual` against the 1.0 the pass cleared to, so it lands on exactly
    /// the samples nothing solid has reached - the ones it was visible on
    /// before. The blended list still draws over it, as it always did, and
    /// nothing solid ever read the colour underneath it.
    ///
    /// Neither culling tier is offered it: a skybox is never outside the
    /// frustum and belongs to no visibility section, which is the behaviour
    /// ADR-0011 already assumes for it. Its draw calls are deliberately **not**
    /// added to the stats either: being exempt from both tiers, folding them in
    /// would shift the denominator ADR-0011's and the roadmap's PVS
    /// effectiveness figures are quoted against.
    fn draw_track(
        &self,
        render: &mut wgpu::RenderPass<'_>,
        pass: &ViewPass,
        handles: &ViewHandles<'_>,
        blended: BlendedList,
    ) -> SceneStats {
        let block = pass.block;
        let (set, chunks, frustum) = (
            pass.visible_set.as_ref(),
            pass.chunk_set.as_ref(),
            pass.frustum.as_ref(),
        );
        let mut stats = SceneStats::default();
        for stage in TRACK_STAGES {
            let is_blended = stage == TrackStage::Blended;
            match blended {
                BlendedList::Without if is_blended => continue,
                BlendedList::Only if !is_blended => continue,
                _ => {}
            }
            match stage {
                TrackStage::Solid => {
                    oag_gpu::perfprobe::marks::mark(render, "track solid");
                    let mut order = pass.opaque_order.take();
                    opaque_order(self.track, pass.eye, &mut order);
                    stats.add(self.track.draw_lists(
                        render,
                        block,
                        self.sections,
                        set,
                        chunks,
                        frustum,
                        Lists::Solid {
                            order: Some(&order),
                        },
                    ));
                    pass.opaque_order.set(order);
                }
                TrackStage::Sky => {
                    oag_gpu::perfprobe::marks::mark(render, "sky");
                    if let Some(sky) = self.sky {
                        let (x, y, w, h) = pass.viewport;
                        render.set_viewport(x, y, w, h, 1.0, 1.0);
                        let _ = sky.draw(render, block, None, None, None, None);
                        render.set_viewport(x, y, w, h, 0.0, 1.0);
                    }
                }
                TrackStage::Shine => {
                    oag_gpu::perfprobe::marks::mark(render, "track shine");
                    if let Some((shine, sources)) = self.track_shine {
                        let cull = TrackCull {
                            sections: self.sections,
                            set,
                            chunks,
                            frustum,
                        };
                        stats.add(shine.draw_track_shine(
                            render,
                            block,
                            self.track,
                            (sources, 0),
                            cull,
                        ));
                    }
                    if let Some((caustic, sources, first)) = self.track_caustic {
                        let cull = TrackCull {
                            sections: self.sections,
                            set,
                            chunks,
                            frustum,
                        };
                        stats.add(caustic.draw_track_shine(
                            render,
                            block,
                            self.track,
                            (sources, first),
                            cull,
                        ));
                    }
                }
                TrackStage::Blended => {
                    oag_gpu::perfprobe::marks::mark(render, "track blended");
                    let (drawer, drawn) = (&handles.drawers.exhaust, &pass.effects.exhaust);
                    let flare = |render: &mut wgpu::RenderPass<'_>, index: usize| {
                        drawer.draw_flare(render, *drawn, index);
                    };
                    stats.add(self.track.draw_lists(
                        render,
                        block,
                        self.sections,
                        set,
                        chunks,
                        frustum,
                        track_blended(
                            pass.depth_plane,
                            (!pass.flare_keys.is_empty()).then_some(Interleave {
                                keys: &pass.flare_keys,
                                draw: &flare,
                            }),
                            pass.foliage_depth,
                        ),
                    ));
                }
            }
        }
        stats
    }

    /// The craft's ribbons, alone: after the hulls, before the circuit's blended list.
    ///
    /// **The original queues every `Trail` at the constant key `0x4d000000`** - layer `0x4d`,
    /// depth zero - so it draws ahead of every list-B mesh (`0x4d` plus a depth that is never
    /// zero within 3,000 units), and the ribbon writes no depth. A translucent circuit mesh near
    /// the craft therefore paints over the ribbon where it passes its own depth test: on the race
    /// pair, one floor patch under the craft leaves the ribbon about a seventh of its colour. The
    /// flare is not part of this: it is keyed by its own depth and sits last. See
    /// `docs/ghidra/functions/psp-pulse-usa/exhaust.md`.
    fn draw_ribbons(
        &self,
        render: &mut wgpu::RenderPass<'_>,
        pass: &ViewPass,
        handles: &ViewHandles<'_>,
    ) {
        oag_gpu::perfprobe::marks::mark(render, "ribbons");
        handles
            .drawers
            .exhaust
            .draw(render, pass.effects.exhaust.trail_only());
    }

    /// The race pass's last stretch: the depth-tested, depth-unwritten effects that draw over
    /// everything solid. The order is load-bearing: the flare tests depth but does not write it,
    /// so the hull's depth has to already be in the buffer for the flare to be occluded by it,
    /// and sparks are the same kind of geometry.
    fn draw_effects(
        &self,
        render: &mut wgpu::RenderPass<'_>,
        pass: &ViewPass,
        handles: &ViewHandles<'_>,
        stats: &mut SceneStats,
    ) {
        let (drawn, drawers) = (&pass.effects, &handles.drawers);
        oag_gpu::perfprobe::marks::mark(render, "exhaust, sparks, clouds, ghost");
        // The ribbons already drew, ahead of the blended list ([`Self::draw_ribbons`]).
        let exhaust = if pass.ribbon_first {
            drawn.exhaust.without_trail()
        } else {
            drawn.exhaust
        };
        drawers.exhaust.draw(render, exhaust);
        for step in effect_steps() {
            match step {
                EffectStep::Particles => drawers.sparks.draw(render, drawn.sparks),
                EffectStep::Strip(strip) => {
                    let index = strip as usize;
                    if let (Some(beam), Some(drawn)) = (&drawers.beams[index], drawn.beams[index]) {
                        beam.draw(render, drawn);
                    }
                }
            }
        }
        if let (Some(stage), Some(drawn)) = (&drawers.mod_shaders, &drawn.mod_shaders) {
            stage.draw_surfaces(render, drawn);
        }
        if let (Some(clouds), Some(drawn)) = (&drawers.clouds, drawn.clouds) {
            clouds.draw(render, drawn);
        }
        drawers.weapon_quads.draw(render, drawn.weapon_quads);
        // The ghost, last of the world - see `oag_render::ghost`, "what is ours", for why last.
        if let (Some(pipeline), Some(ghost)) = (self.ghost, &pass.ghost)
            && let Some(ship) = self.drawables.ships.get(ghost.slot)
        {
            let hull = ship.ghost_hull(ghost.batches.clone());
            stats.draws_submitted += pipeline.draw(render, &hull, ghost.fade);
        }
        // The render queue's key `0x4f000000`, which the flash shares: after
        // every world layer, under the HUD.
        if let (Some(mist), Some(drawn)) = (&drawers.mist, drawn.mist) {
            mist.draw(render, drawn);
        }
        drawers.sparks.draw_flash(render, drawn.sparks);
        if let (Some(stage), Some(drawn)) = (&drawers.mod_shaders, &drawn.mod_shaders) {
            stage.draw_fill(render, drawn);
        }
    }
}

/// What [`Scene::draw_track`] runs, in this order.
///
/// The order is the original's queue order and a test holds it
/// (`tests/track_stages.rs`): the `0x2000` extra pass is queued at the mesh's list-A key
/// (`0x45`/`0x4a`) and every list-B mesh is `0x4d`, so the shine is drawn
/// before the blended list, never after it.
/// Which of the circuit's stages [`Recorder::draw_track`] draws: the whole circuit, all but the
/// blended list, or the blended list alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlendedList {
    With,
    Without,
    Only,
}

impl BlendedList {
    /// What the circuit's own draw takes: where the blended list is a draw of its own, after the
    /// pads and the hulls, the circuit leaves it out.
    pub(crate) const fn after_craft(blended_after_craft: bool) -> Self {
        if blended_after_craft {
            Self::Without
        } else {
            Self::With
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TrackStage {
    Solid,
    Sky,
    Shine,
    Blended,
}

/// [`TrackStage`] in draw order.
pub(crate) const TRACK_STAGES: [TrackStage; 4] = [
    TrackStage::Solid,
    TrackStage::Sky,
    TrackStage::Shine,
    TrackStage::Blended,
];

/// The circuit's blended list for a view whose `depth_plane` is the fourth row of its
/// view-projection matrix: list-B meshes far to near by view depth
/// ([`oag_mesh::mesh::Model::blended_order`]), with `between` drawn among them by queue key.
pub(crate) fn track_blended<'a>(
    depth_plane: [f32; 4],
    between: Option<Interleave<'a>>,
    foliage_depth: bool,
) -> Lists<'a> {
    Lists::Blended {
        depth_plane: Some(depth_plane),
        between,
        foliage_depth,
    }
}

/// The order HD's depth prepass lays the circuit's opaque depth down in: each batch by the
/// distance from `eye` to the nearest point of its bounding sphere, nearest first, as
/// `(key, index)` pairs into [`Drawable::opaque_draws`], so the depth test rejects what is
/// behind as early as it can. See `mesh_render::Prepass`.
///
/// **Only the prepass reads it, and that is why it moves no pixel.** The depth `Less` leaves
/// is the nearest surface whatever order it arrives in.
/// Sorting the shading itself was slower to land: 44.1 -> 37.4 ms at 3200x1800 on an
/// integrated GPU, at the cost of 1 to 419 pixels a capture where coplanar ties resolved to the
/// nearer batch. The prepass took that to 32.4 ms with the original's picture back; the shading
/// that follows keeps the model's own order. Equal keys keep the model's order: the index breaks
/// the tie, which is what a stable sort would do, without the scratch buffer it allocates. Per
/// view, from its own eye, while the view records, into `order`, emptied first.
fn opaque_order(track: &Drawable, eye: Vec3, order: &mut Vec<(f32, u32)>) {
    order.clear();
    order.extend(track.opaque_draws().iter().zip(0u32..).map(|(draw, i)| {
        let centre = Vec3::from_array(draw.bounds.centre);
        (centre.distance(eye) - draw.bounds.radius, i)
    }));
    nearest_first(order);
}

/// Sorts `(key, index)` pairs by key, ties by index.
fn nearest_first(order: &mut [(f32, u32)]) {
    order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
}

// A view's recording reads only these, from a thread of its own (`Scene::render_slots`). wgpu's
// browser objects are not `Send`, and the web records its views on the page's thread.
#[cfg(not(target_arch = "wasm32"))]
const _: () = {
    const fn shared<T: Sync>() {}
    const fn sent<T: Send>() {}
    shared::<Recorder<'_>>();
    sent::<ViewPass>();
    sent::<ViewHandles<'_>>();
};

#[cfg(test)]
mod tests {
    use super::*;

    /// The original queues every `Trail` at the constant key `0x4d000000`, ahead of every
    /// list-B mesh, which then paints over it where it passes its own depth test (the ribbon
    /// writes no depth). The ribbons must be recorded before the circuit's blended list, and the
    /// circuit's own draw must leave that list out, or it draws twice and over the ribbon.
    /// Equal distances keep the model's order, as the stable sort this replaced did.
    #[test]
    fn the_prepass_order_breaks_ties_by_model_order() {
        let keys = [2.0, -1.0, 2.0, 0.5, -1.0, 2.0, 0.5, 0.0];
        let mut stable: Vec<(f32, u32)> = keys.iter().copied().zip(0u32..).collect();
        stable.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut order: Vec<(f32, u32)> = keys.iter().copied().zip(0u32..).collect();
        nearest_first(&mut order);
        assert_eq!(order, stable);
    }

    #[test]
    fn the_ribbons_are_drawn_before_the_blended_list() {
        let mut list = DrawList(Vec::new());
        list.blended_after_craft(true, true);
        assert!(matches!(
            list.0.as_slice(),
            [Draw::Ribbon, Draw::TrackBlended]
        ));
        assert_eq!(BlendedList::after_craft(true), BlendedList::Without);
    }

    /// `trail_order = over-floors` places the ribbons and nothing else: the blended list is
    /// still a draw of its own after the pads and the hulls (a tree writes no depth, so a pad
    /// drawn after it would show through), and no ribbon draw is recorded ahead of it.
    #[test]
    fn over_floors_keeps_the_blended_list_after_the_craft() {
        let mut list = DrawList(Vec::new());
        list.blended_after_craft(false, true);
        assert!(matches!(list.0.as_slice(), [Draw::TrackBlended]));
        assert_eq!(BlendedList::after_craft(true), BlendedList::Without);
    }

    /// HD's tube keeps the old order, its queue key unread: the circuit draws whole and no extra
    /// draw is pushed.
    #[test]
    fn without_a_psp_ribbon_the_circuit_draws_whole() {
        let mut list = DrawList(Vec::new());
        list.blended_after_craft(false, false);
        assert!(list.0.is_empty());
        assert_eq!(BlendedList::after_craft(false), BlendedList::With);
    }

    /// HD's ring draws its `RibbonEffects` strips (the Rocket smoke and the wingtip contrails,
    /// alpha-over triangle strips) before every particle quad of the frame, so the Rocket blast and
    /// its screen wash cover the smoke; the Missile's pools go with them in the same call. The
    /// Leach beam, the magstrip wake and the Leach strip keep their place after the particles.
    #[test]
    fn the_ribbon_effects_strips_draw_before_the_particles() {
        let steps: Vec<EffectStep> = effect_steps().collect();
        let at = |step| {
            steps
                .iter()
                .position(|s| *s == step)
                .expect("every step once")
        };
        let particles = at(EffectStep::Particles);
        for strip in [
            Strip::MissileRibbons,
            Strip::MissileStreaks,
            Strip::Wingtip,
            Strip::RocketSmoke,
        ] {
            assert!(at(EffectStep::Strip(strip)) < particles, "{strip:?}");
        }
        for strip in [
            Strip::LeachBeam,
            Strip::MagstripContact,
            Strip::MagstripArcs,
            Strip::LeachRibbon,
            Strip::LeachLaunch,
        ] {
            assert!(at(EffectStep::Strip(strip)) > particles, "{strip:?}");
        }
        assert_eq!(steps.len(), BEAMS + 1);
        for (index, strip) in Strip::ALL.into_iter().enumerate() {
            assert_eq!(
                strip as usize, index,
                "the beams array is indexed by the strip"
            );
        }
    }
}
