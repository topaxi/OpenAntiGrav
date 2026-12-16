use super::*;

fn blank() -> Atlas {
    Atlas {
        width: 1,
        height: 1,
        levels: vec![vec![255; 4]],
    }
}

fn setup(rays: Rays, scale: f32) -> Setup {
    Setup {
        sun: true,
        direction: [0.0, 0.0, -1.0],
        sun_colour: [2.0, 1.5, 1.0],
        scale,
        sun_scale: 0.0,
        brightness: 1.0,
        sun_brightness: 1.0,
        rays,
        occlusion: Occlusion::Query {
            distance: 2000.0,
            size: 120.0,
        },
        textures: [blank(), blank(), blank()],
        sprite_texture: None,
        sprite_lod_bias: 0.0,
    }
}

const ASPECT: f32 = 16.0 / 9.0;

#[test]
fn visibility_is_one_minus_the_angle_to_the_fourth() {
    assert!(intensity(-0.1).is_none(), "behind the camera");
    let c = 0.8_f32;
    let expected = 1.0 - c.acos().powi(4);
    assert!((intensity(c).unwrap() - expected).abs() < 1e-6);
    // Past one radian `acos^4` exceeds 1: nothing draws (Pure's linear law would still draw).
    assert!(intensity(0.5_f32.cos() * 0.999).is_some());
    assert!(intensity(1.05_f32.cos()).is_none());
}

#[test]
fn the_ring_table_matches_the_executables_bytes() {
    // Entry 3's fade B is `0 .. 0.1` (`cdcccc3d` at byte 20), split `0.03`.
    assert_eq!(RING_TABLE[3].fade_b, [0.0, 0.1]);
    assert_eq!(RING_TABLE[3].split, 0.03);
    assert_eq!(RING_TABLE[5].cell, 1);
    assert_eq!(SIZE_CYCLE, [0.266, 0.5985, 0.133, 0.4655]);
}

#[test]
fn glow_rings_and_their_spacing_follow_the_law() {
    let s = [0.3, 0.4];
    let a = 0.85;
    let q = quads(&setup(Rays::None, 14.0), s, ASPECT, a);
    let kp = (1.0 + ASPECT).sqrt();
    assert!(
        (kp - 5.0 / 3.0).abs() < 1e-6,
        "the half-diagonal at 16:9 is 5/3"
    );
    // The glow first: half-height `(kp - |S|) * 0.18 + 0.02`, square on screen.
    let glow = &q[0];
    assert_eq!(glow.kind, Kind::Glow);
    let half_y = (glow.corners[3][1] - glow.corners[0][1]) * 0.5;
    let half_x = (glow.corners[3][0] - glow.corners[0][0]) * 0.5;
    assert!((half_y - ((kp - 0.5) * 0.18 + 0.02)).abs() < 1e-6);
    assert!((half_x * ASPECT - half_y).abs() < 1e-6);
    assert!((glow.rgb[0] - 0.6 * a * a * 2.0).abs() < 1e-6);
    // Ring 0 is one sprite of three quads at `0.8 S`, half-size `0.2 |S| / kp * Scale * cycle[0]`,
    // turned to the sun's direction: its near edge at `+1` along, its far edge at `-1`.
    let (near, far) = (&q[1], &q[3]);
    assert!(q[1..4].iter().all(|q| q.kind == Kind::Ring));
    let mid = [
        (near.corners[0][0] + far.corners[3][0]) * 0.5,
        (near.corners[0][1] + far.corners[3][1]) * 0.5,
    ];
    assert!(
        (mid[0] - 0.24).abs() < 1e-6 && (mid[1] - 0.32).abs() < 1e-6,
        "{mid:?}"
    );
    let half = 0.2 * 0.5 / kp * 14.0 * SIZE_CYCLE[0];
    // `across` is square to `S = (0.6, 0.8) |S|`: its y is `0.6 half`.
    let across_y = (near.corners[0][1] - near.corners[1][1]) * 0.5;
    assert!((across_y - 0.6 * half).abs() < 1e-6);
    // Entry 1 skips fade A: the strip runs 1, 0.9, -0.9, -1 along, over `v` 0, 0.025, 0.475, 0.5.
    assert_eq!(near.uv[0], [0.5, 0.0]);
    assert!((near.uv[2][1] - 0.025).abs() < 1e-6 && (far.uv[3][1] - 0.5).abs() < 1e-6);
    // Ring 1 starts at index 4, centred at `(1 - 0.3) S`.
    let ring1 = [
        (q[4].corners[0][0] + q[6].corners[3][0]) * 0.5,
        (q[4].corners[0][1] + q[6].corners[3][1]) * 0.5,
    ];
    assert!((ring1[0] - 0.21).abs() < 1e-6, "{ring1:?}");
    // Omega draws neither the H ray nor the fan.
    assert!(
        q.iter()
            .all(|q| q.kind != Kind::HRay && q.kind != Kind::Fan)
    );
}

#[test]
fn the_h_ray_and_the_fan_are_2048s() {
    let s = [0.0, 0.5];
    let ray = HRay {
        min_width: 0.2,
        max_width: 1.2,
        height: 0.06,
        max_brightness: 2.0,
    };
    let q = quads(&setup(Rays::HRay(ray), 1.0), s, ASPECT, 0.5);
    let h = q.iter().find(|q| q.kind == Kind::HRay).expect("an H ray");
    let half_x = (h.corners[3][0] - h.corners[0][0]) * 0.5 * ASPECT;
    let kp = 5.0 / 3.0;
    assert!((half_x - (0.2 + (kp - 0.5) * 1.0)).abs() < 1e-5);
    assert_eq!(h.texture, Texture::HRay);
    let fan = quads(&setup(Rays::Fan, 1.0), s, ASPECT, 0.5);
    assert_eq!(fan.iter().filter(|q| q.kind == Kind::Fan).count(), 6);
    assert!(fan.iter().all(|q| q.kind != Kind::HRay));
}

#[test]
fn rings_stop_past_two_and_a_half_from_the_centre() {
    // `f` runs 0.2, 0.3, 0.45, ...: with `|S| = 1` the ring distance `|1 - f|` passes 2.5 at
    // `f = 5.0625` (ring 8), so eight rings draw.
    let q = quads(&setup(Rays::None, 1.0), [1.0, 0.0], ASPECT, 1.0);
    assert_eq!(q.iter().filter(|q| q.kind == Kind::Ring).count(), 8 * 3);
}

#[test]
fn a_sun_behind_the_camera_places_nothing() {
    let mut behind = setup(Rays::None, 1.0);
    behind.direction = [0.0, 0.0, 1.0];
    let projection = oag_core::math::camera::perspective(1.0, ASPECT, 0.1, 10000.0);
    assert!(
        Placement::new(
            &behind,
            Mat4::IDENTITY,
            projection,
            [0.0, 0.0, 1920.0, 1080.0]
        )
        .is_none()
    );
    let ahead = setup(Rays::None, 1.0);
    let p = Placement::new(
        &ahead,
        Mat4::IDENTITY,
        projection,
        [0.0, 0.0, 1920.0, 1080.0],
    )
    .unwrap();
    assert!((p.probe.centre[0] - 960.0).abs() < 1e-3 && (p.probe.centre[1] - 540.0).abs() < 1e-3);
    assert!(p.probe.depth > 0.0 && p.probe.depth < 1.0);
}

#[test]
fn a_query_spheres_bounds_are_its_silhouette_cut_to_the_frame() {
    let lens = Mat4::from_cols_array(&[
        1.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, -1.0, -1.0, 0.0, 0.0, -0.1, 0.0,
    ]);
    // Dead ahead the silhouette is a cone of half-angle `asin(r / d)`.
    let ahead = SphereProbe::new(Vec3::new(0.0, 0.0, -20.0), 1.2, lens);
    let tan = (1.2_f32 / 20.0).asin().tan();
    let expected = [-tan, -2.0 * tan, tan, 2.0 * tan];
    for (got, want) in ahead.bounds.iter().zip(expected) {
        assert!((got - want).abs() < 1e-5, "{:?}", ahead.bounds);
    }
    // Half over the right edge, which is at `x = 20` there: cut at 1.
    let edge = SphereProbe::new(Vec3::new(20.0, 0.0, -20.0), 1.2, lens);
    assert!(edge.bounds[0] < 0.95 && edge.bounds[2] == 1.0, "{edge:?}");
    for gone in [Vec3::new(30.0, 0.0, -20.0), Vec3::new(0.0, 0.0, 20.0)] {
        assert_eq!(SphereProbe::new(gone, 1.2, lens), SphereProbe::default());
    }
    // Around the eye's own plane it may span the whole frame.
    let beside = SphereProbe::new(Vec3::new(1.0, 0.0, -0.5), 1.2, lens);
    assert_eq!(beside.bounds, [-1.0, -1.0, 1.0, 1.0]);
}
