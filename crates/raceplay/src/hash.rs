//! [`RaceSim::state_hash`]: the race-level half of the determinism hash, over the
//! state that lives outside the world snapshot.
//!
//! Split out of `race.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change. Its tests are
//! `race/tests/hash.rs`.

use super::*;

impl RaceSim {
    /// Which craft's sight holds a lock, one bit per slot. Simulation state a client compares
    /// with the server's (`oag_net::weapon_sync`): a lock decides whom a fired missile follows.
    #[must_use]
    pub fn locked_mask(&self) -> u8 {
        self.locks
            .iter()
            .take(8)
            .enumerate()
            .fold(0, |mask, (slot, sight)| {
                mask | u8::from(sight.locked()) << slot
            })
    }

    /// A fingerprint of the race's rules and its field, whatever files the circuit came from:
    /// two titles that load one circuit from two copies start with a last bit of difference in
    /// a grid position, so a mixed room compares this where another compares
    /// [`Self::state_hash`].
    ///
    /// It covers who flies what and how (each craft's handling, armament and energy, the seats,
    /// the generator), how the race ends, and the laws and the weapon table it runs by, each
    /// through its `Debug` text, which spells a float exactly.
    #[must_use]
    pub fn rules_hash(&self) -> u64 {
        use std::fmt::Write as _;
        let mut text = String::new();
        let world = &self.world;
        for ship in &world.ships[..usize::from(world.ship_count).min(oag_gameplay::MAX_SHIPS)] {
            let _ = write!(
                text,
                "{:?}{:?}{:?}",
                ship.handling, ship.armament, ship.physics.shield
            );
        }
        for race in &world.race {
            let _ = write!(text, "{:?}{:?}", race.mode, race.laps_target);
        }
        let _ = write!(text, "{:?}{:?}", world.controllers, world.rng.snapshot());
        let _ = write!(
            text,
            "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
            self.weapons_on,
            self.allowed_weapons,
            self.weapon_pad_refresh,
            self.pickup_roster,
            self.weapon_pad_sets,
            self.physics_laws,
            self.hover_rig,
            // A Zone race's ending is models and a sound, read only where the disc has them.
            oag_title::destroyed::DestroyedCraft {
                zone_end: None,
                ..self.destroyed
            },
            self.class_gravity_scale,
            self.start_boost,
            self.scheme,
            (
                self.leach_drain,
                self.blast_push,
                self.bomb_reach,
                self.leach_beams,
                self.quake_hit,
                self.rocket_open_air,
                self.plasma_fall,
                self.missile_endings,
                self.own_craft_box_hides_track,
                self.surface_probe_lengths,
                self.weapon_shields,
            ),
        );
        // What an Eliminator is won and flown by.
        let _ = write!(
            text,
            "{:?}{:?}{:?}{:?}{:?}{:?}",
            self.eliminator_kill_target,
            self.score_law,
            self.flip_law,
            self.eliminator_wrong_way_kill,
            self.held_weapon_fires_after,
            self.respawn_destroyed,
        );
        if let Some(limit) = self.eliminator_time_limit {
            let _ = write!(text, "limit{limit}");
        }
        // Where a laid Mine or Bomb starts and how long a Mine lives.
        let _ = write!(
            text,
            "{:?}{:?}",
            self.laid_from_rear, self.laid_mines_outlive_the_last,
        );
        // When a craft is put back.
        let _ = write!(text, "{:?}", self.reset_triggers);
        self.movers.hash_rules(&mut text);
        // What a Zone Battle is won and flown by: its tuning, its target, and the ladder its
        // zones drive the engine up.
        if let Some(setup) = &self.zone_battle_setup {
            let _ = write!(text, "{setup:?}{:?}", self.zone);
        }
        if let Some(weapons) = &self.weapons {
            let weapons = weapons.for_class(&self.class);
            let _ = write!(text, "{weapons:?}");
        }
        let mut hasher = oag_core::hash::StateHasher::new();
        for byte in text.bytes() {
            hasher.write_u8(byte);
        }
        hasher.finish()
    }

    /// A fingerprint of what the simulation reads of the circuit: its collision, spline, lap
    /// course and pads, each through its `Debug` text, which spells a float exactly. Two copies
    /// of one circuit that agree here race alike; a client whose copy differs from the server's
    /// follows the server's state (`docs/networking/online-lobby.md`, "Two pressings of a disc").
    ///
    /// Walks the whole circuit, so a caller takes it once, when the race is loaded.
    #[must_use]
    pub fn circuit_hash(&self) -> u64 {
        use std::fmt::Write as _;
        let mut text = HashText(oag_core::hash::StateHasher::new());
        // The colliders, not the whole `CollisionWorld`: its broadphase is built by the first
        // query, so its text depends on whether one has run.
        let _ = write!(
            text,
            "{:?}{:?}{:?}{:?}{:?}",
            self.collision.colliders(),
            self.spline,
            self.course,
            self.speedup_pads,
            self.weapon_pads,
        );
        self.movers.hash_circuit(&self.collision, &mut text);
        text.0.finish()
    }

    /// One 64-bit fingerprint of everything this race carries from tick to tick.
    ///
    /// [`oag_gameplay::hash::hash_world`] plus the pad state, which lives here
    /// rather than in the world because a pad belongs to the track and not to a
    /// craft - `docs/gameplay/pickups.md` states that and this does not overturn
    /// it. The two are folded into one hasher rather than one hashing the
    /// other's output, so the result is a single stream.
    ///
    /// # Why the pad timers have to be in it
    ///
    /// This is the field the known-gap section of `docs/gameplay/pickups.md`
    /// uses as its worked example: **a pad refresh timer one tick out shifts
    /// every subsequent draw**, because a pad that is ready a tick earlier grants
    /// a pickup a tick earlier and moves the generator with it. Nothing about
    /// that shows in a ship's dynamics until the pickup itself differs, by which
    /// point the cause is thousands of ticks back.
    ///
    /// **Render-only state is not here** - the exhaust, the sparks, the boost
    /// kick, the airbrake flaps and the blast flashes all have their own
    /// generators and none of them may reach the simulation. See
    /// [`RaceView::boost_kick`].
    #[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
    #[must_use]
    pub fn state_hash(&self) -> u64 {
        let mut hasher = oag_core::hash::StateHasher::new();
        oag_gameplay::hash::write_world(&mut hasher, &self.world);

        for left in &self.weapon_pad_refresh_left {
            hasher.write_f32(*left);
        }
        // The broadphase caches, which are simulation state and not a cache in
        // the "can be recomputed" sense: a stale entry changes which tick a pad
        // is next measured on, and therefore which tick it triggers.
        // Every racer's row, not only the player's, and every slot of every row
        // whether or not a craft occupies it - the same argument the world hash
        // makes for its inactive ship slots.
        for row in &self.weapon_pad_distance {
            for distance in row {
                hasher.write_f32(*distance);
            }
        }
        for row in &self.pad_distance {
            for distance in row {
                hasher.write_f32(*distance);
            }
        }
        for current in self.weapon_pad_current {
            write_pad_index(&mut hasher, current);
        }
        for current in self.pad_current {
            write_pad_index(&mut hasher, current);
        }
        for previous in self.pad_previous_position {
            match previous {
                None => hasher.write_u8(0),
                Some(position) => {
                    hasher.write_u8(1);
                    hasher.write_vec3(position);
                }
            }
        }
        // Every slot, because every craft recovers now. Fixed length, so the
        // stream's shape does not depend on how many craft are on the grid.
        for cooldown in self.respawn_cooldown {
            hasher.write_u32(cooldown);
        }
        for run in self.respawns_in_a_row {
            hasher.write_u32(run);
        }
        for dwell in self.beneath_ticks {
            hasher.write_u32(dwell);
        }
        // What the beneath dwell counts depends on it, so it moves which tick
        // a craft is put back on as the dwell does.
        for wide in self.beneath_wide {
            hasher.write_u8(u8::from(wide));
        }
        // The second dwell, on the same terms: a stall counter one tick out moves
        // which tick a craft is put back on, and a respawn moves everything after
        // it.
        for dwell in self.stalled_ticks {
            hasher.write_u32(dwell);
        }
        // The original's distance dwell, on the same terms as the two above.
        for dwell in self.distant_ticks {
            hasher.write_u32(dwell);
        }
        // Where a reset puts each craft, and how fast: a crumb laid a tick
        // apart is a reset somewhere else.
        for crumbs in &self.breadcrumbs {
            crumbs.hash_into(&mut hasher);
        }
        for falls in &self.repeat_falls {
            falls.hash_into(&mut hasher);
        }
        for pinned in &self.pinned {
            pinned.hash_into(&mut hasher);
        }
        // Not a dwell but the same argument: this is *where* the player's next
        // recovery puts them, so two machines that disagree on it produce
        // different races the moment one is needed. See [`RaceSim::last_on_track`].
        //
        // The primary slot's, in the position the single scalar held, so a
        // one-person race hashes exactly as it did before the field became a
        // row per slot; then each other slot a person flies, in slot order. The
        // extra entries are present exactly when `controllers` (hashed with
        // the world) says a second person is in the race, so the stream's
        // shape is still a function of hashed state.
        hasher.write_u32(self.last_on_track[self.world.primary_slot()]);
        for slot in 0..self.last_on_track.len() {
            if slot != self.world.primary_slot() && self.world.person_flown(slot) {
                hasher.write_u32(self.last_on_track[slot]);
            }
        }
        // The respawn countdown and the kill credit: a craft one tick out on
        // its return is one tick out on every position after it, and a kill
        // credited to a different slot is a different Eliminator.
        // The AI kill floor: a kill one tick out lowers it a tick out, and the next opponent
        // under it lives or dies on that. Present only on a race with the rule, so a race
        // without one hashes as it did.
        if let Some(floor) = self.ai_kill_floor {
            hasher.write_f32(floor.floor);
        }
        for delay in self.respawn_delay {
            hasher.write_f32(delay);
        }
        for damager in self.last_damager {
            match damager {
                None => hasher.write_u8(0),
                Some(slot) => {
                    hasher.write_u8(1);
                    hasher.write_u8(slot);
                }
            }
        }

        for tick in self.last_weapon_hit {
            hasher.write_u64(tick);
        }

        // The lock of every slot holding a weapon that locks. The weapon is
        // hashed with the world, so the stream's shape is still a function of
        // hashed state, and a race that holds neither weapon hashes as it did
        // before the lock lived here.
        for (slot, lock) in self.locks.iter().enumerate() {
            let holds = matches!(
                self.world.ships[slot].pickup.weapon,
                Some(oag_tables::weapons::Weapon::Missile | oag_tables::weapons::Weapon::LeachBeam)
            );
            if holds && self.world.person_flown(slot) {
                hasher.write_u8(slot as u8);
                lock.hash_lock(&mut hasher);
            }
        }

        // Nothing at all on a circuit where nothing waits for a trigger.
        self.movers.hash_starts(&mut hasher);
        if self.movers.any_triggered() {
            self.extensions.hash_beacons(&mut hasher);
        }

        // Last, and nothing at all with no module: a vanilla stream keeps its shape.
        self.extensions.hash_into(&mut hasher);

        hasher.finish()
    }
}

/// Feeds formatted text to a hasher without building the string.
struct HashText(oag_core::hash::StateHasher);

impl std::fmt::Write for HashText {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        for byte in text.bytes() {
            self.0.write_u8(byte);
        }
        Ok(())
    }
}

/// A pad index for [`RaceSim::state_hash`], with a discriminant byte.
///
/// Or "not on a pad" hashes the same as "on pad zero", which is precisely the
/// edge the trigger is built on.
pub(super) fn write_pad_index(hasher: &mut oag_core::hash::StateHasher, index: Option<usize>) {
    match index {
        None => hasher.write_u8(0),
        Some(index) => {
            hasher.write_u8(1);
            hasher.write_u32(index as u32);
        }
    }
}
