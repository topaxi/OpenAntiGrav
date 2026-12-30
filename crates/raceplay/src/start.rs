//! [`Race::start`]: a loaded race turned into a running one - the world, the
//! grid, the camera and the drivers on it.
//!
//! Split out of `race.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change.

use super::*;
use log::{debug, info, warn};

impl Race {
    /// Starts a race: one ship, on the racing line, at the start of the spline.
    ///
    /// `setup` is what the simulation is built from, `view` what the picture and the sound
    /// are, and `modules` the simulation modules the race runs ([`RaceSim::extensions`]).
    ///
    /// **It does not learn the speed plans.** They are this project's driver's
    /// (`oag_ai::plan`) and cost seconds a long circuit (HD's default: 3.0 to
    /// 3.7 s of a 5.2 to 5.9 s start, release; the per-hull adapted plans and
    /// the route plans on top). The head of [`Self::tick`] learns them
    /// ([`SimRace::ensure_speed_plans`]) only if something will read them, after
    /// the caller has had its say on whose driver flies
    /// ([`RaceSim::use_original_ai`]); [`SimRace::speed_plan`] and [`SimRace::plan_of`]
    /// learn them first, so no reader sees a plan missing that was there.
    ///
    /// The mass is copied into the rigid body because the force law reads
    /// `handling.physical.mass` while the integrator reads `body.mass`. They are one
    /// quantity stored twice and keeping them equal is this layer's job -
    /// `oag_physics` deliberately does not do it, so that a mismatch stays visible.
    ///
    /// The inertia is the title's box tensor (`crate::launch_hover::craft_inertia`, Pulse's
    /// [`box_inertia`] for `None`); see that function for why a derived tensor is used at all.
    #[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
    #[must_use]
    #[cfg_attr(not(feature = "view"), allow(unused_variables))]
    pub fn start(setup: SimSetup, view: ViewSetup, modules: crate::extensions::Prepared) -> Self {
        let SimSetup {
            mode,
            eliminator_kill_target,
            eliminator_time_limit,
            laps_override,
            weapons_override,
            difficulty,
            ai_measured,
            finished_thrust,
            original_tables,
            opponents,
            no_opponents,
            authored_rivals,
            people,
            seed,
            zone,
            ai,
            spline,
            course,
            start_position,
            collision,
            mut movers,
            handling,
            opponent_handling,
            armament,
            opponent_armament,
            chase,
            #[cfg(all(feature = "camera", not(feature = "view")))]
                camera: camera_setup,
            muzzles,
            cannon_flash,
            zone_stages,
            zone_waves,
            countdown_voice,
            countdown_beat,
            launch_hover,
            hover_rig,
            craft_laws,
            damage_off_recovery,
            autopilot_engine,
            opponent_autopilot,
            destroyed,
            weapon_pad_glow,
            leach_drain,
            blast_push,
            bomb_reach,
            leach_beams,
            weapon_shields,
            quake_hit,
            autopilot_absorb_cancels,
            cannon_absorb_by_magazine,
            autopilot_pad_grants,
            launch_normal_is_track_up,
            floor_arms_steer_to_ride_point,
            floor_arms_ride_launch_normal,
            plasma_release_at_display_scale,
            rocket_launch_at_display_scale,
            cannon_release_zeroes_clock,
            own_craft_box_hides_track,
            laid_poses,
            surface_probe_lengths,
            rocket_open_air,
            plasma_fall,
            missile_endings,
            reset_triggers,
            contact_cues,
            opponent_fire,
            score_law,
            score_pace_terms,
            flip_law,
            wrong_way_kill_off,
            speedup_pads,
            weapon_pads,
            weapons,
            weapon_ai,
            detonator,
            detonator_pads,
            detonator_lap_rewards,
            zone_battle,
            allowed_weapons,
            pickup_roster,
            weapon_pad_sets,
            weapon_pad_refresh,
            class,
            class_gravity_scale,
            start_boost,
            pilot_assist,
            wall_restitution,
            pair_restitution,
            shares_hull_contacts,
            ai_kill_floor,
            pose_override,
            field_poses,
            tournament_grid,
            tournament_grid_places_people,
            laid_from_rear,
            laid_mines_outlive_the_last,
            free_lap_turbo,
            grid_frame_from_sample,
            grid_drop,
            grid_holds_whole_pose,
            slot_teams,
            hit_shake,
            row_teams,
            sight,
            capture_zone,
            foreign: _,
        } = setup;
        #[cfg(feature = "view")]
        let ViewSetup {
            trail_sparks,
            request,
            active_mods,
            race_mods,
            row_names,
            campaign_event,
            score_pass,
            zone_target,
            chase_close,
            internal,
            backward,
            nozzles,
            nozzle_axes,
            engine_lights,
            spu_vertex_lights,
            hull_points,
            hull_ambient_fixed,
            spark_anchors,
            collision_fx,
            flare_sprite,
            flame,
            ribbon,
            native_crafts,
            no_ribbon,
            wakes,
            flare_delays,
            scenery_fx,
            scene_lights,
            effects,
            handles,
            sounds,
            track_emitters,
            announcer,
            class_announcer,
            rumble,
            hull_shake,
            hull_draw_factor,
            zoom_ring,
            zoom_borrowed,
            mine_blast_colours,
            capture_hud,
            hud_waits_for_go,
            look_back_hides_hud,
            now_playing,
            world_clock_offset,
            gantry_seconds,
            flame_seconds,
            camera_override,
            fov_override,
            hd_trail,
            ps2_trail,
            shield_palette,
            shield_targets,
            hd_plasma_blast,
            plasma_blast_law,
            disruptor_halo_law,
            disruptor_craft_law,
            hd_bomb_blast,
            bomb_shockwave_fades,
            hd_missile_blast,
            weapon_lights,
            detonator_cannon_lights,
            detonator_emp_light,
            detonator_emp_repulsor,
            detonator_rounds_as_cannon,
            score_popup_style,
            detonator_mine_spin,
            detonator_bomb_spin,
            detonator_mine_reach,
            detonator_ammo_gauge,
            detonator_hull_charge,
            screen_flash,
            quake_flash,
            craft_blast_carry,
            plasma_head_unscaled,
            plasma_launch_carried,
            cannon_ports,
            bomb_effects,
            mine_glow,
            shockwaves,
            ripples,
            absorb_burst,
            absorb_anchors,
            hit_spark_anchors,
            weapon_spark_anchors,
            floor_contact_sparks,
            cockpit_hit_noise,
            wreck_anchors,
            zone_end,
            ship_debris,
            ship_debris_spec,
            wreck_shockwave,
            wreck_blast_carry,
            magstrip_wake,
            magstrip_pob,
            water,
            leach_strip,
            missile_trail,
            wingtip,
            destroy_stations,
            intro_camera,
            intro_voice,
            airbrake_graphics,
            sight: view_sight,
            track_sections,
        } = view;
        let score_pace = crate::score_pace::ScorePace::of(score_law, score_pace_terms, difficulty);

        // The mode gate, applied once at construction rather than on every tick,
        // because that is where the original applies it: `World_CollectNodeLists`
        // zeroes the trigger list's own count at track load, so a weapons-off
        // race has no weapon pads to walk rather than a walk that decides
        // nothing. Dropping the volumes here also makes it impossible for a
        // later change to reach them by accident.
        let inertia = crate::launch_hover::craft_inertia(craft_laws);
        // Seated with the inertia rather than left to the first tick's `set_hover_caps`:
        // the speed plan is built below, before any tick, and simulates this very state.
        let rig = crate::launch_hover::physics_rig(hover_rig);
        let steer_ramp_clamped = craft_laws.is_some_and(|laws| laws.steer_ramp_clamped.value);
        let air_pitch_bias = craft_laws.is_none_or(|laws| laws.air_pitch_bias.value);
        let pitch_gate = craft_laws.is_none_or(|laws| laws.pitch_gate.value);
        let sideshift_grid_gate = craft_laws.is_none_or(|laws| laws.sideshift_grid_gate.value);
        let turbo_running_laws = craft_laws.is_none_or(|laws| laws.turbo_running_laws.value);
        let eliminator_wrong_way_kill = !wrong_way_kill_off
            && craft_laws.is_none_or(|laws| laws.eliminator_wrong_way_kill.value);
        let damage_recovery =
            damage_off_recovery.map_or(oag_physics::Recovery::PULSE, |recovery| {
                oag_physics::Recovery {
                    per_second: recovery.per_second,
                    floor: recovery.floor,
                }
            });
        let inertia_frame = crate::launch_hover::inertia_frame(craft_laws);
        let mut physics_laws = crate::launch_hover::physics_laws(craft_laws);
        // The disc's own craft-wall restitution where its global handling file authors one
        // (Wipeout HD, 2048, Omega): data, so no title is named here.
        if let Some(restitution) = wall_restitution {
            physics_laws.wall_restitution = restitution;
        }
        if let Some(restitution) = pair_restitution
            && craft_laws.is_some_and(|laws| laws.update.pair_restitution_from_file.value)
        {
            physics_laws.pair.restitution_plus_one = 1.0 + restitution;
        }
        if let oag_physics::wall::HullContacts::Nearest { shared } = &mut physics_laws.hull_contacts
        {
            *shared = shares_hull_contacts;
        }
        if mode.on_zone_mask() {
            physics_laws.wall_friction =
                craft_laws.and_then(|laws| laws.update.zone_wall_friction.value);
        }
        // A title whose engine reads the launch multiplier for the player's craft alone (Pure)
        // launches its field unboosted.
        let field_start_boost = if craft_laws
            .and_then(|laws| laws.code_start_boost)
            .is_some_and(|boost| boost.value.player_only)
        {
            None
        } else {
            start_boost
        };
        let class_gravity_term =
            if craft_laws.is_some_and(|laws| laws.class_gravity_on_flight.value) {
                oag_physics::passive::ClassGravityTerm::Airborne
            } else {
                oag_physics::passive::ClassGravityTerm::Grounded
            };
        let weapons_on = weapons_override.unwrap_or_else(|| mode.weapons_enabled());
        // Detonator runs with weapons off, yet its weapon pads still charge the EMP
        // (`Ship_TestWeaponPad`, `docs/ghidra/functions/ps3-hdfury-eu/detonator-emp.md`).
        let pads_charge = mode == Mode::Detonator
            && detonator_pads.is_some_and(|pads| pads.weapon_pad_charges.value);
        let weapon_pads = if weapons_on || pads_charge {
            weapon_pads
        } else {
            Vec::new()
        };

        let mut world = World::new(seed);
        // The lap count is per speed class, not per mode - the campaign's 236
        // authored `PI_Cell` records carry `laps` as exactly 3 Venom, 4 Flash,
        // 4 Rapier, 5 Phantom, confidence 90 (`race-campaign.md`). `oag_race`
        // matches on the class; resolving the disc's own spelling of it onto
        // that enum is this layer's job, because this is the layer that already
        // carries the name.
        //
        // **An unresolved rung falls back to Venom's count and says so.** The
        // one case that reaches it is Wipeout Pure's `VECTOR`, the rung it
        // authors below Venom - `oag_title::SpeedClasses::VECTOR` explains at
        // length why nothing grows a fifth enum variant for it. No Pure
        // campaign census has been read, so there is no measured lap count for
        // that rung at all; taking the slowest measured one is **chosen, not
        // measured**, and carries no confidence score. The warning is the point
        // - a silent Venom is how three of four classes raced short in the
        // first place.
        #[cfg(feature = "view")]
        let destroy_focus_rate = super::destroy_camera::focus_rate(&class);
        let lap_class = oag_race::SpeedClass::census(&class).unwrap_or_else(|| {
            warn!(
                "speed class {class:?} is not one of the four the lap census covers - \
                 lap count falls back to {venom}'s, which is chosen, not measured",
                venom = oag_race::SpeedClass::VENOM,
            );
            oag_race::SpeedClass::VENOM
        });
        // **Every slot, not slot 0's alone.** A `RaceState` is a racer's clock
        // now, and the mode and speed class it is built from are the *event's*
        // - all eight craft run the same one. Seeding the array uniformly here
        // is what makes `World::mode` and `World::laps_target` safe to read off
        // slot 0; see `World::race`'s own doc comment for the replication this
        // is the writer of.
        world.race = [RaceState::new(mode, lap_class); oag_gameplay::MAX_PLAYERS];
        // The cell's own `laps` wins over the per-class table, for the two
        // modes where a lap count ends the race at all - see
        // `Options::laps_override`'s own doc for why `SpeedLap`/`Zone` must
        // never reach here despite authoring a `laps` attribute too.
        if let Some(laps) = laps_override {
            for race in &mut world.race {
                race.laps_target = Some(laps);
            }
        }
        let ship = &mut world.ships[0];
        ship.active = true;
        ship.handling = handling;
        ship.armament = armament;
        // A race with weapons off hands out no gift either.
        if !weapons_on {
            ship.armament.gift_cannon_time = None;
        }
        ship.physics.body.mass = handling.physical.mass;
        ship.physics.body.inertia = inertia;
        ship.physics.hover_rig = rig;
        ship.physics.steer_ramp_clamped = steer_ramp_clamped;
        ship.physics.air_pitch_bias = air_pitch_bias;
        ship.physics.pitch_gate = pitch_gate;
        ship.physics.sideshift_grid_gate = sideshift_grid_gate;
        ship.physics.turbo_running_laws = turbo_running_laws;
        ship.physics.inertia_frame = inertia_frame;
        // The pool starts full, which is `Ship_ResetShield` (`0x0883dd24`) - the
        // only thing on the disc that sets it outright. Wall contact spends it
        // from here (`oag_physics::damage`), and Zone's perfect-zone recharge
        // adds back to it.
        oag_physics::damage::reset(&mut ship.physics, &handling.dimensions);
        // Whether this race fields a grid at all: the mode's own answer, or
        // the `--opponents` escape hatch that measurement's own ground-truth
        // tests use to force it. Read once, because both the player's own
        // pose below and the opponent loop further down have to agree on it.
        //
        // **A Multiplayer Time Trial grids its people whatever else is asked**
        // ([`Mode::is_multiplayer_time_trial`]): every person is a craft the mode needs, so
        // neither the `--opponents` hatch nor a class with no driver (`no_opponents`, which
        // empties the AI's seats) may add or remove one.
        let multiplayer_time_trial = mode.is_multiplayer_time_trial(usize::from(people));
        let full_grid = start_position.is_some()
            && (multiplayer_time_trial || (!no_opponents && (mode.has_opponents() || opponents)));
        // How many of the grid's other seven slots are actually driven.
        let field_opponents =
            spawn::field_opponents(mode, people, no_opponents, opponents, authored_rivals);
        // The override wins outright rather than being an offset from the grid
        // slot: it exists to put the craft at a position read off somewhere
        // else, and anything added to that would make the two disagree.
        let grid_cap = launch_hover.map(|hover| hover.grid_cap.value);
        let base = spawn_pose(
            &spline,
            start_position.as_ref(),
            &collision,
            &handling,
            grid_cap,
            &rig,
        );
        // Pulse PSP lays its grid out the way `Race_ComputeGridLayout` does: a walk of the
        // located curve, not of resampled samples. `None` where the track has no node, off
        // a PSP Pulse disc, or where the node is not on the track it locates (one circuit,
        // `25_Track` reversed), and every one of those keeps the node-anchored grid below.
        let walked = grid_frame_from_sample
            .then_some(start_position.as_ref())
            .flatten()
            .and_then(|slot| spawn::WalkedGrid::lay(&ai, slot, spline.record_scale(), grid_drop));
        // A solo mode (time trial, speed lap, Zone) grids the player alone, and
        // alone they go on slot 1, not slot 8.
        //
        // `base` above is the authored `Start Position` node's own pose, and
        // `grid.md` measures that node as **slot 8** - the back of an eight-car
        // grid, confirmed against a live single-race capture. That is right for
        // a full grid, where the player really does occupy slot 8 in the
        // original. It is not evidence for where a *solo* run starts: nothing
        // in this project has read whether `Race_SpawnGrid` even runs for a
        // field of one, and its own "a short grid packs to the back" compaction
        // rule (`grid.md`) would say slot 8 there too if it does.
        //
        // What the reference capture does say: `docs/formats/track.md
        // #start-position` reads a live time trial start pose on `16_Track`
        // that lands 137.9 units *ahead* of the authored node and 22.4 to its
        // left. That is slot 1's own offset from the node - `7 *
        // GRID_ROW_PITCH` is 138.53, and slot 1 is the odd slot that takes
        // `GRID_COLUMN_OFFSET` to the left - to within the couple of units the
        // eight-slot grid's own per-slot residual already carries. So slot 1 is
        // measured for a time trial, not merely picked; speed lap and Zone are
        // extended to it by the same mode-sharing `race-modes.md` already
        // documents rather than a capture of their own, and the load report
        // says so.
        //
        // Gated on an authored slot existing at all, same as `full_grid` is:
        // with no `Start Position` node, `base` is [`spawn_pose`]'s spline
        // fallback, not an anchor a grid offset means anything relative to -
        // walking `GRID_ROW_PITCH` forward of *that* would invent a slot from
        // a pose nobody authored, which is exactly what a track with no node
        // already opts out of for the seven opponents below.
        let solo_slot_one = (!full_grid && start_position.is_some())
            .then_some(base)
            .flatten()
            .map(|base| {
                grid_poses(
                    base,
                    &spline,
                    &collision,
                    rig_spawn_height(&handling, grid_cap, &rig),
                    grid_frame_from_sample,
                    walked.as_ref(),
                )[0]
            });
        // The player's grid row. A full grid puts the player on slot 8, the authored node
        // re-laid on the corridor midpoint's own `+/-10` (not the node's raw position:
        // `Race_ComputeGridLayout` derives every slot, the eighth included, from the midpoint
        // at its own sample, `grid.md`; measured on `16_Track`, the raw node sits 1.68 units
        // from the original's eighth craft, all of it lateral). A Head to Head field is
        // anchored at the front instead, see [`grid_row`].
        let front_anchored = spawn::front_anchored(mode, authored_rivals);
        let ranks = grid_ranks(
            field_opponents as usize + 1,
            usize::from(people),
            &tournament_grid,
            tournament_grid_places_people,
        );
        let player_row = grid_row(ranks[0], field_opponents as usize + 1, front_anchored);
        let full_grid_player = full_grid.then_some(base).flatten().map(|base| {
            grid_poses(
                base,
                &spline,
                &collision,
                rig_spawn_height(&handling, grid_cap, &rig),
                grid_frame_from_sample,
                walked.as_ref(),
            )[player_row - 1]
        });
        if let Some(pose) = pose_override
            .or(solo_slot_one)
            .or(full_grid_player)
            .or(base)
        {
            ship.place_at(pose);
        }

        // The rest of the grid. **The player keeps slot 0 of the array and slot
        // 8 of the grid**, which is not a coincidence: the array index is what
        // every rule, camera and HUD in this file means by "the ship", and slot
        // 8 is where the original puts the local player and where the authored
        // `Start Position` node is. So the seven opponents are ahead of the
        // player, which is what a Pulse grid looks like. That is the full-grid
        // case only - see `solo_slot_one` above for the other one.
        //
        // Each one gets a driver here and its own `Environment`, standing and
        // exhaust as the race runs - see [`Self::step_opponents`],
        // [`RaceSim::update_standings`] and [`Self::advance_exhausts`].
        //
        // **Gated on the mode first of all.** `mode.has_opponents()` is `false`
        // for a time trial, a speed lap and a Zone race - measured live,
        // confirmed on the running original, AI DIFFICULTY greyed to N/A the
        // same way WEAPONS is - so those three spawn the player alone, the way
        // the original does, and a single race fields the grid. `opponents` is
        // the verification override [`SimSetup::opponents`] documents.
        //
        // Skipped entirely when the caller overrode the pose: an override exists
        // to put *one* craft somewhere specific, and surrounding it with a grid
        // built from a different anchor would put opponents through the scenery.
        //
        // Also skipped when the track authors no `Start Position`. The whole
        // layout is offsets from that node, which is slot 8; anchored on the
        // spline fallback instead, the offsets would be measured from a pose
        // nobody authored and the seven opponents would be a guess wearing the
        // shape of a measurement.
        let mut ai_pilots = [oag_ai::Pilot::BALANCED; oag_gameplay::MAX_SHIPS];
        let mut trigger_floor = [None; oag_gameplay::MAX_SHIPS];
        let won_on_kills = mode == Mode::Eliminator && score_pace.is_none();
        let order = ai_order(&spline, course.as_ref());
        // Drivers plan on a road that stands still, without what only at times stands across it.
        let planned = collision.for_plans();
        let line = racing_line(
            &spline,
            &order,
            &planned,
            handling.antigrav.ride_height,
            &speedup_pads,
        );
        let rescue_distance = spline.max_half_width() * RESCUE_HALF_WIDTHS;
        let player_rescue_distance = spline.max_half_width() * PLAYER_RESCUE_HALF_WIDTHS;
        let mut pilot_names: [String; oag_gameplay::MAX_SHIPS] = Default::default();
        // The built-ins, plus whatever the player has authored. A directory
        // that cannot be read is not a reason to refuse to race: the built-ins
        // are always there, and the error is reported rather than fatal.
        let roster = match crate::pilots::load() {
            Ok(roster) => roster,
            Err(e) => {
                warn!("pilots: {e:#} - racing with the built-in four");
                crate::pilots::Roster::built_in()
            }
        };
        if (pose_override.is_none() || !field_poses.is_empty())
            && full_grid
            && let Some(base) = base
        {
            let poses = grid_poses(
                base,
                &spline,
                &collision,
                rig_spawn_height(&handling, grid_cap, &rig),
                grid_frame_from_sample,
                walked.as_ref(),
            );
            // **Where a short field sits.** Most modes pack a field smaller than the grid to
            // the back, mirroring `Race_SpawnGrid`'s compaction (`grid.md`, "a short grid packs
            // to the back", confidence 82, composed with "the local player is forced to the
            // back", confidence 75). Head to Head is the measured exception: a field of two
            // starts on the two FRONT places, read off PPSSPP (one person, AI on place 1) and
            // PCSX2 (two people, no compaction, the slot is the racer index), `head2head.md`
            // on both pages, confidence 92. [`grid_row`] holds the rule; the pose below, the
            // load report and the original AI's grid read all go through it.
            let pose_start = (GRID_SLOTS as usize - 1) - field_opponents as usize;
            for slot_index in pose_start..GRID_SLOTS as usize - 1 {
                let ship_index = slot_index - pose_start + 1;
                // **Which grid row this craft starts on** ([`grid_ranks`]): the row it
                // always had (`slot_index`) with one person and no Tournament re-grid.
                // The craft's driver seed and pilot below stay keyed to `slot_index`,
                // the craft's own, so nobody's character moves with its row.
                let row = grid_row(
                    ranks[ship_index],
                    field_opponents as usize + 1,
                    front_anchored,
                );
                let pose = &poses[row - 1];
                // Its own team's tuning where the title's variant family gave
                // it one (`load::family`), the player's otherwise.
                let handling = opponent_handling
                    .get(ship_index)
                    .copied()
                    .flatten()
                    .unwrap_or(handling);
                let opponent = &mut world.ships[ship_index];
                opponent.active = true;
                opponent.handling = handling;
                opponent.armament = opponent_armament
                    .get(ship_index)
                    .copied()
                    .flatten()
                    .unwrap_or(armament);
                if !weapons_on {
                    opponent.armament.gift_cannon_time = None;
                }
                opponent.physics.body.mass = handling.physical.mass;
                opponent.physics.body.inertia = inertia;
                opponent.physics.hover_rig = rig;
                opponent.physics.steer_ramp_clamped = steer_ramp_clamped;
                opponent.physics.air_pitch_bias = air_pitch_bias;
                opponent.physics.pitch_gate = pitch_gate;
                opponent.physics.sideshift_grid_gate = sideshift_grid_gate;
                opponent.physics.turbo_running_laws = turbo_running_laws;
                opponent.physics.inertia_frame = inertia_frame;
                oag_physics::damage::reset(&mut opponent.physics, &handling.dimensions);
                // **Eight drivers, not one driver eight times.** The seed is
                // the race's own and the craft's slot, so the same race fields
                // the same eight characters on every replay and the next race
                // fields eight others. Nothing here reads a clock or the
                // world's generator - see `oag_ai::Driver::for_slot`.
                let slot = slot_index as u32 + 1;
                // The pilot is drawn for that slot and read by ship index, which an
                // authored field keys it by. Head to Head still stores it under the
                // slot (`docs/gameplay/2048-grid-field.md`, "The two one-rival events").
                let pilot_key = if authored_rivals.is_some() {
                    ship_index
                } else {
                    slot as usize
                };
                opponent.driver = oag_ai::Driver::for_slot(seed, slot);
                // **Where on the line this craft actually is**, found once with
                // a search over the whole line rather than left at zero.
                //
                // `Driver::drive` searches a 48-sample *window* around the last
                // index, deliberately, so a track that passes near itself
                // cannot make a craft latch onto a stacked section. That window
                // is also why the starting value matters: a driver that begins
                // at sample zero when the grid is at sample 2,500 never finds
                // itself, and steers at the piece of circuit it thinks it is
                // on. Measured before this line existed - on eight of the
                // disc's twelve circuits the field sat between 280 and 10,862
                // units from its own racing line, and only the two whose start
                // line happens to sit near sample zero worked.
                opponent.driver.index = line.nearest(pose.position, 0, line.len()) as u32;
                // **And the character it is a variation on**, drawn from the
                // race seed through a stream of its own. Sharing the driver
                // seed's would tie a craft's pilot to its personality, so the
                // aggressive slot would always be the one that also drew a high
                // commitment - see `oag_ai::pilot_for_slot`.
                let choice = oag_ai::pilot_for_slot(seed, slot, roster.len());
                let entry = &roster.entries()[choice as usize];
                // The level scales how a pilot treats other craft and leaves
                // the line it drives alone, so a shy pilot at novice is still
                // shy rather than generically slow.
                ai_pilots[pilot_key] = crate::score_pace::ScorePace::temper_opponent(
                    score_pace,
                    difficulty,
                    &entry.pilot,
                );
                trigger_floor[pilot_key] =
                    crate::eliminator_trigger::floor(won_on_kills, difficulty, &entry.pilot);
                pilot_names[pilot_key].clone_from(&entry.name);
                // **The digest, into the world snapshot.** A pilot can come out
                // of the player's own config directory, so two machines running
                // "the same race" with different files must not agree on the
                // hash - see `oag_ai::Driver::pilot`.
                opponent.driver.pilot = entry.digest;
                // A captured field puts the craft where the original had it, not on its row.
                // The driver's lane index above is the row's: a posed capture takes no tick.
                opponent.place_at(field_poses.get(ship_index - 1).copied().unwrap_or(*pose));
            }
            world.ship_count = field_opponents + 1;
            // **What was loaded, and who is flying what, once per race.** The
            // digests are the point of the first line: thirty-two bits cannot
            // be inverted, so when two machines disagree on a world hash this
            // is the only thing that says *which* pilot file differs. The
            // second line is for the player, who wants to know the grid they
            // are about to race. A `*` marks a pilot that came from a file.
            debug!("pilots loaded: {}", roster.summary());
            debug!("ai difficulty: {}", difficulty.name());
            // Each opponent under the row it starts on, counted from the front (1 to 8),
            // which with more than one person is no longer its own slot number.
            let mut rows: Vec<(usize, &str)> = (1..=field_opponents as usize)
                .map(|ship| {
                    (
                        grid_row(ranks[ship], field_opponents as usize + 1, front_anchored),
                        pilot_names[if authored_rivals.is_some() {
                            ship
                        } else {
                            pose_start + ship
                        }]
                        .as_str(),
                    )
                })
                .collect();
            rows.sort_unstable_by_key(|&(row, _)| row);
            let grid: Vec<String> = rows
                .iter()
                .map(|(row, name)| format!("{row}:{name}"))
                .collect();
            info!("pilots on the grid: {}", grid.join(" "));
            if people > 1 {
                // Where each seat starts, counted from the front (1 to 8): the back rows, in seat order.
                let seats: Vec<String> = (0..usize::from(people).min(field_opponents as usize + 1))
                    .map(|seat| {
                        format!(
                            "{}:{}",
                            seat + 1,
                            grid_row(ranks[seat], field_opponents as usize + 1, front_anchored)
                        )
                    })
                    .collect();
                info!("people on the grid: {}", seats.join(" "));
            }
        } else {
            world.ship_count = 1;
        }
        // Every slot's weapon node, the player's and the grid's alike: where a
        // Plasma bolt charges and leaves from (`oag_weapons::projectile::plasma::muzzle`).
        for (slot, ship) in world.ships.iter_mut().enumerate() {
            ship.muzzle = muzzles.get(slot).copied().flatten();
        }

        // Zone Battle's state, for the grid as laid.
        let zone_battle = zone_battle.filter(|_| mode == Mode::ZoneBattle);
        if let Some(setup) = zone_battle {
            let mut field = oag_gameplay::ZoneBattleField {
                rules: oag_race::zone_battle::ZoneBattle::new(
                    usize::from(world.ship_count),
                    setup.target,
                    &setup.stats,
                ),
                ..oag_gameplay::ZoneBattleField::default()
            };
            for (slot, ship) in world.ships.iter().enumerate() {
                field.energy[slot] = ship.physics.shield;
                field.lap[slot] = ship.standing.lap;
            }
            world.zone_battle = Some(field);
        }

        if let Some(zone) = capture_zone {
            // A Zone capture's counters, so the readout, the grade and the sphere read the
            // original's zone (`CaptureZone`).
            let race = &mut world.race[0];
            race.zone = zone.zone;
            race.score = zone.score.unwrap_or(race.score);
            race.zone_timer = zone.timer_seconds.unwrap_or(race.zone_timer);
        }

        #[cfg(feature = "view")]
        let mut follow_camera = super::race_camera::RaceCamera::new(
            super::race_camera::Rigs {
                far: chase,
                close: chase_close,
                internal,
                backward,
            },
            target_of(&world.ships[0]),
        );
        #[cfg(feature = "view")]
        {
            follow_camera.intro =
                intro_camera
                    .filter(|_| camera_override.is_none())
                    .map(|(grid, rule)| {
                        super::intro_camera::IntroCamera::new(grid, rule).with_voice(intro_voice)
                    });
            follow_camera.hud_waits_for_go = hud_waits_for_go;
            follow_camera.look_back_hides_hud = look_back_hides_hud;
            follow_camera.destroy = super::destroy_camera::DestroyCamera::new(
                destroy_stations.clone(),
                destroy_focus_rate,
            );
            follow_camera.director = super::finish_camera::FinishCamera::for_title(
                &destroy_stations,
                destroy_focus_rate,
                &destroyed.camera,
            );
            follow_camera.cockpit_hit =
                cockpit_hit_noise.map(|noise| Box::new(super::cockpit_hit::CockpitHit::new(noise)));
        }

        #[cfg(all(feature = "camera", not(feature = "view")))]
        let follow_camera = {
            let mut camera =
                super::race_camera::RaceCamera::new(camera_setup.rigs, target_of(&world.ships[0]));
            camera.intro = camera_setup.intro.map(|(grid, rule)| {
                super::intro_camera::IntroCamera::new(grid, rule)
                    .with_voice(camera_setup.intro_voice)
            });
            camera.hud_waits_for_go = camera_setup.hud_waits_for_go;
            camera.look_back_hides_hud = camera_setup.look_back_hides_hud;
            camera
        };

        let weapon_pad_line = super::field::pad_seek_positions(&line, &weapon_pads);
        let speed_pad_line = super::field::pad_seek_positions(&line, &speedup_pads);
        let routes = super::routes::route_lines(
            &spline,
            course.as_ref(),
            &order,
            &planned,
            handling.antigrav.ride_height,
            &speedup_pads,
        );
        movers.see_the_gates(&collision, &line, &routes);
        // Where each craft is placed - after the whole grid is, so a slot a
        // person takes over later starts from its own grid pose - so the first recovery before they have
        // driven anywhere is onto the grid rather than onto sample zero - which
        // on a circuit whose start line is sample 2,791 is a different piece of
        // track entirely. See `RaceSim::last_on_track`.
        let last_on_track = std::array::from_fn(|slot| {
            spline
                .nearest(world.ships[slot].physics.body.position)
                .and_then(|(index, _, _)| u32::try_from(index).ok())
                .unwrap_or(0)
        });
        // `Race_PlaceGrid` pushes each craft's grid pose onto its ring, so a
        // reset before the craft has laid a crumb of its own puts it back there.
        let breadcrumbs = std::array::from_fn(|slot| {
            crate::breadcrumbs::Breadcrumbs::seeded(world.ships[slot].physics.body.position)
        });
        // Built before the track tables move into the race: the survey reads them.
        let detonator = detonator.filter(|_| mode == Mode::Detonator).map(|layout| {
            let cannon = weapons.as_ref().and_then(|stats| {
                oag_weapons::detonator::cannon::Config::from_tables(
                    stats,
                    &layout.values,
                    layout.scoring,
                    cannon_flash,
                )
            });
            let emp = weapons.as_ref().and_then(|stats| {
                oag_weapons::detonator::emp::Config::from_tables(
                    stats,
                    layout.values.distance_offset_between_mines,
                    layout.scoring,
                )
            });
            let pads = detonator_pads.map_or([false; 2], |pads| {
                [pads.speed_pad_charges.value, pads.weapon_pad_charges.value]
            });
            crate::detonator::Detonator {
                cannon,
                emp,
                speed_pads_charge: pads[0],
                weapon_pads_charge: pads[1],
                lap_rewards: detonator_lap_rewards,
                survey: Arc::new(crate::detonator::survey(
                    &spline,
                    &order,
                    course.as_ref(),
                    &collision,
                    &layout.values,
                )),
                layout: Arc::new(layout),
                contact: weapons
                    .as_ref()
                    .and_then(oag_weapons::detonator::Contact::from_stats),
            }
        });
        // A drawn race has each hull's locators from its liveries; a race without the picture
        // is handed them (`Race::set_hull_locators`) and raises no contact cue until then.
        #[cfg(feature = "view")]
        let contact_gates = crate::contact_gates::ContactGates::new(
            hit_spark_anchors
                .iter()
                .map(|nodes| nodes.iter().map(|a| a.position).collect())
                .collect(),
            floor_contact_sparks,
        );
        #[cfg(all(feature = "fx", not(feature = "view")))]
        let contact_gates = crate::contact_gates::ContactGates::new(Vec::new(), false);
        let race = Self {
            core: SimRace {
                #[cfg(feature = "hud")]
                incoming: Vec::new(),
                sim: RaceSim {
                    hit_shake,
                    camera_latch: [None; oag_gameplay::MAX_SHIPS],
                    run_stats: Default::default(),
                    recorder: None,
                    extensions: crate::extensions::Extensions::new(modules).seeded(seed),
                    racing_line: Arc::new(line),
                    ai_order: order.into(),
                    routes: routes.into(),
                    // Built below, once the field is seated: see
                    // `RaceSim::field_speed_plan`.
                    speed_plan: None,
                    plans_built: false,
                    plan_reference: None,
                    hull_plans: Arc::default(),
                    ship_plan: [None; oag_gameplay::MAX_SHIPS],
                    meter_plan: [None; oag_gameplay::MAX_SHIPS],
                    plan_steps: Arc::default(),
                    // **Degraded from the measured tuning**, never boosted toward it -
                    // see `oag_ai::Difficulty`. At the top level this is the
                    // measurement unchanged.
                    ai_tuning: difficulty.tune(&ai_measured),
                    ai_measured,
                    ai_pilots: Arc::new(ai_pilots),
                    trigger_floor,
                    finished_thrust,
                    original_tables: original_tables.map(Arc::new),
                    original_ai: None,
                    race_seed: seed,
                    people,
                    grid_ranks: ranks,
                    front_anchored,
                    // `--autopilot-skill` sets this after `Self::start` returns - see
                    // `RaceSim::set_autopilot_tuning`. Every race starts with the two
                    // tunings agreeing.
                    autopilot_tuning: None,
                    autopilots: std::array::from_fn(|_| None),
                    autopilot_rail: [None; oag_gameplay::MAX_PLAYERS],
                    autopilot_ours: false,
                    opponent_autopilot,
                    world,
                    collision,
                    movers,
                    roads: Arc::new(spline.roads()),
                    spline: Arc::new(spline),
                    course: course.map(Arc::new),
                    // Only the Zone-mask modes read these (Zone and Detonator), so the rest
                    // carry `None` and the engine keeps its ordinary throttle path.
                    zone: zone.filter(|_| mode.on_zone_mask()),
                    // ADR-0007: 60 Hz, from the clock rather than from a literal, so there
                    // is one place the rate is decided.
                    dt: TickClock::new(TickRate::DEFAULT).rate().dt(),
                    respawn_cooldown: [0; oag_gameplay::MAX_SHIPS],
                    respawns_in_a_row: [0; oag_gameplay::MAX_SHIPS],
                    respawn_disabled: [false; oag_gameplay::MAX_SHIPS],
                    respawns: [0; oag_gameplay::MAX_SHIPS],
                    jumps: [0; oag_gameplay::MAX_SHIPS],
                    last_respawn_cause: [None; oag_gameplay::MAX_SHIPS],
                    cage_reset: [false; oag_gameplay::MAX_SHIPS],
                    breadcrumbs,
                    repeat_falls: Default::default(),
                    weapons_on,
                    eliminator_time_limit,
                    eliminator_kill_target: eliminator_kill_target
                        .unwrap_or(Mode::ELIMINATOR_KILL_TARGET_DEFAULT),
                    respawn_destroyed: false,
                    held_weapon_fires_after: None,
                    aim_steering: true,
                    last_damager: [None; oag_gameplay::MAX_SHIPS],
                    locks: [sight.lock_sight(); oag_gameplay::MAX_SHIPS],
                    lock_rig: chase,
                    laid_from_rear,
                    laid_mines_outlive_the_last,
                    free_lap_turbo,
                    last_weapon_hit: [0; oag_gameplay::MAX_SHIPS],
                    respawn_delay: [0.0; oag_gameplay::MAX_SHIPS],
                    wreck_voice: [0.0; oag_gameplay::MAX_SHIPS],
                    destroyed_heard: Default::default(),
                    rolls_armed: [0; oag_gameplay::MAX_SHIPS],
                    rolls_spent: [0.0; oag_gameplay::MAX_SHIPS],
                    wall_contact_ticks: [0; oag_gameplay::MAX_SHIPS],
                    wall_inbound_ticks: [0; oag_gameplay::MAX_SHIPS],
                    branching_steps: [0; oag_gameplay::MAX_SHIPS],
                    recommits: [0; oag_gameplay::MAX_SHIPS],
                    last_contact: [None; oag_gameplay::MAX_SHIPS],
                    wall_damage: [0.0; oag_gameplay::MAX_SHIPS],
                    pair_damage: [0.0; oag_gameplay::MAX_SHIPS],
                    weapon_damage: [0.0; oag_gameplay::MAX_SHIPS],
                    pair_contact_ticks: [0; oag_gameplay::MAX_SHIPS],
                    wall_racing_ticks: [0; oag_gameplay::MAX_SHIPS],
                    beneath_ticks: [0; oag_gameplay::MAX_SHIPS],
                    beneath_wide: [false; oag_gameplay::MAX_SHIPS],
                    stalled_ticks: [0; oag_gameplay::MAX_SHIPS],
                    pinned: Default::default(),
                    distant_ticks: [0; oag_gameplay::MAX_SHIPS],
                    rescue_distance,
                    player_rescue_distance,
                    last_on_track,
                    zone_stages,
                    zone_waves,
                    countdown_voice,
                    countdown_beat,
                    launch_hover,
                    hover_rig: rig,
                    steer_ramp_clamped,
                    air_pitch_bias,
                    pitch_gate,
                    sideshift_grid_gate,
                    turbo_running_laws,
                    eliminator_wrong_way_kill,
                    inertia_frame,
                    physics_laws,
                    grid_hold: crate::launch_hover::GridHold::of(craft_laws, grid_holds_whole_pose),
                    autopilot_engine,
                    destroyed,
                    weapon_pad_glow,
                    weapon_shields,
                    leach_beams: leach_beams
                        .min(oag_weapons::projectile::leach_beam::POOL_SIZE as u8),
                    leach_drain,
                    blast_push,
                    bomb_reach,
                    quake_hit,
                    autopilot_absorb_cancels,
                    cannon_absorb_by_magazine,
                    damage_recovery,
                    autopilot_pad_grants,
                    launch_normal_is_track_up,
                    floor_arms_steer_to_ride_point,
                    floor_arms_ride_launch_normal,
                    plasma_release_at_display_scale,
                    rocket_launch_at_display_scale,
                    cannon_release_zeroes_clock,
                    own_craft_box_hides_track,
                    laid_poses,
                    surface_probe_lengths,
                    rocket_open_air,
                    plasma_fall,
                    missile_endings,
                    reset_triggers,
                    contact_cues,
                    score_law,
                    score_pace,
                    flip_law,
                    fire_terms: crate::field::fire_terms(
                        opponent_fire,
                        weapon_ai.as_ref(),
                        difficulty,
                    ),
                    autopilot: false,
                    cues: Vec::new(),
                    mod_sounds: Vec::new(),
                    announcements: Vec::new(),
                    class_announcements: Vec::new(),
                    contact_cue_cooldown: [0.0; oag_gameplay::MAX_SHIPS],
                    #[cfg(feature = "fx")]
                    contact_gates,
                    contact_impulse: [crate::cues::ContactImpulse::default();
                        oag_gameplay::MAX_SHIPS],
                    wall_contact: [None; oag_gameplay::MAX_SHIPS],
                    on_magstrip: [false; oag_gameplay::MAX_SHIPS],
                    // Every pad starts due for a real test. `Pad_Bind` zeroes the same
                    // cache at load, so the first tick measures rather than trusting a
                    // distance nothing has computed yet.
                    pad_distance: std::array::from_fn(|_| vec![0.0; speedup_pads.len()]),
                    speedup_pads: speedup_pads.into(),
                    // The same broadphase, and the same "due for a real test" start.
                    weapon_pad_distance: std::array::from_fn(|_| vec![0.0; weapon_pads.len()]),
                    // Every pad starts collectable. The original's `+0x1a0` is zero
                    // until something stamps it, and nothing stamps it at load.
                    weapon_pad_refresh_left: vec![0.0; weapon_pads.len()],
                    weapon_pads: weapon_pads.into(),
                    weapon_pad_current: [None; MAX_SHIPS],
                    pad_refusals: Default::default(),
                    weapon_pad_refresh,
                    weapon_pad_line: weapon_pad_line.into(),
                    speed_pad_line: speed_pad_line.into(),
                    // A score Eliminator steers for no pad (`crate::score_pace`).
                    pad_seeking: if score_pace.is_some() {
                        super::PadSeeking::Off
                    } else {
                        super::PadSeeking::for_mode(mode)
                    },
                    fire_law: None,
                    weapon_ai: weapon_ai.map(Arc::new),
                    detonator,
                    detonator_events: Vec::new(),
                    zone_battle_setup: zone_battle,
                    engine_thrust: [0.0; oag_gameplay::MAX_SHIPS],
                    zone_spends: [[None; 2]; oag_gameplay::MAX_SHIPS],
                    score_awards: Vec::new(),
                    weapons: weapons.map(Arc::new),
                    allowed_weapons: allowed_weapons.into(),
                    pickup_roster,
                    weapon_pad_sets,
                    class: class.into(),
                    class_gravity_scale,
                    class_gravity_term,
                    start_boost,
                    field_start_boost,
                    pilot_assist,
                    pilot_assist_levels: Default::default(),
                    ai_kill_floor: ai_kill_floor.map(crate::ai_kill_floor::KillFloor::start),
                    barrel_rolls: true,
                    pad_current: [None; MAX_SHIPS],
                    pad_previous_position: [None; MAX_SHIPS],
                    xp: None,
                    scheme: ControlScheme::default(),
                },
                outcome: crate::outcome::Outcome {
                    slot_teams,
                    row_teams,
                    #[cfg(feature = "view")]
                    craft_names: row_names,
                    ..Default::default()
                },
                plans: None,
                #[cfg(feature = "sound")]
                air_brakes: Default::default(),
                #[cfg(feature = "sound")]
                pad_brakes: Default::default(),
            },
            #[cfg(feature = "view")]
            view: Box::new(RaceView {
                rig: follow_camera,
                viewpoints: Default::default(),
                transit_seats: [None; oag_gameplay::MAX_SHIPS],
                poses: Default::default(),
                correction: [Vec3::ZERO; MAX_SHIPS],
                correction_smoothing: true,
                correction_every_craft: false,
                hull_shake: std::array::from_fn(|_| None),
                hull_shake_law: hull_shake,
                hull_draw_factor,
                hull_shake_on: true,
                camera_shake_on: true,
                lap_voices_on: true,
                end_session_asked: false,
                player_tags_on: false,
                track_sections,
                contact: super::contact_fx::ContactFx::new(),
                pair_contacts: [None; oag_gameplay::MAX_SHIPS],
                field_sparks: Default::default(),
                floor_sparks: Default::default(),
                camera_override,
                fov_override,
                capture_hud,
                now_playing,
                world_clock_offset,
                gantry_seconds,
                flame_seconds,
                restores: 0,
                photo: None,
                picture: None,
                spectates_from_start: false,
                demo_follow: None,
                big_screen: scenery_fx.big_screen.as_ref().and_then(|_| {
                    super::big_screen::Director::new(&destroy_stations, destroy_focus_rate, seed)
                }),
                // Cold, then snapped on the first tick. A race starts from a standing
                // start with no thrust, so there is nothing to snap *to* here.
                //
                exhaust: craft_fx::Exhausts::new(),
                zoom: zoom_ring
                    .map(|ring| oag_post::hd_zoom::Pulse::new(crate::zoom::tuning(ring))),
                zoom_borrowed,
                // Cold and empty for the same standing-start reason as `exhaust`
                // above: `hd::Tube::ready` gates on a full ring too.
                hd_trail: [exhaust::hd::Tube::with(ribbon); MAX_SHIPS],
                hd_trail_active: hd_trail.is_some(),
                no_ribbon,
                wakes: std::array::from_fn(|slot| wakes[slot].then(|| super::wake::laid_by(slot))),
                hd_trail_red: hd_trail.unwrap_or([0.0; MAX_SHIPS]),
                ps2_trail,
                hull_reach: [0.0; MAX_SHIPS],
                trail_sparks,
                campaign_event,
                score_pass,
                zone_target,
                medal_targets: None,
                medal_rung: oag_tables::race_campaign::Difficulty::Easy,
                trail_inside: [0; MAX_SHIPS],
                trail_hit_rest: [0; MAX_SHIPS],
                hd_flame: native_crafts
                    .map(|native| exhaust::hd::Flame::with(flame).fixed_width(native)),
                hd_sprite: std::array::from_fn(|slot| {
                    let sprite = exhaust::hd::Sprite::with(flare_sprite);
                    match flare_delays.get(slot).copied().flatten() {
                        Some(law) => {
                            sprite.starting_at(super::flare_start::start(&law, seed, slot))
                        }
                        None => sprite,
                    }
                }),
                flare_delays,
                shield: std::array::from_fn(|slot| {
                    ShipShield::with_palette(oag_fx::shield::Palette {
                        target: shield_targets
                            .get(slot)
                            .copied()
                            .flatten()
                            .unwrap_or(shield_palette.target),
                        ..shield_palette
                    })
                }),
                nozzles,
                nozzle_axes,
                engine_lights,
                spu_vertex_lights,
                hull_points,
                hull_ambient_fixed,
                hd_weapon_lights: true,
                weapon_lights,
                light_flashes: [None; crate::weapon_light::table::FLASHES],
                engine_light_jitter: [super::engine_light::Jitter::default(); MAX_SHIPS],
                engine_light_rng: std::array::from_fn(|slot| {
                    Rng::new(super::engine_light::engine_light_seed(slot))
                }),
                spark_anchors,
                collision_fx,
                effects,
                mine_blasts: crate::detonator_fx::mine_blasts(&handles, &mine_blast_colours),
                handles,
                sounds,
                track_emitters,
                announcer,
                class_announcer,
                rumble,
                stage: psys::Stage::new(),
                surfaces: Vec::new(),
                quake_fx: scenery_fx.quake_fx.then(Default::default),
                scenery_fx: super::scenery_fx::SceneryFx::new(scenery_fx),
                scene_lights,
                engine_flare: [None; MAX_SHIPS],
                projectile_flare: [None; oag_weapons::projectile::MAX_PROJECTILES],
                projectile_flare_orbit: [None; oag_weapons::projectile::MAX_PROJECTILES],
                mine_glow_faded: [None; oag_weapons::projectile::MAX_PROJECTILES],
                plasma_launch: super::plasma_launch::PlasmaLaunch::new(),
                quake_effect: [None; 2],
                emp_effect: None,
                emp_fork_effect: None,
                emp_repulsor: None,
                repulsors: Default::default(),
                mag_floor_fx: Default::default(),
                magstrip_wake: magstrip_wake.map(|anchors| {
                    if magstrip_pob {
                        magstrip_wake::Wakes::pob(anchors)
                    } else {
                        magstrip_wake::Wakes::new(anchors)
                    }
                }),
                water_tails: super::water_tail::WaterTails::new(&water),
                leach_strip: leach_strip.map(crate::leach_strip::Strip::new),
                quake_point: [None; 2],
                quake_surface: [None; 2],
                leeches: Default::default(),
                rocket_smoke: crate::rocket_smoke::Smoke::new(),
                hd_missile_streaks: missile_trail
                    .and_then(|trail| trail.blast_streak)
                    .map(missile_blast::streaks::Streaks::new),
                missile_smoke: missile_trail.map(crate::missile_smoke::Smoke::new),
                wingtip: wingtip.map(crate::wingtip::Contrails::new),
                leach_balls: crate::leach_balls::Balls::default(),
                leach_bursts: crate::leach_bursts::Bursts::default(),
                leach_ball_elapsed: [0.0; oag_weapons::projectile::leach_beam::POOL_SIZE],
                plasma: crate::weapon_fx::plasma::PlasmaBlasts {
                    hd: hd_plasma_blast,
                    law: plasma_blast_law,
                    ..Default::default()
                },
                bomb_blasts: [None; crate::weapon_fx::bomb::BOMB_BLAST_SLOTS],
                hd_bomb_blasts: [None; bomb_blast::hd::SLOTS],
                hd_bomb_blast,
                bomb_shockwave_fades,
                hd_missile_blasts: [None; missile_blast::SLOTS],
                hd_missile_blast,
                detonator_cannon_lights,
                detonator_emp_light,
                detonator_emp_repulsor,
                detonator_rounds_as_cannon,
                score_popup_style,
                score_feedback: Default::default(),
                detonator_mine_spin,
                detonator_bomb_spin,
                detonator_mine_reach,
                detonator_ammo_gauge,
                detonator_hull_charge,
                ammo_gauge_shown: std::sync::Mutex::new(None),
                ammo_gauge_speed: std::sync::Mutex::new(None),
                hull_charge_shown: std::sync::Mutex::new(None),
                disruptor: crate::weapon_fx::disruptor::DisruptorFx::new(
                    disruptor_halo_law,
                    disruptor_craft_law,
                ),
                screen_flash: if screen_flash {
                    Some(oag_fx::flash::ScreenFlash::default())
                } else {
                    quake_flash.then(|| oag_fx::flash::ScreenFlash::only(oag_fx::flash::QUAKE))
                },
                craft_flashes: Default::default(),
                craft_blast_carry,
                plasma_head_unscaled,
                plasma_launch_carried,
                cannon_ports,
                bomb_effects,
                mine_glow,
                shockwaves: super::shockwaves::Pool::for_title(shockwaves, ripples),
                forced_blast_velocity: None,
                zone_end: super::zone_end::ZoneEndFx::new(zone_end),
                ship_debris: super::ship_debris::ShipDebrisFx::new(ship_debris, ship_debris_spec),
                wreck_fx: super::wreck_fx::WreckFx::new(wreck_anchors)
                    .with_shockwave(wreck_shockwave)
                    .with_blast_carry(wreck_blast_carry),
                absorb: crate::weapon_fx::absorb::AbsorbBursts::new(absorb_burst, absorb_anchors),
                hit_sparks: super::hit_sparks::HitSparks::new(hit_spark_anchors)
                    .with_weapon_anchors(weapon_spark_anchors),
                damage_fx: Default::default(),
                absorb_overlay: Default::default(),
                absorb_shell: Default::default(),
                stage_rng: Rng::new(STAGE_SEED),
                // Every bar starts at `0.0`, not `1.0`: the pool is `0.0` until
                // `<Misc>` loads (see `Readout::shield_fraction`'s own
                // zero-guard), and a full-pool reading would arm the flash on a
                // false "drop" from 100% to whatever the first real tick measures.
                huds: std::array::from_fn(|_| crate::slot_hud::SlotHud {
                    sight: view_sight.view_sight(),
                    ..Default::default()
                }),
                pair_spoil: [false; MAX_SHIPS],
                split_gap: None,
                sight_screens: (view_sight.view_screen, view_sight.columns_screen),
                sight: view_sight.view_sight(),
                sight_state: sight::State::Absent,
                sight_aim: None,
                sight_fov: oag_display::display::Fov::AUTHORED,
                model_detail: oag_mesh::mesh::ModelDetail::default(),
                texture_detail: oag_mesh_render::mesh_render::TextureDetail::default(),
                trail_order: oag_display::display::TrailOrder::default(),
                mine_poses: Default::default(),
                mine_pins: Default::default(),
                bomb_poses: Default::default(),
                bomb_pins: Default::default(),
                scenery_sort: oag_display::display::ScenerySort::default(),
                weather: oag_display::display::Weather::default(),
                flaps: [[crate::GRID_FLAP_LEVEL; 2]; MAX_SHIPS],
                grid_flaps: true,
                flap_phase: crate::airbrake_flaps::FlapPhase::Grid,
                flap_graphics: airbrake_graphics,
            }),
            #[cfg(all(feature = "fx", not(feature = "view")))]
            fx: craft_fx::CraftFx::starting(
                #[cfg(feature = "camera")]
                camera_setup.airbrakes,
            ),
            #[cfg(all(feature = "camera", not(feature = "view")))]
            camera: Box::new(follow_camera),
            #[cfg(feature = "view")]
            replay: replay::ReplayState::requested(request, active_mods, race_mods),
            quiet: false,
            #[cfg(all(feature = "camera", feature = "hud"))]
            rear_markers_on: false,
            edges: Default::default(),
            #[cfg(feature = "fx")]
            leach_chains: Default::default(),
            #[cfg(feature = "sound")]
            wrong_way: Default::default(),
            #[cfg(feature = "sound")]
            wrong_way_art: oag_title::hud::WrongWayArt::LINEAGE,
            #[cfg(not(feature = "view"))]
            heard: Default::default(),
            #[cfg(feature = "view")]
            journal: Default::default(),
            #[cfg(test)]
            last_controls: Default::default(),
            #[cfg(test)]
            pair_contacts: Vec::new(),
            #[cfg(test)]
            pair_impulses: Vec::new(),
        };
        // The free Turbo is granted at the release edge, not here - see
        // `Race::tick`'s own `COUNTDOWN_TICKS` check for the mode, full-slot
        // and missing-table gates it shares with every later grant. The
        // original never holds anything in the pickup slot through the
        // countdown; granting it at tick 0 put a HUD icon on screen during
        // those 272 ticks that the disc never draws.
        race
    }
}
