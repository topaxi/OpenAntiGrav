//! A view's draw list with no device: [`plan_draws`] over a real [`Race`], a full roster and a
//! frame that wrote some of every weapon.

use super::*;

/// Every pool holds a drawable and the frame wrote two of each weapon.
fn busy_frame(race: &Race) -> Vec<Draw> {
    let mut roster = Roster {
        spike_slots: MAX_SHIPS,
        ..Roster::default()
    };
    for slot in 0..MAX_SHIPS {
        roster.ship_bound[slot] = Some((Vec3::ZERO, 4.0));
        roster.flare[slot] = true;
        roster.boost[slot] = true;
        roster.shield[slot] = true;
    }
    let slots = std::array::from_fn(|slot| slot < 2);
    let craft = std::array::from_fn(|slot| slot < 2);
    let blasts = BlastsActive {
        hd: std::array::from_fn(|_| None),
        halos: 0,
        mine_halos: 0,
        missiles: std::array::from_fn(|_| false),
        hemisphere: std::array::from_fn(|_| false),
        shockwave: std::array::from_fn(|_| false),
        gaseous: std::array::from_fn(|_| false),
        repulser_field: std::array::from_fn(|_| false),
        mag_floor: std::array::from_fn(|_| false),
    };
    let live = Live {
        rockets: 2,
        mines: 1,
        bombs: 1,
        cannon_rounds: 2,
        plasma_balls: 1,
        shurikens: 1,
        missile_heads: 1,
        leach_balls: 1,
        detonator_flashes: 1,
        detonator_pads: 2,
        plasma_blasts: &slots,
        disruptor_halos: &slots,
        disruptor_craft: &craft,
        bomb_blasts: &blasts,
    };
    plan_draws(&ViewFacts {
        race,
        frustum: None,
        roster: &roster,
        live,
        ribbon_first: race.ribbons_first(),
        blended_after_craft: race.blended_after_craft(),
    })
    .0
}

/// The list with each run of one kind of draw on one pool folded to a count.
fn shape(draws: &[Draw]) -> Vec<String> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for draw in draws {
        let name = match draw {
            Draw::Culled(id) => format!("culled {:?}", id.pool),
            Draw::Mesh(id) => format!("mesh {:?}", id.pool),
            Draw::Additive(id) => format!("additive {:?}", id.pool),
            Draw::Overlay(id) => format!("overlay {:?}", id.pool),
            other => format!("{other:?}"),
        };
        match out.last_mut() {
            Some((last, count)) if *last == name => *count += 1,
            _ => out.push((name, 1)),
        }
    }
    out.into_iter()
        .map(|(name, count)| {
            if count > 1 {
                format!("{name} x{count}")
            } else {
                name
            }
        })
        .collect()
}

fn marks(draws: &[Draw]) -> Vec<&'static str> {
    draws
        .iter()
        .filter_map(|draw| match draw {
            Draw::Mark(label) => Some(*label),
            _ => None,
        })
        .collect()
}

/// The stretches of a view, in order, whatever the title: the circuit, the pads, the shadow and
/// the backdrop before the hulls, the effects last.
fn assert_the_stretches_in_order(draws: &[Draw]) {
    assert_eq!(
        marks(draws),
        [
            "pads, gantry, shadow",
            "craft, weapons, shields",
            "wrecks, weapon bodies",
            "engine flares",
            "boost plumes",
            "shield shells",
        ]
    );
    assert_eq!(draws.first(), Some(&Draw::Track));
    assert_eq!(draws.last(), Some(&Draw::Effects));
    let at = |wanted: Draw| draws.iter().position(|draw| *draw == wanted).unwrap();
    assert!(at(Draw::Track) < at(Draw::Shadow));
    assert!(at(Draw::Shadow) < at(Draw::Backdrop));
    assert!(at(Draw::Backdrop) < at(Draw::Mark("craft, weapons, shields")));
}

fn started(image: &str, class: &str, track: Option<&str>) -> Option<Race> {
    let image = oag_testdata::image(image)?;
    let loaded = crate::load(&crate::Options {
        source: image.display().to_string(),
        class: class.to_string(),
        mode: oag_race::Mode::SingleRace,
        track: track.map(str::to_string),
        no_effects: true,
        ..crate::Options::default()
    })
    .expect("loading a race");
    Some(Race::start(loaded.setup, loaded.view, loaded.modules))
}

/// A view's pass names no GPU type: the file that defines it says `wgpu` nowhere, and the
/// recorder's own handles live in `record.rs` (`ViewHandles`).
#[test]
fn the_view_pass_file_names_no_gpu_type() {
    let source = include_str!("../view_pass.rs");
    let code: String = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    assert!(!code.contains("wgpu"), "view_pass.rs names a wgpu type");
}

/// The busy frame's list: what each stretch of the pass draws, in order. `ribbons_after_hulls`
/// is the PSP preset's queue order, which draws the ribbons and then the circuit's blended list
/// once the hulls are down ([`Race::blended_after_craft`]); HD leaves the circuit whole.
fn expected(ribbons_after_hulls: bool) -> Vec<String> {
    let mut list: Vec<&str> = vec![
        "Track",
        "Mark(\"pads, gantry, shadow\")",
        "culled Pads",
        "culled WeaponPads",
        "culled Gantry",
        "Shadow",
        "Backdrop",
        "Mark(\"craft, weapons, shields\")",
        "mesh Ship x8",
        "Mark(\"wrecks, weapon bodies\")",
        "mesh Rocket x2",
        "mesh Mine",
        "mesh Bomb",
        "mesh MineSpike",
        "mesh BombEqualiser",
        "mesh BombGlowEdge",
        "mesh DetonatorFlash",
        "mesh DetonatorPad x2",
        "mesh CannonRound x2",
        "mesh PlasmaBall",
        "mesh Shuriken",
        "mesh MissileHead",
        "mesh PlasmaHalo",
        "mesh PlasmaHemisphere2",
        "mesh PlasmaHemisphere1",
        "mesh PlasmaHalo",
        "mesh PlasmaHemisphere2",
        "mesh PlasmaHemisphere1",
        "mesh DisruptorHalo x2",
        "mesh DisruptorCraft x2",
        "mesh LeachBall",
        "Mark(\"engine flares\")",
        "mesh Flare x8",
        "Spikes { slot: 0, boost: false }",
        "Spikes { slot: 1, boost: false }",
        "Spikes { slot: 2, boost: false }",
        "Spikes { slot: 3, boost: false }",
        "Spikes { slot: 4, boost: false }",
        "Spikes { slot: 5, boost: false }",
        "Spikes { slot: 6, boost: false }",
        "Spikes { slot: 7, boost: false }",
        "Mark(\"boost plumes\")",
        "Mark(\"shield shells\")",
        "overlay Shine x8",
        "mesh Collision",
        "Effects",
    ];
    if ribbons_after_hulls {
        let at = list
            .iter()
            .position(|line| line.starts_with("Mark(\"wrecks"))
            .unwrap();
        list.splice(at..at, ["Ribbon", "TrackBlended"]);
    }
    list.into_iter().map(str::to_string).collect()
}

#[test]
fn a_view_lists_its_draws_in_the_queue_order_with_no_device() {
    let race = crate::tests::race_with_a_grid();
    let draws = busy_frame(&race);
    assert_the_stretches_in_order(&draws);
    assert_eq!(shape(&draws), expected(race.blended_after_craft()));
}

#[test]
fn a_flown_craft_is_drawn_in_the_near_slice() {
    let mut list = DrawList::default();
    list.flown(true, |list| list.mesh(DrawId::new(Pool::Ship, 3)));
    list.flown(false, |list| list.mesh(DrawId::new(Pool::Ship, 4)));
    assert_eq!(
        list.0,
        [
            Draw::Depth(0.0, 0.001),
            Draw::Mesh(DrawId::new(Pool::Ship, 3)),
            Draw::Depth(0.0, 1.0),
            Draw::Mesh(DrawId::new(Pool::Ship, 4)),
        ]
    );
}

/// Pulse's view and HD's, off the discs: the same list but for the ribbons' place, which is
/// the title's own order.
#[test]
#[ignore = "needs the Pulse and HD images"]
fn pulse_and_hd_lists_differ_only_in_the_ribbons() {
    for (image, class, ribbons_after_hulls) in [
        ("pulse-psp-usa.chd", "VENOM", true),
        ("hdfury-ps3-eu-dec.iso", "VENOM", false),
    ] {
        let Some(race) = started(image, class, None) else {
            continue;
        };
        assert_eq!(race.blended_after_craft(), ribbons_after_hulls, "{image}");
        let draws = busy_frame(&race);
        assert_the_stretches_in_order(&draws);
        assert_eq!(shape(&draws), expected(ribbons_after_hulls), "{image}");
    }
}
