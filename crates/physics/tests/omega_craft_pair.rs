//! Omega's craft-against-craft response ([`oag_physics::pair::respond_by`] under Omega's laws),
//! held to what the original's logs say of the craft that was hit.
//!
//! The captures hold the player's body and its contact ring, not the other craft's, so only the
//! A side of a hit is checkable: the impulse the ring records is applied through the mass, and at
//! the contact point it turns the craft by the tensor's share. The other craft's velocity, and
//! with it `e` and the separating gate, is not in them
//! (`docs/ghidra/functions/ps4-omega-eu/craft-pair-contact.md`, "What the captured hits check").

use oag_core::math::{Mat3, Quat, Vec3};
use oag_physics::laws::{Laws, PairLaws};
use oag_physics::pair::{Side, resolve_by, respond_by};
use oag_physics::params::Dimensions;
use oag_physics::ship::{Body, ShipState};

/// Omega's pair laws with `e = 1.0`, the global file's `shipShipCofR`.
fn omega() -> Laws {
    Laws {
        momentum_rides_body: true,
        pair: PairLaws {
            restitution_plus_one: 2.0,
            spins: true,
            immovability: true,
            from_both_sides: false,
        },
        ..Laws::PULSE
    }
}

/// The inverse inertia diagonal the captured bodies hold at `+0x170`, on `(left, up, forward)`.
const INVERSE_INERTIA: [f32; 3] = [0.0577, 0.0417, 0.0577];

/// A craft built from the body rows a capture holds (`+0x10`, `+0x20`, `+0x30`: left, up,
/// forward) and its stored rate (`+0x1b0`), the mapping `pair/tests.rs`'s `captured` uses.
fn captured(
    position: [f32; 3],
    velocity: [f32; 3],
    rate: [f32; 3],
    rows: [[f32; 3]; 3],
) -> ShipState {
    let row = |r: [f32; 3]| Vec3::from_array(r);
    let orientation = Quat::from_mat3(&Mat3::from_cols(-row(rows[0]), row(rows[1]), -row(rows[2])));
    ShipState {
        body: Body {
            position: Vec3::from_array(position),
            orientation,
            linear_velocity: Vec3::from_array(velocity),
            angular_velocity: -(orientation * Vec3::new(-rate[0], rate[1], -rate[2])),
            mass: 1.0,
            inertia: Vec3::new(
                1.0 / INVERSE_INERTIA[0],
                1.0 / INVERSE_INERTIA[1],
                1.0 / INVERSE_INERTIA[2],
            ),
            ..Body::default()
        },
        ..ShipState::default()
    }
}

/// The stored rate (`+0x1b0`) a craft's angular velocity is, the inverse of [`captured`]'s map.
fn stored_rate(body: &Body) -> [f32; 3] {
    let v = -(body.orientation.inverse() * body.angular_velocity);
    [-v.x, v.y, -v.z]
}

/// A craft of unit mass with the same inertia, level and facing along `-z`.
fn partner(position: Vec3, velocity: Vec3) -> ShipState {
    captured(
        position.to_array(),
        velocity.to_array(),
        [0.0; 3],
        [[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]],
    )
}

/// Resolves a hit on `a` whose ring record holds `impulse`, at `point`: the partner sits at the
/// far side of the midpoint and closes at whatever speed makes `j` equal the record's. Returns
/// the craft after the hit and the impulse it took.
fn hit(mut a: ShipState, point: Vec3, impulse: Vec3) -> (ShipState, f32) {
    let normal = impulse.normalize();
    let centre = a.body.position + (point - a.body.position) * 2.0;
    let trial = |closing: f32| {
        let mut a = a;
        let mut b = partner(centre, a.body.velocity_at(point) + normal * closing);
        respond_by(
            &omega(),
            (&mut a, 0.0),
            (&mut b, 0.0),
            (normal, point, 0.01),
        )
        .expect("a closing pair resolves")
        .impulse
    };
    // `j` is linear in the closing speed: one trial gives `D`.
    let per_unit = trial(10.0) / 10.0;
    let mut b = partner(
        centre,
        a.body.velocity_at(point) + normal * (impulse.length() / per_unit),
    );
    let contact = respond_by(
        &omega(),
        (&mut a, 0.0),
        (&mut b, 0.0),
        (normal, point, 0.01),
    )
    .expect("the hit resolves");
    (a, contact.impulse_a)
}

/// A craft at rest on the grid struck head on, `|J| = 98.96`. Its logged velocity after the step
/// is the impulse through unit mass to four digits, and the logged stored rate moves by the
/// tensor's `0.1` share of `r x J`, all three components.
#[test]
fn a_nose_on_hit_turns_the_struck_craft_as_the_capture_does() {
    let rows = [
        [-0.9997, 0.0163, 0.0182],
        [0.0167, 0.9996, 0.0209],
        [-0.0178, 0.0212, -0.9996],
    ];
    let a = captured(
        [-289.9965, 196.6032, -288.3308],
        [0.0107, -0.0019, 0.0996],
        [0.0, -0.0008, 0.0],
        rows,
    );
    let before = stored_rate(&a.body);
    let (after, paid) = hit(
        a,
        Vec3::new(-289.734, 196.473, -283.841),
        Vec3::new(-1.766, 2.099, -98.926),
    );
    assert!((paid - 98.964).abs() < 0.05, "the craft took {paid}");
    // The logged row after the step: (-1.7553, 2.0967, -98.826).
    let v = after.body.linear_velocity;
    assert!(
        (v - Vec3::new(-1.7553, 2.0967, -98.826)).length() < 0.02,
        "{v}"
    );
    // The logged rate after the step less before: (0.0185, -0.0753, 0.0006).
    let rate = stored_rate(&after.body);
    for (got, (was, logged)) in rate
        .iter()
        .zip(before.iter().zip([0.0185_f32, -0.0753, 0.0006]))
    {
        assert!(
            (got - was - logged).abs() < 0.0006,
            "stored rate {rate:?} from {before:?}, the capture moved it by {logged}"
        );
    }
}

/// A shove from a craft standing on the grid, `|J| = 5.08`. Yaw is the one rate the hover
/// forces leave alone over the step; the logged `-0.0101` is the law's `-0.0099`.
#[test]
fn a_shove_on_the_grid_yaws_the_craft_as_the_capture_does() {
    let rows = [
        [-1.0, 0.0069, 0.0],
        [0.0069, 0.999, 0.0451],
        [0.0003, 0.0451, -0.999],
    ];
    let a = captured([-301.277, 194.5455, -216.527], [0.0; 3], [0.0; 3], rows);
    let (after, _) = hit(
        a,
        Vec3::new(-300.445, 194.395, -211.829),
        Vec3::new(-0.39, 0.232, -5.061),
    );
    let yaw = stored_rate(&after.body)[1];
    assert!((yaw - -0.0101).abs() < 0.0004, "yaw rate {yaw}");
    let v = after.body.linear_velocity;
    assert!(
        (v.x - -0.383).abs() < 0.02 && (v.z - -5.0465).abs() < 0.02,
        "{v}"
    );
}

/// `e = 1` between equal craft meeting head on at their centres: the closing speed comes back
/// out as a parting one, and no one turns.
#[test]
fn equal_craft_meeting_head_on_rebound_elastically() {
    let normal = Vec3::new(0.0, 0.0, -1.0);
    let meet = |laws: &Laws| {
        let mut a = partner(Vec3::new(0.0, 0.0, -2.0), Vec3::new(0.0, 0.0, 60.0));
        let mut b = partner(Vec3::new(0.0, 0.0, 2.0), Vec3::new(0.0, 0.0, -40.0));
        respond_by(
            laws,
            (&mut a, 0.0),
            (&mut b, 0.0),
            (normal, Vec3::ZERO, 0.5),
        )
        .expect("resolves");
        (a, b)
    };
    let (a, b) = meet(&omega());
    assert!((a.body.linear_velocity.z - -40.0).abs() < 1e-3);
    assert!((b.body.linear_velocity.z - 60.0).abs() < 1e-3);
    assert!(a.body.angular_velocity.length() < 1e-6 && b.body.angular_velocity.length() < 1e-6);

    // Pulse's `1.1` gives back a twentieth less than it took.
    let (a, _) = meet(&Laws::PULSE);
    assert!((a.body.linear_velocity.z - 5.0).abs() < 1e-3);
}

/// A hit off the centre turns both craft under Omega's laws and neither under Pulse's.
#[test]
fn an_off_centre_hit_spins_under_omega_and_not_under_pulse() {
    let (point, normal) = (Vec3::new(1.0, 0.0, -4.0), Vec3::new(0.0, 0.0, 1.0));
    let run = |laws: &Laws| {
        let mut a = partner(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -50.0));
        let mut b = partner(Vec3::new(0.5, 0.0, -8.0), Vec3::ZERO);
        respond_by(laws, (&mut a, 0.0), (&mut b, 0.0), (normal, point, 0.1)).expect("resolves");
        (a.body.angular_velocity, b.body.angular_velocity)
    };
    let (a, b) = run(&omega());
    assert!(a.length() > 1e-3 && b.length() > 1e-3);
    assert_eq!(run(&Laws::PULSE), (Vec3::ZERO, Vec3::ZERO));
}

/// A sturdier craft takes `1 - 0.8 d` of the impulse and is pushed `0.25 - 0.2 d` of the depth;
/// the other takes all of it and `0.25 + 0.2 d`. With no difference, or under Pulse's laws, a
/// quarter each.
#[test]
fn the_sturdier_craft_takes_less_impulse_and_is_pushed_less() {
    let run = |laws: &Laws, immovable: f32, other: f32| {
        let mut a = partner(Vec3::new(0.0, 0.0, -2.0), Vec3::new(0.0, 0.0, 30.0));
        let mut b = partner(Vec3::new(0.0, 0.0, 2.0), Vec3::new(0.0, 0.0, -30.0));
        let normal = Vec3::new(0.0, 0.0, -1.0);
        let contact = respond_by(
            laws,
            (&mut a, immovable),
            (&mut b, other),
            (normal, Vec3::ZERO, 1.0),
        )
        .expect("resolves");
        (a, b, contact)
    };
    let (a, b, contact) = run(&omega(), 0.4, 0.0);
    assert!((contact.impulse_a / contact.impulse_b - 0.68).abs() < 1e-5);
    // A is pushed back along -z by 0.25 - 0.08 of the depth, B along +z by 0.25 + 0.08.
    assert!((a.body.position.z - (-2.0 - 0.17)).abs() < 1e-5);
    assert!((b.body.position.z - (2.0 + 0.33)).abs() < 1e-5);

    let (a, b, contact) = run(&omega(), 0.4, 0.4);
    assert_eq!(contact.impulse_a, contact.impulse_b);
    assert!((a.body.position.z - -2.25).abs() < 1e-5 && (b.body.position.z - 2.25).abs() < 1e-5);

    let (a, _, contact) = run(&Laws::PULSE, 0.4, 0.0);
    assert_eq!(contact.impulse_a, contact.impulse_b);
    assert!((a.body.position.z - -2.25).abs() < 1e-5);
}

/// The shape test is the same: `resolve_by` finds the contact `pair::overlap` does.
#[test]
fn resolve_by_finds_the_contact_the_shape_test_does() {
    let hull = Dimensions {
        width: 4.0,
        height: 2.0,
        length: 8.0,
        ..Dimensions::default()
    };
    let mut a = partner(Vec3::ZERO, Vec3::new(0.0, 0.0, -30.0));
    let mut b = partner(Vec3::new(0.0, 0.0, -5.0), Vec3::ZERO);
    let contact = resolve_by(
        &omega(),
        Side {
            ship: &mut a,
            size: &hull,
            immovability: 0.0,
        },
        Side {
            ship: &mut b,
            size: &hull,
            immovability: 0.0,
        },
    )
    .expect("the hulls overlap");
    assert!(contact.depth > 0.0 && contact.impulse > 0.0);
}

// ---- the original's own pairs, both craft logged ----
//
// Pairs placed on the 2048 Altima start straight in a Single Race, the Qirex2048 player and the
// field's craft against each other (`docs/ghidra/functions/ps4-omega-eu/craft-pair-contact.md`). Each entry is one contact step: both craft's body one
// step's impulse before the end (velocity and stored rate with the ring's impulse taken back
// out), the ring's point and impulse, and the logged state after.

/// One craft of a captured pair.
struct Craft {
    position: [f32; 3],
    velocity: [f32; 3],
    rate: [f32; 3],
    rows: [[f32; 3]; 3],
    impulse: [f32; 3],
    velocity_after: [f32; 3],
    rate_after: [f32; 3],
}

/// One captured contact step.
struct Hit {
    name: &'static str,
    immovability: [f32; 2],
    point: [f32; 3],
    a: Craft,
    b: Craft,
}

fn captured_hits() -> Vec<Hit> {
    vec![
        Hit {
            name: "side-5",
            immovability: [0.4, 0.4],
            point: [354.31796, 2.7764158, 91.17825],
            a: Craft {
                position: [356.42953, 2.7770677, 91.217865],
                velocity: [-2.6372776, 6.457405, -19.406729],
                rate: [0.009856574, -0.00023264554, 0.0012303339],
                rows: [
                    [-0.9908886, 0.00043731125, 0.13468346],
                    [0.00019479777, 0.99999833, -0.0018137909],
                    [-0.13468403, -0.0017710286, -0.99088705],
                ],
                impulse: [3.3578656, -0.001366495, -0.40461066],
                velocity_after: [0.72058797, 6.4560385, -19.81134],
                rate_after: [0.009855629, 0.0038814663, 0.0012522183],
            },
            b: Craft {
                position: [352.2064, 2.7757638, 91.13864],
                velocity: [-1.0229099, 6.368043, -35.211914],
                rate: [0.010434536, 0.34081888, 0.0013245647],
                rows: [
                    [-0.9928183, 0.00040403084, 0.119631015],
                    [0.00019270262, 0.9999984, -0.0017780632],
                    [-0.119631544, -0.0017422405, -0.9928168],
                ],
                impulse: [-3.3578656, 0.001366495, 0.40461066],
                velocity_after: [-4.3807755, 6.3694096, -34.807304],
                rate_after: [0.010433897, 0.344933, 0.0013466105],
            },
        },
        Hit {
            name: "nose-40",
            immovability: [0.4, 0.4],
            point: [356.0507, 2.4731612, 88.61195],
            a: Craft {
                position: [356.51575, 2.4805539, 91.909355],
                velocity: [-5.340608, 2.826213, -39.292946],
                rate: [0.005044773, -0.000018835077, 0.0005529705],
                rows: [
                    [-0.99088913, 0.00048929796, 0.13467857],
                    [0.00018588675, 0.9999974, -0.0022654196],
                    [-0.13467935, -0.002219745, -0.99088675],
                ],
                impulse: [5.307296, 0.08878186, 39.30789],
                velocity_after: [-0.03331232, 2.9149947, 0.014945984],
                rate_after: [0.005057127, -0.0032694398, 0.0005501241],
            },
            b: Craft {
                position: [355.58563, 2.4657688, 85.31455],
                velocity: [-3.9573765, 2.9238086, 0.54336166],
                rate: [-0.0014873234, 0.10262656, 0.0027721133],
                rows: [
                    [0.13380413, 0.002238311, 0.99100524],
                    [0.00017010262, 0.9999974, -0.002281588],
                    [-0.9910078, 0.0004738585, 0.1338034],
                ],
                impulse: [-5.307296, -0.08878186, -39.30789],
                velocity_after: [-9.264672, 2.8350267, -38.76453],
                rate_after: [-0.001484525, 0.099375956, 0.0027845632],
            },
        },
        Hit {
            name: "unequal-tail-60",
            immovability: [0.4, 0.0],
            point: [355.8546, 2.4435697, 87.044815],
            a: Craft {
                position: [356.49582, 2.4543366, 91.7625],
                velocity: [-12.024209, 1.3518755, -88.467026],
                rate: [0.002824824, -0.00003772448, 0.00016632065],
                rows: [
                    [-0.9908893, 0.00049208966, 0.13467798],
                    [0.00018303399, 0.9999973, -0.0023071473],
                    [-0.13467875, -0.002261477, -0.99088675],
                ],
                impulse: [5.3183866, 0.08930443, 39.129547],
                velocity_after: [-6.7058225, 1.44118, -49.33748],
                rate_after: [0.0028248401, -0.000036053058, 0.0001663221],
            },
            b: Craft {
                position: [355.20593, 2.4326775, 82.27239],
                velocity: [-4.2038755, 1.5175287, -30.923538],
                rate: [0.0056154593, 0.043340705, 0.0005421567],
                rows: [
                    [-0.9908893, 0.00049208966, 0.13467798],
                    [0.00018303399, 0.9999973, -0.0023071473],
                    [-0.13467875, -0.002261477, -0.99088675],
                ],
                impulse: [-7.8211575, -0.13133006, -57.543457],
                velocity_after: [-12.025033, 1.3861986, -88.466995],
                rate_after: [0.0056154034, 0.0433344, 0.0005421512],
            },
        },
        Hit {
            name: "tail-120",
            immovability: [0.4, 0.4],
            point: [355.85443, 2.4435663, 87.04349],
            a: Craft {
                position: [356.46576, 2.4538317, 91.54133],
                velocity: [-15.993318, 1.2943609, -117.66939],
                rate: [0.0030320343, -0.000036479887, 0.00016649731],
                rows: [
                    [-0.9908893, 0.00049208966, 0.13467798],
                    [0.00018303399, 0.9999973, -0.0023071473],
                    [-0.13467875, -0.002261477, -0.99088675],
                ],
                impulse: [15.7246065, 0.26404193, 115.69237],
                velocity_after: [-0.2687111, 1.5584028, -1.9770203],
                rate_after: [0.0030320107, -0.000033230324, 0.00016650013],
            },
            b: Craft {
                position: [355.24307, 2.4333012, 82.54564],
                velocity: [-0.2695198, 1.568008, -1.9769363],
                rate: [0.0048337327, 0.05260176, 0.00037575496],
                rows: [
                    [-0.9908893, 0.00049208966, 0.13467798],
                    [0.00018303399, 0.9999973, -0.0023071473],
                    [-0.13467875, -0.002261477, -0.99088675],
                ],
                impulse: [-15.7246065, -0.26404193, -115.69237],
                velocity_after: [-15.994126, 1.303966, -117.669304],
                rate_after: [0.0048338803, 0.052590795, 0.0003757454],
            },
        },
    ]
}

/// Both craft of the original's pairs take the impulse the ring recorded: the same `j` for both,
/// `e = 1`, the point rate with the stored rate's sign, the tensor's share at the contact, and the
/// immovability weights (the sturdier craft's `0.68`). Nine digits of agreement are not claimed:
/// the pre-impulse state is the logged one less the ring's impulse, one step of the craft's own
/// forces inside it.
#[test]
fn both_craft_of_a_captured_pair_take_the_logged_impulse() {
    for hit in captured_hits() {
        let mut a = captured(hit.a.position, hit.a.velocity, hit.a.rate, hit.a.rows);
        let mut b = captured(hit.b.position, hit.b.velocity, hit.b.rate, hit.b.rows);
        let point = Vec3::from_array(hit.point);
        let normal = Vec3::from_array(hit.a.impulse).normalize();
        let contact = respond_by(
            &omega(),
            (&mut a, hit.immovability[0]),
            (&mut b, hit.immovability[1]),
            (normal, point, 0.01),
        )
        .unwrap_or_else(|| panic!("{}: the pair did not resolve", hit.name));
        for (side, got, want) in [
            (
                "A",
                contact.impulse_a,
                Vec3::from_array(hit.a.impulse).length(),
            ),
            (
                "B",
                contact.impulse_b,
                Vec3::from_array(hit.b.impulse).length(),
            ),
        ] {
            assert!(
                (got - want).abs() < 0.005 * want,
                "{} {side}: took {got}, the original {want}",
                hit.name
            );
        }
        for (side, ship, craft) in [("A", &a, &hit.a), ("B", &b, &hit.b)] {
            let v = ship.body.linear_velocity;
            let want = Vec3::from_array(craft.velocity_after);
            assert!(
                (v - want).length() < 0.03 * want.length().max(1.0),
                "{} {side}: velocity {v:?}, the original {want:?}",
                hit.name
            );
        }
    }
}

/// The side hits turn the struck craft about the vertical by the tensor's share of `r x J`: the
/// stored yaw rate goes from the logged value before to the logged value after, on the player's
/// craft, which no steering touches.
#[test]
fn a_side_hit_turns_the_players_craft_as_the_original_does() {
    for hit in captured_hits() {
        let mut a = captured(hit.a.position, hit.a.velocity, hit.a.rate, hit.a.rows);
        let mut b = captured(hit.b.position, hit.b.velocity, hit.b.rate, hit.b.rows);
        let normal = Vec3::from_array(hit.a.impulse).normalize();
        respond_by(
            &omega(),
            (&mut a, hit.immovability[0]),
            (&mut b, hit.immovability[1]),
            (normal, Vec3::from_array(hit.point), 0.01),
        )
        .expect("the pair resolves");
        let rate = stored_rate(&a.body);
        let want = hit.a.rate_after;
        assert!(
            (rate[1] - want[1]).abs() < 0.0008,
            "{}: stored yaw rate {}, the original {}",
            hit.name,
            rate[1],
            want[1]
        );
    }
}
