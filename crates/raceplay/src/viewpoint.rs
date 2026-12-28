//! Split screen's cameras: one chase camera per extra local viewport.
//!
//! One window, one [`Race`], one tick, `N` views. The first view is the
//! player's own and takes the code path it always took, which is what keeps a
//! race with no split bit-identical in picture and in hash. View `i > 0` follows
//! grid slot `i`'s craft through [`Viewpoints`], kept here.
//!
//! **Nothing in this file is simulation state.** The cameras live in
//! [`RaceView`](super::view::RaceView), outside [`RaceSim`](super::sim::RaceSim),
//! and no tick reads them back, so a split moves a picture and cannot move a hash
//! - `tests::viewpoint` pins that.
//!
//! # What is chosen, not measured
//!
//! The original's split-screen camera has not been read, so the following are
//! **chosen, not measured**:
//!
//! - Every extra view flies the **player's own `<ExternalCameraFar>` rig**
//!   (`RaceView::chase_far`), whatever team the craft it follows belongs to: the
//!   load keeps one team's camera blocks, and a rig per slot is open work.
//! - An extra view shakes on its own seat's wall hits and weapon hits and the blast of its
//!   own craft (`ContactFx`), and has no intro flyby, no finish or destroy
//!   camera and no cockpit view. Those belong to the player's own camera, and the
//!   flyby plays full screen before the split starts ([`Race::views_drawn`]); in a
//!   multi-window race every window plays it ([`Race::window_drawn`]).
//! - The speed widen of the field of view and the boost kick follow the viewed craft: the
//!   kick is the player's rule, armed from that craft's own pad timer.

use std::cell::Cell;

use oag_core::math::Mat4;
use oag_gameplay::MAX_SHIPS;
use oag_mesh::camera::chase::Chase;

use super::camera::target_of;
use super::contact_fx::ContactFx;
use super::*;

/// One extra view's camera: the spring, and the view of the last two ticks so a
/// draw can blend between them as the player's own does.
#[derive(Clone, Copy, Debug)]
struct Cam {
    chase: Chase,
    previous: Mat4,
    current: Mat4,
    /// The craft's respawn count when the spring was last settled, so a
    /// teleport re-snaps the camera instead of sweeping it across the circuit.
    respawns: u32,
    /// The boost's field-of-view kick on this seat's lens, `0..=1`: the player's
    /// ([`RaceView::boost_kick`](super::view::RaceView::boost_kick)) rule, from this seat's
    /// own craft's pad timer.
    boost_kick: f32,
}

/// The extra views of a split-screen race.
#[derive(Debug, Default)]
pub(super) struct Viewpoints {
    /// How many views are drawn, `1` meaning no split.
    count: usize,
    /// Which way two views are cut. Read through [`Race::cut`], which ignores it for
    /// any other count.
    cut: oag_render::viewport::Cut,
    /// The views are dealt across OS windows (`--windows N`, `--window-seats`): window
    /// `i` shows the seats of `windows[i]`, cut up inside it like a split screen. Empty
    /// is one window (the split of [`Self::cut`], or no split). A presentation choice
    /// beside [`Self::cut`], not a second count: the cameras are still [`Self::count`]'s.
    pub(super) windows: Vec<WindowViews>,
    /// The extra slot the scene is being drawn for right now, `None` for the
    /// player's own view. Set by the draw through `&Race`, so a [`Cell`].
    drawing: Cell<Option<u8>>,
    /// The camera through a portal pair while the secondary view draws, over every other
    /// camera. Set through `&Race`, so a [`Cell`].
    portal: Cell<Option<Mat4>>,
    /// That view's own vertical field of view in radians, `None` for the camera's it stands
    /// in for.
    portal_fov: Cell<Option<f32>>,
    /// The stereo eye being drawn, applied over whichever camera is live; `None` draws mono.
    /// Set through `&Race`, so a [`Cell`].
    eye: Cell<Option<oag_mesh::stereo::Eye>>,
    /// The stereo eye the HUD's world-anchored items are drawn for; see [`crate::RaceView::set_hud_eye`].
    hud_eye: Cell<Option<oag_mesh::stereo::Eye>>,
    /// Indexed by slot. Slot 0 stays `None`: the player's camera is
    /// `RaceView::camera`.
    cams: [Option<Cam>; MAX_SHIPS],
    /// The wall-contact effects of each extra person's seat, indexed by slot like
    /// [`Self::cams`]: the sparks at its craft and the shake on its camera.
    pub(super) contact: [Option<Box<ContactFx>>; MAX_SHIPS],
    /// The boost zoom-streak pulse of each extra person's view, a fresh one of the player's
    /// tuning, fired by that seat's own speed pad and Turbo ([`crate::stage::Stage::fire_zoom_boost`]).
    pub(super) zoom: [Option<oag_post::hd_zoom::Pulse>; MAX_SHIPS],
}

/// What one OS window shows of a multi-window race: which grid slots, cut up the way a split
/// screen cuts its views.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowViews {
    /// The slots this window shows, in view order. Empty is a window with nothing to show
    /// yet, which draws a holding frame.
    pub seats: Vec<usize>,
    /// Which way two views are cut; means nothing for any other count
    /// ([`oag_render::viewport::Cut::for_views`]).
    pub cut: oag_render::viewport::Cut,
}

impl Viewpoints {
    /// See [`Race::set_second_camera`](crate::Race::set_second_camera).
    pub(super) fn set_portal(&self, view: Option<Mat4>, fov: Option<f32>) {
        self.portal.set(view);
        self.portal_fov.set(fov);
    }

    /// The secondary view's own vertical field of view, while it is being drawn and has one.
    pub(super) fn second_fov(&self) -> Option<f32> {
        self.portal_fov.get()
    }

    /// `view` as the stereo eye being drawn sees it, `view` itself in mono.
    pub(super) fn eye_view(&self, view: Mat4) -> Mat4 {
        match self.eye.get() {
            Some(eye) => eye.view(view),
            None => view,
        }
    }

    /// `projection` as the stereo eye being drawn sees it, `projection` itself in mono.
    pub(super) fn eye_projection(&self, projection: Mat4) -> Mat4 {
        match self.eye.get() {
            Some(eye) => eye.projection(projection),
            None => projection,
        }
    }

    /// Whether the view being drawn is the one through a portal pair: the world at the
    /// exit, which wears nothing of the viewer's screen.
    pub(super) fn through_portal(&self) -> bool {
        self.portal.get().is_some()
    }

    /// The shake on extra slot `slot`'s camera, `None` for a slot with no view.
    pub(super) fn shake_of(&self, slot: usize) -> Option<&oag_mesh::camera::shake::Shake> {
        self.contact.get(slot)?.as_ref().map(|fx| &fx.shake)
    }

    /// The blended view of the extra slot `slot`, at draw alpha `alpha`.
    fn view(&self, slot: usize, alpha: f32) -> Mat4 {
        match self.cams.get(slot).copied().flatten() {
            Some(cam) => super::between_ticks::blend_view(cam.previous, cam.current, alpha),
            None => Mat4::IDENTITY,
        }
    }
}

impl RaceSim {
    /// How many people fly this race, across every window ([`SimSetup::people`](super::SimSetup::people)).
    /// Not [`crate::RaceView::viewport_count`]: a `--window-seats 1,1` race draws one view per window and
    /// has two people.
    #[must_use]
    pub fn people(&self) -> usize {
        usize::from(self.people.max(1))
    }
}

impl Race {
    /// Which way the screen is cut: the one answer the scene's view rectangles
    /// ([`Self::view_rects`]) and the HUD's placements both read, so a vertical scene cannot
    /// get a horizontal HUD. Only two views can be cut left and right
    /// ([`oag_render::viewport::Cut::for_views`]).
    #[must_use]
    pub fn cut(&self) -> oag_render::viewport::Cut {
        if self.windowed() {
            return self.window_cut(0);
        }
        self.view
            .viewpoints
            .cut
            .for_views(self.view.viewport_count())
    }

    /// Whether the views are dealt across OS windows. See [`Viewpoints::windows`].
    #[must_use]
    pub fn windowed(&self) -> bool {
        !self.view.viewpoints.windows.is_empty()
    }

    /// Whether the views are dealt across more than one window. A split started from the menus
    /// is a layout of one window, so [`Self::windowed`] alone does not say this.
    #[must_use]
    pub fn several_windows(&self) -> bool {
        self.view.viewpoints.windows.len() > 1
    }

    /// The windows the views are dealt across, window 1 first.
    #[must_use]
    pub fn windows(&self) -> &[WindowViews] {
        &self.view.viewpoints.windows
    }

    /// Deals the views across OS windows: the multi-window presentation. Empty turns it
    /// off. A view-side choice like [`Self::set_cut`]; no tick reads it and the state hash
    /// does not hold it. The seats are slots of the views [`Self::set_viewport_count`]
    /// fielded; a slot past them has no camera and is skipped when drawn.
    pub fn set_windows(&mut self, windows: Vec<WindowViews>) {
        self.view.viewpoints.windows = windows;
        self.fit_sights();
    }

    /// Camera-only windows, for a race nobody flies (an attract demo shown as a wallpaper, one
    /// window per monitor): `windows` OS windows of one view each, window 1 on the player's
    /// slot (its own camera, the spectator director in a demo), each further window on the next
    /// craft's chase camera, cycling once every craft fielded (at most
    /// [`oag_render::viewport::MAX_VIEWPORTS`]) has a window. Seats nobody: view side only, like
    /// [`Self::set_windows`], so no tick reads it and the state hash does not hold it. `0` or
    /// `1` is no windows. Call it again when a window opens or closes.
    pub fn watch_in_windows(&mut self, windows: usize) {
        if windows <= 1 {
            self.set_windows(Vec::new());
            self.set_viewport_count(1);
            return;
        }
        let count = self.set_viewport_count(windows);
        let player = self.core.player_slot();
        let order: Vec<usize> = std::iter::once(player)
            .chain((0..count).filter(|&slot| slot != player))
            .collect();
        let views = (0..windows)
            .map(|window| WindowViews {
                seats: vec![order[window % order.len()]],
                cut: oag_render::viewport::Cut::default(),
            })
            .collect();
        self.set_windows(views);
    }

    /// Takes window `index` out of the layout (it was closed), so the windows after it
    /// keep their place in the list. Its seats stay in the race, flown by the AI.
    /// Window 1 (index 0) is never removed: closing it ends the run.
    pub fn remove_window(&mut self, index: usize) {
        if index > 0 && index < self.view.viewpoints.windows.len() {
            self.view.viewpoints.windows.remove(index);
            self.fit_sights();
        }
    }

    /// The slots window `window` draws right now, in view order. Its own seats while the
    /// race runs; **just the player's own while the intro flyby plays, in every window that
    /// holds a seat** (the flyby is the player's camera and the other seats have none, so each
    /// window plays it full window at its own size and aspect, and each switches to its own
    /// seats when it ends - **chosen, not measured**); **and once the race is over, in every
    /// window that holds a seat, just as the flyby is** (the end screens sit over the spectator
    /// camera, as in a split: [`Self::views_drawn`], each window at its own size and aspect -
    /// **chosen, not measured**). A window past the
    /// layout, or with no seats, draws none.
    #[must_use]
    pub fn window_drawn(&self, window: usize) -> Vec<usize> {
        let Some(views) = self.view.viewpoints.windows.get(window) else {
            return Vec::new();
        };
        let player = self.core.player_slot();
        let seats: Vec<usize> = views
            .seats
            .iter()
            .copied()
            .filter(|&slot| slot < self.view.viewport_count())
            .collect();
        let flyby = self.view.in_intro() && !seats.is_empty();
        if flyby || (!seats.is_empty() && self.core.sim.finished()) {
            vec![player]
        } else {
            seats
        }
    }

    /// Which way window `window` cuts what it draws ([`Self::window_drawn`]).
    #[must_use]
    pub fn window_cut(&self, window: usize) -> oag_render::viewport::Cut {
        let drawn = self.window_drawn(window).len();
        self.view
            .viewpoints
            .windows
            .get(window)
            .map_or_else(Default::default, |views| views.cut.for_views(drawn))
    }

    /// The rectangles of the views window `window` draws in `area`, in view order: the
    /// single source for where a view and its HUD go in that window.
    #[must_use]
    pub fn window_rects(
        &self,
        window: usize,
        area: oag_render::viewport::Rect,
    ) -> Vec<oag_render::viewport::Rect> {
        oag_render::viewport::layout(
            self.window_drawn(window).len(),
            area,
            self.window_cut(window),
        )
    }

    /// Chooses the cut for a two-view race. A view-side choice like the cameras: no tick
    /// reads it and the state hash does not hold it.
    pub fn set_cut(&mut self, cut: oag_render::viewport::Cut) {
        self.view.viewpoints.cut = cut;
        self.fit_sights();
    }

    /// Puts every slot's reticle in the grid of the view it is drawn in: a view cut left and
    /// right projects into the `vert_` family's view where the title authors one
    /// ([`crate::Sighting::columns_screen`]), every other view into the one-view grid. Which
    /// view a slot is in is its window's cut (`--window-seats 2h,2v` has both), or the race's
    /// own with no windows. View side only: the locks are the simulation's, in their own grid.
    fn fit_sights(&mut self) {
        let (rows, columns) = self.view.sight_screens;
        let Some(columns) = columns else {
            return;
        };
        let vertical = |race: &Self, slot: usize| {
            let (seats, cut) = match race
                .view
                .viewpoints
                .windows
                .iter()
                .find(|w| w.seats.contains(&slot))
            {
                Some(window) => (window.seats.len(), window.cut),
                None => (race.view.viewport_count(), race.view.viewpoints.cut),
            };
            cut.for_views(seats) == oag_render::viewport::Cut::Vertical
        };
        let primary = self.core.player_slot();
        let pick = |vertical: bool| if vertical { columns } else { rows };
        let screen = pick(vertical(self, primary));
        self.view.sight.set_screen(screen);
        for slot in 0..self.view.viewport_count() {
            let screen = pick(vertical(self, slot));
            self.view.huds[slot].sight.set_screen(screen);
        }
    }

    /// The rectangles of the views drawn right now ([`Self::views_drawn`]) in `area`,
    /// in view order: the single source for where a view and its HUD go.
    #[must_use]
    pub fn view_rects(&self, area: oag_render::viewport::Rect) -> Vec<oag_render::viewport::Rect> {
        oag_render::viewport::layout(self.views_drawn(), area, self.cut())
    }

    /// How many views are drawn right now: [`crate::RaceView::viewport_count`] while the race
    /// runs, and **one while the intro flyby plays and once the race is over**
    /// (every person has finished). The flyby is the player's own camera and the
    /// extra views have none, so it plays full screen and the split starts when it
    /// ends; the end screens sit over the one picture the single-player flow has -
    /// the spectator camera of `Race End Photo` - and not over a split. The extra
    /// cameras keep stepping through the flyby, so they are settled on their craft
    /// when the split appears.
    ///
    /// **Chosen, not measured**: the original's split screen is not read. The split
    /// itself ([`crate::RaceView::viewport_count`]) is left alone, because it is also the
    /// answer to "was this a split race" (no record, no ghost, restart keeps it),
    /// and it picks the draw path: a split race keeps `Scene::render_viewports`,
    /// with no blur, jitter or upscaler history, for its one last view too.
    #[must_use]
    pub fn views_drawn(&self) -> usize {
        // Window 1's, when the views are dealt across windows: what the track panel and
        // the end screens, which belong to window 1, are laid out against.
        if self.windowed() {
            return self.window_drawn(0).len().max(1);
        }
        if self.view.in_intro() || self.core.sim.finished() {
            1
        } else {
            self.view.viewport_count()
        }
    }

    /// Splits the screen into `count` views, clamped to the grid that is fielded
    /// and to [`oag_render::viewport::MAX_VIEWPORTS`], and returns what it
    /// settled on. View `i` follows slot `i`. `1` turns the split off.
    ///
    /// Each extra camera starts settled on its craft, with no spring to work
    /// off, as a race start's does.
    pub fn set_viewport_count(&mut self, count: usize) -> usize {
        let fielded = usize::from(self.core.sim.world.ship_count).max(1);
        let count = count.clamp(1, oag_render::viewport::MAX_VIEWPORTS.min(fielded));
        self.view.viewpoints.count = count;
        self.view.viewpoints.cams = [None; MAX_SHIPS];
        self.view.viewpoints.contact = std::array::from_fn(|_| None);
        self.view.viewpoints.zoom = std::array::from_fn(|_| None);
        let player = self.core.player_slot();
        for slot in (0..count).filter(|&slot| slot != player) {
            let target = target_of(&self.core.sim.world.ships[slot]);
            let params = self.view.rig.rigs.far;
            let chase = Chase::snapped(target, &params);
            let view = chase.view_with(target, &params, self.view.rig.chase_camera);
            self.view.viewpoints.contact[slot] = Some(Box::new(ContactFx::new()));
            if let Some(fx) = self.view.viewpoints.contact[slot].as_mut() {
                fx.shake
                    .set_craft_scale(self.core.sim.hit_shake.craft_scale[slot]);
            }
            self.view.viewpoints.zoom[slot] = self
                .view
                .zoom
                .as_ref()
                .map(|pulse| oag_post::hd_zoom::Pulse::new(pulse.tuning()));
            self.view.viewpoints.cams[slot] = Some(Cam {
                chase,
                previous: view,
                current: view,
                respawns: self.core.sim.placements_of(slot),
                boost_kick: 0.0,
            });
        }
        count
    }

    /// How many times the picture being drawn has jumped to a different shot - what a camera
    /// history watches to throw its previous frame away. The player's view is
    /// [`crate::RaceView::camera_cuts`]; an extra seat's chase camera jumps when that craft respawns, and
    /// nothing else of the player's cuts (the flyby, the spectator and destroy cameras) is its.
    #[must_use]
    pub fn viewed_camera_cuts(&self) -> u32 {
        match self.view.extra_viewpoint() {
            Some(slot) => self
                .core
                .sim
                .placements_of(slot)
                .wrapping_add(self.view.restores)
                .wrapping_add(self.view.rig.look_back_cuts[slot]),
            None => self.view.camera_cuts(&self.core),
        }
    }

    /// The craft the view being drawn follows: the player's, or the extra slot.
    #[must_use]
    pub fn viewed_ship(&self) -> &Ship {
        &self.core.sim.world.ships[self.view.viewed_slot(&self.core)]
    }

    /// [`crate::RaceView::extra_view`] without the shake: where the seat's camera is really pointed.
    pub(super) fn extra_view_unshaken(&self) -> Option<Mat4> {
        if let Some(view) = self.view.viewpoints.portal.get() {
            return Some(view);
        }
        self.view.extra_viewpoint().map(|slot| {
            self.view
                .seat_look_back_view(&self.core, slot)
                .unwrap_or_else(|| self.view.viewpoints.view(slot, self.view.draw_alpha()))
        })
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// How many views this race draws. `1` is no split.
    #[must_use]
    pub fn viewport_count(&self) -> usize {
        self.viewpoints.count.max(1)
    }

    /// Whether the extra seat in `slot` is looking back: its button held, its craft not
    /// finished, and a camera of its own to swap. The player's own view is
    /// [`Self::looking_back`].
    #[must_use]
    pub fn seat_looking_back(&self, core: &SimRace, slot: usize) -> bool {
        slot != core.player_slot()
            && self.rig.look_back.get(slot).copied().unwrap_or(false)
            && self.viewpoints.cams.get(slot).is_some_and(Option::is_some)
            && !core.sim.world.race[slot].finished
    }

    /// Whether `slot` is the viewed seat's own craft and that view is looking back: what a
    /// title hides there beyond the hull. The cockpit view hides the hull alone.
    fn looks_back_at_own(&self, core: &SimRace, slot: usize) -> bool {
        self.hides_hull_of(core, slot)
            && (self.extra_viewpoint().is_some() || self.looking_back(core))
    }

    /// Whether this view leaves `slot`'s engine flame and magstrip arcs out
    /// (`oag_title::look_back::LookBackRig::hides_hull_fx`).
    #[must_use]
    pub fn hides_hull_fx_of(&self, core: &SimRace, slot: usize) -> bool {
        self.rig.rigs.backward.hides_hull_fx && self.looks_back_at_own(core, slot)
    }

    /// The absorb bursts this view leaves out
    /// (`oag_title::look_back::LookBackRig::hides_absorb`).
    pub(super) fn hidden_bursts(&self, core: &SimRace) -> Vec<psys::Playing> {
        if !self.rig.rigs.backward.hides_absorb {
            return Vec::new();
        }
        self.absorb
            .playing_on(|slot| self.looks_back_at_own(core, slot))
    }

    /// The backward rig on the extra seat in `slot`'s craft while it looks back, rigid and
    /// at this tick, as the player's is ([`oag_mesh::camera::backward`]).
    pub(super) fn seat_look_back_view(&self, core: &SimRace, slot: usize) -> Option<Mat4> {
        if !self.seat_looking_back(core, slot) {
            return None;
        }
        let ship = &core.sim.world.ships[slot];
        Some(oag_mesh::camera::backward::view(
            self.followed(core, slot),
            &self.rig.rigs.backward,
            ship.physics.roll_phase,
            ship.physics.steer_lean,
            self.look_back_lift(core, slot),
        ))
    }

    /// The extra slot being drawn, `None` for the player's own view.
    pub(super) fn extra_viewpoint(&self) -> Option<usize> {
        self.viewpoints.drawing.get().map(usize::from)
    }

    /// An extra view's blended camera with its seat's impact shake, `None` for the player's
    /// own. The shake is the seat's state this tick, turned about the blended view as the
    /// player's is ([`oag_mesh::camera::shake::Shake::apply`]).
    pub(super) fn extra_view(&self, core: &SimRace) -> Option<Mat4> {
        if let Some(view) = self.viewpoints.portal.get() {
            return Some(view);
        }
        let slot = self.extra_viewpoint()?;
        let base = self
            .seat_look_back_view(core, slot)
            .unwrap_or_else(|| self.viewpoints.view(slot, self.draw_alpha()));
        Some(match self.viewpoints.shake_of(slot) {
            Some(shake) => shake.apply(base),
            None => base,
        })
    }

    /// An extra view's vertical field of view, the authored far rig widened by
    /// the viewed craft's speed as the player's is. `None` for the player's own.
    pub(super) fn extra_vertical_fov(
        &self,
        core: &SimRace,
        aspect: f32,
        setting: oag_display::display::Fov,
    ) -> Option<f32> {
        let slot = self.extra_viewpoint()?;
        let body = &core.sim.world.ships[slot].physics.body;
        let speed = body.forward().dot(body.linear_velocity);
        let (authored, widens) = if self.seat_looking_back(core, slot) {
            (
                self.rig.rigs.backward.fov,
                self.rig.rigs.backward.speed_widen,
            )
        } else {
            (self.rig.rigs.far.fov, true)
        };
        let degrees = if widens {
            crate::speed_widened_fov_deg(authored, speed)
        } else {
            authored
        };
        let authored = setting.apply(degrees.to_radians());
        // The player's order and its zero case (`finish_vertical_fov`).
        let kick = self.viewpoints.cams[slot].map_or(0.0, |cam| cam.boost_kick);
        Some(super::race_camera::finish_vertical_fov(
            authored,
            core.sim.extension_fov_offset(slot),
            kick,
            self.rig.boost_fov_kick.gain(),
            aspect,
        ))
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// The wall-contact effects of `slot`'s seat: the player's own for the player's slot, an
    /// extra person's beside their camera, `None` for a craft nobody sits in. The one
    /// place a shake or a spark is routed to the seat it belongs to.
    pub(super) fn seat_shake_mut(
        &mut self,
        core: &SimRace,
        slot: usize,
    ) -> Option<(&mut oag_mesh::camera::shake::Shake, &mut Rng)> {
        if slot == core.player_slot() {
            self.rig
                .shake
                .set_craft_scale(core.sim.hit_shake.craft_scale[slot]);
            return Some((&mut self.rig.shake, &mut self.rig.shake_rng));
        }
        if !core.sim.world.person_flown(slot) {
            return None;
        }
        let fx = self.viewpoints.contact.get_mut(slot)?.as_deref_mut()?;
        Some((&mut fx.shake, &mut fx.shake_rng))
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// The slot of the craft the view being drawn follows: the player's, or the
    /// extra slot.
    #[must_use]
    pub fn viewed_slot(&self, core: &SimRace) -> usize {
        self.extra_viewpoint()
            .unwrap_or_else(|| self.chase_slot(core))
    }

    /// The craft the picture being drawn frames: photo mode's subject while the mode is open,
    /// else [`Self::viewed_slot`]. What places the weather and the boost lens;
    /// [`Self::viewed_slot`] stays the key of the view's scene blocks and histories, which a
    /// change of subject must not move.
    #[must_use]
    pub fn framed_slot(&self, core: &SimRace) -> usize {
        match (self.extra_viewpoint(), self.photo.as_ref()) {
            (None, Some(photo)) => photo.subject(),
            _ => self.viewed_slot(core),
        }
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// Steps every extra camera one tick, from this tick's craft poses. A no-op
    /// with no split. Called from the tick right after the player's own camera.
    pub(super) fn advance_viewpoints(&mut self, core: &SimRace) {
        let params = self.rig.rigs.far;
        let camera = self.rig.chase_camera;
        let dt = core.sim.dt;
        let kicks = self.rig.boost_fov_kick != oag_display::display::BoostFovKick::OFF;
        for slot in 0..MAX_SHIPS {
            let boosting = core.sim.world.ships[slot].physics.pad_timer > 0.0;
            let respawns = core.sim.placements_of(slot);
            let target = self.followed(core, slot);
            let step = self.camera_step(core, slot);
            let ride = self.wave_ride(core, slot);
            let pushed = self.rig.take_push(core, slot);
            let Some(cam) = self.viewpoints.cams[slot].as_mut() else {
                continue;
            };
            if respawns != cam.respawns {
                cam.chase = Chase::snapped(target, &params);
                cam.respawns = respawns;
            } else {
                crate::race_camera::step_chase(
                    &mut cam.chase,
                    target,
                    pushed,
                    &params,
                    (camera == oag_display::display::ChaseCamera::Original).then_some(camera),
                    core,
                    step,
                );
            }
            if kicks {
                cam.boost_kick = crate::step_boost_kick(cam.boost_kick, boosting, dt);
            }
            cam.previous = cam.current;
            cam.current =
                crate::race_camera::ridden_view(cam.chase.view_with(target, &params, camera), ride);
        }
    }

    /// Draws the next [`Scene::render`](super::Scene::render) from slot `slot`'s
    /// camera. The player's own slot is the ordinary view, exactly.
    ///
    /// **Put back with [`Self::reset_viewpoint`]** once the views are drawn: it
    /// is draw-side state behind a shared reference, and anything that reads the
    /// camera afterwards - the HUD's reticle, the next tick's audio listener -
    /// means the player's.
    pub fn set_viewpoint(&self, core: &SimRace, slot: usize) {
        let extra = (slot != core.player_slot() && self.viewpoints.cams[slot].is_some())
            .then(|| u8::try_from(slot).unwrap_or(0));
        self.viewpoints.drawing.set(extra);
    }

    /// The eye of every extra view, from the camera of the last tick.
    pub(super) fn viewpoint_eyes(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.viewpoints
            .cams
            .iter()
            .flatten()
            .map(|cam| cam.current.inverse().w_axis.truncate())
    }

    /// Draws the next views as stereo eye `eye` sees them: [`Self::view`] and
    /// [`Self::projection`] offset by the eye's law ([`oag_mesh::stereo::Eye`]). **Put back with
    /// `None`** once the eyes are drawn, as [`Self::reset_viewpoint`] is: the HUD's reticle and
    /// the listener mean the mono camera.
    pub fn set_eye(&self, eye: Option<oag_mesh::stereo::Eye>) {
        self.viewpoints.eye.set(eye);
    }

    /// The eye the HUD's world-anchored items are drawn for: the lock-on sights
    /// ([`Race::drawn_sight`](crate::Race::drawn_sight)), the player tags and the score popups,
    /// each moved to its craft's depth. Nothing else reads it: the flat HUD stays at screen
    /// depth. **Put back with `None`** once that eye's HUD is drawn.
    pub fn set_hud_eye(&self, eye: Option<oag_mesh::stereo::Eye>) {
        self.viewpoints.hud_eye.set(eye);
    }

    /// The eye [`Self::set_hud_eye`] last set.
    pub(super) fn hud_eye(&self) -> Option<oag_mesh::stereo::Eye> {
        self.viewpoints.hud_eye.get()
    }

    /// The eye [`Self::set_eye`] last set.
    pub(super) fn drawing_eye(&self) -> Option<oag_mesh::stereo::Eye> {
        self.viewpoints.eye.get()
    }

    /// The player's own view again. See [`Self::set_viewpoint`].
    pub fn reset_viewpoint(&self) {
        self.viewpoints.drawing.set(None);
    }

    /// Steps every extra seat's shake one tick, as the player's is. See
    /// [`Self::advance_seat_contact_fx`](super::tick).
    pub(super) fn advance_seat_shakes(&mut self, dt: f32) {
        for fx in self.viewpoints.contact.iter_mut().flatten() {
            fx.shake.advance(dt);
        }
    }
}
