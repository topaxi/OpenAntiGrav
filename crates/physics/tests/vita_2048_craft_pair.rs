//! Wipeout 2048's craft-against-craft response ([`oag_physics::pair::respond_by`] under 2048's
//! laws), held to both craft of contacts placed in the running original
//! (`docs/ghidra/functions/vita-2048-eu-v104/craft-pair-contact.md`). The state before a contact is
//! the logged one less the impulse and the push the original recorded, so what is held here is that
//! the law finds that same impulse, not an independent reading of the speed before.

// Captured numbers, kept as logged.
#![allow(clippy::excessive_precision)]

use oag_core::math::{Mat3, Quat, Vec3};
use oag_physics::laws::{Laws, PairLaws};
use oag_physics::pair::{PairContact, respond_by};
use oag_physics::ship::{Body, ShipState};

/// 2048's pair laws with `e = 1.0`, the global file's `shipShipCofR`.
fn vita() -> Laws {
    Laws {
        pair: PairLaws {
            restitution_plus_one: 2.0,
            spins: true,
            immovability: true,
            from_both_sides: false,
        },
        ..Laws::PULSE
    }
}

/// The inverse inertia diagonal the captured bodies hold at `+0x120`, on `(left, up, forward)`.
const INVERSE_INERTIA: [f32; 3] = [0.057_692_308, 0.041_666_668, 0.057_692_308];

/// A craft built from the body rows a capture holds (`+0x08`, `+0x18`, `+0x28`: left, up,
/// forward) and its stored rate (`+0x1a0`), the mapping `pair/tests.rs`'s `captured` uses.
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

/// The stored rate (`+0x1a0`) a craft's angular velocity is, the inverse of [`captured`]'s map.
fn stored_rate(body: &Body) -> [f32; 3] {
    let v = -(body.orientation.inverse() * body.angular_velocity);
    [-v.x, v.y, -v.z]
}

/// One craft of a captured contact, before and after.
struct Craft {
    position: [f32; 3],
    velocity: [f32; 3],
    rate: [f32; 3],
    rows: [[f32; 3]; 3],
    position_after: [f32; 3],
    velocity_after: [f32; 3],
    rate_after: [f32; 3],
}

/// One captured contact.
struct Hit {
    name: &'static str,
    immovability: [f32; 2],
    point: [f32; 3],
    normal_a_to_b: [f32; 3],
    depth: f32,
    a: Craft,
    b: Craft,
}

/// Each contact resolved, and how far the worst craft is from the original's: velocity, position,
/// stored rate.
fn resolve(hit: &Hit, laws: &Laws) -> (Option<PairContact>, [f32; 3]) {
    let ship = |c: &Craft| captured(c.position, c.velocity, c.rate, c.rows);
    let (mut a, mut b) = (ship(&hit.a), ship(&hit.b));
    let contact = respond_by(
        laws,
        (&mut a, hit.immovability[0]),
        (&mut b, hit.immovability[1]),
        (
            -Vec3::from_array(hit.normal_a_to_b),
            Vec3::from_array(hit.point),
            hit.depth,
        ),
    );
    let mut miss = [0.0_f32; 3];
    for (ship, craft) in [(&a, &hit.a), (&b, &hit.b)] {
        for (worst, (got, want)) in miss.iter_mut().zip([
            (ship.body.linear_velocity, craft.velocity_after),
            (ship.body.position, craft.position_after),
            (Vec3::from_array(stored_rate(&ship.body)), craft.rate_after),
        ]) {
            *worst = worst.max((got - Vec3::from_array(want)).length());
        }
    }
    (contact, miss)
}

fn holds(hits: &[Hit], laws: &Laws) -> usize {
    hits.iter()
        .filter(|hit| {
            let (contact, miss) = resolve(hit, laws);
            println!("{}: {miss:?} {contact:?}", hit.name);
            contact.is_some() && miss[0] < 0.01 && miss[1] < 0.001 && miss[2] < 0.001
        })
        .count()
}

/// Tail, side and nose-on contacts, equal and unequal craft. Pulse's law fits none, and without
/// the weights only the equal ones are right.
#[test]
fn both_craft_leave_a_contact_as_the_original_leaves_them() {
    let hits = hits();
    assert_eq!(holds(&hits, &vita()), hits.len());
    assert_eq!(holds(&hits, &Laws::PULSE), 0, "Pulse's law fits none");
    let mut unweighted = vita();
    unweighted.pair.immovability = false;
    let equal = hits
        .iter()
        .filter(|h| h.immovability[0] == h.immovability[1])
        .count();
    assert_eq!(holds(&hits, &unweighted), equal);
}

fn hits() -> Vec<Hit> {
    vec![
        Hit {
            name: "tail-60, unequal",
            immovability: [0.40000001, 0.0],
            point: [298.86652, 27.059906, 1622.943],
            normal_a_to_b: [-0.305181, -0.157967, -0.93910116],
            depth: 2.0498762130737305,
            a: Craft {
                position: [300.51041, 27.557537, 1626.4248],
                velocity: [12.837077, 6.7935271, 39.231579],
                rate: [0.047836158, 0.063381753, 0.0028856027],
                rows: [
                    [0.93782389, -0.22111443, -0.26757208],
                    [0.16538127, 0.96236938, -0.21562514],
                    [0.305181, 0.157967, 0.93910116],
                ],
                position_after: [300.61676, 27.612585, 1626.7521],
                velocity_after: [24.402151, 12.779811, 74.819557],
                rate_after: [0.041375592, -0.01781193, 0.0075019179],
            },
            b: Craft {
                position: [297.22265, 26.562276, 1619.4612],
                velocity: [30.146616, 15.415859, 92.183891],
                rate: [-0.011733304, -0.15552178, 0.015841514],
                rows: [
                    [0.93782389, -0.22111443, -0.26757208],
                    [0.16538127, 0.96236938, -0.21562514],
                    [0.305181, 0.157967, 0.93910116],
                ],
                position_after: [297.0162, 26.455418, 1618.8259],
                velocity_after: [13.139153, 6.6125002, 39.848625],
                rate_after: [-0.021233805, -0.27491993, 0.022629969],
            },
        },
        Hit {
            name: "side-20, unequal",
            immovability: [0.40000001, 0.0],
            point: [299.16852, 26.02688, 1618.5642],
            normal_a_to_b: [-0.93782389, 0.22111443, 0.26757208],
            depth: 0.7165830135345459,
            a: Craft {
                position: [300.8961, 25.849484, 1619.0974],
                velocity: [19.325423, 10.077028, 59.517398],
                rate: [-0.00086872759, -0.18120033, 0.010059296],
                rows: [
                    [0.93782389, -0.22111443, -0.26757208],
                    [0.16538127, 0.96236938, -0.21562514],
                    [0.305181, 0.157967, 0.93910116],
                ],
                position_after: [301.01035, 25.822548, 1619.0648],
                velocity_after: [28.489613, 7.9163513, 56.902748],
                rate_after: [0.0024633761, -0.13933088, 0.0076778806],
            },
            b: Craft {
                position: [297.44092, 26.204278, 1618.0308],
                velocity: [31.939916, 6.0557375, 51.73613],
                rate: [-0.0070174571, -0.0034177741, 0.0027004359],
                rows: [
                    [0.93782389, -0.22111443, -0.26757208],
                    [0.16538127, 0.96236938, -0.21562514],
                    [0.305181, 0.157967, 0.93910116],
                ],
                position_after: [297.21915, 26.256565, 1618.0941],
                velocity_after: [18.463165, 9.2332039, 55.581203],
                rate_after: [-0.002116512, 0.058164485, -0.00079953554],
            },
        },
        Hit {
            name: "side-20-right",
            immovability: [0.0, 0.0],
            point: [275.75348, 17.49139, 1548.5996],
            normal_a_to_b: [-0.90786439, 0.14982906, 0.39157823],
            depth: 0.7166111469268799,
            a: Craft {
                position: [277.53428, 17.325663, 1548.9184],
                velocity: [10.745365, 5.8645339, 59.824379],
                rate: [0.012335126, 0.0021935646, 4.2195589e-05],
                rows: [
                    [0.90786451, -0.14982907, -0.39157829],
                    [0.11266813, 0.9867962, -0.11635825],
                    [0.40384176, 0.061519124, 0.91275811],
                ],
                position_after: [277.69693, 17.29882, 1548.8483],
                velocity_after: [23.530472, 3.7545485, 54.309933],
                rate_after: [0.015671745, 0.061461046, -0.0013281778],
            },
            b: Craft {
                position: [273.97267, 17.657116, 1548.2808],
                velocity: [24.813974, 3.6855688, 56.465168],
                rate: [0.1635784, -0.26324091, -0.054291222],
                rows: [
                    [0.90786451, -0.14982907, -0.39157829],
                    [0.11266813, 0.9867962, -0.11635825],
                    [0.40384176, 0.061519124, 0.91275811],
                ],
                position_after: [273.81003, 17.683958, 1548.351],
                velocity_after: [12.028868, 5.7955542, 61.979614],
                rate_after: [0.16691501, -0.20397343, -0.055661749],
            },
        },
        Hit {
            name: "side-5, unequal",
            immovability: [0.40000001, 0.0],
            point: [298.62891, 25.924187, 1617.6919],
            normal_a_to_b: [-0.93782389, 0.22111443, 0.26757208],
            depth: 0.21670985221862793,
            a: Craft {
                position: [300.2857, 25.53355, 1617.2192],
                velocity: [18.727722, 9.5950295, 57.812542],
                rate: [-0.022552933, -0.14800465, 0.0052921607],
                rows: [
                    [0.93782389, -0.22111443, -0.26757208],
                    [0.16538127, 0.96236938, -0.21562514],
                    [0.305181, 0.157967, 0.93910116],
                ],
                position_after: [300.32025, 25.525404, 1617.2094],
                velocity_after: [21.194447, 9.0134401, 57.108757],
                rate_after: [-0.022552919, -0.14800449, 0.0052923178],
            },
            b: Craft {
                position: [296.97207, 26.314822, 1618.1646],
                velocity: [21.686386, 8.4662871, 54.659213],
                rate: [-0.005404709, -0.0012032299, 0.0030341171],
                rows: [
                    [0.93782389, -0.22111443, -0.26757208],
                    [0.16538127, 0.96236938, -0.21562514],
                    [0.305181, 0.157967, 0.93910116],
                ],
                position_after: [296.905, 26.330635, 1618.1837],
                velocity_after: [18.058849, 9.3215656, 55.694191],
                rate_after: [-0.0054046712, -0.0012027608, 0.0030341446],
            },
        },
        Hit {
            name: "nose-on-40",
            immovability: [0.0, 0.0],
            point: [280.12119, 18.325394, 1553.4146],
            normal_a_to_b: [-0.42500073, -0.095496811, -0.90014154],
            depth: 1.3830852508544922,
            a: Craft {
                position: [282.16967, 18.685566, 1557.0567],
                velocity: [-10.545658, -4.230762, -21.813036],
                rate: [0.076815174, -0.22407735, -0.033884554],
                rows: [
                    [-0.90176731, 0.13110071, 0.41185972],
                    [0.078677908, 0.98675883, -0.14183378],
                    [-0.42500073, -0.095496811, -0.90014154],
                ],
                position_after: [282.31662, 18.718586, 1557.3679],
                velocity_after: [8.1948643, -0.019804001, 17.87895],
                rate_after: [0.07955838, -0.27975225, -0.035882175],
            },
            b: Craft {
                position: [278.0727, 17.965223, 1549.7723],
                velocity: [8.3451796, 0.5993948, 18.003489],
                rate: [-0.079766339, -0.0029225263, 0.019132663],
                rows: [
                    [0.90176731, -0.13110071, -0.41185972],
                    [0.078677908, 0.98675883, -0.14183378],
                    [0.42500073, 0.095496811, 0.90014154],
                ],
                position_after: [277.92575, 17.932203, 1549.4611],
                velocity_after: [-10.395343, -3.6115632, -21.688498],
                rate_after: [-0.082513943, -0.058588341, 0.02112993],
            },
        },
        Hit {
            name: "nose-on-40, unequal",
            immovability: [0.40000001, 0.0],
            point: [279.56284, 17.356178, 1551.1416],
            normal_a_to_b: [-0.40384176, -0.061519124, -0.91275811],
            depth: 1.383143424987793,
            a: Craft {
                position: [281.52464, 17.56859, 1554.8425],
                velocity: [-9.3445711, -1.3403283, -21.151228],
                rate: [-0.034395096, 0.24236959, 0.00059697271],
                rows: [
                    [-0.90786451, 0.14982907, 0.39157829],
                    [0.11266813, 0.9867962, -0.11635825],
                    [-0.40384176, -0.061519124, -0.91275811],
                ],
                position_after: [281.6196, 17.583055, 1555.0571],
                velocity_after: [2.4419975, 0.4551754, 5.4886284],
                rate_after: [-0.032321811, 0.20551479, -0.00025495375],
            },
            b: Craft {
                position: [277.60105, 17.143768, 1547.4405],
                velocity: [8.0400581, 1.2292957, 18.105793],
                rate: [0.0035917873, -0.00095873889, 8.1512616e-05],
                rows: [
                    [0.90786451, -0.14982907, -0.39157829],
                    [0.11266813, 0.9867962, -0.11635825],
                    [0.40384176, 0.061519124, 0.91275811],
                ],
                position_after: [277.41672, 17.115688, 1547.0239],
                velocity_after: [-9.2931328, -1.4111512, -21.070469],
                rate_after: [0.00053838664, -0.055143852, 0.0013340206],
            },
        },
    ]
}
