//! The lock-on reticle: which of the two lockable weapons is up, and which
//! craft it is over.
//!
//! Split out of `weapons.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`, a move with no behaviour change, to make room
//! for the weapon sound cues landing in the same file. Its tests stay in
//! `race/tests/weapons.rs` alongside the rest of the weapon coverage.
//!
//! Named `reticle` rather than `sight` deliberately: this module sits inside
//! `weapons`, whose own `use super::*` already reaches `oag_race::sight`, and
//! a sibling module named `sight` would shadow that glob import with itself
//! the moment anything here wrote `use super::*;`.

use super::*;

impl Race {
    #[cfg(feature = "view")]
    /// `slot`'s reticle as this draw shows it.
    ///
    /// The reticle's law runs once a tick ([`crate::RaceView::update_sight`]) off the
    /// tick's camera and target. A frame drawn between two ticks draws the
    /// camera and the target craft blended, so the reticle is moved by how far
    /// the target's projection moved between the tick's and this draw's: the
    /// brackets keep their place against the craft as drawn, and a locked
    /// reticle, whose centre is the target's projection, sits on it exactly.
    /// The law's own chase (the centre closing on the target while it seeks)
    /// still steps per tick. At the tick, or with no target on screen, it is
    /// the tick's reticle untouched.
    ///
    /// In stereo 3D the draw of each eye's HUD names that eye
    /// ([`crate::RaceView::set_hud_eye`]) and the reticle moves by how far that eye's camera
    /// moves the target, so it sits at the marked craft's depth, as the original's does
    /// (`docs/rendering/stereo.md`, "Sights, the race camera and the backdrop, read live").
    /// With no target (the brackets opening again) it stays at screen depth.
    #[must_use]
    pub fn drawn_sight(&self, slot: usize) -> sight::Sight {
        let primary = slot == self.core.player_slot();
        let (sight, aim) = if primary {
            (self.view.sight, self.view.sight_aim)
        } else {
            (self.view.huds[slot].sight, self.view.huds[slot].sight_aim)
        };
        let eye = self.view.hud_eye();
        let between = self.view.draw_alpha() < 1.0;
        let Some((target, at_tick)) = aim.filter(|_| between || eye.is_some()) else {
            return sight;
        };
        let drawing = self.view.extra_viewpoint();
        if primary {
            self.view.reset_viewpoint();
        } else {
            self.view.set_viewpoint(&self.core, slot);
        }
        let world = self
            .view
            .body_between(&self.core, usize::from(target))
            .position;
        let drawn =
            self.view
                .project_for_sight(&self.core, world, sight.screen(), sight::DRAW_RANGE);
        // Range and behind-camera are the mono camera's to decide, so both eyes show the
        // reticle or neither.
        let seen = drawn.and_then(|mono| match eye {
            None => Some(mono.screen),
            Some(eye) => self
                .view
                .sight_through_eye(&self.core, eye, world, sight.screen()),
        });
        match drawing {
            Some(extra) => self.view.set_viewpoint(&self.core, extra),
            None => self.view.reset_viewpoint(),
        }
        match (drawn, seen) {
            (Some(mono), Some(seen)) => {
                // Between ticks the reticle moves from where the tick put the target; at the tick
                // only the eye moves it.
                let from = if between { at_tick.screen } else { mono.screen };
                sight.shifted([seen[0] - from[0], seen[1] - from[1]])
            }
            _ => sight,
        }
    }
}

impl RaceSim {
    /// Which of the two lockable weapons `slot` is holding, or `None`.
    ///
    /// **`None` for a weapon this title's table does not author**, not only for
    /// one that cannot lock: Pure ships no `<Weapon type="LeachBeam">` and no
    /// `leachbeam_sight_*` widgets, so a LeachBeam there has no window to run
    /// and gets no reticle rather than borrowing the Missile's.
    pub(crate) fn sight_held(&self, slot: usize) -> Option<sight::Held> {
        let stats = self.weapons.as_deref()?;
        match self.world.ships[slot].pickup.weapon? {
            oag_tables::weapons::Weapon::Missile => stats.missile().map(|_| sight::Held::Missile),
            oag_tables::weapons::Weapon::LeachBeam => {
                stats.leach_beam().map(|_| sight::Held::LeachBeam)
            }
            _ => None,
        }
    }

    /// Which craft `slot`'s lock is over, or `None`: the answer
    /// `Ship_AcquireLock` would give for the weapon `slot` holds.
    ///
    /// **A per-slot simulation quantity**, computed from the world alone for
    /// whichever slot asks. [`RaceSim::advance_locks`] runs a person-flown slot's
    /// reticle law on it; the fire paths read the lock that comes of that. Split
    /// out so the choice can be asserted without a camera. Returns `None` whenever
    /// `slot` is holding something that does not lock, which is every weapon
    /// but the Missile and the LeachBeam.
    ///
    /// # The two arms differ by their window and by where they measure from
    ///
    /// The window is the original's own, off two pairs of `<Stats>` offsets.
    /// The **origin** is not: `Ship_AcquireLock` uses one weapon-independent
    /// origin for both branches, and this engine already moved the Missile's to
    /// the craft's *nose* - a deliberate deviation argued at
    /// [`RaceSim::fire_missile`], where the missile actually starts. The LeachBeam
    /// has no recovered launch offset to move to, so its arm measures from the
    /// craft's own position. **Ours, and the absence of an invention rather
    /// than one**: borrowing the Missile's nose offset for a weapon with no
    /// projectile would be putting a number where the disc authors none. The
    /// two origins are a hull's length apart against a window that starts ten
    /// units out, so nothing visible turns on it.
    pub(crate) fn sight_target(&self, slot: usize) -> Option<u8> {
        let held = self.sight_held(slot)?;
        let stats = self.weapons.as_deref()?;
        let count = self.world.ship_count as usize;
        let ship = &self.world.ships[slot];
        let (origin, min, max) = match held {
            sight::Held::Missile => {
                let missile = stats.missile()?;
                // From the nose and along the craft's forward, the same two the
                // fire path takes the lock from - see [`RaceSim::fire_missile`] on
                // why the nose and not the centre.
                let (origin, _, _) = oag_weapons::projectile::missile::launch(
                    &ship.physics,
                    &ship.handling.dimensions,
                    &missile,
                    &self.class,
                );
                (origin, missile.lock_min_dist, missile.lock_max_dist)
            }
            sight::Held::LeachBeam => {
                let leach = stats.leach_beam()?;
                (
                    ship.physics.body.position,
                    leach.lock_min_dist,
                    leach.lock_max_dist,
                )
            }
        };
        oag_weapons::projectile::missile::lock_window(
            &self.world.ships[..count],
            slot as u8,
            origin,
            ship.physics.body.forward(),
            min,
            max,
            self.course.as_deref().map(oag_race::Course::length),
        )
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// One tick of the lock-on reticle, and the tone state that goes with it.
    ///
    /// **Recovered** from `HudSight_Update` (`0x0881dbcc`) - the law itself is
    /// in [`oag_race::sight`], and this is only what feeds it. See
    /// `docs/ghidra/functions/psp-pulse-usa/lock-sight.md`.
    ///
    /// # Which craft it points at
    ///
    /// The one `Ship_AcquireLock` would pick for the weapon the player is
    /// **holding**, recomputed every tick. The original runs that function per
    /// frame and stores the winner on the entity; running it here reaches the
    /// same answer without storing the target. What *is* stored, per slot and in
    /// the simulation, is the lock the hold has taken on it
    /// ([`RaceSim::advance_locks`]).
    ///
    /// # The lock is not decided here
    ///
    /// This advances the reticle the player sees: it projects the target through
    /// the camera on screen and runs the law over it, so the brackets close on
    /// the craft as drawn. The lock, the red and the tone are the simulation's
    /// and the reticle is told them with [`sight::Sight::follow`].
    ///
    /// **Both lockable weapons drive it.** `Ship_AcquireLock` (`0x08844784`) is
    /// one function serving two: it takes the Missile's window from
    /// `stats+0x50`/`+0x54` and the LeachBeam's from `+0x114`/`+0x118`, and
    /// everything after that switch - the `0.9` cone, the along-track screen,
    /// the nearest-by-longitudinal-distance tie-break - is shared. So the two
    /// differ by two numbers, and this reaches them through
    /// `oag_weapons::projectile::missile::lock_window`.
    ///
    /// The **art** differs too, and that is carried on the reticle rather than
    /// here: [`sight::Sight::set_held`] records which of the two is up, and the
    /// HUD draws the Missile's four brackets plus its inner box, or the
    /// LeachBeam's four arrowheads and no inner.
    ///
    /// # The gate is ours
    ///
    /// The original guards its projection with a condition this project has
    /// read and not understood - see the page's "The gate is the one part not
    /// read". This uses "the held weapon locks, and something is lockable",
    /// which is what the weapon plays like.
    pub(crate) fn update_sight(&mut self, core: &SimRace) {
        // The reticle is the primary person's; every other person-flown slot
        // reads the same lock through [`RaceSim::sight_target`] without one.
        let primary = core.player_slot();
        if let Some(held) = core.sim.sight_held(primary) {
            self.sight.set_held(held);
        }
        let target = core.sim.sight_target(primary);
        let screen = self.sight.screen();
        let projected = target.and_then(|slot| {
            let world = core.sim.world.ships[slot as usize].physics.body.position;
            self.project_for_sight(core, world, screen, sight::DRAW_RANGE)
        });
        self.sight_aim = target.zip(projected);
        // The lock is the simulation's ([`RaceSim::advance_locks`]); this reticle
        // only puts the brackets on the craft and follows it.
        let locked = core.sim.locks[primary].locked();
        self.sight_state = self.sight.follow(core.sim.dt, projected, locked);
        self.update_viewed_sights(core);
        self.advance_tag_fades(core);
    }

    /// The reticle of every other slot a split-screen view follows.
    ///
    /// **Display only, and view-side.** Each is a [`sight::Sight`] of its own in
    /// that slot's [`SlotHud`](crate::slot_hud::SlotHud), fed by
    /// [`RaceSim::sight_target`] and projected through that slot's own chase camera
    /// and field of view, and told the slot's simulation lock exactly as the
    /// primary's is. A no-op with one view.
    ///
    /// Projects at the title's HUD aspect, as the primary's does, and a view
    /// narrower than that sees a wider vertical field than this assumes
    /// (`fit_vertical_fov`), so on a tall quadrant the brackets sit a little off
    /// the craft. **Chosen, not measured.**
    fn update_viewed_sights(&mut self, core: &SimRace) {
        // A network client draws its seat's one view through `self.sight`;
        // the per-slot reticles are for local split screen and windows.
        if core.outcome.seat.is_some() {
            return;
        }
        let primary = core.player_slot();
        for slot in (0..self.viewport_count()).filter(|&slot| slot != primary) {
            if let Some(held) = core.sim.sight_held(slot) {
                self.huds[slot].sight.set_held(held);
            }
            let target = core.sim.sight_target(slot);
            let screen = self.huds[slot].sight.screen();
            // The camera accessors follow the viewpoint; put the player's back
            // after, as the draw does.
            self.set_viewpoint(core, slot);
            let projected = target.and_then(|target| {
                let world = core.sim.world.ships[target as usize].physics.body.position;
                self.project_for_sight(core, world, screen, sight::DRAW_RANGE)
            });
            self.reset_viewpoint();
            let dt = core.sim.dt;
            let locked = core.sim.locks[slot].locked();
            let hud = &mut self.huds[slot];
            hud.sight_aim = target.zip(projected);
            hud.sight_state = hud.sight.follow(dt, projected, locked);
        }
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// Where `world` lands on a reticle's `screen`, through the camera being
    /// drawn (at the tick inside a tick, blended inside a draw).
    ///
    /// **The title's own virtual screen, not the window's.** The original
    /// projects into 480x272 because that *is* its screen; this engine
    /// letterboxes the same rectangle into whatever the window is, so the two
    /// agree exactly at the authored shape and drift a little as the display
    /// aspect is taken away from it. **Ours**, and the alternative - projecting
    /// at the window aspect - would put the reticle off the craft on an
    /// authored-size capture, which is the frame every comparison against the
    /// original is taken at. Off the reticle rather than off a constant,
    /// because Wipeout HD authors its HUD in 1920x1080 and the PSP titles in
    /// 480x272.
    ///
    /// `range` is the eye-space reach of the mark being placed ([`sight::project`]). The far
    /// plane is irrelevant here, the range test running before the projection, so this takes a
    /// value large enough never to clip a craft a mark would otherwise sit on.
    pub(crate) fn project_for_sight(
        &self,
        core: &SimRace,
        world: Vec3,
        screen: [f32; 2],
        range: f32,
    ) -> Option<sight::Projected> {
        let view = self.view(core);
        let projection = self.projection(core, screen[0] / screen[1], SIGHT_FAR, self.sight_fov);
        sight::project(view, projection * view, world, screen, range)
    }

    /// Where `world` lands on `screen` through stereo eye `eye` of the camera being drawn, or
    /// `None` behind it.
    fn sight_through_eye(
        &self,
        core: &SimRace,
        eye: oag_mesh::stereo::Eye,
        world: Vec3,
        screen: [f32; 2],
    ) -> Option<[f32; 2]> {
        let drawing = self.drawing_eye();
        self.set_eye(Some(eye));
        let view = self.view(core);
        let projection = self.projection(core, screen[0] / screen[1], SIGHT_FAR, self.sight_fov);
        self.set_eye(drawing);
        sight::to_screen(projection * view, world, screen)
    }

    /// Where the HUD draws `world`, whose mono position on `screen` is `mono`: as the stereo
    /// eye the HUD is drawn for sees it, which puts it at its own depth, else `mono`. What is
    /// drawn at all is the mono camera's to decide, so both eyes show it or neither: an eye
    /// moves only along the view's x and leaves `w` alone.
    pub(crate) fn hud_point(
        &self,
        core: &SimRace,
        world: Vec3,
        screen: [f32; 2],
        mono: [f32; 2],
    ) -> [f32; 2] {
        self.hud_eye()
            .and_then(|eye| self.sight_through_eye(core, eye, world, screen))
            .unwrap_or(mono)
    }

    /// Where a popup `rise` units above `at`, along the camera's up, lands on `screen`: the
    /// same camera as [`Self::project_for_sight`] and no range test, which is the reticle's
    /// own. `None` behind the camera. In stereo 3D the eye being drawn places it
    /// ([`Self::hud_point`]); the rise is along the mono camera's up.
    ///
    /// The original rises along the viewing craft's body up row; ours takes the camera's up,
    /// which the chase camera keeps close to it. That `0x00083f48` is this projection is read at
    /// confidence 55 (`docs/ghidra/functions/ps3-hdfury-eu/detonator-hud.md`, "The floating
    /// score").
    pub(crate) fn project_score_popup(
        &self,
        core: &SimRace,
        at: Vec3,
        rise: f32,
        screen: [f32; 2],
    ) -> Option<[f32; 2]> {
        let view = self.view(core);
        let up = Vec3::new(view.x_axis.y, view.y_axis.y, view.z_axis.y);
        let projection = self.projection(core, screen[0] / screen[1], SIGHT_FAR, self.sight_fov);
        let world = at + up * rise;
        let mono = sight::to_screen(projection * view, world, screen)?;
        Some(self.hud_point(core, world, screen, mono))
    }
}
