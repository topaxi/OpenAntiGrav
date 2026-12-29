//! What `race.rs` is asserted to do.
//!
//! Its own directory rather than a `#[cfg(test)] mod tests` block at the end of
//! `race.rs`: the tests are 3,400 lines and the code they cover 7,750, so the
//! file that had to be read to change one force law carried a third of itself
//! in assertions. See `scripts/check-file-size.py`, which is the rule as a
//! gate.
//!
//! This file holds only the fixtures more than one theme reads; the tests are in
//! the modules below, named for the seams `HANDOVER.md` records for the eventual
//! `race/` split - loading and its report, the race itself, the scene
//! composition. The capture seam has no tests here at all.

// Tests index several parallel slot arrays with one slot; clippy 1.100 flags that.
#![allow(clippy::needless_range_loop)]

use super::*;
use oag_vex::track;

mod add_on_pads;
mod advert_views;
mod air_brake_sound;
mod autopilot;
mod between_ticks;
pub(crate) mod bindless;
mod blast_push;
mod bloom_switch;
pub(crate) mod cage_near;
mod camera;
#[cfg(feature = "view")]
mod camera_pull_in;
mod campaign_event;
mod cannon_draw;
mod catch_up;
mod chase_fov;
mod cockpit_hit;
mod contact_cues;
mod correction;
mod countdown;
pub(crate) mod craft_cull;
mod craft_flash;
mod craft_glow;
mod craft_shadows;
mod cue_endings;
mod cues;
mod damage_fx;
mod destroy_camera;
mod destroy_camera_latch;
mod destroy_camera_titles;
mod destroyed_fire;
mod detonator;
mod detonator_craft;
#[cfg(feature = "view")]
mod detonator_fx;
mod disruptor_craft_fx;
mod disruptor_launch;
mod distance_reset;
mod eliminator;
mod emp_fork;
mod energy_bar_delay;
#[cfg(feature = "extensions")]
mod extension_admit;
#[cfg(feature = "extensions")]
mod extension_ai_pickup;
#[cfg(feature = "extensions")]
mod extension_aiming;
#[cfg(feature = "extensions")]
mod extension_armor;
mod extension_channels;
#[cfg(feature = "extensions")]
mod extension_examples;
#[cfg(feature = "extensions")]
mod extension_faults;
#[cfg(feature = "extensions")]
#[cfg(feature = "extensions")]
mod extension_lifecycle;
#[cfg(feature = "extensions")]
mod extension_log;
#[cfg(feature = "extensions")]
mod extension_names;
#[cfg(feature = "extensions")]
mod extension_odds;
#[cfg(feature = "extensions")]
mod extension_picture;
#[cfg(feature = "extensions")]
mod extension_replay;
#[cfg(feature = "extensions")]
mod extension_rng;
mod foliage_gate;
mod gift_cannon;
#[cfg(feature = "moving-parts")]
mod gives_way;
mod grid_flaps;
mod hand_back;
mod look_back;
mod mine_branch;
mod prototype_abilities;

mod bomb_effects;
mod cannon_release;
mod colour_walk_2048;
mod craft_blast_carry;
#[cfg(feature = "extensions")]
mod extension_picks;
#[cfg(feature = "extensions")]
mod extension_pickup_kinds;
#[cfg(feature = "extensions")]
mod extension_shaders;
#[cfg(feature = "extensions")]
mod extension_slipstream;
#[cfg(feature = "extensions")]
mod extension_sounds;
#[cfg(feature = "extensions")]
mod extension_strike;
#[cfg(feature = "extensions")]
mod extension_view;
mod extensions;
mod field;
mod field_sparks;
mod flipbooks_2048;
mod floor_sparks;
mod hash;
mod hd_absorb_glow;
mod hd_destroyed_cues;
mod hd_effect_sprites;
mod hd_plasma_effects;
mod hd_plasma_head;
mod hd_sprite;
mod hd_wreck;
mod headless;
mod held_buttons;
mod held_fire;
mod hit_sparks;
mod incoming_warnings;
mod laid_from_rear;
mod landed;
mod leach_ball_draw;
mod leach_beam;
mod lineage_bars;
mod live_choices;
mod load;
mod local_seat_fx;
mod lock;
mod message_cue;
mod mode_override;
mod models;
#[cfg(feature = "moving-parts")]
mod movers;
#[cfg(all(feature = "moving-parts", feature = "extensions"))]
mod movers_and_modules;
mod multiplayer_time_trial;
mod near_law;
mod original_weapon_use;
mod ours_weapon_use;
mod pack_band;
mod pad_classes;
mod pad_glow;
mod pad_meter;
mod pads;
mod particle_pool;
mod people_grid;
mod perfect_start;
mod photo;
mod photo_rewind;
mod pickup_roster;
#[cfg(feature = "extensions")]
mod portal_view;
mod program_glow;
mod pulse_stepped_size;
mod pure_absorb_bar;
mod pure_destroyed;
mod pure_stepped_size;
mod put_back_road;
mod quake_armed;
mod quake_forks;
mod quake_forks_psp;
mod quake_lift;
mod reconcile;
mod reconcile_cost;
mod reconcile_predict;
mod replay_timeline_cost;
mod repulser;
pub(crate) mod respawn;
mod ripples;
mod rocket_smoke_light;
mod roll_payout;
mod run_stats;
mod scene;
mod scene_blocks;
pub(crate) mod scene_build;
mod score_popups;
mod seat_view;
mod second_person;
#[cfg(feature = "moving-parts")]
mod sends;
mod shared_half;
mod shield_flash;
mod shield_hits;
mod shield_shell_lit;
mod shine_writes;
mod ship_debris;
mod shockwaves;
mod slot_hud;
mod spawn;
mod spectator_press;
mod speed_plan_overlap;
mod spline;
mod split_bloom;
mod split_blur;
mod split_exposure;
mod split_finish;
mod split_frames;
mod split_shadows;
mod split_stereo;
mod split_temporal;
mod split_windows;
mod stereo_eyes;
mod stereo_fsr3;
mod stereo_glow;
mod stereo_shared;
mod streak_census;
mod streak_quads;
mod sub_weapon;
mod thrust_chase;
mod timeline;
mod title_effects;
mod tournament_grid;
mod track_race;
#[cfg(feature = "extensions")]
mod track_shaders;
mod track_stages;
mod trail_hits;
mod trail_length;
mod trail_order;
mod transit;
mod velocity_gate;
mod vertex_chunks;
mod view_squeeze;
mod viewer;
mod viewpoint;
mod wall_laws;
mod water_mirror;
mod way_back;
mod weapon_shields;
mod weapons;
mod who_pays;
mod windowed;
mod wreck_contact;
mod wreck_finished;
mod wreck_fx;
mod wreck_place;
mod wreck_voice;
mod wrong_way;
mod xp_edges;
mod xp_feed;
mod zone_end;
mod zoom;

/// A model declaring `slots` texture slots of which the first `decoded` filled.
pub(crate) fn model(slots: usize, decoded: usize) -> Model {
    Model {
        stray_looks: Vec::new(),
        clamp_textures: false,
        looks: Vec::new(),
        airbrakes: [None, None],
        node_vertex_ranges: Vec::new(),
        pad_bars: Vec::new(),
        lod_groups: Default::default(),
        sun_occlusion_chunks: Vec::new(),
        skin_binds: Vec::new(),
        label: "Ship.vex".to_string(),
        vertices: Vec::new(),
        indices: vec![0; 6],
        draws: Vec::new(),
        alpha_tested_draws: Vec::new(),
        transparent_draws: Vec::new(),
        textures: (0..slots)
            .map(|index| {
                (index < decoded).then(|| {
                    std::sync::Arc::new(mesh::ModelTexture::rgba8(
                        format!("#{index}"),
                        1,
                        1,
                        vec![255; 4],
                        None,
                    ))
                })
            })
            .collect(),
        lightmaps: Vec::new(),
        pad_masks: Vec::new(),
        wave_maps: Vec::new(),
        fifth_maps: Vec::new(),
        sixth_maps: Vec::new(),
        material_slots: Vec::new(),
        material_specular_exponent: Vec::new(),
        material_flip_v: Vec::new(),
        material_quake: Vec::new(),
        light_bounds: Vec::new(),
        spot_lights: None,
        material_tangent: Vec::new(),
        material_variants: Vec::new(),
        material_anim: Vec::new(),
        shine_draws: Vec::new(),
        caustic: oag_mesh::mesh::caustic_pass::Caustic::default(),

        vertex_colour_is_light: false,
        stamps_glow: false,
        glow_by_texel: false,
        glow_from_program: false,

        flame: None,
        absorb_shell: false,
        shield_shell: false,
        shield_lit: false,
        own_shield: false,
        material_lod_bias: 0.0,
        material_state: Vec::new(),
        per_batch_cull: false,
        viewer_floor: false,
        sky_reflection: None,
        alpha_test_ref: None,
        centre: [0.0; 3],
        radius: 1.0,
        anim_tracks: Vec::new(),
        anim_nodes: Vec::new(),
        materials: Vec::new(),
        mesh_count: 1,
    }
}

/// A straight synthetic path, so the locator and the spawn can be tested with no
/// disc image. Eight control points along `+x`, twelve units wide either side.
fn straight_track() -> AiTrack {
    straight_track_with_widths(12.0, 12.0)
}

/// [`straight_track`] with its own half-widths, left then right.
pub(crate) fn straight_track_with_widths(left: f32, right: f32) -> AiTrack {
    straight_track_in_sections(left, right, |_| 0)
}

/// [`straight_track_with_widths`] with the authored section of each control point, by index.
pub(crate) fn straight_track_in_sections(
    left: f32,
    right: f32,
    section: impl Fn(usize) -> u8,
) -> AiTrack {
    let count = 8usize;
    let paths_at = track::HEADER_LEN + track::RESERVED_LEN;
    let junctions_at = paths_at + track::PATH_LEN;
    let points_at = junctions_at + track::JUNCTION_LEN;
    let mut out = vec![0u8; points_at + count * track::POINT_LEN];
    out[0..4].copy_from_slice(&track::MAGIC.to_le_bytes());
    out[4..8].copy_from_slice(&0x105u32.to_le_bytes());
    out[8..12].copy_from_slice(&1u32.to_le_bytes());
    out[12..16].copy_from_slice(&1u32.to_le_bytes());
    out[paths_at..paths_at + 4].copy_from_slice(&(count as u32).to_le_bytes());
    for k in 0..count {
        let at = points_at + k * track::POINT_LEN;
        let mut put = |off: usize, v: f32| {
            out[at + off..at + off + 4].copy_from_slice(&v.to_le_bytes());
        };
        // Position along +x, tangent +x, down -y, lateral +z.
        put(0x00, k as f32 * 10.0);
        put(0x10, 1.0);
        put(0x24, -1.0);
        put(0x38, 1.0);
        put(0x44, left);
        put(0x48, right);
        // The four light-scale bytes (`+0x62..+0x65`): an open road, full light. Left at zero they would
        // read as a tunnel dark enough to black out a hull the course now locates wherever it stands.
        out[at + 0x62..at + 0x66].fill(255);
        out[at + 0x60] = section(k);
    }
    track::parse(&out).expect("the synthetic track must parse")
}

pub(crate) fn setup(handling: Handling) -> SimSetup {
    let ai = straight_track();
    let spline = Spline::from_track(&ai);
    // **This does produce a ring, and the comment here said otherwise until
    // 2026-08-11.** The blob's junction record is all zeros, so path 0's `next`
    // reads as path 0 and the chain closes on itself: `Course::from_track`
    // returns 32 points over 136.6 units, and every test built on this fixture
    // has lap counting *on*, over a circuit that is geometrically a straight
    // line. Harmless for what these tests assert - the force law and the camera
    // do not read the course - but a test that wants the no-ring path has to
    // build its own `None` rather than assume this one is it.
    let course = Course::from_track(&ai, None);
    SimSetup {
        movers: Default::default(),
        foreign: None,
        mode: Mode::TimeTrial,
        eliminator_kill_target: None,
        eliminator_time_limit: None,
        laps_override: None,
        weapons_override: None,
        difficulty: oag_ai::Difficulty::default(),
        ai_measured: oag_ai::Tuning::default(),
        class: "VENOM".to_string(),
        wall_restitution: None,
        pair_restitution: None,
        shares_hull_contacts: false,
        ai_kill_floor: None,
        opponents: false,
        no_opponents: false,
        authored_rivals: None,
        people: 1,
        seed: SEED,
        // A time trial does not read it, and these tests never run a Zone
        // race: the numbers are the disc's and there is no disc here.
        zone: None,
        ai,
        spline,
        course,
        // The synthetic track has no authored slot, which is the fallback
        // path: every assertion below is about a ship placed on the spline.
        start_position: None,
        laid_from_rear: false,
        laid_mines_outlive_the_last: false,
        free_lap_turbo: true,
        grid_frame_from_sample: false,
        grid_drop: None,
        grid_holds_whole_pose: false,
        finished_thrust: None,
        original_tables: None,
        slot_teams: Vec::new(),
        hit_shake: Default::default(),
        row_teams: Vec::new(),
        sight: Sighting::default(),
        collision: CollisionWorld::new(),
        handling,
        opponent_handling: Vec::new(),
        armament: oag_weapons::armament::CraftArmament::default(),
        opponent_armament: Vec::new(),
        // Round numbers, chosen to make the geometry readable. None of these
        // claims to be the game's; a real race reads all seven off the disc.
        chase: ChaseParams {
            fov: 60.0,
            lookat_height: 1.0,
            lookat_length: 10.0,
            pos_height: 2.0,
            pos_length: 8.0,
            spring_horiz: 4.0,
            spring_vert: 2.0,
            // `1.0` rather than the craft's `0.75`, so the round numbers
            // above stay the numbers a reader can check the geometry
            // against. A real load passes the scale through.
            craft_scale: 1.0,
            view_sheared: false,
        },
        muzzles: vec![None; MAX_SHIPS],
        cannon_flash: [None, None],
        // No title data here either, so no zone-to-stage ladder to fire the
        // class announcer against - the same "not this title" reason `zone`
        // above is `None`.
        zone_stages: None,
        zone_waves: None,
        countdown_voice: false,
        countdown_beat: false,
        launch_hover: None,
        hover_rig: None,
        craft_laws: None,
        damage_off_recovery: None,
        autopilot_engine: oag_title::autopilot_engine::MEASURED,
        opponent_autopilot: false,
        destroyed: oag_title::destroyed::DestroyedCraft::PULSE,
        weapon_pad_glow: &oag_title::weapon_pad::WeaponPadGlow::Authored,
        leach_drain: oag_title::weapons::LeachDrain::PerTick,
        blast_push: oag_title::weapons::BlastPush::Posted,
        bomb_reach: oag_title::weapons::BombReach::Everyone,
        leach_beams: 8,
        weapon_shields: oag_title::weapons::WeaponShields::NONE,
        quake_hit: oag_title::weapons::QuakeHit::WaveHeight {
            origin: oag_title::Origin::Chosen,
        },
        autopilot_absorb_cancels: true,
        cannon_absorb_by_magazine: false,
        autopilot_pad_grants: false,
        launch_normal_is_track_up: true,
        floor_arms_steer_to_ride_point: true,
        floor_arms_ride_launch_normal: false,
        plasma_release_at_display_scale: true,
        rocket_launch_at_display_scale: true,
        cannon_release_zeroes_clock: false,
        own_craft_box_hides_track: oag_title::weapons::OwnCraftBox::Falls,
        laid_poses: Default::default(),
        surface_probe_lengths: oag_title::weapons::ProbeLengths::PULSE,
        rocket_open_air: oag_title::weapons::RocketOpenAir::Falls,
        plasma_fall: oag_title::weapons::PlasmaFall::AlongCarriedNormal,
        missile_endings: oag_title::weapons::MissileEndings::PULSE,
        reset_triggers: oag_race::recovery::ResetTriggers::PULSE,
        contact_cues: oag_title::contact_cue::ContactCues::Rearmed,
        opponent_fire: oag_title::weapons::OpponentFire::PULSE,
        score_law: None,
        score_pace_terms: oag_title::eliminator::ScorePaceTerms::WITH_REPULSER_AND_SHURIKEN,
        flip_law: None,
        wrong_way_kill_off: false,
        // A synthetic track authors no pads, which is also what every Pure
        // track does: an empty set is an ordinary state, not a stub.
        speedup_pads: Vec::new(),
        weapon_pads: Vec::new(),
        // No disc here, so no weapon table: the same state a race reaches
        // when `WeaponStats_Race.xml` is unreadable, where a pad hands
        // nothing out. `race_with_weapon_pads` supplies one where a test
        // needs a pickup to exist.
        weapons: None,
        // No restriction - the same "empty is no override" state every
        // non-2048 race is in. See `SimSetup::allowed_weapons`'s own doc
        // comment.
        weapon_ai: None,
        detonator: None,
        detonator_pads: None,
        detonator_lap_rewards: false,
        zone_battle: None,
        allowed_weapons: Vec::new(),
        pickup_roster: None,
        weapon_pad_sets: None,
        weapon_pad_refresh: 0.0,
        // These tests run on a synthetic straight and want the ordinary
        // spawn and the ordinary chase camera; `--pose` and its camera are
        // capture aids with nothing to say here.
        pose_override: None,
        field_poses: Vec::new(),
        tournament_grid: Vec::new(),
        tournament_grid_places_people: false,
        // The identity, so every assertion below is about the force law and
        // not about a scale. This is also what a race gets when the
        // engine-wide file is unreadable.
        class_gravity_scale: 1.0,
        start_boost: None,
        pilot_assist: Default::default(),
        capture_zone: None,
    }
}

/// The view half of [`setup`]'s race: what its tests draw with.
pub(crate) fn fixture_view() -> ViewSetup {
    ViewSetup {
        airbrake_graphics: oag_gameplay::AirbrakeGraphics {
            amount: 0.4363323,
            up_speed: 30.0,
            down_speed: 30.0,
        },
        // Not HD's tube: these tests drive the PSP ribbon and physics.
        hd_trail: None,
        ps2_trail: false,
        // Pulse's own palette - these tests build a synthetic Pulse fixture.
        shield_palette: oag_fx::shield::PULSE_PALETTE,
        shield_targets: Vec::new(),
        // Pulse's own mechanism, same reasoning as `shield_palette` above.
        hd_plasma_blast: false,
        disruptor_halo_law: None,
        disruptor_craft_law: None,
        plasma_blast_law: oag_pulse::race::WEAPON_MODELS
            .plasma_blast_pulse
            .map(|blast| blast.law),
        hd_bomb_blast: false,
        hd_missile_blast: false,
        weapon_lights: None,
        detonator_cannon_lights: false,
        detonator_emp_light: false,
        detonator_emp_repulsor: false,
        detonator_rounds_as_cannon: false,
        score_popup_style: None,
        detonator_mine_spin: None,
        detonator_bomb_spin: None,
        detonator_mine_reach: None,
        detonator_ammo_gauge: None,
        detonator_hull_charge: None,
        bomb_shockwave_fades: false,
        screen_flash: false,
        quake_flash: false,
        craft_blast_carry: false,
        plasma_head_unscaled: false,
        plasma_launch_carried: false,
        cannon_ports: Vec::new(),
        bomb_effects: None,
        mine_glow: None,
        shockwaves: None,
        ripples: None,
        absorb_burst: None,
        absorb_anchors: Vec::new(),
        hit_spark_anchors: Vec::new(),
        weapon_spark_anchors: Vec::new(),
        floor_contact_sparks: false,
        cockpit_hit_noise: None,
        wreck_anchors: Vec::new(),
        zone_end: None,
        ship_debris: None,
        ship_debris_spec: None,
        wreck_shockwave: true,
        wreck_blast_carry: None,
        magstrip_wake: None,
        magstrip_pob: false,
        water: Vec::new(),
        leach_strip: None,
        missile_trail: None,
        wingtip: None,
        destroy_stations: Vec::new(),
        intro_camera: None,
        intro_voice: None,
        trail_sparks: false,
        request: None,
        active_mods: Vec::new(),
        race_mods: Vec::new(),
        row_names: Vec::new(),
        campaign_event: false,
        score_pass: None,
        zone_target: None,
        spark_anchors: Vec::new(),
        // The nearer external view, deliberately a *different* set of round
        // numbers from `chase`: a test that cycles to it and back has to be
        // able to tell the two apart. Note these go into `ViewSetup` already
        // converted, so unlike a real load no `chase_params` scale or sign
        // flip is applied to them.
        chase_close: ChaseParams {
            fov: 50.0,
            lookat_height: 1.0,
            lookat_length: 10.0,
            pos_height: 1.0,
            pos_length: 4.0,
            spring_horiz: 4.0,
            spring_vert: 2.0,
            craft_scale: 1.0,
            view_sheared: false,
        },
        // The cockpit view. `length` positive puts the eye ahead of the
        // craft's origin, which is the sign the original's own measured
        // sample pins - see `oag_mesh::camera::internal`.
        internal: InternalParams {
            fov: 65.0,
            headtilt: Some(3.0),
            height: 1.0,
            length: 5.0,
            pitch: 0.0,
            up_through_transpose: false,
            aim_bob: false,
        },
        // The look-back view: three units behind the origin, no pitch.
        backward: oag_mesh::camera::backward::BackwardParams {
            fov: 65.0,
            length: 3.0,
            pitch: 0.0,
            rise: 5.0,
            speed_widen: true,
            hides_hull_fx: false,
            hides_absorb: false,
        },
        // A synthetic setup has no ship model, so no locators either. The
        // exhaust still ticks; it just has nowhere to be drawn, which is the
        // same path a model with no `Engine Flare` node takes. Sparks
        // likewise fall back to anchoring at the contact point.
        nozzles: vec![None; MAX_SHIPS],
        nozzle_axes: vec![None; MAX_SHIPS],
        engine_lights: vec![None; MAX_SHIPS],
        spu_vertex_lights: true,
        hull_points: oag_mesh::hull_points::HullPointLights::none(),
        hull_ambient_fixed: false,
        collision_fx: Vec::new(),
        flare_sprite: oag_fx::exhaust::hd::SpriteTuning::HD,
        flame: oag_fx::exhaust::hd::FlameLaw::HD,
        ribbon: oag_fx::exhaust::hd::RibbonLaw::HD,
        native_crafts: [false; oag_gameplay::MAX_SHIPS],
        no_ribbon: [false; oag_gameplay::MAX_SHIPS],
        wakes: [false; oag_gameplay::MAX_SHIPS],
        flare_delays: Vec::new(),
        scenery_fx: Default::default(),
        scene_lights: None,
        // No disc, so no `.pob` at all: every effect trigger runs and
        // draws nothing, which is the same path a missing entry takes.
        // A headless test that wants real particles parses a blob itself
        // and inserts it here.
        effects: psys::Library::new(),
        handles: Default::default(),
        // No disc, so no banks: a headless race raises its cues and plays none
        // of them, which is the same path a source with no sound banks takes.
        sounds: oag_sound::sfx::Banks::default(),
        // No circuit `.vex` either, so no authored ambience - the same path a
        // Zone circuit takes, which authors none of the three audio classes.
        track_emitters: oag_sound::sfx::TrackEmitters::default(),
        // Same path: no title data, so no ladder, so nothing decodes.
        announcer: oag_sound::sfx::Announcer::default(),
        class_announcer: oag_sound::sfx::ClassAnnouncer::default(),
        rumble: oag_tables::rumble::Library::default(),
        hull_shake: None,
        hull_draw_factor: 1.0,
        zoom_ring: None,
        zoom_borrowed: false,
        mine_blast_colours: Vec::new(),
        capture_hud: None,
        hud_waits_for_go: false,
        look_back_hides_hud: true,
        now_playing: None,
        world_clock_offset: 0.0,
        gantry_seconds: None,
        flame_seconds: None,
        camera_override: None,
        fov_override: None,
        sight: Sighting::default(),
        track_sections: None,
    }
}

/// A pad whose volume is `half` units across in every direction, centred on
/// `at`, pushing along world `+z`.
///
/// The identity basis is what makes the push direction readable: row 2 of an
/// identity matrix is `+z`, so the boost the assertions look for is `+z`.
fn pad_at(at: Vec3, half: f32) -> oag_vex::pads::PadVolume {
    let mut to_world = [0.0f32; 16];
    to_world[0] = 1.0;
    to_world[5] = 1.0;
    to_world[10] = 1.0;
    to_world[15] = 1.0;
    to_world[12] = at.x;
    to_world[13] = at.y;
    to_world[14] = at.z;
    oag_vex::pads::PadVolume {
        to_world,
        min: [-half; 3],
        max: [half; 3],
        disabled: 0.0,
        set: oag_vex::pads::PadSet::default(),
    }
}

/// Switches the player's off-track rescue off for a fixture that drives.
///
/// **The synthetic straight is 70 units long.** Any fixture whose ship holds the
/// throttle down for more than a second leaves the far end of the sample table,
/// and [`Race::lost_off_the_track`] reads that - correctly - as a craft off the
/// track and puts it back, resetting the timers the test was measuring. A real
/// circuit's table closes on itself, so travelling forward never increases the
/// distance to it: this is a property of the fixture, not of the trigger.
///
/// Applied to the fixtures that drive rather than to `setup`, so a test *about*
/// the rescue still gets one - see `race/tests/respawn.rs`.
fn without_player_rescue(mut race: Race) -> Race {
    race.core.sim.player_rescue_distance = f32::INFINITY;
    race
}

/// A race whose ship is inside a pad from its first tick, and one that is
/// nowhere near one, so a test can difference them.
fn race_with_pads(mode: Mode, pads: Vec<oag_vex::pads::PadVolume>) -> Race {
    let mut handling = hulled_handling();
    // Invented, and large enough that the boost is unmistakable against the
    // rest of the force law rather than lost in it. Deliberately **not** a
    // round hundred: the shipped `amount` is one, and ADR-0006 keeps shipped
    // values out of this repository even where they would read as arbitrary.
    handling.speedup_pads = oag_physics::params::SpeedupPads {
        amount: 37.0,
        time: 0.5,
    };
    let mut setup = setup(handling);
    setup.mode = mode;
    setup.speedup_pads = pads;
    without_player_rescue(Race::start(
        setup,
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    ))
}

/// A pad big enough to hold the ship wherever `spawn_pose` puts it, so the
/// test is about the trigger rather than about the spawn.
fn enveloping_pad() -> Vec<oag_vex::pads::PadVolume> {
    vec![pad_at(Vec3::ZERO, 1.0e6)]
}

/// A full grid on the synthetic straight, which needs an authored slot: the
/// whole grid layout is offsets from one, and `Race::start` refuses to guess
/// at it. Faces along `+x`, which is the direction `straight_track` runs.
pub(super) fn race_with_a_grid() -> Race {
    race_with_a_grid_sighted(Sighting::default())
}

/// [`race_with_a_grid`] with the title's reticle `sight` handed to `Race::start`
/// the way a load hands it.
pub(super) fn race_with_a_grid_sighted(sight: Sighting) -> Race {
    let mut setup = setup(hulled_handling());
    let mut view = fixture_view();
    view.sight = sight;
    setup.sight = sight;
    setup.mode = Mode::SingleRace;
    setup.start_position = Some(oag_vex::track::StartPosition {
        position: [0.0, 0.0, 0.0],
        left: [0.0, 0.0, -1.0],
        up: [0.0, 1.0, 0.0],
        forward: [1.0, 0.0, 0.0],
    });
    // **Not `without_player_rescue`**, unlike the two fixtures that drive: this
    // one's craft have no engine, so nothing here reaches the end of the straight
    // - and the opponent-rescue tests built on it assert that slot 0 was *not*
    // recovered, which is worth nothing if slot 0's recovery is switched off.
    Race::start(setup, view, crate::extensions::Prepared::default())
}

/// The reticle a title's sight dialect gives a race, as a load builds it.
pub(super) fn sighting_of(sights: &oag_title::hud::Sights) -> Sighting {
    Sighting {
        leach_law: sights.runs_leach_law(),
        chase_gain: sights.chase_gain(),
        ..Sighting::default()
    }
}

/// Pulse's reticle (`pulse`) or one whose LeachBeam keeps the Missile's law (2048's
/// concentric rings, whose own update is unread), for a test that compares the two.
pub(super) fn title_sighting(pulse: bool) -> Sighting {
    sighting_of(if pulse {
        oag_pulse::hud::ART.sights
    } else {
        UNREAD_CONCENTRIC
    })
}

/// HD's concentric reticle with no run-time reading (`live: None`): the Missile's law for every
/// weapon and the authored ring sizes. No shipped title is left like this (2048 and Omega
/// inherit HD's reading), so the fallback is built here.
const UNREAD_CONCENTRIC: &oag_title::hud::Sights = &oag_title::hud::Sights::Concentric {
    seeking: &[
        "MissileSightBG",
        "MissileSightOuter",
        "MissileSightInner",
        "MissileSightMiddle",
    ],
    locked: &["MissileSightLockedOnLines", "MissileSightLockedOnMiddle"],
    leach: Some([
        "LeachBeamSightBG",
        "LeachBeamSightOuter",
        "LeachBeamSightMiddle",
        "LeachBeamSightInner",
    ]),
    live: None,
};

/// A weapon table with one Turbo in it, weighted for a human.
///
/// **Built by parsing a document rather than by constructing the struct**,
/// which is not only because `WeaponStats::simple` is private: it means
/// every test below runs against the same reader a real disc goes through,
/// so a parser change that broke the pickup path could not pass here.
///
/// Every number is invented, per ADR-0006 - what the shipped file authors is
/// not in this repository. `absorb` and `time` are deliberately different
/// from each other and from every other constant here, so a test that
/// confused them would fail rather than pass by coincidence.
fn one_turbo_table() -> oag_tables::weapons::WeaponStats {
    oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="Turbo"><Stats absorb="23" time="0.75"/></Weapon>
             <Pickupodds class="Venom">
               <Weapon type="Turbo"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
             </Pickupodds>
           </WeaponStats>"#,
    )
    .expect("the fixture table must parse")
}

/// A table authoring a Missile and nothing else, for the tests about firing one
/// without a lock.
///
/// The two lock distances are the shipped shape - a window a long way down the
/// nose - so a test on an empty grid is provably unable to lock rather than
/// merely unlucky.
fn one_missile_table() -> oag_tables::weapons::WeaponStats {
    oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="Missile"><Stats absorb="23" blastforce="10"
                blastradius="8" damage="12" slowdown_time="0.5" launchSpeed="200"
                lock_min_dist="10" lock_max_dist="400" venomspeed="800"
                flashspeed="800" rapierspeed="800" phantomspeed="800"/></Weapon>
             <Pickupodds class="Venom">
               <Weapon type="Missile"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
             </Pickupodds>
           </WeaponStats>"#,
    )
    .expect("the fixture table must parse")
}

/// Drives buttons the way the real input layer does: a per-tick *level*,
/// with the pressed and released edges derived from the previous tick's.
///
/// Not [`HeldButtons`], which goes through the keyboard map and therefore
/// only reaches the seven buttons `key_for_button` binds - `SQUARE` and
/// `CIRCLE`, the two the pickup reads, are not among them.
struct Buttons(oag_gameplay::input::Input);

impl Buttons {
    fn new() -> Self {
        Self(oag_gameplay::input::Input::new())
    }

    /// One tick's snapshot with exactly `mask` held.
    fn tick(&mut self, mask: u32) -> InputSnapshot {
        self.0.begin_frame(mask);
        InputSnapshot {
            buttons: self.0,
            ..InputSnapshot::default()
        }
    }
}

const CROSS: u32 = oag_gameplay::input::Button::Cross.bit();
const SQUARE: u32 = oag_gameplay::input::Button::Square.bit();
const CIRCLE: u32 = oag_gameplay::input::Button::Circle.bit();

/// A race with weapon pads, the mode that arms them, and a table to draw
/// from. `refresh` is `<WeaponPad refresh_time>`.
fn race_with_weapon_pads(mode: Mode, pads: Vec<oag_vex::pads::PadVolume>, refresh: f32) -> Race {
    race_with_weapon_table(mode, pads, refresh, one_turbo_table())
}

/// [`race_with_weapon_pads`] with the table chosen by the caller, so a test
/// about a weapon other than the Turbo does not have to reproduce the rest
/// of the fixture. Every existing caller wants a table weighting Turbo alone
/// - which is also what keeps their draws stable as `IMPLEMENTED` grows.
fn race_with_weapon_table(
    mode: Mode,
    pads: Vec<oag_vex::pads::PadVolume>,
    refresh: f32,
    table: oag_tables::weapons::WeaponStats,
) -> Race {
    let mut handling = hulled_handling();
    // `Handling::ZERO` gives an engine that produces no thrust and a hull
    // with no energy pool, and both of those are what these tests measure a
    // *difference* in. Invented numbers, large enough to read cleanly.
    handling.engine.amount = 20.0;
    handling.engine.accelcap = 1000.0;
    // The turbo add. Deliberately **larger than the whole capped thrust
    // above**, which is the shipped relationship rather than an arbitrary
    // one: every class on the disc authors `<Engine turbo>` an order of
    // magnitude above its own `accelcap`. A fixture where the turbo were a
    // small fraction would pass a test that had wired the wrong term.
    handling.engine.turbo = 500.0;
    handling.dimensions.shield = 100.0;
    let mut setup = setup(handling);
    setup.mode = mode;
    setup.weapon_pads = pads;
    setup.weapons = Some(table);
    setup.weapon_pad_refresh = refresh;
    without_player_rescue(Race::start(
        setup,
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    ))
}

/// The Rocket's own fixture. Invented numbers, all distinct, and the four
/// class speeds ascending so a class read from the wrong index is a wrong
/// *value* rather than a coincidence.
///
/// **`spread` is the exception to "all distinct" and has to be**: it is an
/// angle in radians now that `Weapon_FireRocket` is read, so the arbitrary
/// `17` this fixture used while the attribute was undecoded is 974 degrees
/// and fires two of the three rockets backwards. A plausible fan instead.
fn one_rocket_table() -> oag_tables::weapons::WeaponStats {
    oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="Rocket"><Stats absorb="11" blastforce="12" blastradius="13"
               damage="14" slowdown_time="15" venomspeed="600" flashspeed="700"
               rapierspeed="800" phantomspeed="900" launchSpeed="16" spread="0.2"/></Weapon>
             <Pickupodds class="Venom">
               <Weapon type="Rocket"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
             </Pickupodds>
           </WeaponStats>"#,
    )
    .expect("the fixture table must parse")
}

/// The Mine's own fixture, for the tests about the drop path and its cue.
/// Invented numbers, all distinct from the Rocket fixture's.
fn one_mine_table() -> oag_tables::weapons::WeaponStats {
    oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="Mine"><Stats absorb="17" blastforce="18" blastradius="19"
               damage="20" slowdown_time="0.5" timetodie="3"
               trigger_radius="2"/></Weapon>
             <Pickupodds class="Venom">
               <Weapon type="Mine"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
             </Pickupodds>
           </WeaponStats>"#,
    )
    .expect("the fixture table must parse")
}

/// The Plasma's own fixture: the Rocket's schema with `spread` swapped for
/// `charge_time`, which is what both shipped tables author. Invented numbers,
/// all distinct from the Rocket fixture's, and the four class speeds ascending
/// for [`one_rocket_table`]'s reason.
///
/// `charge_time` is present and unread on purpose - the file authors it, this
/// build spends it nowhere, and a fixture that omitted it would stop looking
/// like the document.
fn one_plasma_table() -> oag_tables::weapons::WeaponStats {
    oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="Plasma"><Stats absorb="21" blastforce="22" blastradius="23"
               charge_time="3" damage="24" slowdown_time="25" venomspeed="650"
               flashspeed="750" rapierspeed="850" phantomspeed="950"
               launchSpeed="26"/></Weapon>
             <Pickupodds class="Venom">
               <Weapon type="Plasma"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
             </Pickupodds>
           </WeaponStats>"#,
    )
    .expect("the fixture table must parse")
}

/// The LeachBeam's own fixture: the whole nine-attribute schema both shipped
/// tables author, every number distinct so a test that read the wrong offset
/// fails on the value rather than passing by coincidence.
///
/// `active_time` is short (`0.5`) where the Race table authors `3`, for the
/// reason [`one_shuriken_table`]'s `fuse` is: these tests drive tens of ticks,
/// and a link that outlives every one of them cannot exercise its own expiry.
/// `energy_multiplier` is `1` rather than the disc's `50` so the first tick is
/// not a special case in a test measuring the steady rate.
fn one_leach_beam_table() -> oag_tables::weapons::WeaponStats {
    oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="LeachBeam"><Stats absorb="41" damage="42" repair="43"
               slowShipFactor="0.44" lock_min_dist="5" lock_max_dist="450"
               range="460" active_time="0.5" energy_multiplier="1"/></Weapon>
             <Pickupodds class="Venom">
               <Weapon type="LeachBeam"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
             </Pickupodds>
           </WeaponStats>"#,
    )
    .expect("the fixture table must parse")
}

/// The Shuriken's own fixture: the schema both shipped tables author, with the
/// ricochet pair present and distinct from the blast pair so a test can tell
/// which one reached the blast.
///
/// `fuse` is short (`0.5`) on purpose where the disc authors `2`: these tests
/// drive tens of ticks, not hundreds, and a blade that outlives every one of
/// them cannot exercise the expiry.
fn one_shuriken_table() -> oag_tables::weapons::WeaponStats {
    oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="Shuriken"><Stats absorb="31" rhicochetForce="32"
               blastForce="33" blastradius="34" rhicochetdamage="35"
               blastdamage="36" slowdown_time="37" venomspeed="500"
               flashspeed="600" rapierspeed="700" phantomspeed="800"
               launchSpeed="38" fuse="0.5"/></Weapon>
             <Pickupodds class="Venom">
               <Weapon type="Shuriken"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
             </Pickupodds>
           </WeaponStats>"#,
    )
    .expect("the fixture table must parse")
}

/// The Cannon's own fixture. Invented numbers, all distinct from every other
/// weapon's fixture here. `rate="10"` fires a round every tenth of a second -
/// `CannonStats::rate` is the file's own reciprocal, so this is fast enough
/// that a handful of held-fire ticks reaches a round without a hundred-tick
/// test.
fn one_cannon_table() -> oag_tables::weapons::WeaponStats {
    oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="Cannon"><Stats absorb="51" rounds="5" rate="10"
               damage_per_bullet="52" slowdown_time="53"/></Weapon>
             <Pickupodds class="Venom">
               <Weapon type="Cannon"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
             </Pickupodds>
           </WeaponStats>"#,
    )
    .expect("the fixture table must parse")
}

/// The Quake's own fixture. Invented numbers, all distinct from every other
/// weapon's fixture here. `radius="200"` is wide on purpose: this is what
/// decides whether the wave's own hit test reaches a craft at all, and these
/// tests place one within a few tens of units rather than measuring a real
/// circuit's own spread.
fn one_quake_table() -> oag_tables::weapons::WeaponStats {
    oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="Quake"><Stats absorb="61" damage="62" radius="200"
               slowdown_time="63"/></Weapon>
             <Pickupodds class="Venom">
               <Weapon type="Quake"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
             </Pickupodds>
           </WeaponStats>"#,
    )
    .expect("the fixture table must parse")
}

/// The Repulser's own fixture. Invented numbers, distinct from every other
/// weapon's here, but for `blast_time`/`wave_time`, which are short so a test
/// reaches the waves in a handful of ticks.
fn one_repulser_table() -> oag_tables::weapons::WeaponStats {
    oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="100"/></Weapon>
             <Weapon type="Repulser"><Stats blastforce="71" blastradius="72" absorb="73"
               damage="74" slowdown_time="0.75" blast_time="0.1" wave_time="0.5"/></Weapon>
             <Pickupodds class="Venom">
               <Weapon type="Repulser"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
             </Pickupodds>
           </WeaponStats>"#,
    )
    .expect("the fixture table must parse")
}

/// Every weapon [`every_cue_has_something_that_raises_it`]'s own wall fixture
/// exercises in one race - what that test needs, since a race holds only one
/// table at a time. Same numbers each weapon's own single-weapon fixture
/// above already uses.
fn wall_fixture_weapons_table() -> oag_tables::weapons::WeaponStats {
    oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="Mine"><Stats absorb="17" blastforce="18" blastradius="19"
               damage="20" slowdown_time="0.5" timetodie="3"
               trigger_radius="2"/></Weapon>
             <Weapon type="Plasma"><Stats absorb="21" blastforce="22" blastradius="23"
               charge_time="3" damage="24" slowdown_time="25" venomspeed="650"
               flashspeed="750" rapierspeed="850" phantomspeed="950"
               launchSpeed="26"/></Weapon>
             <Weapon type="Rocket"><Stats absorb="11" blastforce="12" blastradius="13"
               damage="14" slowdown_time="15" venomspeed="600" flashspeed="700"
               rapierspeed="800" phantomspeed="900" launchSpeed="16" spread="0.2"/></Weapon>
             <Weapon type="Missile"><Stats absorb="23" blastforce="10"
                blastradius="8" damage="12" slowdown_time="0.5" launchSpeed="200"
                lock_min_dist="10" lock_max_dist="400" venomspeed="800"
                flashspeed="800" rapierspeed="800" phantomspeed="800"/></Weapon>
             <Weapon type="Cannon"><Stats absorb="51" rounds="5" rate="10"
               damage_per_bullet="52" slowdown_time="53"/></Weapon>
             <Weapon type="Shuriken"><Stats absorb="31" rhicochetForce="32"
               blastForce="33" blastradius="34" rhicochetdamage="35"
               blastdamage="36" slowdown_time="37" venomspeed="500"
               flashspeed="600" rapierspeed="700" phantomspeed="800"
               launchSpeed="38" fuse="0.5"/></Weapon>
             <Pickupodds class="Venom">
               <Weapon type="Mine"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
               <Weapon type="Plasma"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
               <Weapon type="Rocket"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
               <Weapon type="Missile"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
               <Weapon type="Cannon"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
               <Weapon type="Shuriken"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
             </Pickupodds>
           </WeaponStats>"#,
    )
    .expect("the fixture table must parse")
}

/// A parameter set with a real hull, so the reset probes have something to
/// probe with, and no gravity, so a ship only moves when a test moves it.
fn hulled_handling() -> Handling {
    Handling {
        physical: oag_physics::params::Physical {
            mass: 1.0,
            ..Default::default()
        },
        antigrav: oag_physics::params::Antigrav {
            ride_height: 8.0,
            ..Default::default()
        },
        dimensions: oag_physics::params::Dimensions {
            width: 2.0,
            height: 1.0,
            length: 4.0,
            ..Default::default()
        },
        ..Handling::ZERO
    }
}

/// A horizontal quad at height `at` whose wound normal points **up**, for a
/// fixture that drives the hull down into it.
///
/// [`plane`]'s horizontal quad faces down, and the hull narrowphase is
/// single-sided - `Collision_BoxAgainstMesh`'s `dot(centre - s, n) > 0`
/// rejection - so a craft pressed onto it from above makes no contact. The
/// swept centre ray this crate used to cast ignored facing and hid that; since
/// `Body_StepWorld`'s pass 1 replaced it, the fixture has to face the craft.
fn upward_plane(at: f32, surface: oag_physics::Surface) -> oag_physics::TriangleSoup {
    oag_physics::TriangleSoup::new(
        vec![
            [-500.0, at, -500.0],
            [500.0, at, -500.0],
            [500.0, at, 500.0],
            [-500.0, at, 500.0],
        ],
        vec![[0, 2, 1], [0, 3, 2]],
        Vec::new(),
        surface,
        0,
    )
}

/// A large quad, as a collider of one class.
///
/// `axis` picks the plane: 1 is horizontal at height `at`, 0 is vertical at
/// `x = at`.
fn plane(
    axis: usize,
    at: f32,
    surface: oag_physics::Surface,
    collider: u32,
) -> oag_physics::TriangleSoup {
    let corner = |u: f32, v: f32| {
        let mut p = [0.0f32; 3];
        p[axis] = at;
        let others: Vec<usize> = (0..3).filter(|&k| k != axis).collect();
        p[others[0]] = u;
        p[others[1]] = v;
        p
    };
    oag_physics::TriangleSoup::new(
        vec![
            corner(-500.0, -500.0),
            corner(500.0, -500.0),
            corner(500.0, 500.0),
            corner(-500.0, 500.0),
        ],
        vec![[0, 1, 2], [0, 2, 3]],
        Vec::new(),
        surface,
        collider,
    )
}

fn setup_with(handling: Handling, colliders: Vec<oag_physics::TriangleSoup>) -> SimSetup {
    let mut setup = setup(handling);
    for c in colliders {
        setup.collision.push(c);
    }
    setup
}
