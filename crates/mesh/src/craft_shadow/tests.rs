use oag_core::rng::Rng;

use super::*;

/// Red if the pulled view moves a point on screen, or brings it nearer by another share
/// of its distance.
#[test]
fn a_pulled_view_keeps_a_point_on_its_ray_and_brings_it_nearer() {
    let view = Mat4::from_translation(Vec3::new(3.0, -2.0, -40.0));
    let point = Vec3::new(1.0, 5.0, -24.0);
    let plain = view.transform_point3(point);
    let pulled = pulled_view(view).transform_point3(point);
    assert!(pulled.cross(plain).length() < 1e-3, "{pulled:?} {plain:?}");
    assert!(pulled.length() < plain.length());
    assert!(((plain.length() - pulled.length()) / plain.length() - VIEW_SHARE).abs() < 1e-5);
}

/// Red if a pulled point leaves its place on screen, or is pulled by other than
/// `shadow.wesl`'s amount.
#[test]
fn a_pull_moves_a_point_along_its_own_ray_and_never_past_half_way() {
    let view = Mat4::from_rotation_x(-0.4)
        * Mat4::from_rotation_y(0.7)
        * Mat4::from_translation(Vec3::new(-3.0, -5.0, -2.0));
    let pull = Pull::of_view(view);
    for (depth, pulled) in [(20.0, DEPTH_PULL), (2.0, 1.0)] {
        let at = view
            .inverse()
            .transform_point3(Vec3::new(0.3, -0.4, -1.0) * depth);
        let seen = view.transform_point3(pull.at(at));
        assert!(
            (-seen.z - (depth - pulled)).abs() < 1.0e-4,
            "{seen} at {depth}"
        );
        let ray = seen / -seen.z;
        assert!(ray.distance(Vec3::new(0.3, -0.4, -1.0)) < 1.0e-4, "{ray}");
    }
}

/// The cutter as its law reads: each product times the winding's sign, in the ring's own order.
fn plain_ear_clip(points: &[[f32; 2]]) -> Vec<[usize; 3]> {
    let cross = |o: [f32; 2], a: [f32; 2], b: [f32; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let count = points.len();
    let area: f32 = (0..count)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % count]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    let sign = if area < 0.0 { -1.0 } else { 1.0 };
    let mut left: Vec<usize> = (0..count).collect();
    let mut out = Vec::new();
    while left.len() > 3 {
        let ear = (0..left.len()).find(|&at| {
            let ear = [left.len() - 1, 0, 1].map(|by| left[(at + by) % left.len()]);
            let [a, b, c] = ear.map(|i| points[i]);
            cross(a, b, c) * sign > 0.0
                && !left.iter().any(|other| {
                    let p = points[*other];
                    !ear.contains(other)
                        && [(a, b), (b, c), (c, a)]
                            .iter()
                            .all(|&(from, to)| cross(from, to, p) * sign >= 0.0)
                })
        });
        let Some(at) = ear else { break };
        out.push([left.len() - 1, 0, 1].map(|by| left[(at + by) % left.len()]));
        left.remove(at);
    }
    out.extend((1..left.len().saturating_sub(1)).map(|at| [left[0], left[at], left[at + 1]]));
    out
}

/// Red if a shortcut of the cutter changes an ear or their order. The rings are rounded to a
/// coarse grid, so points repeat and lie on each other's edges.
#[test]
fn the_cutter_cuts_what_its_plain_form_cuts() {
    let mut rng = Rng::new(7);
    let (mut out, mut remaining) = (Vec::new(), Vec::new());
    let mut fanned = 0;
    for ring in 0..4_000 {
        let count = 3 + ring % 40;
        let points: Vec<[f32; 2]> = (0..count)
            .map(|i| {
                let turn = i as f32 / count as f32 * std::f32::consts::TAU;
                let turn = if ring % 3 == 0 { -turn } else { turn };
                // One ring in five crosses itself.
                let turn = if ring % 5 == 0 { turn * 2.0 } else { turn };
                let reach = 1.0 + 7.0 * rng.next_f32();
                [turn.cos() * reach, turn.sin() * reach].map(|x| (x * 2.0).round() / 2.0)
            })
            .collect();
        ear_clip(&points, &mut out, &mut remaining);
        assert_eq!(out, plain_ear_clip(&points), "{points:?}");
        fanned += usize::from(remaining.len() > 3);
    }
    assert!(fanned > 100, "only {fanned} rings ran out of ears");
}

/// The same on the rings the craft of both PSP titles throw, from every side.
#[test]
#[ignore = "needs the PSP disc images in data/images"]
fn the_cutter_cuts_every_crafts_outline_as_its_plain_form() {
    let mut rng = Rng::new(11);
    let (mut out, mut remaining) = (Vec::new(), Vec::new());
    for image in ["pulse-psp-eu.chd", "pure-psp-eu.chd"] {
        let Some(image) = oag_testdata::image(image) else {
            continue;
        };
        let source = format!("{}:PSP_GAME/USRDIR/Data.wad", image.display());
        let mut archive = oag_assets::Archive::open(&source).expect("opening the archive");
        let mut hulls = 0;
        for team in [
            "AG_Systems",
            "Assegai",
            "Auricom",
            "EGX",
            "Feisar",
            "Goteki",
            "Harimau",
            "Icaras",
            "Mirage",
            "Piranha",
            "Qirex",
            "Triakis",
            "Van-Uber",
            "Zone",
        ] {
            let Ok(model) = archive.read_name(&format!(r"Data\Ships\{team}\Ship.vex")) else {
                continue;
            };
            let Some((hull, ..)) = Occluder::of_model(&model) else {
                continue;
            };
            hulls += 1;
            for _ in 0..400 {
                let direction = Vec3::new(
                    rng.next_f32() - 0.5,
                    rng.next_f32() - 0.5,
                    rng.next_f32() - 0.5,
                );
                let (right, up) = direction.normalize_or(Vec3::Y).any_orthonormal_pair();
                for ring in hull.outline(direction.to_array()) {
                    let points: Vec<[f32; 2]> = ring
                        .iter()
                        .map(|slot| Vec3::from_array(hull.vertices[usize::from(*slot)]))
                        .map(|at| [at.dot(right), at.dot(up)])
                        .collect();
                    ear_clip(&points, &mut out, &mut remaining);
                    assert_eq!(out, plain_ear_clip(&points), "{team}, {direction}");
                }
            }
        }
        assert!(hulls >= 6, "only {hulls} craft of {}", image.display());
    }
}
