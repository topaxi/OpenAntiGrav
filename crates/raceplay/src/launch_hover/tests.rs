use super::*;
use oag_race::COUNTDOWN_TICKS;
use oag_title::pre_race::Sourced;

const DT: f32 = 1.0 / 60.0;

const HOVER: LaunchHover = LaunchHover {
    grid_cap: Sourced::chosen(3.0),
    release_rate: Sourced::measured(1.0),
    in_zone: Sourced::chosen(true),
};

#[test]
fn the_clamp_is_flat_on_the_grid() {
    assert_eq!(cap_at(&HOVER, 0, DT), 3.0);
    assert_eq!(cap_at(&HOVER, COUNTDOWN_TICKS - 2, DT), 3.0);
}

#[test]
fn the_clamp_climbs_one_unit_a_second_from_the_tick_the_grid_ends() {
    let first = cap_at(&HOVER, COUNTDOWN_TICKS - 1, DT);
    assert!((first - (3.0 + DT)).abs() < 1e-6, "{first}");
    let second_later = cap_at(&HOVER, COUNTDOWN_TICKS - 1 + 59, DT);
    assert!((second_later - 4.0).abs() < 1e-5, "{second_later}");
}

#[test]
fn the_race_target_takes_over_after_two_and_a_half_seconds() {
    // 5.5 is a Venom's ride height; the clamp passes it 2.5 s after the grid ends.
    let at = |s: f32| cap_at(&HOVER, COUNTDOWN_TICKS - 1 + (s * 60.0) as u64, DT);
    assert!(at(2.4) < 5.5);
    assert!(at(2.6) > 5.5);
}

/// A four-probe rig of round numbers, not a title's.
const RIG: HoverRig = HoverRig {
    probes: Sourced::measured(&[
        [-1.0, -1.0, -2.0],
        [-1.0, -1.0, 2.0],
        [1.0, -1.0, -2.0],
        [1.0, -1.0, 2.0],
    ]),
    spring_share: Sourced::measured(0.15),
    cast_every_probe: Sourced::measured(true),
    along_hit_normal: Sourced::measured(true),
    quarter_sum_normal: Sourced::measured(true),
    sum_escapes: Sourced::measured(true),
    probe_escape: Sourced::measured(true),
    mag_floor_escape: Sourced::chosen(oag_title::hover_rig::MagFloorEscape::BelowFullLock),
    four_corner_spring: Sourced::measured(false),
    plain_mean_normal: Sourced::measured(false),
    alignment_pitches: Sourced::measured(false),
    downforce_unscaled: Sourced::measured(false),
    snap: Sourced::measured(None),
    brakes_off: Sourced::measured(false),
    grid_damped: Sourced::measured(false),
};

#[test]
fn a_title_without_a_rig_flies_pulses_two_point_law() {
    assert_eq!(physics_rig(None), Rig::TWO_POINT);
}

#[test]
fn a_titles_rig_reaches_the_physics_field_for_field() {
    let rig = physics_rig(Some(&RIG));
    assert_eq!(
        rig.offsets(),
        &[
            Vec3::new(-1.0, -1.0, -2.0),
            Vec3::new(-1.0, -1.0, 2.0),
            Vec3::new(1.0, -1.0, -2.0),
            Vec3::new(1.0, -1.0, 2.0),
        ]
    );
    assert_eq!(rig.spring_share, 0.15);
    assert!(
        !rig.derive_rear,
        "cast_every_probe turns the derived rear hit off"
    );
    assert!(rig.along_normal);
    assert_eq!(rig.normal_mean, NormalMean::QuarterSum);
    assert!(rig.sum_escapes);
}

/// HD's craft laws reach the tensor (`(17.333, 24, 17.333)`, `Ship_Construct`'s mass `1.0`); a
/// title with none keeps Pulse's tensor to the bit.
#[test]
fn a_titles_craft_laws_build_its_inertia_and_none_keeps_pulses() {
    let pulse = craft_inertia(None);
    assert_eq!(pulse, oag_physics::forces::ship_inertia());
    let hd = craft_inertia(Some(&oag_hd::race::CRAFT_LAWS));
    assert!((hd.y - 24.0).abs() < 1.0e-3, "I_yy {}", hd.y);
    assert!((hd.x - 17.333).abs() < 1.0e-3, "I_xx {}", hd.x);
}

/// A title's compiled-in pitch carries its grid damping into the physics' laws, and a title
/// with none keeps the handling's damping on the grid too (Pulse's).
#[test]
fn a_titles_code_pitch_carries_its_grid_damping_into_the_laws() {
    let laws = |code_pitch| CraftLaws {
        inertia_mass: Sourced::chosen(0.9),
        steer_ramp_clamped: Sourced::chosen(false),
        air_pitch_bias: Sourced::chosen(false),
        class_gravity_on_flight: Sourced::chosen(false),
        engine_output_double: Sourced::chosen(true),
        drag_ground: Sourced::chosen(-0.005),
        bank_to_yaw: Sourced::chosen(30.0),
        damage_off_recovery: oag_2048::race::CRAFT_LAWS.damage_off_recovery,
        bank_to_yaw_zone: Sourced::chosen(50.0),
        wall_one_sided: Sourced::chosen(false),
        wall_steer_away: Sourced::chosen(false),
        wall_point_rate_body_local: Sourced::chosen(false),
        pending_impulse_on_side: Sourced::chosen(false),
        body_linear_damping: Sourced::chosen(0.0),
        body_angular_damping: Sourced::chosen(0.0),
        integrator_steps: Sourced::chosen(3),
        update: oag_title::craft_laws::UpdateLaws::PULSE,
        cage_from_track_header: Sourced::chosen(true),
        chase_view_sheared: Sourced::chosen(false),
        shield_by_skill: Sourced::chosen(true),
        code_pitch,
        code_sideshift: None,
        code_start_boost: None,
        tilt_steer_lean: None,
        tilt_camera_lean: None,
        cockpit_lean_tilt: None,
        pitch_gate: Sourced::chosen(true),
        eliminator_wrong_way_kill: Sourced::chosen(true),
        sideshift_grid_gate: Sourced::chosen(true),
        turbo_running_laws: Sourced::chosen(true),
        inertia_rotates: Sourced::chosen(true),
    };
    let pitch = oag_title::craft_laws::CodePitch {
        air: 0.1,
        ground: 0.4,
        damping: 1.5,
        grid_damping: 0.6,
    };
    assert_eq!(
        physics_laws(Some(&laws(Some(Sourced::measured(pitch))))).pitch_damping_grid,
        Some(0.6)
    );
    assert_eq!(physics_laws(Some(&laws(None))).pitch_damping_grid, None);
    assert_eq!(physics_laws(None).pitch_damping_grid, None);
}

/// 2048 and Omega build the box with mass `1.0`, read in each executable's ship constructor
/// (`docs/ghidra/functions/vita-2048-eu-v104/craft-laws.md`), so their tensor is HD's and not
/// Pulse's `0.9` one.
#[test]
fn omega_and_2048_build_hds_tensor_not_pulses() {
    let hd = craft_inertia(Some(&oag_hd::race::CRAFT_LAWS));
    for laws in [&oag_omega::race::CRAFT_LAWS, &oag_2048::race::CRAFT_LAWS] {
        assert_eq!(laws.inertia_mass, Sourced::measured(1.0));
        assert_eq!(craft_inertia(Some(laws)), hd);
        assert_ne!(craft_inertia(Some(laws)), craft_inertia(None));
    }
}

/// The laws read off Omega's own craft update reach its physics, and no other title's: the four
/// probes, the ramp that stops at the stick, no bank-to-yaw, and the six terms its update adds or
/// orders its own way (`docs/ghidra/functions/ps4-omega-eu/craft-update.md`, "What is Omega's own").
#[test]
fn omegas_own_craft_laws_reach_its_physics_alone() {
    let omega = physics_laws(Some(&oag_omega::race::CRAFT_LAWS));
    assert_eq!((omega.bank_to_yaw, omega.bank_to_yaw_zone), (0.0, 0.0));
    assert_eq!(omega.air.roll_level, 5.0);
    assert!(omega.air.bias_needs_upright && omega.airbrake_never_pushes && omega.brakes_level);
    assert!(omega.local_forces_after_turn && omega.rolling_resistance_fades);
    assert_eq!(omega.integrator_steps, 1);
    assert!(omega.momentum_rides_body && omega.vertical_damping_needs_air);
    assert!(omega.stun_waits_for_slowdown);
    assert_eq!(omega.opening_clip, oag_physics::wall::OpeningClip::Slowing);
    assert_eq!(
        omega.hull_contacts,
        oag_physics::wall::HullContacts::Nearest { shared: false }
    );
    assert_eq!(omega.floor_restitution, Some(1.0));
    assert_eq!(
        inertia_frame(Some(&oag_omega::race::CRAFT_LAWS)),
        oag_physics::InertiaFrame::World
    );
    let clamped = oag_omega::race::CRAFT_LAWS.steer_ramp_clamped;
    assert_eq!(clamped, Sourced::measured(true));
    let rig = physics_rig(oag_omega::race::DEFAULTS.hover_rig);
    // HD's four probes, and Omega's own damping on the grid.
    let hd = physics_rig(oag_hd::race::DEFAULTS.hover_rig);
    assert!(rig.grid_damped && !hd.grid_damped);
    let undamped = oag_physics::hover::Rig {
        grid_damped: false,
        ..rig
    };
    assert_eq!(undamped, hd);
    assert_eq!(rig.offsets().len(), 4);

    let pulse = physics_laws(None);
    for other in [
        &oag_hd::race::CRAFT_LAWS,
        &oag_2048::race::CRAFT_LAWS,
        &oag_pure::race::CRAFT_LAWS,
    ] {
        let laws = physics_laws(Some(other));
        assert_eq!(laws.air, pulse.air);
        assert!(!laws.airbrake_never_pushes && !laws.brakes_level);
        assert!(!laws.local_forces_after_turn && !laws.rolling_resistance_fades);
        assert!(!laws.momentum_rides_body && !laws.vertical_damping_needs_air);
        assert!(!laws.stun_waits_for_slowdown);
        assert_eq!(laws.opening_clip, pulse.opening_clip);
        assert_eq!(laws.hull_contacts, pulse.hull_contacts);
        assert_eq!(laws.floor_restitution, None);
    }
}

/// Craft against craft, each title by its own resolver: HD's, 2048's and Omega's take `e` from the
/// file and spin the craft, 2048 and Omega weigh them by immovability, HD resolves a pair from
/// both sides, and Pulse and Pure do none of it.
#[test]
fn each_title_flies_its_own_pair_law() {
    let flies = |laws: Option<&oag_title::craft_laws::CraftLaws>| {
        let pair = physics_laws(laws).pair;
        (
            laws.is_some_and(|laws| laws.update.pair_restitution_from_file.value),
            pair.spins,
            pair.immovability,
            pair.from_both_sides,
        )
    };
    assert_eq!(
        flies(Some(&oag_hd::race::CRAFT_LAWS)),
        (true, true, false, true)
    );
    for laws in [&oag_2048::race::CRAFT_LAWS, &oag_omega::race::CRAFT_LAWS] {
        assert_eq!(flies(Some(laws)), (true, true, true, false));
    }
    for laws in [Some(&oag_pure::race::CRAFT_LAWS), None] {
        assert_eq!(flies(laws), (false, false, false, false));
    }
}

/// 2048 and Omega read the difficulty into the shield slot, as HD and Pulse do.
#[test]
fn omega_and_2048_index_the_shield_slot_by_skill() {
    for laws in [&oag_omega::race::CRAFT_LAWS, &oag_2048::race::CRAFT_LAWS] {
        assert_eq!(laws.shield_by_skill, Sourced::measured(true));
    }
}

/// HD's measured body damping reaches the physics' laws, with Omega's own and 2048's inherited
/// pair, and Pure's own read; Pulse (no laws) flies `Laws::PULSE`'s.
#[test]
fn the_body_damping_follows_the_title() {
    let damped = oag_physics::laws::BodyDamping {
        linear: 0.01,
        angular: 0.01,
    };
    for laws in [
        &oag_hd::race::CRAFT_LAWS,
        &oag_omega::race::CRAFT_LAWS,
        &oag_2048::race::CRAFT_LAWS,
        &oag_pure::race::CRAFT_LAWS,
    ] {
        assert_eq!(physics_laws(Some(laws)).body_damping, damped);
    }
    assert_eq!(
        physics_laws(None).body_damping,
        oag_physics::laws::BodyDamping::PULSE
    );
}

/// HD's measured one-sided contact reaches the physics' laws, as do Omega's and 2048's own reads;
/// Pulse (no laws) and Pure keep the two-sided one.
#[test]
fn the_one_sided_wall_contact_follows_the_title() {
    assert!(physics_laws(Some(&oag_hd::race::CRAFT_LAWS)).wall_one_sided);
    assert!(physics_laws(Some(&oag_omega::race::CRAFT_LAWS)).wall_one_sided);
    assert!(physics_laws(Some(&oag_2048::race::CRAFT_LAWS)).wall_one_sided);
    assert!(!physics_laws(Some(&oag_pure::race::CRAFT_LAWS)).wall_one_sided);
    assert!(!physics_laws(None).wall_one_sided);
}

/// Pulse and HD drain a blast's pending impulse along the craft's side axis, Pure inheriting
/// Pulse's; 2048 and Omega keep forward until their own drains are read
/// (`oag_physics::laws::Laws::pending_impulse_on_side`).
#[test]
fn the_blast_drain_axis_follows_the_title() {
    assert!(physics_laws(Some(&oag_hd::race::CRAFT_LAWS)).pending_impulse_on_side);
    assert!(physics_laws(Some(&oag_omega::race::CRAFT_LAWS)).pending_impulse_on_side);
    assert!(!physics_laws(Some(&oag_2048::race::CRAFT_LAWS)).pending_impulse_on_side);
    assert!(physics_laws(Some(&oag_pure::race::CRAFT_LAWS)).pending_impulse_on_side);
    assert!(physics_laws(None).pending_impulse_on_side);
}

/// HD's measured steer-away torque reaches the physics' laws, as do Omega's and 2048's own reads;
/// Pulse and Pure queue none.
#[test]
fn the_wall_steer_away_torque_follows_the_title() {
    assert!(physics_laws(Some(&oag_hd::race::CRAFT_LAWS)).wall_steer_away);
    assert!(physics_laws(Some(&oag_omega::race::CRAFT_LAWS)).wall_steer_away);
    assert!(physics_laws(Some(&oag_2048::race::CRAFT_LAWS)).wall_steer_away);
    assert!(!physics_laws(Some(&oag_pure::race::CRAFT_LAWS)).wall_steer_away);
    assert!(!physics_laws(None).wall_steer_away);
}

/// HD's measured body-local point rate reaches the physics' laws, as do Omega's and 2048's own
/// reads of it; Pulse and Pure keep the textbook one.
#[test]
fn the_wall_point_rate_frame_follows_the_title() {
    assert!(physics_laws(Some(&oag_hd::race::CRAFT_LAWS)).wall_point_rate_body_local);
    assert!(physics_laws(Some(&oag_omega::race::CRAFT_LAWS)).wall_point_rate_body_local);
    assert!(physics_laws(Some(&oag_2048::race::CRAFT_LAWS)).wall_point_rate_body_local);
    assert!(!physics_laws(Some(&oag_pure::race::CRAFT_LAWS)).wall_point_rate_body_local);
    assert!(!physics_laws(None).wall_point_rate_body_local);
}

/// HD's, Omega's and 2048's integrators take one Euler step a frame; Pulse's loop and Pure's copy
/// of it take three.
#[test]
fn the_integrator_step_count_follows_the_title() {
    assert_eq!(
        physics_laws(Some(&oag_hd::race::CRAFT_LAWS)).integrator_steps,
        1
    );
    assert_eq!(
        physics_laws(Some(&oag_omega::race::CRAFT_LAWS)).integrator_steps,
        1
    );
    assert_eq!(
        physics_laws(Some(&oag_2048::race::CRAFT_LAWS)).integrator_steps,
        1
    );
    assert_eq!(
        physics_laws(Some(&oag_pure::race::CRAFT_LAWS)).integrator_steps,
        3
    );
    assert_eq!(physics_laws(None).integrator_steps, 3);
}
