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

    /// Whether the player's craft is pointing back down the track ([`RaceSim::facing_back`]).
    #[must_use]
    pub fn wrong_way(&self) -> bool {
        self.sim.facing_back(self.player_slot())
    }
}

impl Race {
    /// Whether `slot`'s `WrongWay` warning is lit this tick, hidden by the HUD or not: what its
    /// cue and its rumble follow.
    #[cfg(feature = "view")]
    #[must_use]
    pub fn wrong_way_lit(&self, slot: usize) -> bool {
        self.wrong_way[slot].lit()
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
            // A weapon's Shield keeps the length it was raised with, which may be shorter than what
            // the one it replaced had left.
            shield_drain_fraction: if ship.weapon_shield.seconds > 0.0 {
                (ship.physics.shield_pickup_timer / ship.weapon_shield.seconds).clamp(0.0, 1.0)
            } else {
                hud.shield_fraction_left(ship.physics.shield_pickup_timer)
            },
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
            shield_absorbing: self.view.absorb_window_active(slot),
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
            // A score race counts toward its pass mark until the craft has it.
            kill_target: self
                .view
                .score_pass
                .filter(|&pass| {
                    self.core.sim.world.mode() == oag_race::Mode::Eliminator
                        && self.core.sim.world.ships[slot].standing.whole_score() < pass
                })
                .unwrap_or(sim.kill_target),
            messages: hud.messages.lines(),
            incoming: hud.incoming.shown().clone(),
            // Facing back is the move under a flip law, and HD's update blanks the widget in
            // those modes (`Hud_UpdateWrongWay`), its cue left playing.
            wrong_way_lit: self.core.sim.flip_law.is_none() && self.wrong_way[slot].lit(),
            time_gap: self
                .view
                .split_gap
                .as_ref()
                .filter(|_| primary)
                .and_then(|split| split.display.line().cloned()),
            best_lap_centiseconds: None,
            boost_phase: self.exhaust_of(slot).boost_phase(),
            now_playing: if primary { self.now_playing() } else { None },
            ..sim
        };
        hud.flash.show(&mut readout);
        if self.rig().look_back_hides_hud && readout.looking_back {
            readout.hud_bare = true;
            readout.sight = None;
            readout.now_playing = None;
            readout.ext = Default::default();
        }
        if let Some(held) = finished {
            if self.core.sim.course.is_some() {
                readout.lap = held.lap;
            }
            readout.race_ticks = held.race_ticks.into();
            readout.lap_ticks = held.lap_ticks.into();
        }
        if let Some(hud) = self.view.capture_hud.as_ref().filter(|_| primary) {
            readout.place = hud.place;
            readout.lap = hud.lap;
            readout.lap_ticks = hud.lap_ticks.into();
            readout.race_ticks = hud.race_ticks.into();
            if let Some(speed) = hud.speed_kmh {
                readout.speed_kmh = speed.into();
            }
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
                // The settled look: a posed capture runs no tick, so 2048's grant animation would stay on its first
                // frame, a line one pixel wide.
                readout.pickup_announcing = false;
                readout.pickup_fly = None;
                readout.pickup_pop = None;
            }
            if let Some(flash) = hud.shield_flash {
                readout.shield_flashing = flash.timer > 0.0;
                readout.shield_blink_phase = oag_hud::live::Live::new(flash.blink);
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
