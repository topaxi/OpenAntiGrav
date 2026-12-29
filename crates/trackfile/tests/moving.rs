//! Collision that moves (`docs/formats/track-file.md`, "Moving collision"): it reads back bit for
//! bit and byte-stable beside the art its animation moves, a file without it is what it was, and
//! every way it is refused names the object and says what to change.

use oag_trackfile::art::motion::{
    Animation, Back, Channel, Interpolation, Keys, Repeat, Target, Trs,
};
use oag_trackfile::moving::{FASTEST, LONGEST, MOST_PARTS, Mover, Part};
use oag_trackfile::sends::{On, Send};
use oag_trackfile::{Track, Trapped, from_parts, to_parts};
use oag_vex::collision::{CollisionGeometry, CollisionMesh, CollisionNode, SurfaceKind};
use oag_vex::track::{Junction, Path};

use crate::art::{art, with_art};
use crate::motion::rejson;

const NONE: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// A slab 20 long, 40 wide and 1 thick round its own origin.
fn slab(kind: SurfaceKind, name: &str, index: usize) -> CollisionNode {
    let mut vertices = Vec::new();
    for corner in 0..8 {
        let end = |bit: usize, half: f32| if corner & bit == 0 { -half } else { half };
        vertices.push([end(1, 10.0), end(2, 0.5), end(4, 20.0)]);
    }
    let triangles = [
        [0, 1, 3],
        [0, 3, 2],
        [4, 6, 7],
        [4, 7, 5],
        [0, 4, 5],
        [0, 5, 1],
        [2, 3, 7],
        [2, 7, 6],
        [0, 2, 6],
        [0, 6, 4],
        [1, 5, 7],
        [1, 7, 3],
    ];
    CollisionNode {
        kind,
        node_index: index,
        name: Some(name.into()),
        geometry: CollisionGeometry {
            version: 1,
            meshes: vec![CollisionMesh {
                vertex_scalars: vec![1.0; 8],
                vertices,
                triangles: triangles.to_vec(),
                chunks: Vec::new(),
            }],
        },
    }
}

fn part(node: usize, moves: Vec<(f32, [f32; 3])>) -> Part {
    Part {
        node,
        translation: moves.first().map_or([0.0; 3], |key| key.1),
        rotation: NONE,
        moves,
        turns: Vec::new(),
        carries: true,
    }
}

fn mover(name: &str, parts: Vec<Part>) -> Mover {
    Mover {
        name: name.into(),
        repeat: Repeat::Loop,
        on: None,
        on_value: None,
        back: None,
        parts,
    }
}

/// A lift whose picture moves with it, a gate that turns open on a channel, and a floor that
/// slides away under a craft. The lift is node 2, the gate 3, the floor 4.
fn moving() -> Track {
    let mut a = art();
    let lift = vec![
        (0.0, [1.0, 0.1, 0.0]),
        (2.0, [1.0, 30.0, 0.0]),
        (4.0, [1.0, 0.1, 0.0]),
    ];
    a.meshes[1].transform = Some(Trs {
        translation: lift[0].1,
        ..Trs::IDENTITY
    });
    a.animations = vec![Animation {
        name: "lift".into(),
        repeat: Repeat::Loop,
        on: None,
        on_value: None,
        back: None,
        moves_collision: true,
        channels: vec![Channel {
            target: Target::Mesh(1),
            interpolation: Interpolation::Linear,
            times: lift.iter().map(|key| key.0).collect(),
            keys: Keys::Translation(lift.iter().map(|key| key.1).collect()),
        }],
    }];
    let mut t = with_art(a);
    assert_eq!(t.nodes.len(), 2);
    t.nodes.push(slab(SurfaceKind::Floor, "lift", 2));
    t.nodes.push(slab(SurfaceKind::Wall, "gate", 3));
    t.nodes.push(slab(SurfaceKind::Floor, "slide", 4));
    let h = std::f32::consts::FRAC_1_SQRT_2;
    let gate = Mover {
        repeat: Repeat::Clamp,
        on: Some("test.gate/open".into()),
        on_value: Some(2.0),
        back: Some(Back {
            on: "test.gate/open".into(),
            value: Some(3.0),
            gives_way: 40.0,
        }),
        ..mover(
            "gate",
            vec![Part {
                translation: [50.0, 5.0, 0.0],
                turns: vec![(0.0, NONE), (1.0, [0.0, h, 0.0, h]), (3.0, NONE)],
                ..part(3, Vec::new())
            }],
        )
    };
    let slide = Part {
        carries: false,
        ..part(
            4,
            vec![
                (0.0, [0.0; 3]),
                (1.0 / 3.0, [0.0, 0.0, 9.0]),
                (3.0, [0.0; 3]),
            ],
        )
    };
    t.movers = vec![
        mover("lift", vec![part(2, lift)]),
        gate,
        mover("slide", vec![slide]),
    ];
    t.trapped = Trapped::Destroyed;
    t
}

fn bits(track: &Track) -> Vec<u32> {
    let parts = track.movers.iter().flat_map(|mover| &mover.parts);
    parts
        .flat_map(|part| {
            let moves = part.moves.iter().flat_map(|(t, k)| [*t, k[0], k[1], k[2]]);
            let turns = part
                .turns
                .iter()
                .flat_map(|(t, k)| [*t, k[0], k[1], k[2], k[3]]);
            let rest = part.translation.into_iter().chain(part.rotation);
            moves.chain(turns).chain(rest).map(f32::to_bits)
        })
        .collect()
}

#[test]
fn moving_collision_reads_back_bit_for_bit_and_stays_byte_stable() {
    let track = moving();
    let p = to_parts(&track, "t.glb").expect("writable");
    assert!(
        p.manifest.contains("trapped = \"destroyed\""),
        "{}",
        p.manifest
    );
    let loaded = from_parts(&p.manifest, &p.glb).expect("reads");
    assert!(loaded.unread.is_empty(), "{:?}", loaded.unread);
    assert_eq!(loaded.track, track);
    assert_eq!(bits(&loaded.track), bits(&track));
    assert_eq!(to_parts(&loaded.track, "t.glb").unwrap(), p);
}

/// One glTF animation for the lift and its picture, so any glTF viewer plays them together.
#[test]
fn a_collider_and_its_picture_share_one_animation() {
    let p = to_parts(&moving(), "t.glb").unwrap();
    rejson(&p.glb, |doc| {
        let animations = doc["animations"].as_array().unwrap();
        let names: Vec<_> = animations.iter().map(|a| a["name"].as_str()).collect();
        assert_eq!(names, [Some("lift"), Some("gate"), Some("slide")]);
        let nodes: Vec<_> = animations[0]["channels"]
            .as_array()
            .unwrap()
            .iter()
            .map(|ch| {
                let at = ch["target"]["node"].as_u64().unwrap() as usize;
                doc["nodes"][at]["name"].as_str().unwrap()
            })
            .collect();
        assert_eq!(nodes, ["oag/art/1", "oag/collision/2"]);
    });
}

/// The picture's keys count for how long the animation is, or the two would drift apart.
#[test]
fn an_animation_is_as_long_as_the_longest_thing_it_moves() {
    let mut t = moving();
    assert_eq!(t.mover_seconds(&t.movers[0]), 4.0);
    let channel = &mut t.art.as_mut().unwrap().animations[0].channels[0];
    channel.times[2] = 6.0;
    assert_eq!(t.mover_seconds(&t.movers[0]), 6.0);
}

#[test]
fn a_file_without_it_says_nothing_of_it() {
    let p = to_parts(&with_art(art()), "t.glb").unwrap();
    assert!(!p.manifest.contains("trapped"), "{}", p.manifest);
    let json = String::from_utf8_lossy(&p.glb);
    assert!(!json.contains("oag_carries"), "{json}");
    // Where a floor takes a craft along, which is what a file that is silent means.
    let mut t = moving();
    t.movers.pop();
    let p = to_parts(&t, "t.glb").unwrap();
    assert!(!String::from_utf8_lossy(&p.glb).contains("oag_carries"));
}

/// Standing still, a turned and moved collider's vertices are where its first keys put them, and
/// the ones that never moved are untouched.
#[test]
fn what_moves_can_be_left_standing_where_it_starts() {
    let mut t = moving();
    let h = std::f32::consts::FRAC_1_SQRT_2;
    // A quarter turn about Y takes +X to -Z.
    t.movers[1].parts[0].turns[0].1 = [0.0, h, 0.0, h];
    let before = t.nodes.clone();
    assert_eq!(t.stand_still(), 3);
    assert!(t.movers.is_empty());
    assert_eq!(t.nodes[..2], before[..2]);
    let corner = |node: usize| t.nodes[node].geometry.meshes[0].vertices[7];
    assert_eq!(corner(2), [11.0, 0.6, 20.0]);
    let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4);
    assert!(near(corner(3), [70.0, 5.5, -10.0]), "{:?}", corner(3));
    to_parts(&t, "t.glb").expect("a still track");
}

#[test]
fn a_start_plays_again_only_what_ends_where_it_began() {
    let mut t = moving();
    assert!(t.movers[1].plays_again(&t.nodes));
    assert!(!t.movers[0].plays_again(&t.nodes), "a loop never ends");
    t.movers[1].parts[0].turns.pop();
    assert!(!t.movers[1].plays_again(&t.nodes));
    to_parts(&t, "t.glb").expect("a gate that stays open");
}

fn refused(change: impl FnOnce(&mut Track), says: &[&str]) {
    let mut t = moving();
    change(&mut t);
    let err = to_parts(&t, "t.glb").unwrap_err().to_string();
    for says in says {
        assert!(err.contains(says), "{says:?} is not in: {err}");
    }
}

#[test]
fn a_way_back_that_cannot_be_is_refused_with_what_to_change() {
    let gate = |change: fn(&mut Mover), says: &str| {
        refused(|t| change(&mut t.movers[1]), &["\"gate\"", says]);
    };
    gate(|m| m.repeat = Repeat::Loop, "a loop cannot go back");
    gate(
        |m| (m.on, m.on_value) = (None, None),
        "oag_off needs an oag_on",
    );
    let value = |m: &mut Mover, value| m.back.as_mut().unwrap().value = value;
    for same in [None, Some(2.0)] {
        refused(
            |t| value(&mut t.movers[1], same),
            &["one event would start it and send it back"],
        );
    }
    refused(
        |t| value(&mut t.movers[1], Some(f32::NAN)),
        &["oag_off_value is not a finite number"],
    );
    for seconds in [0.5, -1.0, 601.0, f32::NAN] {
        refused(
            |t| t.movers[1].back.as_mut().unwrap().gives_way = seconds,
            &["oag_gives_way is", "write 1 to 600 seconds, or 0"],
        );
    }
    gate(
        |m| m.back.as_mut().unwrap().on = "gate".into(),
        "oag_off \"gate\" is not a channel name",
    );
    let back = || {
        Some(Back {
            on: "test.gate/shut".into(),
            value: None,
            gives_way: Back::GIVES_WAY,
        })
    };
    // The picture of the lift says it goes back, and the lift does not.
    refused(
        |t| t.art.as_mut().unwrap().animations[0].back = back(),
        &["\"lift\"", "disagree"],
    );
    refused(
        |t| {
            t.movers.remove(0);
            t.art.as_mut().unwrap().animations[0].back = back();
        },
        &["\"lift\"", "it moves no collision"],
    );
}

#[test]
fn what_may_not_move_is_refused_by_its_name_with_what_to_change() {
    for (kind, says) in [
        (SurfaceKind::MagFloor, "an ordinary floor"),
        (SurfaceKind::Reset, "let it stand under the whole way"),
        (SurfaceKind::Cage, "tag it floor or wall"),
    ] {
        refused(
            |t| t.nodes[2].kind = kind,
            &["\"lift\" (oag/collision/2)", "cannot move", says],
        );
    }
    refused(
        |t| t.movers[1].parts[0].carries = false,
        &["\"gate\"", "oag_carries is for a floor that moves"],
    );
    refused(
        |t| t.movers[2].parts[0].node = 2,
        &["\"lift\"", "two animations move it"],
    );
    refused(|t| t.movers[2].name = "lift".into(), &["give each its own"]);
    refused(
        |t| t.movers[0].repeat = Repeat::Clamp,
        &["\"lift\"", "disagree on oag_loop"],
    );
    refused(
        |t| {
            for index in 0..MOST_PARTS as u16 {
                let node = t.nodes.len();
                t.nodes.push(slab(SurfaceKind::Floor, "many", node));
                let still = part(node, vec![(0.0, [f32::from(index), 0.0, 0.0])]);
                t.movers[0].parts.push(still);
            }
        },
        &["67 collision objects move, 64 may"],
    );
}

/// Everything that looks along an animation takes as long as it is, so one stray key far out would
/// hold a race up for good: the collider's own, or only its picture's.
#[test]
fn nothing_moves_for_longer_than_the_limit() {
    let late = |seconds: f32| {
        move |t: &mut Track| {
            let last = t.movers[2].parts[0].moves.last_mut().unwrap();
            last.0 = seconds;
        }
    };
    let mut t = moving();
    late(LONGEST)(&mut t);
    to_parts(&t, "t.glb").expect("at the limit");
    refused(
        late(1e9),
        &[
            "\"slide\"",
            "1000000000.0 s long",
            "120 is the most",
            "earlier",
        ],
    );
    let drawn_late = |t: &mut Track| {
        let channel = &mut t.art.as_mut().unwrap().animations[0].channels[0];
        channel.times[2] = 121.0;
    };
    refused(drawn_late, &["\"lift\"", "121.0 s long", "picture"]);
}

#[test]
fn a_loop_that_would_jump_is_refused() {
    refused(
        |t| t.movers[2].parts[0].moves[2].1 = [0.0, 0.0, 3.0],
        &["\"slide\"", "3.0 units from where it began", "clamp"],
    );
}

/// The limit is on the point that goes fastest: along a straight line, at the end of a gate that
/// turns, and where a turn and a move add up or cancel.
#[test]
fn nothing_goes_faster_than_the_limit() {
    let slide = |speed: f32| {
        move |t: &mut Track| {
            let there = [0.0, 0.0, speed];
            t.movers[2].parts[0].moves = vec![(0.0, [0.0; 3]), (1.0, there), (2.0, [0.0; 3])];
        }
    };
    let mut t = moving();
    slide(FASTEST)(&mut t);
    to_parts(&t, "t.glb").expect("at the limit");
    refused(
        slide(130.0),
        &[
            "\"slide\"",
            "130 units a second",
            "0.00 s and 1.00 s",
            "120 is the most",
        ],
    );

    // A quarter turn a second, in sixty keys: its far corner, 22.4 from the axis, goes 35.
    let turning = |seconds: f32, off: f32| {
        move |t: &mut Track| {
            let key = |i: usize| {
                let half = std::f32::consts::FRAC_PI_4 * i as f32 / 60.0;
                let (sin, cos) = half.sin_cos();
                (seconds * i as f32 / 60.0, [0.0, sin, 0.0, cos])
            };
            let part = &mut t.movers[1].parts[0];
            part.turns = (0..=60).map(key).collect();
            // Moved so that the point `off` along the gate's X stands still.
            part.moves = (0..=60)
                .map(|i| {
                    let (sin, cos) = (std::f32::consts::FRAC_PI_2 * i as f32 / 60.0).sin_cos();
                    (key(i).0, [50.0 - off * cos, 5.0, off * sin])
                })
                .collect();
        }
    };
    for (seconds, off, speed) in [(0.25, 0.0, "140 units"), (0.25, 10.0, "178 units")] {
        refused(turning(seconds, off), &["\"gate\"", speed]);
    }
    for (seconds, off) in [(0.3, 0.0), (0.4, 10.0)] {
        let mut t = moving();
        turning(seconds, off)(&mut t);
        to_parts(&t, "t.glb").unwrap_or_else(|e| panic!("{seconds} s about {off}: {e}"));
    }
    // One key pair for the whole quarter turn is fastest halfway: 1.05 times the even turn.
    refused(
        |t| {
            t.movers[1].parts[0].turns[1].0 = 0.29;
        },
        &["\"gate\"", "128 units"],
    );
}

/// What a file this crate did not write may hold.
#[test]
fn foreign_moving_collision_is_refused_by_name_on_read() {
    let p = to_parts(&moving(), "t.glb").unwrap();
    let at = |doc: &serde_json::Value, name: &str| {
        let nodes = doc["nodes"].as_array().unwrap();
        nodes.iter().position(|node| node["name"] == name).unwrap()
    };
    let read = |edit: &dyn Fn(&mut serde_json::Value), says: &[&str]| {
        let glb = rejson(&p.glb, edit);
        let err = from_parts(&p.manifest, &glb).unwrap_err().to_string();
        for says in says {
            assert!(err.contains(says), "{says:?} is not in: {err}");
        }
    };
    read(
        &|d| d["animations"][2]["samplers"][0]["interpolation"] = "STEP".into(),
        &["\"slide\"", "LINEAR"],
    );
    read(
        &|d| d["animations"][2]["channels"][0]["target"]["path"] = "scale".into(),
        &["\"slide\"", "keeps its size"],
    );
    read(
        &|d| {
            let node = at(d, "oag/collision/4");
            d["nodes"][node]["scale"] = vec![2.0, 1.0, 1.0].into();
        },
        &["\"slide\"", "apply the scale"],
    );
    read(
        &|d| {
            let node = at(d, "oag/collision/4");
            d["nodes"][node]["extras"]["oag_carries"] = "no".into();
        },
        &["\"slide\"", "write true or false"],
    );
    read(
        &|d| {
            let node = at(d, "oag/collision/0");
            d["nodes"][node]["extras"]["oag_carries"] = true.into();
        },
        &["oag/collision/0", "a floor that moves"],
    );
    read(
        &|d| {
            let node = at(d, "oag/collision/4");
            d["nodes"][node]["extras"]["oag_kind"] = "reset".into();
        },
        &["\"slide\"", "a reset surface cannot move"],
    );
    let manifest = p.manifest.replace("\"destroyed\"", "\"eaten\"");
    let err = from_parts(&manifest, &p.glb).unwrap_err().to_string();
    assert!(err.contains("\"put_back\" or \"destroyed\""), "{err}");
}

/// Our oval with the slab across the road at sample 22, `starts` aside, and a box at sample
/// `trigger` that moves it.
fn waiting(starts: f32, trigger: usize) -> Track {
    let mut t = oag_trackfile::fixture::oval();
    let road = t.ai.paths[0].points.clone();
    let node = t.nodes.len();
    t.nodes.push(slab(SurfaceKind::Wall, "gate", node));
    // On its edge, across the road.
    let h = std::f32::consts::FRAC_1_SQRT_2;
    let (at, across) = (road[22].pos, road[22].lateral);
    let place = |aside: f32| std::array::from_fn(|i| at[i] + across[i] * aside);
    t.movers = vec![Mover {
        repeat: Repeat::Clamp,
        on: Some(format!("{}/open", t.id)),
        ..mover(
            "gate",
            vec![Part {
                rotation: [0.0, 0.0, h, h],
                ..part(node, vec![(0.0, place(starts)), (1.0, place(60.0))])
            }],
        )
    }];
    let mut to_world = [0.0; 16];
    for axis in 0..4 {
        to_world[axis * 5] = 1.0;
    }
    to_world[12..15].copy_from_slice(&road[trigger].pos);
    t.channels = vec![format!("{}/open", t.id)];
    t.triggers = vec![oag_trackfile::props::Trigger {
        name: "before".into(),
        to_world,
        min: [-30.0; 3],
        max: [30.0; 3],
        props: Default::default(),
        emits: Some(t.channels[0].clone()),
    }];
    t
}

/// A gate that starts shut across the road is worth a word where nobody can have opened it by
/// the time they get there, and only there.
#[test]
fn a_gate_nobody_can_have_opened_gets_a_warning() {
    let behind = warnings(&waiting(0.0, 30));
    assert_eq!(behind.len(), 1, "{behind:?}");
    assert!(behind[0].contains("\"gate\"") && behind[0].contains("starts shut"));
    assert!(behind[0].contains("about 20 seconds"), "{behind:?}");
    assert_eq!(warnings(&waiting(0.0, 14)), Vec::<String>::new(), "before");
    assert_eq!(warnings(&waiting(60.0, 30)), Vec::<String>::new(), "open");

    let mut gives_way = waiting(0.0, 30);
    gives_way.movers[0].back = Some(Back {
        on: format!("{}/shut", gives_way.id),
        value: None,
        gives_way: 40.0,
    });
    let behind = warnings(&gives_way);
    assert!(behind[0].contains("has waited 40 seconds"), "{behind:?}");
}

/// [`waiting`] the other way round: open until its order, and across the road `after` seconds
/// after that.
fn shutting(after: f32, back: Option<Back>) -> Track {
    let mut t = waiting(0.0, 14);
    let part = &mut t.movers[0].parts[0];
    let (shut, open) = (part.moves[0].1, part.moves[1].1);
    part.translation = open;
    part.moves = vec![(0.0, open), (after, open), (after + 1.0, shut)];
    t.movers[0].back = back;
    t
}

fn warnings(t: &Track) -> Vec<String> {
    let parts = to_parts(t, "t.glb").expect("writes");
    from_parts(&parts.manifest, &parts.glb)
        .expect("reads")
        .warnings
}

/// The only road shut for the rest of the race is worth a word: where nothing sends it back and it
/// does not give way by itself.
#[test]
fn a_gate_that_shuts_the_only_road_for_good_gets_a_warning() {
    let back = |gives_way| {
        Some(Back {
            on: "test.oval/again".into(),
            value: None,
            gives_way,
        })
    };
    let none = Vec::<String>::new();
    let never = warnings(&shutting(4.0, None));
    assert_eq!(never.len(), 1, "{never:?}");
    assert!(never[0].contains("shuts the only road") && never[0].contains("give it an oag_off"));
    let unsent = warnings(&shutting(4.0, back(0.0)));
    assert_eq!(unsent.len(), 1, "{unsent:?}");
    assert!(unsent[0].contains("nothing on the track sends \"test.oval/again\""));
    assert_eq!(warnings(&shutting(4.0, back(15.0))), none, "it gives way");
    let mut sent = shutting(4.0, back(0.0));
    let mut trigger = sent.triggers[0].clone();
    trigger.name = "again".into();
    trigger.emits = Some("test.oval/again".into());
    sent.triggers.push(trigger);
    sent.channels.push("test.oval/again".into());
    assert_eq!(warnings(&sent), none, "something opens it");
}

/// So is a road that is taken sooner after the order than a craft at full speed can stop.
#[test]
fn a_gate_that_shuts_too_soon_gets_a_warning() {
    let back = Some(Back {
        on: "test.oval/again".into(),
        value: None,
        gives_way: Back::GIVES_WAY,
    });
    let soon = warnings(&shutting(1.0, back.clone()));
    assert_eq!(soon.len(), 1, "{soon:?}");
    assert!(
        soon[0].contains("a craft at full speed needs 3.5"),
        "{soon:?}"
    );
    assert_eq!(warnings(&shutting(3.5, back)), Vec::<String>::new());

    // Its way back shuts it too, from its last key.
    let mut again = waiting(0.0, 14);
    again.movers[0].back = Some(Back {
        on: "test.oval/again".into(),
        value: None,
        gives_way: Back::GIVES_WAY,
    });
    let soon = warnings(&again);
    assert_eq!(soon.len(), 1, "{soon:?}");
    assert!(soon[0].contains("after \"test.oval/again\""), "{soon:?}");
}

/// [`waiting`] at a shut gate that has a second way round it, 90 units to its right.
fn waiting_at_a_fork() -> Track {
    let mut t = waiting(0.0, 14);
    let ring = std::mem::take(&mut t.ai.paths[0].points);
    let spacing = t.ai.paths[0].max_spacing;
    let path = |points, entry, exit| Path {
        points,
        max_spacing: spacing * 2.0,
        entry: Some(entry),
        exit: Some(exit),
    };
    let mut around = ring[16..=28].to_vec();
    for point in &mut around[1..12] {
        point.pos = std::array::from_fn(|axis| point.pos[axis] + point.lateral[axis] * 90.0);
    }
    let on = ring[29..].iter().chain(&ring[..16]).cloned().collect();
    t.ai.paths = vec![
        path(ring[16..=28].to_vec(), 0, 1),
        path(around, 0, 1),
        path(on, 1, 0),
    ];
    t.ai.junctions = vec![
        Junction {
            prev: [Some(2), None],
            next: [Some(0), Some(1)],
        },
        Junction {
            prev: [Some(0), Some(1)],
            next: [Some(2), None],
        },
    ];
    t
}

/// By lap is soon enough for a gate on one arm of a fork, whose other arm is open until then.
/// Nothing at all is not.
#[test]
fn a_gate_on_one_arm_of_a_fork_may_open_by_lap() {
    let mut t = waiting_at_a_fork();
    t.triggers.clear();
    let unsent = warnings(&t);
    assert_eq!(unsent.len(), 1, "{unsent:?}");
    assert!(unsent[0].contains("starts shut"), "{unsent:?}");
    t.sends = vec![Send {
        channel: t.channels[0].clone(),
        on: On::LeaderLap,
        after: 1.0,
        every: None,
        values: Vec::new(),
    }];
    assert_eq!(warnings(&t), Vec::<String>::new());
}

/// The race's clock opens a gate as a box on the road does. A lap does not: nobody completes one
/// on a road that is shut.
#[test]
fn a_gate_the_clock_opens_gets_no_warning() {
    let send = |channel: &str, on, every| Send {
        channel: channel.into(),
        on,
        after: 20.0,
        every,
        values: Vec::new(),
    };
    let again = "test.oval/again";
    for (on, every, warned) in [
        (On::Go, Some(60.0), 0),
        // Once may be before it shuts.
        (On::Go, None, 1),
        (On::LeaderLap, Some(1.0), 1),
        (On::CraftLap, Some(1.0), 1),
    ] {
        let mut shuts = shutting(
            4.0,
            Some(Back {
                on: again.into(),
                value: None,
                gives_way: 0.0,
            }),
        );
        shuts.channels.push(again.into());
        shuts.sends = vec![send(again, on, every)];
        let warnings = warnings(&shuts);
        assert_eq!(warnings.len(), warned, "{on:?} {every:?}: {warnings:?}");
    }
    for (on, warned) in [(On::Go, 0), (On::LeaderLap, 1)] {
        let mut starts_shut = waiting(0.0, 30);
        starts_shut.sends = vec![send(&starts_shut.channels[0], on, None)];
        assert_eq!(warnings(&starts_shut).len(), warned, "{on:?}");
    }
}
