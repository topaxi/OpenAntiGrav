use super::super::tests::ships;
use super::super::{FloorArms, LaunchScale, OwnCraftProbe, Projectiles, TriggerRadii};
use super::*;
use oag_physics::CollisionWorld;

/// A blade flown past a grid: its slot after every tick, and what it hit on which tick. It
/// flies five units a tick along `-Z` from the origin, thrown by slot 0, for `fuse` seconds.
fn flown(
    grid: &[crate::test_craft::Ship],
    fuse: f32,
    ticks: usize,
) -> (Vec<(usize, super::super::Impact)>, super::super::Projectile) {
    let mut projectiles = Projectiles::new();
    projectiles.throw(Vec3::ZERO, Vec3::new(0.0, 0.0, -300.0), 0, fuse, Vec3::Y);
    let mut hits = Vec::new();
    for tick in 0..ticks {
        let impacts = projectiles.advance(
            1.0 / 60.0,
            &CollisionWorld::new(),
            None,
            grid,
            None,
            None,
            None,
            TriggerRadii::default(),
            "VENOM",
            FloorArms::SteerToRidePoint,
            OwnCraftProbe::NoBox,
            LaunchScale::DisplayScaled,
        );
        hits.extend(impacts[0].map(|impact| (tick, impact)));
    }
    (hits, projectiles.slots[0])
}

/// A blade hits the craft it passes once, keeps its heading and its slot, and never its
/// thrower; a craft further than six units off its line is missed.
#[test]
fn a_blade_hits_the_craft_it_passes_once_and_flies_on() {
    let grid = ships(&[
        (true, Vec3::new(0.0, 0.0, -10.0)),
        (true, Vec3::new(3.0, 0.0, -20.0)),
        (true, Vec3::new(9.0, 0.0, -20.0)),
    ]);
    let (hits, blade) = flown(&grid, 9.0, 12);
    let struck: Vec<_> = hits.iter().map(|(_, impact)| impact.struck).collect();
    assert_eq!(struck, [Some(1)]);
    assert!(!hits[0].1.ended());
    assert_eq!(blade.kind, Some(oag_tables::weapons::Weapon::Shuriken));
    assert_eq!((blade.velocity.x, blade.velocity.z), (0.0, -300.0));
    assert_eq!(blade.bounces, 1, "the bounce's effect and cue");
}

/// A fuse that runs out on the tick a craft is hit still ends the blade, one tick later, with
/// the blast of an ending.
#[test]
fn a_blade_whose_fuse_runs_out_as_it_hits_still_ends() {
    // The nose is 4.875 ahead of the centre: crossed on the second tick.
    let grid = ships(&[
        (true, Vec3::new(0.0, 0.0, 300.0)),
        (true, Vec3::new(1.0, 0.0, -3.0)),
    ]);
    let (hits, blade) = flown(&grid, 1.5 / 60.0, 3);
    assert_eq!(hits.len(), 2, "{hits:?}");
    assert_eq!((hits[0].0, hits[0].1.struck), (1, Some(1)));
    assert_eq!((hits[1].0, hits[1].1.struck), (2, None));
    assert!(hits[1].1.ended() && hits[1].1.blast);
    assert_eq!(blade.kind, None);
}
