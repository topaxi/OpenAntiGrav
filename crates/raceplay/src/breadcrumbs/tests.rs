use super::*;

fn at(x: f32) -> Vec3 {
    Vec3::new(x, 0.0, 0.0)
}

/// Lays a crumb every 25 units along `+x`, fully grounded, on a record with no
/// flag: one push each.
fn laid(count: usize) -> Breadcrumbs {
    let mut crumbs = Breadcrumbs::seeded(at(0.0));
    for step in 1..=count {
        crumbs.lay(at(step as f32 * 25.0), 80.0, 1.0, 0);
    }
    crumbs
}

#[test]
fn a_reset_reads_the_oldest_of_seven_crumbs() {
    // Ten pushes after the seed: eleven laid, and the ring keeps the last
    // seven, so the oldest is the fifth laid (x = 100).
    let mut crumbs = laid(10);
    assert_eq!(crumbs.newest(), at(250.0));
    assert_eq!(crumbs.take_oldest(), at(100.0));
}

#[test]
fn a_young_ring_resets_to_the_grid() {
    let mut crumbs = laid(3);
    assert_eq!(crumbs.take_oldest(), at(0.0));
}

#[test]
fn a_reset_forgets_every_newer_crumb() {
    let mut crumbs = laid(10);
    let first = crumbs.take_oldest();
    // `FUN_0883ef30` moves the head to just past the oldest: the crumb it
    // returned is now the newest, and a second reset with nothing laid
    // between comes back to the same place.
    assert_eq!(crumbs.newest(), first);
    assert_eq!(crumbs.take_oldest(), first);
}

#[test]
fn a_crumb_needs_twenty_units_on_one_axis() {
    let mut crumbs = Breadcrumbs::seeded(at(0.0));
    // 20 on x and y and z is not past 20 on any of them.
    crumbs.lay(Vec3::new(20.0, 20.0, -20.0), 80.0, 1.0, 0);
    assert_eq!(crumbs.newest(), at(0.0));
    crumbs.lay(Vec3::new(0.0, 0.0, 20.5), 80.0, 1.0, 0);
    assert_eq!(crumbs.newest(), Vec3::new(0.0, 0.0, 20.5));
}

#[test]
fn no_crumb_on_a_flagged_record_or_off_the_ground() {
    let mut crumbs = Breadcrumbs::seeded(at(0.0));
    crumbs.lay(at(50.0), 80.0, 1.0, NO_CRUMB_FLAG);
    crumbs.lay(at(50.0), 80.0, 0.5, 0);
    crumbs.lay(at(50.0), 80.0, 0.0, 0);
    assert_eq!(crumbs.newest(), at(0.0));
    // Other bits of `flags` do not gate it.
    crumbs.lay(at(50.0), 80.0, 1.0, 0x02);
    assert_eq!(crumbs.newest(), at(50.0));
}

#[test]
fn the_launch_speed_latches_on_every_fully_grounded_tick() {
    let mut crumbs = Breadcrumbs::seeded(at(0.0));
    assert_eq!(crumbs.launch_speed(), 50.0);
    // Latched even where no crumb may be laid: the latch is outside
    // `FUN_0883d9ec`.
    crumbs.lay(at(1.0), 92.0, 1.0, NO_CRUMB_FLAG);
    assert_eq!(crumbs.launch_speed(), 92.0 * 0.25 + 50.0);
    // Not on a half contact or in the air.
    crumbs.lay(at(2.0), 30.0, 0.5, 0);
    crumbs.lay(at(3.0), 10.0, 0.0, 0);
    assert_eq!(crumbs.launch_speed(), 92.0 * 0.25 + 50.0);
}

#[test]
fn the_relocation_is_the_width_midpoint_five_up_launched_down_the_track() {
    // Down is -y and lateral +z, so the lift is +3 y and the midpoint sits
    // (right - left) / 2 = 4 units toward +z.
    let spline = Spline::from_track(&crate::tests::straight_track_with_widths(4.0, 12.0));
    let relocation = relocate(&spline, Vec3::new(20.0, 4.0, 0.0), 73.0).expect("a spline");
    let position = relocation.pose.position;
    assert!((position.y - 8.0).abs() < 1e-4, "{position:?}");
    assert!((position.z - 4.0).abs() < 1e-4, "{position:?}");
    assert!((position.x - 20.0).abs() < 2.0, "{position:?}");
    let forward = relocation.pose.orientation * Vec3::NEG_Z;
    assert!((relocation.velocity - forward * 73.0).length() < 1e-4);
    assert!(forward.x > 0.99, "faces down the track: {forward:?}");
}

#[test]
fn a_craft_emerges_where_a_reset_would_put_it_without_the_drop() {
    let spline = Spline::from_track(&crate::tests::straight_track_with_widths(4.0, 12.0));
    let point = Vec3::new(20.0, 4.0, 0.0);
    let reset = relocate(&spline, point, 73.0).expect("a spline");
    let out = emerge(&spline, point, 73.0).expect("a spline");
    // The hover lift's 3 off the surface, the height a craft flies at.
    assert!((out.pose.position.y - 3.0).abs() < 1e-4, "{:?}", out.pose);
    let dropped = reset.pose.position - out.pose.position;
    assert!((dropped - Vec3::new(0.0, RESET_LIFT, 0.0)).length() < 1e-4);
    assert_eq!(out.pose.orientation, reset.pose.orientation);
    assert_eq!(out.velocity, reset.velocity);
}

#[test]
fn a_reset_counts_how_often_in_a_row_it_took_the_same_crumb() {
    let mut crumbs = laid(10);
    let first = crumbs.take_oldest();
    assert_eq!(crumbs.repeats(), 0);
    assert_eq!(crumbs.take_oldest(), first);
    assert_eq!(crumbs.repeats(), 1);
    // Crumbs laid in between do not move the oldest, so the third reset still repeats.
    crumbs.lay(at(300.0), 80.0, 1.0, 0);
    assert_eq!(crumbs.take_oldest(), first);
    assert_eq!(crumbs.repeats(), 2);
    // Enough crumbs to push the oldest off the ring: a new crumb, no repeat.
    for step in 1..=CRUMB_SLOTS {
        crumbs.lay(at(300.0 + step as f32 * 25.0), 80.0, 1.0, 0);
    }
    assert_ne!(crumbs.take_oldest(), first);
    assert_eq!(crumbs.repeats(), 0);
}

#[test]
fn a_repeat_reset_starts_a_different_fraction_of_a_tick_down_its_launch() {
    let dt = 1.0 / 60.0;
    let relocation = Relocation {
        pose: Pose {
            position: Vec3::new(1.0, 2.0, 3.0),
            orientation: oag_core::math::Quat::IDENTITY,
        },
        velocity: Vec3::new(0.0, 0.0, -90.0),
    };
    assert_eq!(stagger(relocation, 0, dt), relocation);
    let mut phases = Vec::new();
    for repeats in 1..=8 {
        let staggered = stagger(relocation, repeats, dt);
        assert_eq!(staggered.velocity, relocation.velocity);
        assert_eq!(staggered.pose.orientation, relocation.pose.orientation);
        let moved = staggered.pose.position - relocation.pose.position;
        // Along the launch, never a whole tick of it.
        assert_eq!(moved.x, 0.0);
        assert_eq!(moved.y, 0.0);
        let phase = moved.z / (relocation.velocity.z * dt);
        assert!(
            (0.0..1.0).contains(&phase),
            "repeat {repeats}: phase {phase}"
        );
        phases.push(phase);
    }
    // No two of the first eight repeats meet the circuit at the same phase.
    for (i, a) in phases.iter().enumerate() {
        for b in &phases[i + 1..] {
            assert!((a - b).abs() > 0.05, "phases {phases:?}");
        }
    }
}
