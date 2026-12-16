use super::*;

fn full_tube(step: Vec3) -> Tube {
    let mut tube = Tube::new();
    for k in 0..SAMPLES {
        tube.push(step * k as f32, Vec3::Y, 0.0);
    }
    tube
}

#[test]
fn the_first_push_seeds_a_full_bunched_ring() {
    // Measured at a live race load (engine-trail.md, e0..e4): the earliest
    // readable ring is already full, every sample bunched at the grid slot,
    // and the SPU extrudes all 324 vertices from it. No fill gate exists.
    let mut tube = Tube::new();
    assert!(!tube.ready());
    assert!(tube.vertices(1.0, 0.0, 0.0).is_empty());
    tube.push(Vec3::X, Vec3::Y, 0.0);
    assert!(tube.ready());
    let vertices = tube.vertices(1.0, 0.0, 0.0);
    assert_eq!(vertices.len(), VERTICES_PER_CRAFT);
    // The seeded ring is a clump at the sample: every vertex within the fin
    // half-width of it, exactly like the live grid-start buffers.
    for v in &vertices {
        let p = Vec3::from_array(v.position);
        assert!((p - Vec3::X).length() <= FIN_HALF_WIDTH + 1e-6);
    }
}

#[test]
fn clear_forgets_the_pose_and_the_next_push_reseeds() {
    let mut tube = full_tube(Vec3::X);
    tube.clear();
    assert!(!tube.ready());
    assert!(tube.vertices(1.0, 0.0, 0.0).is_empty());
    tube.push(Vec3::Z * 100.0, Vec3::Y, 0.0);
    // Re-bunched at the new pose - nothing spans the teleport.
    for v in &tube.vertices(1.0, 0.0, 0.0) {
        let p = Vec3::from_array(v.position);
        assert!((p - Vec3::Z * 100.0).length() <= FIN_HALF_WIDTH + 1e-6);
    }
}

#[test]
fn vertex_count_matches_the_originals_index_count() {
    // 954 - the count `TrailEffectManager`'s own draw call submits.
    assert_eq!(VERTICES_PER_CRAFT, 954);
}

#[test]
fn edges_sit_half_a_unit_from_the_trail_line() {
    let tube = full_tube(Vec3::X);
    let verts = tube.vertices(1.0, 0.0, 0.0);
    // Segment vertices pair up across the trail line: each corner is at
    // exactly FIN_HALF_WIDTH from the sample position it was extruded from.
    for v in &verts {
        let p = Vec3::from_array(v.position);
        // The trail runs along X at multiples of 1; the offset is in YZ.
        let radial = Vec3::new(0.0, p.y, p.z).length();
        assert!(
            (radial - FIN_HALF_WIDTH).abs() < 1e-5,
            "radial {radial} at {p:?}"
        );
    }
}

#[test]
fn fin_zero_spans_the_up_axis_and_the_others_sit_at_sixty_degrees() {
    let tube = full_tube(Vec3::X);
    let verts = tube.vertices(1.0, 0.0, 0.0);
    let per_fin = VERTICES_PER_CRAFT / FINS;
    // Fins are emitted at 0, 60, 120 degrees from up; block 0 is the
    // up-spanning fin. Its first two vertices are the head ring's edges.
    let e0 = Vec3::from_array(verts[0].position);
    let e1 = Vec3::from_array(verts[1].position);
    assert!((e0 - Vec3::new(53.0, -0.5, 0.0)).length() < 1e-4, "{e0:?}");
    assert!((e1 - Vec3::new(53.0, 0.5, 0.0)).length() < 1e-4, "{e1:?}");
    // The other fins' edge directions make 60 degrees with up either way.
    for fin in [1, 2] {
        let a = Vec3::from_array(verts[fin * per_fin].position);
        let b = Vec3::from_array(verts[fin * per_fin + 1].position);
        let dir = (b - a).normalize();
        let cos = dir.dot(Vec3::Y).abs();
        assert!((cos - 0.5).abs() < 1e-4, "fin {fin} cos {cos}");
    }
    // The single-sided facing fade is what makes the normal *directions*
    // load-bearing: with travel along +X and up +Y, the dumped normals are
    // -Z for the vertical fin and (0, +0.87, -+0.5) for the other two -
    // both tilted toward up, so a camera above the trail keeps two fins
    // lit. See the fin comment in `Tube::vertices`.
    let n0 = Vec3::from_array(verts[6].normal).normalize();
    assert!((n0 - Vec3::new(0.0, 0.0, -1.0)).length() < 1e-4, "{n0:?}");
    for (fin, expect_z) in [(1, -0.5), (2, 0.5)] {
        let n = Vec3::from_array(verts[fin * per_fin + 6].normal).normalize();
        let want = Vec3::new(0.0, 3.0f32.sqrt() / 2.0, expect_z);
        assert!((n - want).length() < 1e-4, "fin {fin}: {n:?} want {want:?}");
    }
}

#[test]
fn alpha_attacks_over_five_rings_and_falls_to_the_tail() {
    let tube = full_tube(Vec3::X);
    let verts = tube.vertices(0.717, 0.0, 0.0);
    // Ring k's first vertex within fin 0's strip is at (k * 6) of that block.
    let per_fin = VERTICES_PER_CRAFT / FINS;
    let alpha_at = |k: usize| verts[per_fin + k * 6].colour[3];
    assert_eq!(alpha_at(0), 0.0);
    // The measured peak: brightness * 1.0 * (1 - 6/54) at ring 6 = 0.637 for
    // brightness 0.717 - the dumped 162/255.
    let peak = alpha_at(6);
    assert!((peak - 0.717 * (1.0 - 6.0 / 54.0)).abs() < 1e-4, "{peak}");
    // Monotone fall after the attack.
    assert!(alpha_at(20) > alpha_at(40));
    let tail = alpha_at(52);
    assert!(tail > 0.0 && tail < 0.05, "{tail}");
}

#[test]
fn tint_reaches_pure_red_at_half_the_ring() {
    let tube = full_tube(Vec3::X);
    let verts = tube.vertices(1.0, 0.0, 1.0);
    let per_fin = VERTICES_PER_CRAFT / FINS;
    let colour_at = |k: usize| verts[per_fin + k * 6].colour;
    assert_eq!(colour_at(0)[1], 1.0);
    assert_eq!(colour_at(27)[1], 0.0);
    // Ring 53 exists only as segment 52's far corner (index 3 of its six).
    assert_eq!(verts[per_fin + 52 * 6 + 3].colour[1], 0.0);
    assert_eq!(colour_at(30)[0], 1.0);
    // And the mix flag rides `lit`.
    assert_eq!(verts[0].lit, 1.0);
}

#[test]
fn u_stretches_with_speed_and_falls_off_at_four_over_fiftyfour() {
    let tube = full_tube(Vec3::X);
    let phase = tube.phase_for_tests();
    let at_rest = tube.vertices(1.0, 0.0, 0.0);
    let at_speed = tube.vertices(1.0, 1.0, 0.0);
    let per_fin = VERTICES_PER_CRAFT / FINS;
    let u_at = |v: &[TrailVertex], k: usize| v[per_fin + k * 6].texcoord[0];
    assert!((u_at(&at_rest, 0) - (1.0 + phase)).abs() < 1e-5);
    assert!((u_at(&at_speed, 0) - (0.4 + phase)).abs() < 1e-5);
    // The measured law is `u(k) = u_head * (1 - 4k/54)` with no phase in it -
    // the original leaves the scroll to the draw-time `TrailSpeed` constant.
    // What this engine emits folds the two, which is why `+ phase` is here and
    // not in the dumped buffers. See `Tube::phase`.
    let expect = 1.0 * (1.0 - 4.0 * 20.0 / 54.0) + phase;
    assert!((u_at(&at_rest, 20) - expect).abs() < 1e-4);
}

#[test]
fn the_scroll_phase_advances_per_push_and_wraps() {
    let mut tube = Tube::new();
    for _ in 0..10 {
        tube.push(Vec3::ZERO, Vec3::Y, 0.0);
    }
    assert!((tube.phase_for_tests() - 0.8).abs() < 1e-5);
    for _ in 0..3 {
        tube.push(Vec3::ZERO, Vec3::Y, 1.0);
    }
    // 0.8 + 3 * 0.1 = 1.1, wrapped.
    assert!((tube.phase_for_tests() - 0.1).abs() < 1e-4);
}

#[test]
fn speed01_combines_the_gained_speed_and_thrust_and_clamps() {
    assert_eq!(RibbonLaw::HD.speed01(0.0, 0.0), 0.0);
    // 100 km/h -> field 150 -> 0.15; the dump's cross-check: a live field of
    // 456 under full throttle read back u_head = 1 - 0.6 * 0.706 = 0.576.
    assert!((RibbonLaw::HD.speed01(100.0, 0.0) - 0.15).abs() < 1e-6);
    assert!((RibbonLaw::HD.speed01(304.0, 1.0) - 0.706).abs() < 1e-6);
    assert_eq!(RibbonLaw::HD.speed01(600.0, 1.0), 1.0);
}

#[test]
fn the_brightness_ramp_saturates_where_hd_races() {
    // The live fields: 456 -> ramp 0.7117 (exact), 248 -> 0.2959, and our
    // km/h is the field over 1.5.
    assert_eq!(RibbonLaw::HD.speed_ramp(0.0), 0.0);
    assert!((RibbonLaw::HD.speed_ramp(456.0 / 1.5) - 0.7117).abs() < 1e-3);
    assert!((RibbonLaw::HD.speed_ramp(248.0 / 1.5) - 0.2959).abs() < 1e-2);
    assert_eq!(RibbonLaw::HD.speed_ramp(400.0), 1.0);
}

/// The centre-line query the trail-hit test rides on.
///
/// The mechanism it serves is measured (`Trail_SpawnHitEffect` spawns
/// `WO_TRAIL_HITSHIP` on a craft inside a trail); this is only the geometry,
/// so what it asserts is the geometry alone.
#[test]
fn nearest_projects_onto_a_segment_rather_than_snapping_to_a_sample() {
    let tube = full_tube(Vec3::X * 10.0);
    // A point beside the ribbon, halfway between two stored samples 10 units
    // apart. Snapping to the nearest sample would answer 5-ish; projecting
    // onto the segment answers the perpendicular distance.
    let (on, distance) = tube
        .nearest(Vec3::new(25.0, 3.0, 0.0))
        .expect("a full ring");
    assert!((distance - 3.0).abs() < 1e-4, "{distance}");
    assert!((on - Vec3::new(25.0, 0.0, 0.0)).length() < 1e-4, "{on:?}");
    // Past the head, the answer clamps to the end of the line rather than
    // running off it.
    let (on, _) = tube
        .nearest(Vec3::new(-100.0, 0.0, 0.0))
        .expect("a full ring");
    assert!(on.x >= -1e-4, "{on:?}");
}

/// A tube nothing pushed to has no centre line, and says so.
#[test]
fn nearest_answers_none_before_the_first_push() {
    assert!(Tube::new().nearest(Vec3::ZERO).is_none());
}

/// A bunched ring - which is every ring at a race start - collapses each
/// segment to a point rather than dividing by its own zero length.
#[test]
fn nearest_survives_the_degenerate_ring_a_race_starts_with() {
    let mut tube = Tube::new();
    tube.push(Vec3::new(4.0, 0.0, 0.0), Vec3::Y, 0.0);
    let (on, distance) = tube.nearest(Vec3::new(4.0, 2.0, 0.0)).expect("seeded");
    assert!(
        distance.is_finite() && (distance - 2.0).abs() < 1e-4,
        "{distance}"
    );
    assert!((on - Vec3::new(4.0, 0.0, 0.0)).length() < 1e-4, "{on:?}");
}

fn walked_sprite() -> Sprite {
    // Ten ticks of a fixed stream: the walk has moved off its seed and the
    // jitter is a known draw.
    let mut sprite = Sprite::new();
    for _ in 0..10 {
        sprite.advance(|| 0.5);
    }
    sprite
}

#[test]
fn the_fade_is_full_inside_the_fadeout_distance_and_zero_past_its_range() {
    // `1 - saturate((d - 15) / 15)`: 1.0 up to 15 units, 0 from 30 on.
    let on_axis = 1.0;
    let walk = 0.7;
    let near = sprite_fade(0.0, on_axis, walk);
    let at_start = sprite_fade(SPRITE_FADEOUT_DIST, on_axis, walk);
    assert!((near - walk).abs() < 1e-6, "{near}");
    assert!((at_start - walk).abs() < 1e-6, "{at_start}");
    let halfway = sprite_fade(
        SPRITE_FADEOUT_DIST + SPRITE_FADEOUT_RANGE * 0.5,
        on_axis,
        walk,
    );
    assert!((halfway - walk * 0.5).abs() < 1e-6, "{halfway}");
    let gone = sprite_fade(SPRITE_FADEOUT_DIST + SPRITE_FADEOUT_RANGE, on_axis, walk);
    assert_eq!(gone, 0.0);
    assert_eq!(sprite_fade(1000.0, on_axis, walk), 0.0);
    // A craft at the fadeout distance through the state type: no quad at
    // all - the original leaves after the store when the fade is not
    // positive, before the quad is built. One unit inside, a quad.
    let sprite = walked_sprite();
    assert_eq!(
        sprite.fade(SPRITE_FADEOUT_DIST + SPRITE_FADEOUT_RANGE, on_axis),
        None
    );
    assert!(
        sprite
            .fade(SPRITE_FADEOUT_DIST + SPRITE_FADEOUT_RANGE - 1.0, on_axis)
            .is_some_and(|f| f > 0.0)
    );
}

#[test]
fn the_highlight_is_a_narrow_lobe_and_the_far_hemisphere_draws_nothing() {
    let sprite = walked_sprite();
    let walk = sprite.alpha_walk();
    // Dead on the axis the walk comes through whole (Boost is 1.0).
    let on = sprite.fade(1.0, 1.0).expect("on axis");
    assert!((on - walk).abs() < 1e-6);
    // `cos^32`: 30 degrees off is already a hundredth of the peak.
    let off = sprite
        .fade(1.0, 30f32.to_radians().cos())
        .expect("off axis");
    assert!(off < walk * 0.02, "{off} against {walk}");
    // The ceiling: a walk above `Flare Opacity Max` cannot exceed it.
    assert!(sprite_fade(0.0, 1.0, 5.0) <= SPRITE_OPACITY_MAX);
    // Side-on and behind: the original's `ble` before any of the math.
    assert_eq!(sprite.fade(1.0, 0.0), None);
    assert_eq!(sprite.fade(1.0, -0.5), None);
}

#[test]
fn the_view_dot_is_positive_looking_into_the_nozzle() {
    // Camera behind a craft that flies along +X: the view looks along +X and
    // the exhaust points back along -X, toward the eye.
    let forward = Vec3::X;
    let nozzle_axis = Vec3::NEG_X;
    assert!((sprite_view_dot(forward, nozzle_axis) - 1.0).abs() < 1e-6);
    // Head-on, the nozzle points away from the eye.
    assert!((sprite_view_dot(Vec3::NEG_X, nozzle_axis) + 1.0).abs() < 1e-6);
    // Unnormalised inputs are normalised, and a zero axis is a zero dot.
    assert!((sprite_view_dot(Vec3::X * 7.0, Vec3::NEG_X * 0.1) - 1.0).abs() < 1e-6);
    assert_eq!(sprite_view_dot(Vec3::X, Vec3::ZERO), 0.0);
}

#[test]
fn the_half_height_is_min_plus_radius_by_fade_plus_a_one_sided_jitter() {
    // Faded out entirely: the base term plus nothing.
    assert_eq!(sprite_half_height(0.0, 0.0), SPRITE_RADIUS_MIN);
    // Full fade, full jitter: every term at its top - 5.5 authored.
    assert_eq!(
        sprite_half_height(1.0, 1.0),
        SPRITE_RADIUS_MIN + SPRITE_RADIUS + SPRITE_RADIUS_JITTER
    );
    // The fade is clamped into the size; the jitter never subtracts.
    assert_eq!(
        sprite_half_height(3.0, 0.0),
        SPRITE_RADIUS_MIN + SPRITE_RADIUS
    );
    for jitter in [0.0, 0.25, 1.0] {
        assert!(sprite_half_height(0.5, jitter) >= sprite_half_height(0.5, 0.0));
    }
    // And the state type feeds its own tick's draw in.
    let sprite = walked_sprite();
    assert_eq!(sprite.jitter(), 0.5);
    assert_eq!(
        sprite.half_height(0.0),
        SPRITE_RADIUS_MIN + SPRITE_RADIUS_JITTER * 0.5
    );
}

#[test]
fn the_quad_is_four_times_wider_than_it_is_tall() {
    let half = 1.5;
    let quad = sprite_quad(Vec3::ZERO, Vec3::X, Vec3::Y, half, 0.3);
    let (mut max_x, mut max_y) = (0.0f32, 0.0f32);
    for v in &quad {
        max_x = max_x.max(v.position[0].abs());
        max_y = max_y.max(v.position[1].abs());
        assert_eq!(v.colour[3], 0.3, "alpha is the fade");
    }
    assert!((max_y - half).abs() < 1e-6, "{max_y}");
    assert!((max_x - half * SPRITE_ASPECT).abs() < 1e-6, "{max_x}");
    assert_eq!(SPRITE_ASPECT, 4.0, "1024 x 256 texels");
}

#[test]
fn the_vertex_ramp_follows_the_fury_flag_as_the_running_game_wrote_it() {
    // Read from the SPU output buffers of a live race (engine-trail.md, "The
    // vertex colour ramp is per skin"): u8 rgb at rings 0, 3 and 27+.
    let u8s = |c: [f32; 3]| c.map(|x| (x * 255.0).round() as i32);
    assert_eq!(u8s(tint_at(0, 1.0)), [255, 255, 255]);
    assert_eq!(u8s(tint_at(27, 1.0)), [255, 0, 0]);
    assert_eq!(u8s(tint_at(53, 1.0)), [255, 0, 0]);
    assert_eq!(u8s(tint_at(0, 0.0)), [63, 255, 255]);
    let ring3 = u8s(tint_at(3, 0.0));
    assert!((ring3[0] - 84).abs() <= 1 && (ring3[1] - 240).abs() <= 1 && ring3[2] == 255);
    assert_eq!(u8s(tint_at(27, 0.0)), [255, 127, 255]);
    assert_eq!(u8s(tint_at(53, 0.0)), [255, 127, 255]);
    // A classic ribbon never loses blue or green below half: no trip to red.
    let tube = full_tube(Vec3::NEG_Z);
    for v in tube.vertices(1.0, 0.0, 0.0) {
        assert!(v.colour[1] >= 0.49 && (v.colour[2] - 1.0).abs() < 1e-6);
    }
}

#[test]
fn every_spike_flickers_inside_the_authored_range_and_differs_by_shape_and_tick() {
    let mut seen = std::collections::BTreeSet::new();
    for tick in 0..600 {
        for slot in 0..12 {
            for spike in 0..5 {
                let r = spike_flicker(tick, slot, spike);
                assert!(
                    (SPIKES_RANDOM_SCALE.0..=SPIKES_RANDOM_SCALE.1).contains(&r),
                    "{r}"
                );
                seen.insert(r.to_bits());
            }
        }
    }
    assert!(seen.len() > 30_000, "only {} distinct draws", seen.len());
    assert_eq!(spike_flicker(7, 3, 2), spike_flicker(7, 3, 2), "repeatable");
    assert_ne!(spike_flicker(7, 3, 2), spike_flicker(7, 3, 3), "per shape");
    assert_ne!(spike_flicker(7, 3, 2), spike_flicker(8, 3, 2), "per frame");
}

#[test]
fn the_spikes_scale_uniformly_from_their_own_law_not_the_groups() {
    let mut flame = Flame::new();
    // At rest both lerps are 1: the disassembly adds them, so 2.0.
    assert_eq!(flame.main_spike_scale(), 2.0);
    assert_eq!(flame.boost_spike_scale(), 0.0);
    for _ in 0..200 {
        flame.advance(1.0, true);
    }
    assert!((flame.main_spike_scale() - (SPIKES_THRUST_MAX + SPIKES_BOOST_MAX)).abs() < 1e-3);
    assert_eq!(flame.boost_spike_scale(), BOOST_EXTRA_Z);
}

/// 2048's law as `oag_title::flare::FlameLaw::ERA_2048` carries it.
const ERA_2048: FlameLaw = FlameLaw {
    steps_per_tick: 1,
    rate: 0.115_908,
    boost_hold: 0.8,
    analogue_throttle: true,
};

/// A second of 2048's law is the 33.1 steps of 0.2 its 30 updates take; HD's second is 120.
#[test]
fn the_2048_flame_takes_33_chase_steps_a_second() {
    let (mut era, mut hd) = (Flame::with(ERA_2048), Flame::new());
    for _ in 0..6 {
        era.advance(1.0, false);
        hd.advance(1.0, false);
    }
    let xy = |steps: f32| {
        THRUST_SCALE_XY.1 + (THRUST_SCALE_XY.0 - THRUST_SCALE_XY.1) * 0.8_f32.powf(steps)
    };
    assert!((era.main_scale().0 - xy(3.31)).abs() < 1e-3);
    assert!((hd.main_scale().0 - xy(12.0)).abs() < 1e-3);
}

/// The update that sets the boost blend decays it before the draw reads it: every live read
/// under a running boost timer was 0.8, or 0.64 after a double step, never 1
/// (`docs/ghidra/functions/vita-2048-eu-v104/exhaust.md`, "The flame").
#[test]
fn the_2048_boost_blend_is_never_drawn_at_one() {
    let mut era = Flame::with(ERA_2048);
    for _ in 0..30 {
        era.advance(1.0, true);
        assert_eq!(era.boost_blend(), 0.8);
    }
    for _ in 0..60 {
        era.advance(1.0, false);
    }
    assert!((era.boost_blend() / (0.8 * 0.8_f32.powf(33.1)) - 1.0).abs() < 0.01);
}

/// 2048's flame follows the throttle (a rival's read 0.38 to 1.12 live); HD's only that it is open.
#[test]
fn the_2048_flame_follows_a_part_open_throttle() {
    let (mut era, mut hd) = (Flame::with(ERA_2048), Flame::new());
    for _ in 0..600 {
        era.advance(0.5, false);
        hd.advance(0.5, false);
    }
    assert!((era.main_scale().0 - 1.25).abs() < 1e-3);
    assert!((hd.main_scale().0 - 1.5).abs() < 1e-3);
}

/// A native 2048 craft's `EF_Main` keeps its authored width at full throttle and on a boost and
/// still grows in length; an HD-era craft's widens.
#[test]
fn a_native_craft_s_flame_grows_in_length_alone() {
    let mut native = Flame::with(ERA_2048).fixed_width(true);
    let mut hd_era = Flame::with(ERA_2048);
    for _ in 0..600 {
        native.advance(1.0, true);
        hd_era.advance(1.0, true);
    }
    assert_eq!(native.main_scale().0, 1.0);
    assert!(hd_era.main_scale().0 > 2.5, "{:?}", hd_era.main_scale());
    assert_eq!(native.main_scale().1, hd_era.main_scale().1);
}

/// The five flame draws of Harimau classic at 0 km/h, read off RPCS3's draw list
/// (2026-10-20, `hd-hull-nozzle`): the model matrix rows of the two `EF_Main`
/// material draws are 0.75 x (1, 1, 0.25) and the three spikes' are 0.75 x 2.0 x a
/// flicker in 0.65-0.85 (0.75 x 1.361, 1.606, 1.380 on that frame). The flame is
/// drawn at rest, so these are what the rest scale has to be.
#[test]
fn the_rest_flame_scales_are_what_the_original_submits_at_0_kmh() {
    let flame = Flame::new();
    assert_eq!(flame.main_scale(), (1.0, 0.25));
    assert_eq!(flame.main_spike_scale(), 2.0);
    for read in [1.361_f32, 1.606, 1.380] {
        let flicker = read / flame.main_spike_scale();
        assert!((0.65..=0.85).contains(&flicker), "{flicker}");
    }
}

#[test]
fn the_window_law_ramps_in_holds_and_ramps_out_and_takes_the_view_dot_as_it_is() {
    let tuning = SpriteTuning {
        shape: SpriteShape::Window {
            start: 12.0,
            fade_in: 20.0,
            range: 100.0,
            fade_out: 120.0,
            reference_half_fov_deg: 32.5,
        },
        opacity_max: 0.75,
        ..SpriteTuning::HD
    };
    let at = |d: f32| tuning.fade_law(d, 1.0, 0.5);
    assert_eq!(at(12.0), 0.0);
    assert!((at(22.0) - 0.25).abs() < 1e-6);
    assert!((at(32.0) - 0.5).abs() < 1e-6);
    assert!((at(132.0) - 0.5).abs() < 1e-6);
    assert!((at(192.0) - 0.25).abs() < 1e-6);
    assert_eq!(at(252.0), 0.0);
    // Linear in the view dot (no `cos^32`), capped at the opacity max.
    assert!((tuning.fade_law(60.0, 0.5, 0.5) - 0.25).abs() < 1e-6);
    assert!((tuning.fade_law(60.0, 1.0, 1.0) - 0.75).abs() < 1e-6);
}

#[test]
fn the_tweaks_file_parses_into_the_window_law_and_refuses_a_disabled_sprite() {
    let text = |enable: u8| {
        [
            ("Flare Radius", "3.000000"),
            ("Flare Radius Min", "2.000000"),
            ("Max Radius Jitter", "0.500000"),
            ("Slow Alpha Noise Min", "0.700000"),
            ("Slow Alpha Noise Max", "1.000000"),
            ("Slow Alpha Noise Chase Speed", "0.100000"),
            ("Slow Alpha Noise Timer", "10"),
            ("Flare Opacity Max", "0.750000"),
            ("Flare Size Clamp", "0.550000"),
            ("Flare Occluder Radius", "1.200000"),
            ("Flare Start Dist", "12.000000"),
            ("Flare Fade In Dist", "20.000000"),
            ("Flare Range", "100.000000"),
            ("Flare Fade Out Dist", "120.000000"),
        ]
        .iter()
        .map(|(key, value)| format!("\"Ship Effects.Engine Trails.{key}\"={value}\r\n"))
        .chain([format!(
            "\"Ship Effects.Engine Trails.Enable Flare Sprite\"={enable}\r\n"
        )])
        .collect::<String>()
    };
    let tuning = SpriteTuning::from_window_tweaks(&text(1), 32.5, -1.0).expect("parses");
    assert_eq!(tuning.retarget_ticks, 20);
    assert_eq!(tuning.occluder_radius, 1.2);
    assert!(tuning.has_query() && !SpriteTuning::HD.has_query());
    assert!(tuning.hidden_on_a_wreck());
    assert!(!SpriteTuning::HD.hidden_on_a_wreck());
    assert!(SpriteTuning::from_window_tweaks(&text(0), 32.5, -1.0).is_err());
}

#[test]
fn the_size_clamp_shrinks_both_axes_to_the_authored_screen_width() {
    let clamped = SpriteTuning {
        size_clamp: Some(0.55),
        ..SpriteTuning::HD
    };
    assert_eq!(clamped.clamped_half_height(3.0, 0.5), 3.0);
    assert!((clamped.clamped_half_height(3.0, 1.1) - 1.5).abs() < 1e-6);
    assert_eq!(SpriteTuning::HD.clamped_half_height(3.0, 1.1), 3.0);
}

#[test]
fn a_sprite_whose_tuning_did_not_read_never_draws() {
    let mut sprite = Sprite::with(SpriteTuning::NONE);
    sprite.advance(|| 0.5);
    assert_eq!(sprite.fade(1.0, 1.0), None);
}

#[test]
fn the_window_sprite_ramps_in_over_a_fifth_of_a_second_and_stops_at_the_ceiling_in_the_shader() {
    let tuning = SpriteTuning {
        shape: SpriteShape::Window {
            start: 12.0,
            fade_in: 20.0,
            range: 100.0,
            fade_out: 120.0,
            reference_half_fov_deg: 32.5,
        },
        noise: (1.0, 1.0),
        opacity_max: 0.75,
        occluder_radius: 1.2,
        ..SpriteTuning::HD
    };
    let mut sprite = Sprite::with(tuning).starting_at(2.0);
    for _ in 0..40 {
        sprite.advance(|| 0.5);
    }
    // Dark until the start, then linear over 0.2 s: `clamp((clock - start) * 5, 0, 1)`.
    assert_eq!(sprite.base_alpha(60.0, 1.0, 1.9, 1.0), None);
    let first = sprite.base_alpha(60.0, 1.0, 2.1, 1.0).expect("ramping");
    assert!((first - 0.5).abs() < 1e-5, "{first}");
    // Past the ramp the base is the law before its ceiling: it may exceed `Opacity Max`, which
    // the draw takes after the query's ratio, so a ratio under 1 brings it below.
    let base = sprite
        .base_alpha(60.0, 1.0, 100.0, 1.0)
        .expect("inside the window");
    assert_eq!(base, 1.0);
    assert_eq!(sprite.fade(60.0, 1.0), Some(0.75));
    // A craft with no delay is at full from the first frame, one that never chose stays dark.
    assert_eq!(
        Sprite::with(tuning).base_alpha(60.0, 1.0, 0.0, 1.0),
        Sprite::with(tuning).base_alpha(60.0, 1.0, 100.0, 1.0)
    );
    let never = Sprite::with(tuning).starting_at(f32::INFINITY);
    assert_eq!(never.base_alpha(60.0, 1.0, 1.0e9, 1.0), None);
    assert_eq!(sprite.base_alpha(60.0, 0.0, 100.0, 1.0), None);
}

/// The window law with 2048's constants, for the two terms the executable adds to it.
fn window_2048() -> SpriteTuning {
    SpriteTuning {
        jitter_low: -1.0,
        shape: SpriteShape::Window {
            start: 12.0,
            fade_in: 20.0,
            range: 100.0,
            fade_out: 120.0,
            reference_half_fov_deg: 32.5,
        },
        noise: (1.0, 1.0),
        occluder_radius: 1.2,
        ..SpriteTuning::HD
    }
}

#[test]
fn a_wider_lens_scales_the_window_distance_and_only_on_the_window_law() {
    let tuning = window_2048();
    let tan = |half_deg: f32| half_deg.to_radians().tan();
    // 60 degrees of vertical field, the original's chase view at rest, and 65, where it is 1.
    assert!((tuning.view_scale(tan(30.0)) - 0.906).abs() < 1e-3);
    assert!((tuning.view_scale(tan(32.5)) - 1.0).abs() < 1e-6);
    assert_eq!(SpriteTuning::HD.view_scale(tan(30.0)), 1.0);
    assert_eq!(SpriteTuning::HD.view_scale(tan(43.5)), 1.0);
    // In the far ramp (from 132 units) a scale of 1.49 takes a craft at 120 to 178.8: the
    // window falls from whole to `1 - (178.8 - 132) / 120`.
    let sprite = Sprite::with(tuning);
    let at = |scale| sprite.base_alpha(120.0, 1.0, 0.0, scale).expect("lit");
    assert!((at(1.0) - 1.0).abs() < 1e-6, "{}", at(1.0));
    assert!(
        (at(1.49) - (1.0 - 46.8 / 120.0)).abs() < 1e-4,
        "{}",
        at(1.49)
    );
}

#[test]
fn the_radius_jitter_runs_both_ways_on_2048_and_one_way_on_hd() {
    let drawn = |tuning: SpriteTuning, random: f32| {
        let mut sprite = Sprite::with(tuning);
        sprite.advance(|| random);
        sprite.jitter()
    };
    assert_eq!(drawn(window_2048(), 0.0), -1.0);
    assert_eq!(drawn(window_2048(), 0.5), 0.0);
    assert_eq!(drawn(window_2048(), 1.0), 1.0);
    assert_eq!(drawn(SpriteTuning::HD, 0.0), 0.0);
    assert_eq!(drawn(SpriteTuning::HD, 0.25), 0.25);
    assert_eq!(drawn(SpriteTuning::HD, 1.0), 1.0);
}

#[test]
fn the_query_centre_sits_into_the_hull_and_takes_one_x_off_every_axis() {
    let flare = Vec3::new(10.0, 2.0, -3.0);
    // Facing -x: read live as `(-0.5625, 0.5625, 0.5625)`.
    let offset = sprite_query_centre(flare, Vec3::NEG_X * 0.75, Vec3::ZERO) - flare;
    assert!(
        (offset - Vec3::new(-0.5625, 0.5625, 0.5625)).length() < 1e-6,
        "{offset:?}"
    );
    // Facing -z, the Mall grid: no x, so 1.125 units straight into the hull.
    let offset = sprite_query_centre(flare, Vec3::NEG_Z * 0.75, Vec3::ZERO) - flare;
    assert!(
        (offset - Vec3::new(0.0, 0.0, -1.125)).length() < 1e-6,
        "{offset:?}"
    );
    // At 150 units a second it trails where that centre now is by 5: out behind the nozzle.
    let offset = sprite_query_centre(flare, Vec3::NEG_Z * 0.75, Vec3::NEG_Z * 150.0) - flare;
    assert!(
        (offset - Vec3::new(0.0, 0.0, 3.875)).length() < 1e-6,
        "{offset:?}"
    );
}

#[test]
fn a_2048_jitter_draw_is_held_for_two_ticks_and_an_hd_one_for_one() {
    let changes = |tuning: SpriteTuning| {
        let mut sprite = Sprite::with(tuning);
        let mut n = 0.0;
        let mut last = f32::NAN;
        let mut changed = 0;
        for _ in 0..40 {
            sprite.advance(|| {
                n += 0.01;
                n
            });
            changed += u32::from(sprite.jitter() != last);
            last = sprite.jitter();
        }
        (changed, n)
    };
    let held = SpriteTuning {
        jitter_ticks: 2,
        ..window_2048()
    };
    let (per_update, drawn) = changes(held);
    assert_eq!(per_update, 20);
    let (per_tick, hd_drawn) = changes(SpriteTuning::HD);
    assert_eq!(per_tick, 40);
    // The held ticks still take their random, so the craft's stream serves the rest unchanged.
    assert_eq!(drawn, hd_drawn);
}

/// 2048's law as `oag_title::exhaust::RibbonLaw::ERA_2048` carries it.
const ERA_2048_RIBBON: RibbonLaw = RibbonLaw {
    ticks: 20,
    scroll: 0.5,
    speed_gain: 1.0,
    straighten: 0.9,
};

/// A tube laid along a path that bends: forward along `+X` for `SAMPLES` ticks, sidestepping
/// `+Z` ever faster, the nozzle still pointing along `+X`.
fn bent(law: RibbonLaw) -> Tube {
    let mut tube = Tube::with(law);
    for k in 0..SAMPLES {
        let x = k as f32;
        tube.aim(Vec3::X);
        tube.push(Vec3::new(x, 0.0, x * x * 0.01), Vec3::Y, 0.5);
    }
    tube
}

/// The centre of each ring of the first fin, newest first.
fn centres(vertices: &[TrailVertex]) -> Vec<Vec3> {
    let fin = &vertices[..vertices.len() / FINS];
    fin.chunks(6)
        .map(|quad| (Vec3::from(quad[0].position) + Vec3::from(quad[1].position)) * 0.5)
        .collect()
}

#[test]
fn the_2048_ribbon_is_a_third_of_a_second_long_and_fades_over_it() {
    let (era, hd) = (bent(ERA_2048_RIBBON), bent(RibbonLaw::HD));
    let (era, hd) = (era.vertices(1.0, 0.0, 0.0), hd.vertices(1.0, 0.0, 0.0));
    assert_eq!(era.len(), 19 * FINS * 6);
    assert_eq!(hd.len(), VERTICES_PER_CRAFT);
    // Each fades to within one sample of nothing at its own tail.
    let tail = |v: &[TrailVertex]| v.last().expect("a vertex").colour[3];
    assert!(tail(&era) < 0.11 && tail(&hd) < 0.04);
}

#[test]
fn the_2048_ribbon_leaves_the_nozzle_along_its_axis() {
    let (era, hd) = (bent(ERA_2048_RIBBON), bent(RibbonLaw::HD));
    let era = centres(&era.vertices(1.0, 0.0, 0.0));
    let hd = centres(&hd.vertices(1.0, 0.0, 0.0));
    for (k, (era, path)) in era.iter().zip(&hd).enumerate() {
        // How far each is off the nozzle's axis, which HD's follows the path out of.
        let (off, path) = (hd[0].z - era.z, hd[0].z - path.z);
        let kept = 1.0 - 0.9f32.powi(k as i32);
        assert!((off - path * kept).abs() < 1e-4, "ring {k}: {off} {path}");
    }
}

#[test]
fn the_2048_ribbon_scrolls_at_half_hds_rate() {
    let scrolled = |law| {
        let mut tube = Tube::with(law);
        tube.push(Vec3::ZERO, Vec3::Y, 0.0);
        tube.push(Vec3::ZERO, Vec3::Y, 0.0);
        tube.phase_for_tests()
    };
    assert!((scrolled(RibbonLaw::HD) - 0.16).abs() < 1e-6);
    assert!((scrolled(ERA_2048_RIBBON) - 0.08).abs() < 1e-6);
}
