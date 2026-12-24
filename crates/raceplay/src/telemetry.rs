//! What a running race says about itself: one tick's telemetry, the wrong-way
//! test, and the HUD's readout.
//!
//! Split out of `race.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change.

use super::*;

/// One tick's worth of what the simulation did, for a log or an overlay.
///
/// Everything here is read out of the state *after* a step; nothing in it is an
/// input to the next one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Telemetry {
    /// Ticks elapsed since the race began.
    pub tick: u64,
    /// Where the ship is.
    pub position: Vec3,
    /// How fast it is going, in world units per second.
    pub speed: f32,
    /// Probes in contact over two: `0.0`, `0.5` or `1.0`.
    pub grounded: f32,
    /// Distance to the nearest spline sample.
    pub spline_distance: f32,
    /// Height above that sample along its own up axis. Negative is below the
    /// surface line.
    pub height_above_spline: f32,
    /// What the craft is carrying, if anything.
    ///
    /// Here so `--race --screenshot`'s own log answers "did the pad grant
    /// anything" without a debugger. It is the question every weapon capture
    /// starts with, and a HUD icon in a screenshot is a poor way to ask it.
    pub pickup: Option<oag_tables::weapons::Weapon>,
    /// How many projectiles are in the air.
    pub projectiles: usize,
}

impl SimRace {
    /// What the ship did, as of the last tick.
    #[must_use]
    pub fn telemetry(&self) -> Telemetry {
        let ship = self.ship();
        let position = ship.physics.body.position;
        let (spline_distance, height_above_spline) = self.sim.spline.nearest(position).map_or(
            (f32::NAN, f32::NAN),
            |(_, sample, distance)| {
                let up = (-Vec3::from_array(sample.down)).normalize_or_zero();
                (distance, (position - Vec3::from_array(sample.pos)).dot(up))
            },
        );

        Telemetry {
            tick: self.sim.world.tick,
            position,
            speed: ship.physics.body.linear_velocity.length(),
            pickup: ship.pickup.weapon,
            projectiles: self.sim.world.projectiles.live(),
            grounded: ship.physics.grounded,
            spline_distance,
            height_above_spline,
        }
    }

    /// Whether the ship is pointing back down the track.
    ///
    /// `dot(craft_forward, sample.tangent) < 0`. **The tangent, not the sample
    /// index** - `HANDOVER.md` records index order as unusable for this, because
    /// `Spline::from_track` concatenates paths in file order rather than travel
    /// order, and on a slow capture most windows step by zero. The dot product has
    /// neither failure mode and reads `+0.9999` against `-0.9999`.
    ///
    /// [`ai_order`] did not change that. It gives the *drivers* a travel-ordered
    /// view; this reads `Spline::nearest`, which is still the whole table in
    /// file order, and has to be - the player can be anywhere the track is,
    /// including on a branch the lap never drives.
    ///
    /// `false` when the ship is not near the spline at all, which is the safe way
    /// round: a spurious warning is worse than a missing one.
    #[must_use]
    pub fn wrong_way(&self) -> bool {
        self.sim.wrong_way_for(self.player_slot())
    }
}

impl RaceSim {
    /// [`SimRace::wrong_way`] for the craft in `slot`.
    #[must_use]
    pub fn wrong_way_for(&self, slot: usize) -> bool {
        let ship = &self.world.ships[slot];
        let Some((_, sample, _)) = self.spline.nearest(ship.physics.body.position) else {
            return false;
        };
        let tangent = Vec3::from_array(sample.tangent).normalize_or_zero();
        ship.physics.body.forward().dot(tangent) < 0.0
    }
}

impl Race {
    #[cfg(feature = "view")]
    /// The other craft as the 2048 dialect's radar places them, relative to `slot`'s craft:
    /// dot `N` follows grid slot `N` (`oag_hud::radar`). A slot past the field, `slot` itself and
    /// a craft sitting on `slot`'s hide their dots.
    fn radar_blips(&self, slot: usize) -> [Option<oag_hud::radar::Blip>; oag_hud::radar::DOTS] {
        let world = &self.core.sim.world;
        let me = &world.ships[slot].physics.body;
        let (forward, right) = (me.forward().to_array(), me.right().to_array());
        std::array::from_fn(|other| {
            if other == slot || other >= usize::from(world.ship_count) {
                return None;
            }
            let offset = world.ships[other].physics.body.position - me.position;
            oag_hud::radar::Blip::from_offset(offset.to_array(), forward, right)
        })
    }

    #[cfg(feature = "view")]
    /// The other craft as HD's rear-proximity indicator sees them, relative to `slot`'s craft:
    /// the along-track gap (`oag_hud::proximity::wrapped_gap` over each craft's progress) and
    /// the direction to it against `slot`'s right axis. `None` for `slot` itself, a slot past the
    /// field, an inactive craft or before the first progress fix.
    fn proximity_craft(
        &self,
        slot: usize,
    ) -> [Option<oag_hud::proximity::Candidate>; oag_hud::radar::DOTS] {
        let world = &self.core.sim.world;
        let Some(course) = self.core.sim.course.as_deref() else {
            return [None; oag_hud::radar::DOTS];
        };
        let me = &world.ships[slot];
        let Some(mine) = me.standing.progress else {
            return [None; oag_hud::radar::DOTS];
        };
        let right = me.physics.body.right();
        std::array::from_fn(|other| {
            if other == slot || other >= usize::from(world.ship_count) {
                return None;
            }
            let craft = &world.ships[other];
            let theirs = craft.standing.progress.filter(|_| craft.active)?;
            let direction =
                (craft.physics.body.position - me.physics.body.position).normalize_or_zero();
            Some(oag_hud::proximity::Candidate {
                gap: oag_hud::proximity::wrapped_gap(mine, theirs, course.length()),
                right: direction.dot(right),
            })
        })
    }

    #[cfg(feature = "view")]
    /// What the HUD shows, as of the last tick.
    ///
    /// Separate from [`Telemetry`], which is a log line and carries diagnostics
    /// no player sees. The fields with no source yet are left at their "unknown"
    /// value rather than filled with a plausible number - `lap` and `place` read
    /// zero, and [`oag_hud`] omits a widget rather than claiming a value it does
    /// not have. See `docs/ui/hud.md`.
    #[must_use]
    pub fn readout(&self) -> oag_hud::Readout {
        self.readout_for(self.core.player_slot())
    }

    #[cfg(feature = "view")]
    /// What the HUD of the view that follows `slot` shows.
    ///
    /// [`Self::readout`] for the primary slot, which is the full-screen HUD. A
    /// split-screen race draws one per viewed slot. Every number comes off that
    /// slot's craft and race state; the bars animate from that slot's
    /// [`SlotHud`](super::slot_hud::SlotHud). **Primary only**, and left empty for
    /// any other slot: the split gap, which compares laps against the primary's
    /// stored best. The message lines are per slot (`SlotHud::messages`), each
    /// person's own. The Zone
    /// colour grade the caller fills in is one per scene.
    #[must_use]
    pub fn readout_for(&self, slot: usize) -> oag_hud::Readout {
        let primary = slot == self.core.player_slot();
        let ship = &self.core.sim.world.ships[slot];
        let hud = &self.view.huds[slot];
        // A person's view after their own crossing, while the others race on: the
        // lap counter holds at the target, the clocks at the moment they finished,
        // and a standing line says so. See `Self::finished_view`.
        let finished = self.finished_view(slot);
        let sim = self.core.sim_readout(slot);
        let held = sim.pickup;
        // A gifted craft's HUD never runs the grant announcement: the ammo cluster stands in.
        let gift = self
            .core
            .sim
            .gift_cannon_of(slot)
            .map(|gift| oag_hud::GiftBar {
                rounds: ship.pickup.cannon_rounds,
                full: gift.full(),
                held_for: hud.held_for,
            });
        let mut readout = oag_hud::Readout {
            shield_drain_fraction: hud.shield_fraction_left(ship.physics.shield_pickup_timer),
            zone_target: self.view.zone_target,
            // The colour grade lives on `crate::Scene`, not on the
            // simulation, so the two draw sites that have both fill this in -
            // see `Scene::zone_stage`. Zero here means "no grade", which is what
            // rung zero already reads as: unnamed.
            zone_stage: 0,
            zone_next_in: None,
            ext: oag_hud::ext_draws::Outputs {
                pickup_look: hud.pickup_look.clone(),
                ..self.core.sim.extensions.hud(slot, self.core.sim.world.tick)
            },
            detonator: self
                .core
                .sim
                .detonator_cannon()
                .filter(|_| primary)
                .zip(self.core.sim.detonator_stage())
                .map(|(cannon, stage)| {
                    let emp = self.core.sim.detonator_emp().unwrap_or((0, false));
                    let medal = super::detonator_hud::medal(cannon.score, self.view.medal_targets);
                    super::detonator_hud::readout(cannon, stage, emp, medal, &hud.chain)
                }),
            cell_medals: self
                .view
                .medal_targets
                .filter(|_| primary)
                .map(|targets| (targets, self.view.medal_rung)),
            score_popups: self.score_popups(slot),
            campaign_event: self.view.campaign_event,
            // The reticle, whatever it is doing. `Sight::visible` is what
            // decides whether anything reaches the screen, so this is passed
            // unconditionally rather than gated here - the brackets are watched
            // opening again after a target is lost, which a gate on "has a
            // target" would cut off.
            sight: Some(self.drawn_sight(slot)),
            shield_flashing: hud.shield_flash_timer > 0.0,
            shield_absorbing: self.view.absorb_window_active(slot),
            shield_blink_phase: hud.shield_blink_timer,
            shield_flashing_whole: hud.shield_flash_timer_whole > 0.0,
            shield_blink_phase_whole: hud.shield_blink_timer_whole,
            energy_bar_delay_fraction: hud.energy_bar_delay_fraction,
            pickup_announcing: gift.is_none() && hud.pickup_announce_left > 0.0,
            pickup_fly: Some(hud.pickup_fly_travel),
            pickup_pop: Some([1.0 + hud.pickup_pop[0], hud.pickup_pop[1]]),
            pickup_releasing: hud
                .pickup_last
                .filter(|_| gift.is_none() && held.is_none() && hud.pickup_pop[1] > 0.0),
            gift_cannon: gift,
            race_xp: self.core.sim.xp_tally().map(|tally| {
                if primary {
                    hud.xp.value(tally)
                } else {
                    tally.total()
                }
            }),
            xp_popup: hud.xp.view(),
            pickup_fade: hud.pickup_fade,
            thrust_chase_percent: hud.thrust_chase_percent,
            assist: hud.assist_indicator.readout(),
            // Not this struct's to know: it needs the campaign cell and the
            // stored best, which live on `RaceStage`, one level up -
            // `RaceStage::draw_hud` fills it in after this method returns,
            // the same seam
            // `zone_stage`/`zone_next_in` already use above.
            time_trial_pace: None,
            // Likewise the caller's: a 2048 timed event's target.
            target_time_ticks: None,
            ghost: None,
            zone_battle: self
                .core
                .zone_battle_readout(slot, &self.view.huds[slot].bar_effects),
            player_tags: self.player_tags_for(slot),
            looking_back: self.looks_back_from(slot),
            rear_markers: self.rear_markers_for(slot),
            kill_target: if self.core.sim.world.mode() == oag_race::Mode::Eliminator {
                let score = self.core.sim.world.ships[slot].standing.whole_score();
                self.view
                    .score_pass
                    .filter(|&pass| score < pass)
                    .unwrap_or(self.core.sim.eliminator_kill_target)
            } else {
                0
            },
            messages: hud.messages.lines(),
            incoming: hud.incoming.shown().clone(),
            time_gap: self
                .view
                .split_gap
                .as_ref()
                .filter(|_| primary)
                .and_then(|split| split.display.line().cloned()),
            // The flare's boost timer over its length: what the HUD's multi-copy draw and the speed
            // bar's glow stamp run on (`oag_hud::boost_smear`). Display state, never hashed.
            best_lap_centiseconds: None,
            boost_phase: (self.exhaust_of(slot).boost_timer() / oag_fx::exhaust::BOOST_SECONDS)
                .clamp(0.0, 1.0),
            now_playing: if primary { self.now_playing() } else { None },
            radar_blips: self.radar_blips(slot),
            proximity_craft: self.proximity_craft(slot),
            pickup_figures: self.core.sim.pickup_figures(slot),
            ..sim
        };
        if let Some(held) = finished {
            if self.core.sim.course.is_some() {
                readout.lap = held.lap;
            }
            readout.race_ticks = held.race_ticks;
            readout.lap_ticks = held.lap_ticks;
        }
        if let Some(hud) = self.view.capture_hud.as_ref().filter(|_| primary) {
            readout.place = hud.place;
            readout.lap = hud.lap;
            readout.lap_ticks = hud.lap_ticks;
            readout.race_ticks = hud.race_ticks;
            readout.speed_kmh = hud.speed_kmh.unwrap_or(readout.speed_kmh);
            if let Some(percent) = hud.shield_percent {
                readout.shield = readout.shield_max * percent * 0.01;
            }
            readout.best_lap_ticks = hud.best_lap_ticks.or(readout.best_lap_ticks);
            readout.best_lap_centiseconds = hud.best_lap_centiseconds;
            if let Some(phase) = hud.boost_phase {
                readout.boost_phase = phase.clamp(0.0, 1.0);
            }
            if let Some(weapon) = hud.held_pickup {
                readout.pickup = Some(weapon);
            }
            if let Some(flash) = hud.shield_flash {
                readout.shield_flashing = flash.timer > 0.0;
                readout.shield_blink_phase = flash.blink;
            }
            if let Some(seconds) = hud.autopilot_seconds.filter(|&seconds| seconds > 0.0) {
                // The same icon fallback and countdown a running Autopilot gives above.
                readout.pickup = readout
                    .pickup
                    .or(Some(oag_tables::weapons::Weapon::Autopilot));
                readout.sub_weapon = Some(oag_hud::SubWeapon::Autopilot(seconds));
            }
            if let Some(pinned) = hud.head_to_head {
                readout.head_to_head = Some(self.core.pinned_head_to_head(slot, pinned));
            }
        }
        if finished.is_some() {
            readout.messages[oag_hud::messages::SLOTS - 1] = Some(oag_hud::messages::MessageLine {
                text: FINISHED_LINE.to_string(),
                color: [1.0; 4],
                authored: true,
                fades_border: false,
            });
        }
        readout
    }

    #[cfg(feature = "view")]
    /// What a person's own view holds once their craft has crossed the line for the
    /// last time and the race is not over: `None` for one person (whose finish ends
    /// the race and hides the HUD), for a craft still racing, and for an AI craft.
    ///
    /// **Chosen, not measured.** The original has one player, and its HUD vanishes
    /// at the finish, so what a split view shows between its own line and the
    /// others' is ours: the lap counter held at the target, the clocks held at
    /// that crossing, the place the field gives them (frozen at the finish tick,
    /// see [`oag_race::Standing::finish_tick`]) and a standing line.
    pub(super) fn finished_view(&self, slot: usize) -> Option<FinishedView> {
        if self.view.viewport_count() <= 1 || !self.core.sim.world.person_flown(slot) {
            return None;
        }
        let finish = self.core.sim.world.ships[slot].standing.finish_tick?;
        let race = &self.core.sim.world.race[slot];
        let target = race.laps_target?;
        let laps = usize::try_from(target).unwrap_or(usize::MAX);
        Some(FinishedView {
            lap: target,
            race_ticks: oag_race::race_clock_ticks(finish),
            // The last lap's own time, from the splits the standing keeps; a race
            // longer than they hold shows the best lap instead of inventing one.
            lap_ticks: race
                .lap_splits
                .get(laps.saturating_sub(1))
                .copied()
                .flatten()
                .map(u64::from)
                .or_else(|| race.best_lap_ticks.map(u64::from))
                .unwrap_or(0),
        })
    }
}

impl SimRace {
    #[cfg(feature = "view")]
    /// The readout a capture pins ([`crate::CaptureHeadToHead`]): its gap and leader, with the team
    /// names the real readout would carry, read off the first other craft in the race.
    fn pinned_head_to_head(
        &self,
        player: usize,
        pinned: crate::CaptureHeadToHead,
    ) -> oag_hud::HeadToHead {
        let world = &self.sim.world;
        let opponent =
            (0..world.ship_count as usize).find(|&slot| slot != player && world.ships[slot].active);
        oag_hud::HeadToHead {
            gap: pinned.gap,
            player_leads: pinned.player_leads,
            own_team: None,
            other_team: opponent.and_then(|slot| self.outcome.slot_teams.get(slot).cloned()),
            stacked: false,
        }
    }
}

#[cfg(feature = "view")]
/// The id of the line a finished person's view carries: our own text, in
/// `assets/ui/strings/english.toml`.
const FINISHED_LINE: &str = "OAG_SPLIT_FINISHED";

#[cfg(feature = "view")]
/// A finished person's held readout, see [`Race::finished_view`].
#[derive(Debug, Clone, Copy)]
pub(super) struct FinishedView {
    lap: u32,
    race_ticks: u64,
    lap_ticks: u64,
}

/// One telemetry line, for a log or a report.
#[must_use]
pub fn describe(telemetry: &Telemetry) -> String {
    format!(
        "tick {:>5}  speed {:>8.2}  grounded {:>3.1}  spline {:>8.2}  height {:>8.2}  at {:.1}\
         {}",
        telemetry.tick,
        telemetry.speed,
        telemetry.grounded,
        telemetry.spline_distance,
        telemetry.height_above_spline,
        telemetry.position,
        match (telemetry.pickup, telemetry.projectiles) {
            (None, 0) => String::new(),
            (held, count) => {
                let held = held.map_or("-", oag_tables::weapons::Weapon::as_type);
                format!("  holding {held}  in the air {count}")
            }
        },
    )
}
