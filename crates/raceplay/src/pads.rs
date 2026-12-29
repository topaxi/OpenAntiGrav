//! Speed pads and weapon pads: the swept test a craft crosses one with, and
//! what each class does when it fires.
//!
//! Split out of `race.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change. Its tests are
//! `race/tests/pads.rs`.

use super::*;

/// The points a craft's tick is tested at: one, or the steps of a sweep.
pub(super) struct Sweep {
    points: [Vec3; Race::PAD_SWEEP_STEPS as usize],
    count: usize,
}

impl std::ops::Deref for Sweep {
    type Target = [Vec3];

    fn deref(&self) -> &[Vec3] {
        &self.points[..self.count]
    }
}

impl Race {
    /// Below this much movement in a tick, the pad test is swept instead of a
    /// point.
    ///
    /// `Pad_SweptTest`'s `25.0`. It reads backwards at first - the *slow* case
    /// gets the more careful test - and the reason is that the interpolation is
    /// only worth anything when the step is short enough that four samples cover
    /// it. Past this the ship has moved further than a pad is deep and four points
    /// would not close the gap either, so the original stops paying for them.
    /// Confidence 88: measured live against a running PPSSPP session - a
    /// stationary or driving craft never crosses it (`0.000162`/`0.778459`
    /// units of movement observed), a scripted 200-unit same-tick teleport
    /// does (`199.999969`, confirmed to take the direct-test branch by
    /// breakpoint). See `pads.md`'s `Pad_SweptTest` section.
    pub(super) const PAD_SWEEP_LIMIT: f32 = 25.0;

    /// How many interpolated points the swept test checks.
    ///
    /// `Pad_SweptTest` walks `t = 0.25, 0.5, 0.75, 1.0` - the destination is
    /// included and the origin is not, because the origin was this test's
    /// destination last tick.
    pub(super) const PAD_SWEEP_STEPS: u32 = 4;

    /// How far the ship moved since the last pad test, and the path it swept.
    ///
    /// One computation shared by both pad triggers, because the original's two -
    /// `Pads_TestCraft` and `WeaponPads_TestCraft` - run in the same craft
    /// update against the same recorded previous position. Computing it twice
    /// would be harmless today and wrong the moment either advanced the record,
    /// which is exactly the mistake `pad_previous_position.replace` invites.
    ///
    /// The sweep's destination is included and its origin is not, because the
    /// origin was the previous test's destination. A stationary ship and a long
    /// jump both fall through to the single point: interpolating a zero-length
    /// step adds nothing, and interpolating a long one does not close the gap.
    pub(super) fn pad_sweep(&mut self, slot: usize, position: Vec3) -> (f32, Sweep) {
        let previous = self.core.sim.pad_previous_position[slot].replace(position);
        let moved = previous.map_or(f32::INFINITY, |from| position.distance(from));
        let mut sweep = Sweep {
            points: [position; Self::PAD_SWEEP_STEPS as usize],
            count: 1,
        };
        if let Some(from) = previous
            && (0.0..Self::PAD_SWEEP_LIMIT).contains(&moved)
            && moved > 0.0
        {
            sweep.count = sweep.points.len();
            for (point, step) in sweep.points.iter_mut().zip(1u16..) {
                *point = from.lerp(position, f32::from(step) / Self::PAD_SWEEP_STEPS as f32);
            }
        }
        (moved, sweep)
    }

    /// Which way the speed pad under the ship pushes, or `None` if there is none.
    ///
    /// Reimplements `Pads_TestCraft` (`0x08887144`) and the two functions under
    /// it. Called once a tick with the position the tick *starts* at, and returns
    /// the direction `oag_physics`' step-15 term needs; see
    /// [`oag_physics::forces::Environment::pad_hit`], which is deliberately a
    /// per-tick containment answer rather than an entry edge.
    ///
    /// Also does the two things that happen on **entering a new** pad, because
    /// both are edges on the same value the original latches at `craft+0x1d0`:
    /// the Zone score, and arming the exhaust flare.
    ///
    /// `moved` and `sweep` come from [`Self::pad_sweep`] and are shared with
    /// [`SimRace::test_weapon_pads`], because the original's two trigger functions
    /// run in the same craft update against the same previous position.
    pub(super) fn test_speedup_pads(
        &mut self,
        slot: usize,
        position: Vec3,
        moved: f32,
        sweep: &[Vec3],
    ) -> Option<Vec3> {
        if self.core.sim.speedup_pads.is_empty() {
            return None;
        }

        let mut hit = None;
        for (index, pad) in self.core.sim.speedup_pads.iter().enumerate() {
            // The broadphase. Spend the distance travelled, and skip until it is
            // used up. `moved` is infinite on the first tick, so every pad is
            // measured once before any of them is skipped.
            self.core.sim.pad_distance[slot][index] -= moved;
            if self.core.sim.pad_distance[slot][index] > 0.0 {
                continue;
            }

            // Measured from the destination, which is where the cache has to be
            // correct from for the next tick's subtraction to mean anything.
            self.core.sim.pad_distance[slot][index] = pad.distance(position.to_array());

            // First pad wins. The cache above is still updated for every pad whose
            // turn it was, or a skipped one would keep a stale distance forever.
            if hit.is_none()
                && sweep.iter().any(|point| pad.contains(point.to_array()))
                && let Some(direction) = pad.direction()
            {
                hit = Some((index, Vec3::from_array(direction)));
            }
        }

        // Everything below is the *edge*, and it is deliberately outside the loop:
        // two pads overlapping on one tick is one entry, not two, matching the
        // original's single `craft+0x1d0` slot and its single `DAT_08b3435c` flag,
        // which `Zone_Update` (`0x0882f5cc`) consumes and clears once per tick.
        let entered = hit.map(|(index, _)| index);
        // Detonator: a speed pad gives no force, no timer and no plume; each entry charges the
        // EMP and plays `WEAPONPICKUP` instead (`Craft_ApplySpeedPad`'s mode-14 arm,
        // `docs/ghidra/functions/ps3-hdfury-eu/detonator-emp.md`, "Pads charge, they do not
        // boost"). Re-armed by the same edge as the boost: off every pad, then on one.
        let charges = self
            .core
            .sim
            .detonator
            .as_ref()
            .is_some_and(|detonator| detonator.speed_pads_charge);
        if charges {
            if entered != self.core.sim.pad_current[slot] {
                self.core.sim.pad_current[slot] = entered;
                if let Some(index) = entered {
                    self.core.sim.extensions.pad_entered(slot, index, false);
                    if slot == self.core.sim.world.primary_slot() {
                        self.core.sim.charge_emp(slot);
                        self.core.sim.cues.push(oag_gameplay::cue::CueEvent::new(
                            oag_gameplay::cue::Cue::WeaponPickup,
                            slot,
                        ));
                    }
                }
            }
            return None;
        }
        // A simulation mod's `scale-pad` (`crate::extensions`), the pad's race-wide factor
        // times the slot's: exactly 1.0 without a module. It scales the push alone; at 0
        // the pad gives no push, and the entry below pays no plume, sound, boost count
        // or Zone score (chosen). The edge and the cache are the pad's as ever, and the
        // module hears every entry.
        let factor = entered.map_or(1.0, |index| {
            self.core.sim.extensions.pad_factor(slot, index)
        });
        if entered != self.core.sim.pad_current[slot] {
            self.core.sim.pad_current[slot] = entered;
            if let Some(index) = entered {
                self.core.sim.extensions.pad_entered(slot, index, false);
            }
            if entered.is_some() && factor > 0.0 {
                self.core.xp_speed_pad(slot);
                self.core.sim.meter_pad(slot);
                // The prototype's own post, on every new pad its meter counts.
                if self.core.sim.world.ships[slot].armament.pad_meter.is_some()
                    && self.core.sim.world.controllers[slot].is_human()
                {
                    self.core.sim.cues.push(oag_gameplay::cue::CueEvent::new(
                        oag_gameplay::cue::Cue::SpeedupPadProto,
                        slot,
                    ));
                }
                // The lap table's third column: `Ship_ApplySpeedupPad` adds one to the
                // human craft's own per-lap counter on this same edge (`craft+0x900 +
                // lap * 0x10 + 0x94`, its only writer). See [`RunStats`]. This machine's
                // craft alone: a network race's other people are human too.
                if slot == self.core.sim.recorder_slot()
                    && self.core.sim.world.controllers[slot].is_human()
                {
                    let lap = self.core.sim.world.race[slot].lap;
                    self.core.sim.run_stats.count_boost(lap);
                }
                // Zone mode only. `Ship_ApplySpeedupPad` raises its flag under
                // the mode selector `zone-mode.md` identifies.
                // **Whichever slot a person flies, not slot 0** - the same
                // single crossing while slot 0 is the only human, and the
                // score lands on the craft that actually crossed. Zone has no
                // AI field today, so this gate is about who is being scored
                // for rather than about excluding opponents.
                if self.core.sim.world.controllers[slot].is_human()
                    && self.core.sim.world.mode() == Mode::Zone
                {
                    self.core.sim.world.race[slot].score += oag_race::zone::SPEEDUP_PAD_SCORE;
                }
                // Zone Battle: `ScoreSpeedPad` on any racer's bar (craft bit `0x4000000`).
                self.core.sim.zone_battle_pad(slot);
                // The visual, on the same edge and with the same **fixed**
                // duration the original uses. `ExhaustFlare_OnSpeedupPad`
                // (`0x08904f10`) is called from exactly here in
                // `Ship_ApplySpeedupPad`, inside its new-pad branch, and stores a
                // code literal - **not** `<SpeedupPads time>`. So the flare
                // outlives the force rather than expiring with it; see
                // `oag_fx::exhaust::BOOST_SECONDS`, which is where the reason
                // is written down.
                //
                // **The craft that crossed the pad, whichever it is.** Every
                // racer carries its own `Exhaust`, so an opponent's boost shows
                // as an opponent's plume rather than as the player's - the
                // original arms `ExhaustFlare_OnSpeedupPad` from inside the
                // per-craft update, with that craft's own flare.
                #[cfg(feature = "fx")]
                self.boost_plume(slot);
                #[cfg(feature = "view")]
                crate::stage::stage!(self).fire_zoom_boost(&self.core, slot);
                // The sound is on the same edge and from the same branch:
                // `Ship_ApplySpeedupPad` calls `Sound_Play(..., "SPEEDUPPAD",
                // ...)` here, immediately beside `ExhaustFlare_OnSpeedupPad`.
                // The two used to differ only in that this port had no audio
                // system - see pads.md's own "Not determined" entry, which this
                // closes.
                //
                // **Whichever craft crossed, and that is the original's own
                // shape**: `ExhaustFlare_OnSpeedupPad` plays the cue off the
                // craft's emitter (`craft+0x50`) rather than off a global, so a
                // rival's pad arrives from where the rival is. This used to be
                // gated to slot 0 because nothing here could pan; the audio
                // layer decides how to place it now. See
                // `oag_sound::sfx::Placement::CraftUnlessPlayer`, which
                // carries the one hypothesis that split rides on.
                // 2048 posts a second cue on the same edge, the team's layer.
                for cue in [
                    oag_gameplay::cue::Cue::SpeedupPad,
                    oag_gameplay::cue::Cue::SpeedupPadTeam,
                ] {
                    self.core
                        .sim
                        .cues
                        .push(oag_gameplay::cue::CueEvent::new(cue, slot));
                }
            }
        }

        if factor == 0.0 {
            return None;
        }
        // The direction's length is the push's scale (`Environment::pad_hit`); the jump
        // lift the physics adds to it is not scaled (chosen).
        hit.map(|(_, direction)| {
            if factor == 1.0 {
                direction
            } else {
                direction * factor
            }
        })
    }
}

impl SimRace {
    /// Crosses the ship against the track's weapon pads, granting a pickup.
    ///
    /// Reimplements `WeaponPads_TestCraft` (`0x0888727c`), which
    /// `docs/ghidra/functions/psp-pulse-usa/pads.md` reads as "the exact mirror
    /// of `Pads_TestCraft`" for the `world+0x10c` list - same swept test, same
    /// per-racer distance cache. So the broadphase and the sweep below are
    /// [`Race::test_speedup_pads`]' verbatim, and what differs is only what
    /// happens on a hit.
    ///
    /// # Three things happen here and one of them is partly recovered
    ///
    /// Worth separating at the call site rather than only in
    /// `docs/gameplay/pickups.md`, because they are easy to read as one ported
    /// branch:
    ///
    /// 1. **Stamping the pad** with `<WeaponPad refresh_time>` is the whole of
    ///    what the original's `WeaponPads_TestCraft` does on a hit, at confidence
    ///    90. It is done here on **any** hit, including one that grants nothing.
    /// 2. **Granting a pickup at all** is ours. No pickup-grant call site has
    ///    been found, so a crossing handing something over is this project's
    ///    reading of what a weapon pad is for. What is read is the gate around
    ///    it: `Ship_TestWeaponPads` (`0x0883efb4`) asks the pad only with an
    ///    **empty slot** and raises its grant request only with the Autopilot's
    ///    running bit clear (`0x0883f0c0`), so a craft flying the pickup is handed
    ///    nothing while the pad is still stamped. That half is
    ///    [`oag_title::weapons::Weapons::autopilot_pad_grants`].
    /// 3. **Only granting into an empty slot** agrees with that gate, with one
    ///    divergence: the original does not ask the pad at all while the slot is
    ///    full, so a full craft leaves the pad unstamped there, and here it
    ///    stamps. Left as it was, which costs a full craft the pad's cooldown
    ///    and cannot hand out two pickups from one crossing.
    ///
    /// Called once a tick with the position the tick *starts* at, like the speed
    /// pad's, and **after** it, so both spend the same `moved` and neither can
    /// see a position the other has already advanced past.
    pub(super) fn test_weapon_pads(
        &mut self,
        slot: usize,
        position: Vec3,
        moved: f32,
        sweep: &[Vec3],
    ) {
        if self.sim.weapon_pads.is_empty() {
            return;
        }

        // `WeaponPad_UpdateRefreshTimer` (`0x0892c034`): every pad counts its own
        // stamp down by `dt`, floored at zero, whether or not anything is near
        // it. Outside the hit loop because the original runs it as the class's
        // `update` method on every pad, every tick.
        // **Once a tick, not once a craft.** The timer belongs to the pad, so
        // the first craft through it is the one that runs the countdown and the
        // other seven read what it left. The primary slot is stepped first,
        // every tick: the player step runs before the opponents', lowest
        // person first, and the primary is always a person - slot 0 unless
        // slot 0 is handed to the AI.
        if slot == self.sim.world.primary_slot() {
            for left in &mut self.sim.weapon_pad_refresh_left {
                *left = (*left - self.sim.dt).max(0.0);
            }
        }

        let mut hit = None;
        for (index, pad) in self.sim.weapon_pads.iter().enumerate() {
            self.sim.weapon_pad_distance[slot][index] -= moved;
            if self.sim.weapon_pad_distance[slot][index] > 0.0 {
                continue;
            }
            self.sim.weapon_pad_distance[slot][index] = pad.distance(position.to_array());

            if hit.is_none() && sweep.iter().any(|point| pad.contains(point.to_array())) {
                hit = Some(index);
            }
        }

        // The edge, outside the loop for the same reason the speed pad's is: two
        // pads overlapping on one tick is one entry.
        if hit == self.sim.weapon_pad_current[slot] {
            return;
        }
        self.sim.weapon_pad_current[slot] = hit;
        let Some(index) = hit else {
            return;
        };
        // A simulation mod hears every entry, cooling down or not.
        self.sim.extensions.pad_entered(slot, index, true);

        // Detonator: a weapon pad hands out nothing and charges the EMP once per pad, again
        // only after another weapon pad or the next start-line crossing (`Ship_TestWeaponPad`,
        // `detonator-emp.md`). Not while the Autopilot flies the craft: the original's test
        // excludes its running bit, and this project's autopilot stands in for it (chosen).
        if let Some(detonator) = &self.sim.detonator
            && detonator.weapon_pads_charge
        {
            let pad = u16::try_from(index).ok();
            let emp = &self.sim.world.detonator.emp;
            if slot == self.sim.world.primary_slot()
                && !self.sim.flown_for_the_player(slot)
                && emp.weapon_pad != pad
            {
                self.sim.world.detonator.emp.weapon_pad = pad;
                self.sim.charge_emp(slot);
            }
            return;
        }

        // Point 1 above. Unconditional, and before the grant, so a pad that
        // hands nothing over is still spent.
        if self.sim.weapon_pad_refresh_left[index] > 0.0 {
            // Still cooling down. The stamp is not refreshed - re-stamping would
            // make a craft parked on a pad hold it inert forever, and the
            // original cannot reach this branch at all: its timer is what
            // `Pad_ContainsPoint` is asked about before the hit is reported.
            return;
        }
        // A craft whose `<WeaponSet>` holds nothing of the pad's class is not answered, and
        // the pad is left unstamped for the next one.
        if !self.sim.pad_answers(slot, index) {
            self.sim.refuse_pad(slot, index);
            return;
        }
        self.sim.weapon_pad_refresh_left[index] = self.sim.weapon_pad_refresh;
        // The pad answered: 2048 posts `ActivateWPad` and the class's `WPickup_<n>` here, on
        // the stamp and before the grant's own gates
        // (`docs/ghidra/functions/vita-2048-eu-v104/pad-sounds.md`, "Weapon pads"). Silent on a
        // title whose banks do not name them.
        let class = match self.sim.weapon_pads[index].set.class {
            oag_vex::pads::PadClass::Offensive => Some(oag_gameplay::cue::Cue::WeaponPadOffensive),
            oag_vex::pads::PadClass::Defensive => Some(oag_gameplay::cue::Cue::WeaponPadDefensive),
            oag_vex::pads::PadClass::Other => None,
        };
        if let Some(class) = class {
            for cue in [oag_gameplay::cue::Cue::WeaponPadActivate, class] {
                self.sim
                    .cues
                    .push(oag_gameplay::cue::CueEvent::new(cue, slot));
            }
        }

        // **Nothing is granted to a craft whose Autopilot runs**, on any slot, an
        // opponent on this project's Autopilot included: `Ship_TestWeaponPads`
        // (`0x0883efb4`) raises the grant request only with `craft+0x1b8 & 0x800`
        // clear (`0x0883f0c0`), after `WeaponPads_TestCraft` has stamped the pad,
        // so the stamp above stays. Read statically on Pulse, confidence 80 - see
        // [`oag_title::weapons::Weapons::autopilot_pad_grants`].
        if self.sim.world.ships[slot].autopilot_timer > 0.0 && !self.sim.autopilot_pad_grants {
            return;
        }

        // Points 2 and 3.
        if !self.sim.world.ships[slot].pickup.is_empty() {
            return;
        }
        let Some(weapons) = self.sim.weapons.as_deref() else {
            return;
        };
        let Some(table) = weapons.pickups_for(&self.sim.class) else {
            return;
        };
        // A mod's own pickup, drawn beside the title's weapons at its `[[pickup.odds]]`.
        let with_mod;
        let mod_odds = self.sim.extensions.pickup_odds(&self.sim.class);
        let table = if mod_odds.is_empty() {
            table
        } else {
            let mut modded = table.clone();
            modded.odds.extend(mod_odds);
            with_mod = modded;
            &with_mod
        };
        // **The `human` column for a person's craft and the `ai` column for the rest**, and
        // the player's is blended with `front`/`back` by their place - which is
        // the original's own arrangement, recovered from `WeaponPickup_Grant`
        // (`0x08861d20`). The AI's column is spent flat, so an opponent's odds do
        // not depend on where it is; the rubber-banding is aimed at the player.
        // See `docs/gameplay/pickups.md`.
        // **Whichever slot a person flies**: their own place, their own column.
        let who = if self.sim.world.person_flown(slot) {
            oag_weapons::pickup::Driver::Human {
                place: self.places()[slot],
                field: self.sim.world.ship_count,
            }
        } else {
            oag_weapons::pickup::Driver::Ai
        };
        // HD's AI draw writes the slot without comparing the previous grant.
        let roster = self.sim.pickup_roster;
        let last = match roster {
            Some(roster) if who == oag_weapons::pickup::Driver::Ai && !roster.ai_refuses_repeat => {
                None
            }
            _ => self.sim.world.ships[slot].pickup.last,
        };
        // HD's one-live exclusions (`docs/ghidra/functions/ps3-hdfury-eu/pickup-draw.md`).
        let mut excluded: Vec<oag_tables::weapons::Weapon> = roster
            .map_or(&[][..], |roster| roster.exclusions)
            .iter()
            .filter(|exclusion| {
                held_or_running(&self.sim.world, exclusion.weapon) >= exclusion.limit
            })
            .map(|exclusion| exclusion.weapon)
            .collect();
        // They never take out all the mode allows. No roster of HD's can be emptied by them;
        // a 2048 event's one- or two-weapon set can, and its pads would fall silent
        // (chosen: `docs/ghidra/functions/ps3-hdfury-eu/pickup-draw.md`, "Cross-title").
        let allowed_list = &self.sim.allowed_weapons;
        if !allowed_list.is_empty() && allowed_list.iter().all(|w| excluded.contains(w)) {
            excluded.clear();
        }
        // A yellow pad hands out offensive weapons alone and a green pad defensive ones: the
        // other class's weights leave the roll, as both of 2048's draws leave them out of the
        // total (`docs/gameplay/pickups.md`, "2048's pad sets"). After the fallback above, so
        // it can never reopen the other class. A mod's own pickup is in no class.
        if let Some(sets) = self.sim.weapon_pad_sets {
            let class = match self.sim.weapon_pads[index].set.class {
                oag_vex::pads::PadClass::Offensive => Some(sets.offensive),
                oag_vex::pads::PadClass::Defensive => Some(sets.defensive),
                oag_vex::pads::PadClass::Other => None,
            };
            if let Some(class) = class {
                excluded.extend(
                    table
                        .odds
                        .iter()
                        .map(|&(weapon, _)| weapon)
                        .filter(|weapon| {
                            !class.contains(weapon)
                                && !matches!(weapon, oag_tables::weapons::Weapon::Extension(_))
                        }),
                );
            }
        }
        // The craft's own `<WeaponSet>`, on every pad: a weapon it clears leaves the roll the
        // same way. After the fallback above for the same reason as the class.
        let set = self.sim.world.ships[slot].armament.set;
        excluded.extend(
            table
                .odds
                .iter()
                .map(|&(weapon, _)| weapon)
                .filter(|&weapon| !set.holds(weapon)),
        );
        // The title's pickup roster for this mode, or a 2048 event's weapon set; `None`
        // with neither - the same "empty is no restriction" reading
        // `SimSetup::allowed_weapons`'s own doc comment gives. AI slots are gated
        // the same as the player's: on HD that is read (both draws gate on the
        // mask); for a 2048 event's `WeaponSetDefinition` it is **chosen, not
        // measured**, since no consumer of it has been found in `eboot.elf`.
        let allowed = (!self.sim.allowed_weapons.is_empty()).then_some(&*self.sim.allowed_weapons);
        let drawn = oag_weapons::pickup::draw(
            &mut self.sim.world.rng,
            table,
            who,
            last,
            allowed,
            roster.map(|roster| roster.player_order),
            &excluded,
        );
        if let Some(weapon) = drawn {
            let pickup = &mut self.sim.world.ships[slot].pickup;
            pickup.grant(weapon);
            self.xp_weapon_pad(slot);
            let pickup = &mut self.sim.world.ships[slot].pickup;
            // A simulation mod's `pickup-roll`: this grant becomes the mod's own pickup,
            // with `last` still the drawn weapon, so the title's repeat rule is unchanged.
            if let Some(kind) = self.sim.extensions.rolls(slot, weapon) {
                pickup.weapon = Some(oag_tables::weapons::Weapon::Extension(kind));
            }
            // The announcer names what the person who drew it now holds (2048's
            // `WeaponPickup_DrawPerson`, `vita-2048-eu-v104/pickup-voice.md`); silent for a mod's
            // pickup and where the title loads no line.
            let held = pickup.weapon.and_then(oag_gameplay::cue::PickupVoice::of);
            if slot == self.sim.world.primary_slot()
                && let Some(voice) = held
            {
                self.sim.cues.push(oag_gameplay::cue::CueEvent::new(
                    oag_gameplay::cue::Cue::PickupVoice(voice),
                    slot,
                ));
            }
        }
    }
}

/// What each class of pad hands out in this race: the title's sets, or for a track file whose
/// author marked a pad [`WeaponPadSets::AUTHORED`](oag_title::weapon_pad::WeaponPadSets::AUTHORED),
/// whatever the title has of its own. A disc circuit's pad classes are read off its node names
/// and filter only where the title does.
pub(crate) fn pad_sets(
    title: &oag_title::Title,
    track_file: bool,
    pads: &[oag_vex::pads::PadVolume],
) -> Option<oag_title::weapon_pad::WeaponPadSets> {
    let marked = |pad: &oag_vex::pads::PadVolume| pad.set.class != oag_vex::pads::PadClass::Other;
    if track_file && pads.iter().any(marked) {
        Some(oag_title::weapon_pad::WeaponPadSets::AUTHORED)
    } else {
        title.weapon_pad_sets.map(|sets| sets.value)
    }
}

/// How many of `weapon` the field holds or runs: every craft holding one, plus a LeachBeam's live
/// beams or a Quake's wave in flight. Counted from the grant, as the original's words are; a
/// Cannon firing its clip is still held.
fn held_or_running(world: &oag_gameplay::World, weapon: oag_tables::weapons::Weapon) -> u8 {
    use oag_tables::weapons::Weapon;
    let held = world.ships[..world.ship_count as usize]
        .iter()
        .filter(|ship| ship.pickup.weapon == Some(weapon))
        .count();
    let running = match weapon {
        Weapon::LeachBeam => world.leach_beams_live(),
        Weapon::Quake => usize::from(world.quake.is_some()),
        _ => 0,
    };
    u8::try_from(held + running).unwrap_or(u8::MAX)
}
