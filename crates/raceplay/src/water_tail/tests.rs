use super::*;
use crate::tests::race_with_a_grid;
use oag_physics::CollisionWorld;

const SLOT: usize = 1;

/// A square of side `2 * half` at height `y` around `x = 30`, as two triangles facing up.
fn square(y: f32, half: f32) -> Vec<[[f32; 3]; 3]> {
    let (west, east) = (30.0 - half, 30.0 + half);
    let corner = |x: f32, z: f32| [x, y, z];
    vec![
        [corner(west, -half), corner(west, half), corner(east, half)],
        [corner(west, -half), corner(east, half), corner(east, -half)],
    ]
}

/// A grid on a wide floor at `0`, `water` under craft [`SLOT`], which moves at `speed`.
fn race_over(water: &[[[f32; 3]; 3]], speed: f32) -> Race {
    let mut race = race_with_a_grid();
    let name = crate::tests::respawn::trigger_name(Trigger::WaterTail);
    let blob = crate::tests::respawn::one_emitter_pob(name, oag_pob::flags::LOOPING);
    let effect = oag_fx::psys::Effect::parse(&blob, oag_fx::psys::ColourScale::Full)
        .expect("the hand-laid effect parses");
    race.view.handles.insert(Trigger::WaterTail, effect);
    let mut world = CollisionWorld::new();
    let floor = square(0.0, 1000.0);
    world.push(TriangleSoup::new(
        floor.concat(),
        vec![[0, 1, 2], [3, 4, 5]],
        Vec::new(),
        Surface::Floor,
        0,
    ));
    race.core.sim.collision = std::sync::Arc::new(world);
    race.view.water_tails = WaterTails::new(water);
    place(&mut race, 2.0, speed);
    race
}

fn place(race: &mut Race, height: f32, speed: f32) {
    let body = &mut race.core.sim.world.ships[SLOT].physics.body;
    body.position = Vec3::new(30.0, height, 0.0);
    body.linear_velocity = body.forward() * speed;
}

fn towing(race: &mut Race) -> bool {
    race.view.advance_water_tails(&race.core);
    race.water_tail_for_tests(SLOT).0
}

#[test]
fn a_craft_tows_its_spray_only_over_the_water_and_leaves_it_there() {
    let mut race = race_over(&square(0.0, 20.0), 100.0);
    assert!(towing(&mut race), "over the water");
    let at = race.view.water_tails.towed[SLOT]
        .and_then(|playing| race.view.stage.anchor_of(playing))
        .expect("the spray's place");
    assert!(
        (at - Vec3::new(30.0, 0.0, 0.0)).length() < 1e-3,
        "on the ground under the craft, not at the craft: {at:?}"
    );
    race.core.sim.world.ships[SLOT].physics.body.position.x = 60.0;
    assert!(!towing(&mut race), "over the road beside it");
}

#[test]
fn a_slow_craft_or_one_in_the_air_tows_none() {
    let water = square(0.0, 20.0);
    assert!(!towing(&mut race_over(&water, 19.9)), "under 20 units/s");
    assert!(towing(&mut race_over(&water, 20.1)), "over 20 units/s");
    let mut race = race_over(&water, 100.0);
    place(&mut race, 40.0, 100.0);
    assert!(!towing(&mut race), "above the hover's reach");
}

#[test]
fn water_under_a_road_wets_nobody() {
    assert!(!towing(&mut race_over(&square(-1.0, 20.0), 100.0)));
}

#[test]
fn a_dry_circuit_and_a_zone_race_tow_none() {
    assert!(!towing(&mut race_over(&[], 100.0)));
    for mode in [Mode::Zone, Mode::ZoneBattle] {
        let mut race = race_over(&square(0.0, 20.0), 100.0);
        for state in &mut race.core.sim.world.race {
            state.mode = mode;
        }
        assert!(!towing(&mut race), "{mode:?}");
    }
}

/// Past 750 units from every camera the original rests the instance.
#[test]
fn a_craft_far_from_the_camera_tows_none() {
    let far = square(0.0, 20.0)
        .into_iter()
        .map(|t| t.map(|[x, y, z]| [x, y, z + 900.0]));
    let mut race = race_over(&far.collect::<Vec<_>>(), 100.0);
    race.core.sim.world.ships[SLOT].physics.body.position.z = 900.0;
    let ground = race
        .view
        .water_tails
        .under(&race.core.sim.world.ships[SLOT], &race.core.sim.collision);
    assert!(ground.is_some(), "the fixture's water is under the craft");
    assert!(!towing(&mut race));
}
