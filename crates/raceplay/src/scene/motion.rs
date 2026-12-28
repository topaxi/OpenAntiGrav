//! [`MotionState`]: the previous tick's matrices, and the velocity
//! attachment they give meaning to.
//!
//! Split out of `frame.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change.

use super::super::*;

/// The previous drawn frame's camera and model matrices - what every
/// drawable's `prev_mvp` is measured against, and therefore what the velocity
/// buffer means.
///
/// Keyed by the simulation tick **and** the draw alpha the frame was drawn
/// at (`docs/rendering/motion-blur.md`). A frame that draws a tick exactly -
/// every capture, a paused race, the warmup - has alpha `1.0`, so for those
/// the key is the tick alone: repeats of one tick keep measuring the same
/// one-tick travel instead of reading as zero motion and pulsing the blur
/// off, which is why this was tick-keyed before the window drew between ticks.
/// The window now draws each frame at its own alpha (`crate::between_ticks`),
/// so every frame is a new pose and promotes: the velocity is the travel
/// across the real frame delta, and the shutter a fraction of it. A camera or
/// craft that genuinely holds still simply snapshots equal matrices - zero
/// velocity with no special case.
#[derive(Debug, Clone)]
pub(super) struct MotionState {
    key: FrameKey,
    /// [`crate::RaceView::camera_cuts`] as of the last promotion: a change is a cut, and the blur must not
    /// read the jump as motion.
    cuts: u32,
    /// [`Race::viewer_restores`] as of the last promotion: a change is a seek, where every
    /// pose jumped, so nothing measures against the frame before it.
    restores: u32,
    prev: Snapshot,
    cur: Snapshot,
}

/// How many windows keep a history: a multi-window race's windows, the most `--windows` allows.
pub(super) const MAX_HISTORIES: usize = 8;

/// How many histories a scene holds: the windows', one per seat of a split (so a view of a split,
/// or of a window cut into several, has a camera history of its own that no window's can alias),
/// the right stereo eye's, one per seat for a split's right eye, and the secondary view's.
pub(super) const HISTORY_COUNT: usize = 3 * MAX_HISTORIES + 2;

/// The right stereo eye's history; the left eye's is the picture's own, window 0's
/// (ADR-0129 decision 2: each eye keeps its own, as each split seat does).
pub(super) const RIGHT_EYE_HISTORY: usize = 2 * MAX_HISTORIES;

/// The secondary view's history: it never reads one, and no seat's may take its writes.
pub(super) const PORTAL_HISTORY: usize = HISTORY_COUNT - 1;

/// The history of the split-screen view that follows `slot` as `eye` draws it (mono and the
/// left eye share one): seats are unique across a race, so the views of one window and the views
/// of a plain split never share one, and neither do two seats or two eyes.
pub(super) fn split_history(slot: usize, eye: Option<oag_mesh::stereo::Side>) -> usize {
    let seat = slot.min(MAX_HISTORIES - 1);
    match eye {
        Some(oag_mesh::stereo::Side::Right) => RIGHT_EYE_HISTORY + 1 + seat,
        Some(oag_mesh::stereo::Side::Left) | None => MAX_HISTORIES + seat,
    }
}

/// One camera's frame-to-frame state, the fields [`Scene::history`] picks one set of.
#[derive(Debug, Default)]
pub(super) struct History {
    /// The previous tick's matrices. `RefCell` for the reason [`Scene::exhaust`] is:
    /// promoting a tick's snapshot is per-frame state `render`'s `&self` has to move.
    pub(super) motion: std::cell::RefCell<Option<MotionState>>,
    /// The camera-jitter phase: frames, not ticks. See [`Scene::jittered`].
    pub(super) frame_index: std::cell::Cell<u32>,
    /// What the last [`Scene::render`] drew with, for a temporal upscaler that runs
    /// *after* it and cannot see any of it.
    ///
    /// **Recorded rather than recomputed.** The jitter offset, the sequence length and
    /// the camera are all decided inside `render` - the offset from a counter this scene
    /// owns, the camera from the tick's own speed-widened field of view - and a caller
    /// re-deriving them would be a second answer to the same question, wrong in exactly
    /// the way that produces a plausible picture. `None` until the first frame.
    pub(super) last_frame: std::cell::Cell<Option<TemporalFrame>>,
    /// The camera view and player respawn count as of the last recorded frame, for
    /// detecting a camera cut mid-race - see [`CutWatch`].
    pub(super) cut_watch: std::cell::Cell<CutWatch>,
    /// The lens's own screen motion (the impact shake and the field of view) as of the last
    /// [`Scene::render`] on this history, which the blur takes out of its velocities
    /// ([`Race::lens_screen_motion`]). Kept here because a split's blur runs after every view
    /// is drawn, from this view's own value.
    pub(super) blur_lens: std::cell::Cell<Mat4>,
    /// This view's sun flare for the frame being drawn, placed in `prepare_view` and drawn
    /// in `finish_view` ([`Scene::encode_lens_flare`]); `None` draws nothing.
    pub(super) lens_flare: std::cell::Cell<Option<oag_fx::lens_flare::Placement>>,
    /// This view's 2048-lineage sun flare, placed and drawn as [`Self::lens_flare`] is
    /// ([`Scene::encode_sun_flare`]).
    pub(super) sun_flare: std::cell::RefCell<Option<oag_fx::sun_flare::Placement>>,
    /// This view's wakes, placed and drawn the same way ([`Scene::encode_wakes`]).
    pub(super) wakes: std::cell::RefCell<Option<oag_fx::exhaust::wake::Placement>>,
    /// This view's particles of a track file's own effects, placed and drawn the same way
    /// ([`Scene::encode_bursts`]).
    pub(super) bursts: std::cell::RefCell<Option<oag_fx_render::psys::soft::Placement>>,
    /// This view's shockwave rings and their projection, placed the same way and drawn by 2048's
    /// post chain ([`Scene::hand_shockwaves`]).
    pub(super) shockwaves: std::cell::RefCell<Option<(Vec<oag_post::wo_composite::Ring>, Mat4)>>,
}

impl History {
    /// Brings the right stereo eye's history into step with `left`'s before either eye draws.
    /// The left one also counts the mono frames the right one never saw (a load's warm-up, the
    /// race before 3D was switched on), so without this the eyes walk the jitter sequence apart
    /// and the right eye's first velocities measure against itself while the left's measure the
    /// travel since that frame, which a temporal upscaler carries on from then
    /// (`docs/rendering/stereo.md`, "Wired"). An eye that drew the frame the left one last
    /// drew keeps its own matrices, which are its own camera's.
    pub(super) fn join(&self, left: &Self) {
        self.frame_index.set(left.frame_index.get());
        let theirs = left.motion.borrow();
        let mine = self.motion.borrow().as_ref().map(|state| state.key);
        if mine != theirs.as_ref().map(|state| state.key) {
            self.motion.borrow_mut().clone_from(&theirs);
        }
    }

    /// Forgets the camera: the next frame measures against itself, starts the jitter sequence
    /// again (so its record says reset and a temporal upscaler drops its history) and has no
    /// record before it. What a split seat that missed a frame gets.
    pub(super) fn forget(&self) {
        self.motion.borrow_mut().take();
        self.frame_index.set(0);
        self.last_frame.set(None);
    }
}

/// One tick's worth of the matrices anything draws with.
#[derive(Clone, Debug)]
pub(super) struct Snapshot {
    pub(super) view_projection: Mat4,
    /// The unjittered projection alone, whose field of view the boost kick and
    /// the speed widen move from tick to tick - for the blur to take that zoom
    /// out of its velocities. See [`Race::lens_screen_motion`].
    pub(super) projection: Mat4,
    /// The impact shake as a view-space rotation that tick - identity with
    /// none - for the blur to take out of its velocities, the same way.
    pub(super) shake: Mat4,
    /// The camera's translation alone, for the sky's own `prev_mvp` - see
    /// the sky write in [`Scene::render`].
    pub(super) camera_translation: Mat4,
    ships: Vec<Mat4>,
    pub(super) rockets: Vec<Mat4>,
    /// A live Plasma bolt's own head, same terms - HD only, empty on every
    /// other source. See `Loaded::plasma_ball_model`.
    pub(super) plasma_balls: Vec<Mat4>,
    /// A live Shuriken blade's own, same terms.
    pub(super) shurikens: Vec<Mat4>,
    /// A live Missile's heads, same terms.
    pub(super) missile_heads: Vec<Mat4>,
    /// The Mine's own, same terms as [`Self::rockets`].
    pub(super) mines: Vec<Mat4>,
    /// A laid Detonator mine's spikes at their own size, the pose the spikes pool is measured against.
    pub(super) mine_spikes: Vec<Mat4>,
    /// The Bomb's own, same terms.
    pub(super) bombs: Vec<Mat4>,
    /// The Cannon round's own, same terms.
    pub(super) cannon_rounds: Vec<Mat4>,
}

impl Snapshot {
    fn take(
        race: &Race,
        cannon: &CannonDraw,
        projection: Mat4,
        view_projection: Mat4,
        drawn: usize,
    ) -> Self {
        Self {
            view_projection,
            projection,
            shake: race.view_shake_rotation(),
            camera_translation: Mat4::from_translation(race.view.camera_position(&race.core)),
            ships: (0..drawn)
                .map(|slot| race.view.ship_model_matrix_of(&race.core, slot))
                .collect(),
            rockets: race.rocket_model_matrices(),
            plasma_balls: race.plasma_ball_model_matrices(),
            shurikens: race.shuriken_model_matrices(),
            missile_heads: race.missile_head_model_matrices(),
            mines: race.mine_model_matrices(),
            mine_spikes: race.mine_spike_matrices(),
            bombs: race.bomb_model_matrices(),
            // Detonator rounds move too fast and die too often for a slot-indexed previous
            // pose; they take none.
            cannon_rounds: if race.view.detonator_rounds_as_cannon {
                Vec::new()
            } else {
                race.cannon_model_matrices(cannon)
            },
        }
    }

    /// The slot's previous model matrix, or its current one when the
    /// previous tick had no entry for it - zero object velocity, never a
    /// smear from stale or missing state.
    pub(super) fn ship(&self, slot: usize, race: &Race) -> Mat4 {
        self.ships
            .get(slot)
            .copied()
            .unwrap_or_else(|| race.view.ship_model_matrix_of(&race.core, slot))
    }
}

/// What a frame's poses are a function of: [`Race::motion_tick`] and the bits
/// of [`crate::RaceView::draw_alpha`]. Two frames with the same key draw the same poses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FrameKey {
    tick: u64,
    alpha: u32,
}

impl FrameKey {
    fn of(race: &Race) -> Self {
        Self {
            tick: race.motion_tick(),
            alpha: race.view.draw_alpha().to_bits(),
        }
    }
}

impl MotionState {
    /// Folds this frame in and returns the snapshot to measure against, borrowed from the
    /// state rather than copied: hold it no longer than the frame that reads it.
    pub(super) fn advance<'c>(
        cell: &'c std::cell::RefCell<Option<Self>>,
        race: &Race,
        cannon: &CannonDraw,
        projection: Mat4,
        view_projection: Mat4,
        drawn: usize,
    ) -> std::cell::Ref<'c, Snapshot> {
        Self::fold(cell, race, cannon, projection, view_projection, drawn);
        std::cell::Ref::map(cell.borrow(), |state| {
            &state.as_ref().expect("`fold` leaves a state").prev
        })
    }

    fn fold(
        cell: &std::cell::RefCell<Option<Self>>,
        race: &Race,
        cannon: &CannonDraw,
        projection: Mat4,
        view_projection: Mat4,
        drawn: usize,
    ) {
        let mut state = cell.borrow_mut();
        match state.as_mut() {
            // A scene's first frame measures against itself: zero velocity,
            // not a smear from an uninitialised matrix.
            None => {
                let now = Snapshot::take(race, cannon, projection, view_projection, drawn);
                *state = Some(Self {
                    key: FrameKey::of(race),
                    cuts: race.viewed_camera_cuts(),
                    restores: race.viewer_restores(),
                    prev: now.clone(),
                    cur: now,
                });
            }
            Some(state) if state.key != FrameKey::of(race) => {
                let now = Snapshot::take(race, cannon, projection, view_projection, drawn);
                state.prev = std::mem::replace(&mut state.cur, now);
                state.key = FrameKey::of(race);
                // **A cut is not motion.** On the tick the picture jumps to another shot - a
                // flyby cut, the flyby ending, the destroy or spectator camera, a respawn - the
                // camera's "previous" is taken from the new shot, so the blur measures no camera
                // travel across it. The craft and the projectiles keep their own previous
                // matrices: they did move.
                let cuts = race.viewed_camera_cuts();
                // **A seek is not motion either**, for anything: the viewer put the whole race
                // at another tick, so the frame it lands on measures against itself and the
                // next one blurs as the race does.
                let restores = race.viewer_restores();
                if restores != state.restores {
                    state.restores = restores;
                    state.cuts = cuts;
                    state.prev = state.cur.clone();
                } else if cuts != state.cuts {
                    state.cuts = cuts;
                    state.prev.view_projection = state.cur.view_projection;
                    state.prev.projection = state.cur.projection;
                    state.prev.shake = state.cur.shake;
                    state.prev.camera_translation = state.cur.camera_translation;
                }
            }
            // The same tick re-rendered at the same alpha - a capture's
            // bench repeat, a paused race above 60 Hz - keeps measuring
            // against the same previous pose.
            Some(_) => {}
        }
    }
}

/// The race pass's three attachment views, rebuilt with the textures behind
/// them and not before. See [`Scene::attachment_views`].
#[derive(Debug)]
pub(super) struct Attachments {
    pub(super) depth: wgpu::TextureView,
    pub(super) velocity: wgpu::TextureView,
    /// `None` at sample count 1, matching [`Scene::msaa_color`].
    pub(super) msaa: Option<wgpu::TextureView>,
    /// The stored twin of a transient [`Self::msaa`], for a split screen, whose
    /// later views load what the earlier ones drew. Made on the first split.
    kept: std::sync::OnceLock<wgpu::TextureView>,
    /// What [`Self::msaa`] was made from, when it is transient.
    transient: Option<wgpu::Texture>,
}

impl Attachments {
    pub(super) fn new(
        depth: &wgpu::Texture,
        velocity: &wgpu::Texture,
        msaa: Option<&wgpu::Texture>,
    ) -> Self {
        Self {
            depth: depth.create_view(&Default::default()),
            velocity: velocity.create_view(&Default::default()),
            msaa: msaa.map(|texture| texture.create_view(&Default::default())),
            kept: std::sync::OnceLock::new(),
            transient: msaa
                .filter(|texture| {
                    texture
                        .usage()
                        .contains(wgpu::TextureUsages::TRANSIENT_ATTACHMENT)
                })
                .cloned(),
        }
    }

    /// Makes the stored twin of a transient MSAA target, before a split records.
    pub(super) fn keep_msaa(&self, device: &wgpu::Device) {
        let Some(texture) = &self.transient else {
            return;
        };
        self.kept.get_or_init(|| {
            super::frame::msaa_color_texture(
                device,
                texture.format(),
                (texture.width(), texture.height()),
                texture.sample_count(),
                false,
            )
            .expect("a transient target is multisampled")
            .create_view(&Default::default())
        });
    }

    /// The multisampled view a scene pass draws into: for a split, one whose
    /// samples a later view can load.
    pub(super) fn msaa_for(&self, split: bool) -> Option<&wgpu::TextureView> {
        let msaa = self.msaa.as_ref()?;
        Some(match self.kept.get() {
            Some(kept) if split => kept,
            _ => msaa,
        })
    }
}

/// What a multisampled colour pass does with its samples: it resolves them or it
/// stores them, never both, because a Mali-G78 draws such a pass black
/// (`docs/rendering/msaa-store.md`). Every view but the last of a split stores;
/// the last, and a whole picture, resolves.
pub(super) fn msaa_ops<T>(resolves: bool, target: T) -> (Option<T>, wgpu::StoreOp) {
    if resolves {
        (Some(target), wgpu::StoreOp::Discard)
    } else {
        (None, wgpu::StoreOp::Store)
    }
}

/// The scene's velocity attachment - see `Scene::velocity`.
pub(super) fn velocity_texture(
    device: &wgpu::Device,
    size: (u32, u32),
    sample_count: u32,
) -> wgpu::Texture {
    crate::gpu_texture::texture_2d(
        device,
        "race velocity",
        (size.0.max(1), size.1.max(1)),
        sample_count,
        oag_gpu::formats::VELOCITY_FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | readable_in_tests(),
    )
}

/// `COPY_SRC` in this crate's own tests, which read the velocity and depth attachments back;
/// nothing in a build that is not a test.
pub(super) const fn readable_in_tests() -> wgpu::TextureUsages {
    if cfg!(test) {
        wgpu::TextureUsages::COPY_SRC
    } else {
        wgpu::TextureUsages::empty()
    }
}

/// Detects a camera cut mid-race: a view change or the player's own respawn,
/// either of which hands the next frame's resolve a history of a different
/// shot than the one it is about to draw - see
/// [docs/rendering/fsr3.md](../../../../../docs/rendering/fsr3.md#the-game-decides-when-a-reset-happens-not-the-port).
///
/// `None` before the first observation, so the sequence's opening frame reads
/// as a cut for free rather than needing a second initial-state rule kept in
/// sync with [`Scene::record_frame`]'s own `phase == 0`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct CutWatch {
    last: Option<(oag_display::display::CameraView, u32)>,
}

impl CutWatch {
    /// Whether `view`/`respawns` describe a different shot than the last
    /// observation, and records this one as the new baseline either way -
    /// so a caller that never checks the result still keeps the watch
    /// current for the frame after.
    ///
    /// **The player's own respawn count, not the field's** - [`RaceSim::respawns`]
    /// rather than `respawns_of` - because the camera being watched is the
    /// player's, and only the player's respawn moves it: an opponent
    /// recovering elsewhere on the circuit is not a cut in *this* shot, the
    /// same distinction `race/tests/respawn.rs`'s
    /// `a_respawn_in_flight_makes_everything_visible` draws for the PVS.
    ///
    /// [`RaceSim::respawns`]: crate::RaceSim::respawns
    pub(super) fn observe(
        &mut self,
        view: oag_display::display::CameraView,
        respawns: u32,
    ) -> bool {
        let cut = self.last != Some((view, respawns));
        self.last = Some((view, respawns));
        cut
    }
}

#[cfg(test)]
mod cut_watch_tests {
    use super::CutWatch;
    use oag_display::display::CameraView;

    #[test]
    fn the_first_observation_is_always_a_cut() {
        assert!(CutWatch::default().observe(CameraView::Far, 0));
    }

    #[test]
    fn the_same_view_and_respawn_count_twice_is_not_a_cut() {
        let mut watch = CutWatch::default();
        assert!(watch.observe(CameraView::Far, 0));
        assert!(!watch.observe(CameraView::Far, 0));
        assert!(!watch.observe(CameraView::Far, 0));
    }

    #[test]
    fn a_view_change_is_a_cut() {
        let mut watch = CutWatch::default();
        assert!(watch.observe(CameraView::Far, 0));
        assert!(watch.observe(CameraView::Close, 0));
        assert!(!watch.observe(CameraView::Close, 0));
    }

    #[test]
    fn a_player_respawn_is_a_cut() {
        let mut watch = CutWatch::default();
        assert!(watch.observe(CameraView::Internal, 3));
        assert!(watch.observe(CameraView::Internal, 4));
        assert!(!watch.observe(CameraView::Internal, 4));
    }
}

impl super::Scene {
    /// The history the draw in progress reads and writes ([`Scene::history`]'s field).
    pub(super) fn history(&self) -> &History {
        &self.histories[self.history.get().min(HISTORY_COUNT - 1)]
    }

    /// Seat `slot`'s history, of the stereo eye being drawn.
    pub(super) fn seat_history(&self, slot: usize) -> &History {
        &self.histories[split_history(slot, self.stereo_eye.get())]
    }

    /// Records what this frame is being drawn with, for the upscaler that
    /// resolves it afterwards and can derive none of it.
    ///
    /// **Called before [`super::Scene::jittered`] applies the offset**, and
    /// with the *unjittered* projection: the camera FSR 3.1 wants is the one
    /// the scene was framed by, and the offset it wants is a number rather than
    /// a matrix it would have to factor back out.
    ///
    /// `camera_from_projection` recovers the three values from the matrix
    /// rather than re-deriving them - the projection is the tick's own
    /// speed-widened field of view, and computing that twice would be a second
    /// answer to the same question. Its one lossy term, `far`, is not one the
    /// depth transform is sensitive to; see its own documentation.
    ///
    /// `view` and `respawns` are the race's own [`oag_display::display::CameraView`]
    /// and [`crate::RaceSim::respawns`] this frame - passed rather than
    /// read off a `&Race` here, because [`CutWatch`] is the only thing that
    /// needs them and a parameter is cheaper to keep honest than a second
    /// borrow this function would otherwise take just to read two getters.
    pub(super) fn record_frame(
        &self,
        phases: Option<u32>,
        projection: Mat4,
        view: oag_display::display::CameraView,
        respawns: u32,
    ) {
        let history = self.history();
        let phase = history.frame_index.get();
        let mut watch = history.cut_watch.get();
        let cut = watch.observe(view, respawns);
        history.cut_watch.set(watch);
        history
            .last_frame
            .set(phases.map(|phase_count| TemporalFrame {
                camera: oag_post::fsr3::camera_from_projection(projection),
                jitter: oag_post::jitter::offset_pixels(phase, phase_count),
                phase_count,
                // The sequence's first frame has nothing behind it, and a camera
                // cut mid-race - a view change or the player's own respawn - hands
                // the resolve a history of a different shot, so both throw it away
                // the same way. See `CutWatch`.
                reset: phase == 0 || cut,
            }));
    }

    /// The depth and velocity attachments, and what the last frame was drawn
    /// with - everything a temporal upscaler needs and cannot derive.
    ///
    /// `None` before the first [`Scene::render`], which is the same frame on
    /// which there would be no history anyway.
    ///
    /// `window` is whose frame: 0 for a race that is not dealt across windows, and for window 1.
    /// **A window whose picture is several views (a split) answers one frame per view**, each
    /// its seat's record and its rectangle of the scene target, so the upscaler resolves each
    /// view with a chain of its own (`oag_present::upscale`'s `views`); `None` when any view
    /// has no record yet.
    #[must_use]
    pub fn temporal(&self, window: usize) -> Option<oag_present::upscale::Temporal<'_>> {
        let window = window.min(MAX_HISTORIES - 1);
        let views = self.split_views.borrow();
        let frames = match views.get(window).filter(|views| !views.is_empty()) {
            Some(views) => views
                .iter()
                .map(|&(slot, rect)| {
                    self.seat_history(slot)
                        .last_frame
                        .get()
                        .map(|frame| frame.for_view(Some((slot, rect))))
                })
                .collect::<Option<Vec<_>>>()?,
            None => vec![self.histories[window].last_frame.get()?.for_view(None)],
        };
        Some(oag_present::upscale::Temporal {
            depth: &self.attachment_views.depth,
            velocity: &self.attachment_views.velocity,
            sample_count: self.msaa.samples(),
            frames,
        })
    }

    /// [`Self::temporal`] for the picture being drawn now, whose history is [`Self::history`]:
    /// a stereo eye's, inside its draw. `None` when that history has no record.
    pub(super) fn temporal_of_history(&self) -> Option<oag_present::upscale::Temporal<'_>> {
        Some(oag_present::upscale::Temporal {
            depth: &self.attachment_views.depth,
            velocity: &self.attachment_views.velocity,
            sample_count: self.msaa.samples(),
            frames: vec![self.history().last_frame.get()?.for_view(None)],
        })
    }

    /// Notes which views window `window` drew this frame, in view order (empty for a picture of
    /// its own), for [`Self::temporal`].
    pub(super) fn note_split_views(&self, window: usize, views: &[SplitView]) {
        let mut noted = self.split_views.borrow_mut();
        let window = window.min(MAX_HISTORIES - 1);
        if noted.len() <= window {
            noted.resize_with(window + 1, Vec::new);
        }
        noted[window].clear();
        noted[window].extend_from_slice(views);
    }

    /// How many samples this scene's attachments carry.
    ///
    /// **What the scene was built with, not what the setting says.** MSAA's
    /// sample count is baked into every pipeline at `Scene::new`, so the row
    /// and the scene disagree for a whole race after a player moves it - which
    /// is what that row's `restart_required` note exists for, and which would
    /// otherwise hand a temporal upscaler a bind group of the wrong shape.
    #[must_use]
    pub fn sample_count(&self) -> u32 {
        self.msaa.samples()
    }
}

impl TemporalFrame {
    /// The upscaler's view of this record: the whole picture, or the view `(seat, rect)`.
    fn for_view(
        self,
        view: Option<(usize, (u32, u32, u32, u32))>,
    ) -> oag_present::upscale::ViewFrame {
        oag_present::upscale::ViewFrame {
            view,
            camera: self.camera,
            jitter: self.jitter,
            phase_count: self.phase_count,
            reset: self.reset,
        }
    }
}

/// One view of a split as the upscaler is told of it: the seat it follows and its rectangle of
/// the scene target, `x, y, width, height` in pixels.
pub(super) type SplitView = (usize, (u32, u32, u32, u32));

/// What one frame was drawn with, for the upscaler that resolves it.
///
/// `Copy` and four numbers, so [`Scene`] can hold it in a `Cell` beside the
/// frame counter it is derived from.
#[derive(Debug, Clone, Copy)]
pub struct TemporalFrame {
    /// The camera, in the terms FSR 3.1 asks for.
    pub camera: oag_post::fsr3::Camera,
    /// The sub-pixel offset this frame was actually drawn with, in pixels.
    pub jitter: (f32, f32),
    /// The jitter sequence's length.
    pub phase_count: u32,
    /// Whether this was the first frame of the sequence, and so has no history
    /// behind it.
    pub reset: bool,
}

impl super::Scene {
    /// Applies this frame's camera jitter, or nothing when it is off.
    ///
    /// **Here rather than inline in `Scene::render` because the ordering is the
    /// decision** ([ADR-0039](../../../../docs/architecture/adr/0039-camera-jitter-post-multiplies-onto-the-view-projection.md)),
    /// and a named call is harder to move by accident than four lines of matrix
    /// arithmetic. It must be called *after* the frustum is built and after
    /// [`MotionState::advance`] has stored the tick's snapshot, so that neither
    /// culling nor the previous-tick matrix a future frame measures against ever
    /// sees a sub-pixel wobble.
    ///
    /// Both matrices take the **same** phase, which is what cancels the offset out
    /// of the velocity target - `oag_post::jitter`'s own tests carry that claim.
    /// The counter advances whether or not jitter is on, so turning it on does not
    /// restart the sequence.
    ///
    /// Returned as a pair for the caller to shadow its own bindings with: the
    /// dozen use sites downstream then pick the jittered matrices up without one
    /// of them being missed, and a miss would be wrong only with jitter on.
    ///
    /// `phases` is `None` for off, and otherwise the sequence length - which is
    /// a property of whatever is *resolving* these frames, not of the camera.
    /// A temporal upscaler wants more phases the further it is magnifying
    /// ([`oag_post::jitter::phases`]); nothing at all wants
    /// [`oag_post::jitter::DEFAULT_PHASES`].
    pub(super) fn jittered(
        &self,
        phases: Option<u32>,
        viewport: (f32, f32, f32, f32),
        view_projection: Mat4,
        prev_vp: Mat4,
    ) -> (Mat4, Mat4) {
        let history = self.history();
        let frame = history.frame_index.get();
        history.frame_index.set(frame.wrapping_add(1));
        let Some(phases) = phases else {
            return (view_projection, prev_vp);
        };
        let jitter = oag_post::jitter::matrix(frame, phases, (viewport.2, viewport.3));
        (jitter * view_projection, jitter * prev_vp)
    }
}

impl super::Scene {
    /// The blur's gather resolution from the next frame on. Called before
    /// every draw rather than once, so the menu row applies live, the way
    /// `Race::set_texture_detail` does.
    pub fn set_blur_resolution(&self, resolution: oag_display::display::BlurResolution) {
        self.blur_half
            .set(resolution == oag_display::display::BlurResolution::Half);
    }

    /// The share of the full width the next frames' viewport keeps when the host will stretch
    /// it back out: the projection is built for the full width, so the picture is squeezed
    /// rather than cropped. `1.0` when the viewport is shown at its own shape.
    pub fn set_squeeze(&self, squeeze: f32) {
        self.squeeze.set(if squeeze > 0.0 { squeeze } else { 1.0 });
    }

    /// The projection the last [`Scene::render`] folded into this view's history.
    #[cfg(test)]
    pub(crate) fn drawn_projection(&self) -> Option<Mat4> {
        let motion = self.history().motion.borrow();
        motion.as_ref().map(|state| state.cur.projection)
    }

    /// The camera aspect a viewport of `width` by `height` pixels is drawn with.
    pub(super) fn view_aspect(&self, width: f32, height: f32) -> f32 {
        view_aspect(width, height, self.squeeze.get())
    }

    /// The audio output's band levels for the next frame (`oag_audio::spectrum::Spectrum::levels`),
    /// raw. A view-side input like the blur resolution: nothing in the simulation reads it.
    pub fn set_band_levels(&self, levels: [f32; 16]) {
        self.band_levels.set(levels);
    }

    /// The audio output's whole-spectrum level for the next frame
    /// (`oag_audio::spectrum::Spectrum::total`), the one level the Detonator mine's visualiser reads.
    /// View-side, like [`Self::set_band_levels`].
    pub fn set_music_level(&self, level: f32) {
        self.music_level.set(level);
    }

    /// Encodes the motion blur over the finished frame, `false` when the
    /// pass is absent or off. `views` are the frame, the velocity attachment
    /// and the depth attachment; `blur` is the tier, its shutter and its tap
    /// count. `lens_motion` is
    /// [`Race::lens_screen_motion`], which the pass takes out of every
    /// velocity it reads.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn encode_motion_blur(
        &self,
        device: &wgpu::Device,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        views: [&wgpu::TextureView; 3],
        viewport: (f32, f32, f32, f32),
        blur: oag_display::display::MotionBlur,
        lens_motion: Mat4,
        timestamps: Option<oag_post::motion_blur::ChainTimestamps<'_>>,
    ) -> bool {
        let Some(pass) = &self.motion_blur else {
            return false;
        };
        let size = self.depth.size();
        let [scene, velocity, depth] = views;
        let mut pass = pass.borrow_mut();
        pass.set_half_resolution(self.blur_half.get());
        pass.render(
            device,
            queue,
            encoder,
            &oag_post::motion_blur::Frame {
                scene,
                velocity,
                depth,
                sample_count: self.msaa.samples(),
                size: (size.width, size.height),
                viewport,
                strength: blur.shutter(),
                taps: blur.taps(),
                lens_motion,
            },
            timestamps,
        )
    }
}

#[cfg(test)]
impl super::Scene {
    /// Window `window`'s previous and current view-projection, for the tests that pin which
    /// camera a history belongs to.
    pub(crate) fn motion_probe(&self, window: usize) -> Option<(Mat4, Mat4)> {
        self.histories[window]
            .motion
            .borrow()
            .as_ref()
            .map(|state| (state.prev.view_projection, state.cur.view_projection))
    }

    /// The velocity and depth attachments, for the tests that read them back.
    pub(crate) fn attachment_textures(&self) -> (&wgpu::Texture, &wgpu::Texture) {
        (&self.velocity, &self.depth)
    }

    /// The same for the split-screen view that follows `slot`.
    pub(crate) fn split_motion_probe(&self, slot: usize) -> Option<(Mat4, Mat4)> {
        self.motion_probe(split_history(slot, None))
    }
}

#[cfg(test)]
mod advance_tests {
    use super::*;

    fn race() -> Race {
        Race::start(
            SimSetup::headless(oag_race::Mode::TimeTrial, 1),
            crate::ViewSetup::headless(),
            crate::extensions::Prepared::default(),
        )
    }

    /// [`MotionState::advance`]'s snapshot, copied out so a test can advance again while
    /// it holds the last one.
    fn advance(
        cell: &std::cell::RefCell<Option<MotionState>>,
        race: &Race,
        cannon: &CannonDraw,
        projection: Mat4,
        view_projection: Mat4,
        drawn: usize,
    ) -> Snapshot {
        MotionState::advance(cell, race, cannon, projection, view_projection, drawn).clone()
    }

    fn at(x: f32) -> Mat4 {
        Mat4::from_translation(Vec3::new(x, 0.0, 0.0))
    }

    /// One frame at `x` after the world has ticked once more.
    fn frame(cell: &std::cell::RefCell<Option<MotionState>>, race: &mut Race, x: f32) -> Snapshot {
        race.tick(&oag_gameplay::PlayerInputs::none());
        advance(cell, race, &CannonDraw::default(), Mat4::IDENTITY, at(x), 1)
    }

    #[test]
    fn the_camera_of_the_previous_tick_is_what_the_blur_measures_against() {
        let cell = std::cell::RefCell::new(None);
        let mut race = race();
        let first = advance(
            &cell,
            &race,
            &CannonDraw::default(),
            Mat4::IDENTITY,
            at(0.0),
            1,
        );
        assert_eq!(
            first.view_projection,
            at(0.0),
            "the first frame measures against itself"
        );
        let prev = frame(&cell, &mut race, 1.0);
        assert_eq!(prev.view_projection, at(0.0));
        let prev = frame(&cell, &mut race, 2.0);
        assert_eq!(prev.view_projection, at(1.0));
    }

    #[test]
    fn a_cut_measures_no_camera_travel() {
        let cell = std::cell::RefCell::new(None);
        let mut race = race();
        advance(
            &cell,
            &race,
            &CannonDraw::default(),
            Mat4::IDENTITY,
            at(0.0),
            1,
        );
        frame(&cell, &mut race, 1.0);
        // The shot changes: the camera jumps a hundred units and brings a field
        // of view of its own, as the destroy camera's zoom does, and the
        // picture says so.
        race.core.sim.respawns[0] += 1;
        race.tick(&oag_gameplay::PlayerInputs::none());
        let zoomed = Mat4::from_scale(Vec3::new(2.0, 2.0, 1.0));
        let prev = advance(&cell, &race, &CannonDraw::default(), zoomed, at(101.0), 1);
        assert_eq!(
            prev.view_projection,
            at(101.0),
            "the blur's previous view is the post-cut camera"
        );
        // Its field too: the lens map would otherwise take the cut's zoom out
        // of a velocity the camera half already reads as still.
        assert_eq!(
            prev.projection, zoomed,
            "the blur's previous field is the post-cut one"
        );
        // And the tick after it is ordinary again.
        let prev = frame(&cell, &mut race, 102.0);
        assert_eq!(prev.view_projection, at(101.0));
    }

    #[test]
    fn one_tick_rerendered_keeps_its_previous() {
        let cell = std::cell::RefCell::new(None);
        let race = race();
        // Without a flyby the key is the world's tick.
        assert_eq!(race.motion_tick(), race.core.sim.world.tick);
        advance(
            &cell,
            &race,
            &CannonDraw::default(),
            Mat4::IDENTITY,
            at(0.0),
            1,
        );
        let same = advance(
            &cell,
            &race,
            &CannonDraw::default(),
            Mat4::IDENTITY,
            at(5.0),
            1,
        );
        assert_eq!(
            same.view_projection,
            at(0.0),
            "one tick re-rendered keeps its previous"
        );
    }

    #[test]
    fn frames_drawn_between_ticks_measure_against_the_frame_before() {
        let cell = std::cell::RefCell::new(None);
        let mut race = race();
        race.tick(&oag_gameplay::PlayerInputs::none());
        race.set_draw_alpha(0.25);
        advance(
            &cell,
            &race,
            &CannonDraw::default(),
            Mat4::IDENTITY,
            at(0.0),
            1,
        );
        race.set_draw_alpha(0.5);
        let prev = advance(
            &cell,
            &race,
            &CannonDraw::default(),
            Mat4::IDENTITY,
            at(1.0),
            1,
        );
        assert_eq!(
            prev.view_projection,
            at(0.0),
            "a new alpha inside one tick is a new frame to measure from"
        );
        race.set_draw_alpha(0.75);
        let prev = advance(
            &cell,
            &race,
            &CannonDraw::default(),
            Mat4::IDENTITY,
            at(2.0),
            1,
        );
        assert_eq!(prev.view_projection, at(1.0));
    }
}

/// [`super::Scene::view_aspect`]: the shape of the picture the viewport stands for.
fn view_aspect(width: f32, height: f32, squeeze: f32) -> f32 {
    width.max(1.0) / height.max(1.0) / squeeze
}
