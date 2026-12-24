//! The part of the HUD's readout the simulation alone answers. [`Race::readout_for`] lays what
//! its view keeps (messages, bar animations, the sight) over it; a port that draws with its own
//! renderer reads this one.

use super::*;

impl SimRace {
    /// What a HUD shows of `slot`'s craft, from the simulation's state. Everything a view keeps
    /// between ticks is left at its "nothing" value.
    #[must_use]
    pub fn sim_readout(&self, slot: usize) -> oag_hud::Readout {
        let ship = &self.sim.world.ships[slot];
        let race = &self.sim.world.race[slot];
        // Zero still means "unknown", and a track with no closed ring still has
        // no lap counter - the widget is omitted rather than reading 1 of 3 on a
        // course that cannot tell.
        let counted = self.sim.course.is_some();
        let held = self.sim.held_for_hud(slot);
        oag_hud::Readout {
            speed_kmh: ship.physics.body.linear_velocity.length() * oag_core::math::SPEED_TO_KMH,
            // The ship's own pool, which wall contact spends and absorbing a
            // pickup pays back into - `oag_physics::damage`.
            shield: ship.physics.shield,
            shield_max: ship.handling.dimensions.shield,
            shield_seconds: ship.physics.shield_pickup_timer.max(0.0),
            lap: if counted { race.lap } else { 0 },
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
            place: if counted && self.sim.world.ship_count > 1 {
                self.sim.field_place(slot)
            } else {
                0
            },
            ships: self.sim.field_total(),
            // The racing clock, not the raw tick: the original's clocks read
            // zero through the whole start-line countdown and start on the
            // release. `oag_race::race_clock_ticks` has the measurement.
            // The gates and animations that need the raw tick read
            // `world.tick` themselves.
            race_ticks: oag_race::race_clock_ticks(self.sim.world.tick),
            lap_ticks: if counted {
                race.lap_ticks(self.sim.world.tick)
            } else {
                oag_race::race_clock_ticks(self.sim.world.tick)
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
            wrong_way: self.sim.flip_law.is_none() && self.sim.wrong_way_for(slot),
            zone: race.zone.into(),
            zone_seconds: race.zone_timer,
            last_zone_perfect: (self.sim.xp.as_ref()).is_some_and(|xp| xp.last_zone_perfect()),
            score: race.score,
            // A running Autopilot keeps its icon up when nothing else is held:
            // `PlayerStatus_Update` forces the icon id to the Autopilot's while the
            // running bit is set and the held id maps to none. The timer under it is
            // `RaceSim::sub_weapon`.
            pickup: held,
            sub_weapon: self.sim.sub_weapon(slot),
            pad_refused: Some(self.sim.pad_refusals[slot])
                .filter(|refusal| refusal.left > 0.0)
                .map(|refusal| oag_hud::PadRefused {
                    offensive: refusal.offensive,
                    left: refusal.left,
                }),
            thrust_percent: ship.physics.thrust.max(0.0),
            pad_meter: self.sim.pad_meter_lit(slot),
            craft: self.slot_team(slot).map(str::to_string),
            pilot_assist: self.sim.pilot_assist_shown(slot),
            mode: self.sim.world.mode(),
            kill_target: if self.sim.world.mode() == oag_race::Mode::Eliminator {
                self.sim.eliminator_kill_target
            } else {
                0
            },
            radar_blips: self.radar_blips(slot),
            proximity_craft: self.proximity_craft(slot),
            pickup_figures: self.sim.pickup_figures(slot),
            head_to_head: self.head_to_head(slot),
            kill_tags: self.kill_tags(slot),
            score_rows: self.sim.score_law.is_some()
                && self.sim.world.mode() == oag_race::Mode::Eliminator,
            race_line: self.sim.race_line(slot),
            // The drawn lean's follower, which a title with a measured sway slides its whole HUD
            // by (`oag_hud::Readout::steer_lean_follower`). Display state, never hashed.
            steer_lean_follower: ship.physics.steer_lean_follower,
            ..oag_hud::Readout::default()
        }
    }

    /// The other craft as the 2048 dialect's radar places them, relative to `slot`'s craft:
    /// dot `N` follows grid slot `N` (`oag_hud::radar`). A slot past the field, `slot` itself and
    /// a craft sitting on `slot`'s hide their dots.
    fn radar_blips(&self, slot: usize) -> [Option<oag_hud::radar::Blip>; oag_hud::radar::DOTS] {
        let world = &self.sim.world;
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

    /// The other craft as HD's rear-proximity indicator sees them, relative to `slot`'s craft:
    /// the along-track gap (`oag_hud::proximity::wrapped_gap` over each craft's progress) and
    /// the direction to it against `slot`'s right axis. `None` for `slot` itself, a slot past the
    /// field, an inactive craft or before the first progress fix.
    fn proximity_craft(
        &self,
        slot: usize,
    ) -> [Option<oag_hud::proximity::Candidate>; oag_hud::radar::DOTS] {
        let world = &self.sim.world;
        let Some(course) = self.sim.course.as_deref() else {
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

impl RaceSim {
    /// The weapon `slot`'s pickup icon shows: the one held, or a running Autopilot's when
    /// nothing is held (`PlayerStatus_Update` forces the icon id to the Autopilot's while its
    /// running bit is set and the held id maps to none).
    pub(super) fn held_for_hud(&self, slot: usize) -> Option<oag_tables::weapons::Weapon> {
        let ship = &self.world.ships[slot];
        // A mod's own pickup (`Weapon::Extension`) is held as itself: the HUD draws the icon
        // and backdrop its look names (`crate::extension_pickup`), none on a mod that
        // declares none.
        // A hand-back runs over a held pickup: the Autopilot shows, the pickup returns after.
        if ship.handback && ship.autopilot_timer > 0.0 {
            return Some(oag_tables::weapons::Weapon::Autopilot);
        }
        ship.pickup.weapon.or_else(|| {
            (ship.autopilot_timer > 0.0).then_some(oag_tables::weapons::Weapon::Autopilot)
        })
    }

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

    /// Whether `slot` is one of the craft the HUD's place and total count: a craft with a
    /// body in the race that is not a wreck out of it, on every title
    /// (`docs/ghidra/functions/psp-pulse-usa/race-progress.md`, "The HUD's place and total").
    fn counts_in_field(&self, slot: usize) -> bool {
        let ship = &self.world.ships[slot];
        ship.active && ship.physics.craft_state != oag_physics::CraftState::Eliminated
    }

    /// The total of the HUD's `place / total`: the craft that count.
    fn field_total(&self) -> u32 {
        let in_race = (0..usize::from(self.world.ship_count))
            .filter(|&slot| self.counts_in_field(slot))
            .count();
        u32::try_from(in_race).unwrap_or(0)
    }
}

impl RaceSim {
    /// The held weapon's `damage` and `absorb` for the pickup bar's pills: the weapon whose icon
    /// the bar shows ([`Self::held_for_hud`], so a running Autopilot's too), when it is one the
    /// disc authors.
    ///
    /// Not the LeachBeam: its state is the one that computes the second figure from the beam's
    /// own fields (2048's twin reads `absorb * craft field / record field`), and HD's case for it
    /// is unread (`docs/formats/hd-hud.md`, "The DAMAGE and Absorb pills while a weapon is held").
    pub(super) fn pickup_figures(&self, slot: usize) -> Option<oag_hud::PickupFigures> {
        let weapon = self
            .held_for_hud(slot)
            .filter(|w| *w != oag_tables::weapons::Weapon::LeachBeam)?;
        let stats = self.weapon_stats()?;
        let absorb = self.absorb_figure(slot, weapon)?;
        let gift = (weapon == oag_tables::weapons::Weapon::Cannon)
            .then(|| self.gift_cannon_of(slot))
            .flatten();
        Some(oag_hud::PickupFigures {
            damage: gift.map_or_else(
                || stats.damage(weapon),
                |gift| gift.cannon.damage_per_bullet,
            ),
            absorb,
        })
    }
}
