use super::*;

/// HD's rigid body damps both velocities at `0.01` a second, read off `Body_Integrate` and
/// `Body_Init` and measured under held throttle.
#[test]
fn the_body_damping_is_hds_own_measured_law() {
    assert_eq!(
        CRAFT_LAWS.body_linear_damping,
        oag_title::pre_race::Sourced::measured(0.01)
    );
    assert_eq!(
        CRAFT_LAWS.body_angular_damping,
        oag_title::pre_race::Sourced::measured(0.01)
    );
}

/// HD's integrator is one Euler step, read off `Body_Integrate` and its one call in the step
/// loop, not Pulse's three sub-steps.
#[test]
fn the_integrator_takes_one_step() {
    assert_eq!(
        CRAFT_LAWS.integrator_steps,
        oag_title::pre_race::Sourced::measured(1)
    );
}

/// HD's engine doubles its output, read off `Craft_UpdateThrottle` and measured under
/// player input, not inherited from Pulse.
#[test]
fn the_engine_doubling_is_hds_own_measured_law() {
    assert_eq!(
        CRAFT_LAWS.engine_output_double,
        oag_title::pre_race::Sourced::measured(true)
    );
}

/// HD's grounded drag coefficient is `-0.005`, read off `Craft_ApplyQuadraticDrag` and
/// measured under player input.
#[test]
fn the_grounded_drag_is_hds_own_measured_law() {
    assert_eq!(
        CRAFT_LAWS.drag_ground,
        oag_title::pre_race::Sourced::measured(-0.005)
    );
}

/// HD withholds the sideshift gestures on the grid, read and watched live.
#[test]
fn the_sideshift_grid_gate_is_hds_own_measured_law() {
    assert_eq!(
        CRAFT_LAWS.sideshift_grid_gate,
        oag_title::pre_race::Sourced::measured(true)
    );
}

/// HD's running Turbo escapes the stun return, holds the pad fade and adds the lift, read and
/// watched live on HD's own flag bit.
#[test]
fn the_turbo_running_laws_are_hds_own_measured_laws() {
    assert_eq!(
        CRAFT_LAWS.turbo_running_laws,
        oag_title::pre_race::Sourced::measured(true)
    );
}

/// HD has no Eliminator wrong-way kill: the bit has no writer, and a flipped craft keeps its
/// engine live.
#[test]
fn hd_has_no_eliminator_wrong_way_kill() {
    assert_eq!(
        CRAFT_LAWS.eliminator_wrong_way_kill,
        oag_title::pre_race::Sourced::measured(false)
    );
}

/// HD's Zone banks into a turn at its racing hover's `30`, read off the executable, not at
/// Pulse's four-corner `50`.
#[test]
fn the_zone_bank_to_yaw_gain_is_hds_own_thirty() {
    assert_eq!(
        CRAFT_LAWS.bank_to_yaw_zone,
        oag_title::pre_race::Sourced::measured(30.0)
    );
}

/// **The two Zone tables cannot drift apart.**
///
/// [`ZONE_STAGES`] is indexed by zone and [`crate::hud::ZONE_SPEED_CLASSES`]
/// by rung, and both carry the same fourteen string ids because both were
/// read off the same fourteen records. `oag_hud` reads the second and
/// the colour grade the first, so a drift would put a class name on screen
/// that disagrees with the palette the circuit is graded with.
#[test]
fn the_two_zone_tables_name_the_same_class_at_every_zone() {
    for zone in 0..=120u16 {
        let stage = ZONE_STAGES
            .stage_for(zone)
            .expect("a shipped table ends at 0");
        assert_eq!(
            crate::hud::ZONE_SPEED_CLASSES.id_for(stage),
            ZONE_STAGES.class_for(zone),
            "zone {zone} on rung {stage}"
        );
    }
}

/// The fourteen records, as the executable stores them: descending, no
/// sentinel, ending at zero.
#[test]
fn the_ladder_is_the_fourteen_records_the_executable_holds() {
    assert_eq!(ZONE_STAGES.records.len(), 14);
    assert_eq!(ZONE_STAGES.records[0], (75, "IG_HUD_SUPSON"));
    assert_eq!(ZONE_STAGES.records[13], (0, "MSC_SVENOM"));
    for pair in ZONE_STAGES.records.windows(2) {
        assert!(pair[0].0 > pair[1].0, "{pair:?} is not descending");
    }
    // Fourteen distinct names: unlike 2048's, this table has no guard entry
    // sharing a name with its neighbour.
    let mut names: Vec<_> = ZONE_STAGES.records.iter().map(|r| r.1).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 14);
}

/// **The two rungs the running game pins.** The reference frame reads
/// `SUB-VENOM` at zone 1, and the maintainer's play names zone 2 as already
/// Venom - the one-zone band that rules out one rung per zone.
#[test]
fn the_bands_match_what_the_original_shows() {
    assert_eq!(ZONE_STAGES.class_for(0), Some("MSC_SVENOM"));
    assert_eq!(ZONE_STAGES.class_for(1), Some("MSC_SVENOM"));
    assert_eq!(ZONE_STAGES.class_for(2), Some("Venom"));
    assert_eq!(ZONE_STAGES.class_for(3), Some("MSC_SFLASH"));
    assert_eq!(ZONE_STAGES.stage_for(1), Some(1));
    assert_eq!(ZONE_STAGES.stage_for(2), Some(2));
    // `14 - i`, the executable's own arithmetic, tops out on the fifteenth
    // `.effectSettings` rung.
    assert_eq!(ZONE_STAGES.stage_for(75), Some(14));
    assert_eq!(ZONE_STAGES.stage_for(999), Some(14));
}

/// The next bump, which is what places the HUD's next-class bar.
#[test]
fn the_next_bump_is_the_threshold_above_the_current_band() {
    assert_eq!(ZONE_STAGES.next_zone(1), Some(2));
    assert_eq!(ZONE_STAGES.next_zone(2), Some(3));
    assert_eq!(ZONE_STAGES.next_zone(7), Some(12));
    // The top rung has nothing above it.
    assert_eq!(ZONE_STAGES.next_zone(75), None);
    assert_eq!(ZONE_STAGES.next_zone(999), None);
}
