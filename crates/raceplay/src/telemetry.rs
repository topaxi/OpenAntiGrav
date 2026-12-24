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
        let race = &self.core.sim.world.race[slot];
        let hud = &self.view.huds[slot];
        // Zero still means "unknown", and a track with no closed ring still has
        // no lap counter - the widget is omitted rather than reading 1 of 3 on a
        // course that cannot tell.
        let counted = self.core.sim.course.is_some();
        // A person's view after their own crossing, while the others race on: the
        // lap counter holds at the target, the clocks at the moment they finished,
        // and a standing line says so. See `Self::finished_view`.
        let finished = self.finished_view(slot);
        let held = self.core.sim.held_for_hud(slot);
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
            speed_kmh: ship.physics.body.linear_velocity.length() * oag_fx::exhaust::SPEED_TO_KMH,
            // The ship's own pool, which wall contact spends and absorbing a
            // pickup pays back into - `oag_physics::damage`.
            shield: ship.physics.shield,
            shield_max: ship.handling.dimensions.shield,
            shield_seconds: ship.physics.shield_pickup_timer.max(0.0),
            shield_drain_fraction: hud.shield_fraction_left(ship.physics.shield_pickup_timer),
            lap: if counted {
                finished.map_or(race.lap, |held| held.lap)
            } else {
                0
            },
            // A speed lap and a Zone run have no lap target. Zero is what the HUD
            // already reads as "unknown" and it omits the "of N" half.
            laps: race.laps_target.filter(|_| counted).unwrap_or(0),
            speed_lap: race.mode == oag_race::Mode::SpeedLap,
            // The player's place in the field, from the same table the results
            // will read - [`SimRace::player_place`], slot 0 of [`SimRace::places`].
            //
            // Two gates, both meaning "there is no place to report" rather than
            // "the place is one". `counted`, because with no closed ring there is
            // no distance round the circuit to order the field by and
            // [`SimRace::places`] answers "everyone is first" - honest as a return
            // value and a lie on screen. And a field of **more than one craft**,
            // because a place is a position among opponents: a time trial, a speed
            // lap and a Zone run all grid the player alone, and so does a single
            // race on a track with no authored `Start Position` node. `1 / 1` is
            // arithmetic rather than a standing, and the widget group is omitted
            // the same way the lap group is on a track that cannot count.
            place: if counted && self.core.sim.world.ship_count > 1 {
                self.core.sim.field_place(slot)
            } else {
                0
            },
            ships: self.core.sim.field_total(),
            // The racing clock, not the raw tick: the original's clocks read
            // zero through the whole start-line countdown and start on the
            // release. `oag_race::race_clock_ticks` has the measurement.
            // The gates and animations that need the raw tick read
            // `world.tick` themselves.
            race_ticks: finished.map_or_else(
                || oag_race::race_clock_ticks(self.core.sim.world.tick),
                |held| held.race_ticks,
            ),
            lap_ticks: if let Some(held) = finished {
                held.lap_ticks
            } else if counted {
                race.lap_ticks(self.core.sim.world.tick)
            } else {
                oag_race::race_clock_ticks(self.core.sim.world.tick)
            },
            best_lap_ticks: race.best_lap_ticks,
            // Gated the same as `lap`/`laps` above: a track with no closed ring
            // has no lap history either.
            lap_splits: if counted {
                race.lap_splits
            } else {
                [None; oag_race::MAX_RECORDED_LAPS]
            },
            // Facing back is the move here: no frame of the original's flips shows the
            // warning (`docs/ghidra/functions/ps3-hdfury-eu/eliminator-flip.md`, "Ours").
            wrong_way: self.core.sim.flip_law.is_none() && self.core.sim.wrong_way_for(slot),
            zone: race.zone.into(),
            zone_seconds: race.zone_timer,
            last_zone_perfect: (self.core.sim.xp.as_ref()).is_some_and(|xp| xp.last_zone_perfect()),
            zone_target: self.view.zone_target,
            score: race.score,
            // The colour grade lives on `crate::Scene`, not on the
            // simulation, so the two draw sites that have both fill this in -
            // see `Scene::zone_stage`. Zero here means "no grade", which is what
            // rung zero already reads as: unnamed.
            zone_stage: 0,
            zone_next_in: None,
            // A running Autopilot keeps its icon up when nothing else is held:
            // `PlayerStatus_Update` forces the icon id to the Autopilot's while the
            // running bit is set and the held id maps to none. The timer under it is
            // `RaceSim::sub_weapon`.
            pickup: held,
            pickup_figures: self.core.sim.pickup_figures(slot),
            ext: oag_hud::ext_draws::Outputs {
                pickup_look: hud.pickup_look.clone(),
                ..self.core.sim.extensions.hud(slot, self.core.sim.world.tick)
            },
            sub_weapon: self.core.sim.sub_weapon(slot),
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
            pad_refused: Some(self.core.sim.pad_refusals[slot])
                .filter(|refusal| refusal.left > 0.0)
                .map(|refusal| oag_hud::PadRefused {
                    offensive: refusal.offensive,
                    left: refusal.left,
                }),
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
            thrust_percent: ship.physics.thrust.max(0.0),
            pad_meter: self.core.sim.pad_meter_lit(slot),
            craft: self.core.slot_team(slot).map(str::to_string),
            pilot_assist: self.core.sim.pilot_assist_shown(slot),
            assist: hud.assist_indicator.readout(),
            mode: self.core.sim.world.mode(),
            // Not this struct's to know: it needs the campaign cell and the
            // stored best, which live on `RaceStage`, one level up -
            // `RaceStage::draw_hud` fills it in after this method returns,
            // the same seam
            // `zone_stage`/`zone_next_in` already use above.
            time_trial_pace: None,
            head_to_head: self.core.head_to_head(slot),
            kill_tags: self.core.kill_tags(slot),
            // Likewise the caller's: a 2048 timed event's target.
            target_time_ticks: None,
            ghost: None,
            zone_battle: self
                .core
                .zone_battle_readout(slot, &self.view.huds[slot].bar_effects),
            score_rows: self.core.sim.score_law.is_some()
                && self.core.sim.world.mode() == oag_race::Mode::Eliminator,
            race_line: self.core.sim.race_line(slot),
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
            // The drawn lean's follower, which a title with a measured sway slides its whole HUD
            // by (`oag_hud::Readout::steer_lean_follower`). Display state, never hashed.
            steer_lean_follower: ship.physics.steer_lean_follower,
            // The flare's boost timer over its length: what the HUD's multi-copy draw and the speed
            // bar's glow stamp run on (`oag_hud::boost_smear`). Display state, never hashed.
            best_lap_centiseconds: None,
            boost_phase: (self.exhaust_of(slot).boost_timer() / oag_fx::exhaust::BOOST_SECONDS)
                .clamp(0.0, 1.0),
            now_playing: if primary { self.now_playing() } else { None },
            radar_blips: self.radar_blips(slot),
            proximity_craft: self.proximity_craft(slot),
        };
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

impl RaceSim {
    #[cfg(feature = "view")]
    /// The `SubWeapon` line for `slot`'s craft: the Cannon's rounds left, else the
    /// Autopilot's seconds left, else nothing - see [`oag_hud::SubWeapon`].
    ///
    /// **The Cannon wins**, the order `PlayerStatus_Update` writes them in
    /// (`docs/ghidra/functions/psp-pulse-usa/sub-weapon.md`).
    ///
    /// **A Cannon nobody has fired reads the full magazine.** The original arms
    /// `craft+0x154` with `<Stats rounds>` the moment the pickup is granted
    /// (`FUN_0885776c`), so its HUD shows `30` on the pad; this engine arms
    /// [`oag_weapons::pickup::Held::cannon_rounds`] on the first round and holds it at
    /// `0` until then, so the unarmed counter reads as the authored count here, which
    /// is what the original has in it.
    fn sub_weapon(&self, slot: usize) -> Option<oag_hud::SubWeapon> {
        let ship = &self.world.ships[slot];
        // A hand-back's countdown reads over a held Cannon's rounds.
        let handing_back = ship.handback && ship.autopilot_timer > 0.0;
        if ship.pickup.weapon == Some(oag_tables::weapons::Weapon::Cannon) && !handing_back {
            let cannon = self
                .weapons
                .as_deref()
                .and_then(oag_tables::weapons::WeaponStats::cannon)?;
            let rounds = match ship.pickup.cannon_rounds {
                0 => cannon.rounds.max(0.0).round() as u32,
                armed => u32::from(armed),
            };
            return Some(oag_hud::SubWeapon::Rounds(rounds));
        }
        (ship.autopilot_timer > 0.0).then_some(oag_hud::SubWeapon::Autopilot(ship.autopilot_timer))
    }
}

impl SimRace {
    #[cfg(feature = "view")]
    /// The Eliminator's kill column, top row first, in the order the original
    /// draws it - see [`oag_hud::kill_tags`]. Empty in every other mode, and
    /// for a slot with no team on record (a `SimSetup` built by hand).
    fn kill_tags(&self, player: usize) -> Vec<oag_hud::KillTag> {
        let world = &self.sim.world;
        if world.mode() != oag_race::Mode::Eliminator {
            return Vec::new();
        }
        let slots: Vec<usize> = (0..world.ship_count as usize)
            .filter(|&slot| world.ships[slot].active)
            .collect();
        let scored = self.sim.score_law.is_some();
        let counts: Vec<u32> = slots
            .iter()
            .map(|&slot| {
                let standing = &world.ships[slot].standing;
                if scored {
                    standing.whole_score()
                } else {
                    standing.kills
                }
            })
            .collect();
        oag_race::score::ranked(&counts)
            .into_iter()
            .filter_map(|row| {
                let slot = slots[row];
                Some(oag_hud::KillTag {
                    team: self.outcome.row_teams.get(slot)?.clone(),
                    count: counts[row],
                    player: slot == player,
                })
            })
            .collect()
    }
}

impl RaceSim {
    #[cfg(feature = "view")]
    /// The Eliminator's race line: each craft's distance round the lap as a fraction, the
    /// player's first. `None` outside an Eliminator and on a track with no closed ring.
    ///
    /// The fraction is [`oag_race::Standing::distance`] wrapped into one lap, so a craft still
    /// behind the line on the grid reads just under 1 (`oag_hud::race_line`).
    fn race_line(&self, player: usize) -> Option<oag_hud::RaceLine> {
        let world = &self.world;
        if world.mode() != oag_race::Mode::Eliminator {
            return None;
        }
        let course = self.course.as_deref()?;
        let length = course.length();
        let fraction = |slot: usize| {
            let distance = world.ships[slot].standing.distance(course);
            (distance / length).rem_euclid(1.0)
        };
        let others = || {
            (0..world.ship_count as usize)
                .filter(|&slot| slot != player && world.ships[slot].active)
        };
        Some(oag_hud::RaceLine {
            player: fraction(player),
            player_turned: self.facing_back(player),
            others: others().map(fraction).collect(),
            others_turned: others().map(|slot| self.facing_back(slot)).collect(),
        })
    }

    #[cfg(feature = "view")]
    /// The place the HUD shows: [`Self::places`] ranked among the craft that are in
    /// the race. A slot with no craft in it sits at distance zero, so on a grid still
    /// short of the line (the back rows are) a field smaller than eight read `8 / 2`
    /// for the craft at the back. Only what is drawn: the simulation, the AI and the
    /// results keep reading [`Self::places`] as they always did.
    fn field_place(&self, slot: usize) -> u32 {
        let places = self.places();
        let empty_ahead = (0..oag_gameplay::MAX_SHIPS)
            .filter(|&other| !self.counts_in_field(other) && places[other] < places[slot])
            .count();
        u32::from(places[slot]) - u32::try_from(empty_ahead).unwrap_or(0)
    }

    #[cfg(feature = "view")]
    /// Whether `slot` is one of the craft the HUD's place and total count: a craft with a
    /// body in the race that is not a wreck out of it, on every title
    /// (`docs/ghidra/functions/psp-pulse-usa/race-progress.md`, "The HUD's place and total").
    fn counts_in_field(&self, slot: usize) -> bool {
        let ship = &self.world.ships[slot];
        ship.active && ship.physics.craft_state != oag_physics::CraftState::Eliminated
    }

    #[cfg(feature = "view")]
    /// The total of the HUD's `place / total`: the craft that count.
    fn field_total(&self) -> u32 {
        let in_race = (0..usize::from(self.world.ship_count))
            .filter(|&slot| self.counts_in_field(slot))
            .count();
        u32::try_from(in_race).unwrap_or(0)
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

    #[cfg(feature = "view")]
    /// Head2Head's gap readout: the unwrapped-progress difference between the
    /// player and the one opponent, and who leads. `None` outside Head2Head.
    /// With two people the opponent is the other person, so each view reads its
    /// own gap to the other (**chosen, not measured**).
    ///
    /// The original takes `|craft+0xad0 - craft+0xad0|` over the pair
    /// (`FUN_0881d458`), and [`oag_race::Standing::distance`] is this
    /// engine's `craft+0xad0` with the same lap-1 wrap fix, in the same
    /// arc-length units. See `docs/ghidra/functions/psp-pulse-usa/head2head.md`.
    fn head_to_head(&self, player: usize) -> Option<oag_hud::HeadToHead> {
        if self.sim.world.mode() != oag_race::Mode::Head2Head {
            return None;
        }
        let course = self.sim.course.as_deref()?;
        let world = &self.sim.world;
        let opponent = (0..world.ship_count as usize)
            .find(|&slot| slot != player && world.ships[slot].active)?;
        // **Measured between the two craft, not read off [`SimRace::places`].** A place is
        // a rank among all eight slots, and a slot with no craft in it sits at
        // distance zero, so a person still short of the line (the back of the grid
        // is) ranks behind empty slots and neither of two people ever read first.
        let ahead = world.ships[player].standing.distance(course)
            - world.ships[opponent].standing.distance(course);
        // Two people: both rows carry a team name, each view's own first. One person: the
        // player's row is the profile tag in the original, which this build has none of.
        let named = self.sim.people > 1;
        let team = |slot: usize| self.outcome.slot_teams.get(slot).cloned();
        Some(oag_hud::HeadToHead {
            gap: ahead.abs(),
            player_leads: ahead > 0.0,
            own_team: if named { team(player) } else { None },
            other_team: team(opponent),
            stacked: false,
        })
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
