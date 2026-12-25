//! The struck hull's damage sparks - see `race::hit_sparks`.
//!
//! Hand-laid effect and locators, no disc: what is asserted is the trigger's
//! own rules (one or two locators per landed hit, a 0.8 s gate per locator,
//! nothing on an absorbed hit or a hull with no locators), and that a weapon
//! hit landing in `Race::tick` reaches it, with the `.COLLISIONS` cue that
//! rides each locator's gate.

use super::*;
use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::Cue;
use oag_mesh::locators::SparkAnchor;
use oag_tables::weapons::Weapon;
use oag_title::Trigger::{HitSpark, LeachHitSpark};
use oag_weapons::projectile::WeaponHit;

/// Six locators, Assegai's count, a unit apart along the hull.
fn six_locators() -> Vec<SparkAnchor> {
    (0..6)
        .map(|i| SparkAnchor {
            position: Vec3::new(i as f32 - 2.5, 0.0, 0.0),
            up: Vec3::Y,
        })
        .collect()
}

/// A race whose slot 0 carries `locators` and whose two hit-spark effects
/// are one-emitter stand-ins.
fn race_with_locators(locators: Vec<SparkAnchor>) -> Race {
    let (setup, view) = setup_with_locators(locators);
    Race::start(setup, view, crate::extensions::Prepared::default())
}

fn setup_with_locators(locators: Vec<SparkAnchor>) -> (SimSetup, ViewSetup) {
    let mut handling = hulled_handling();
    handling.dimensions.shield = 100.0;
    let setup = setup(handling);
    let mut view = crate::tests::fixture_view();
    for trigger in [HitSpark, LeachHitSpark] {
        let blob = super::respawn::one_emitter_pob(super::respawn::trigger_name(trigger), 0);
        let effect = oag_fx::psys::Effect::parse(&blob, oag_fx::psys::ColourScale::Full)
            .expect("the hand-laid effect parses");
        view.handles.insert(trigger, effect);
    }
    view.hit_spark_anchors = vec![locators];
    (setup, view)
}

/// The hulls of a running race replaced: what draws the sparks and what picks their locators.
fn set_locators(race: &mut Race, locators: Vec<Vec<SparkAnchor>>) {
    let positions = locators
        .iter()
        .map(|nodes| nodes.iter().map(|a| a.position).collect())
        .collect();
    race.core.sim.contact_gates = crate::contact_gates::ContactGates::new(positions, false);
    race.view.hit_sparks = crate::hit_sparks::HitSparks::new(locators);
}

fn landed_on_player() -> [WeaponHit; MAX_SHIPS] {
    let mut hits = [WeaponHit::default(); MAX_SHIPS];
    hits[0].landed = true;
    hits
}

/// The `.COLLISIONS` cues raised on the player's craft since the last drain.
fn collisions_on_the_player(race: &mut Race) -> usize {
    race.core
        .sim
        .drain_cues()
        .into_iter()
        .filter(|e| e.cue == Cue::Collision && e.slot == 0)
        .count()
}

/// One landed hit: one or two locators fire (two draws, the second skipped
/// when it repeats the first), and neither fires again inside 0.8 s.
#[test]
fn a_landed_hit_sparks_one_or_two_locators_and_they_rest_for_0_8_s() {
    let mut race = race_with_locators(six_locators());
    race.hit_sparks(&landed_on_player(), false, true);
    let first = race.hit_sparks_started_for_tests();
    assert!(
        (1..=2).contains(&first),
        "{first} sparks from one hit, not one or two"
    );

    // Every locator hit on every tick for a little under the gate: no
    // locator may fire twice, so at most six can have started.
    let ticks = (oag_gameplay::cue::COLLISION_COOLDOWN / race.core.sim.dt()) as usize - 2;
    for _ in 0..ticks {
        race.tick(&PlayerInputs::none());
        race.hit_sparks(&landed_on_player(), false, true);
    }
    assert!(
        race.hit_sparks_started_for_tests() <= 6,
        "a locator fired twice inside its 0.8 s gate: {} started",
        race.hit_sparks_started_for_tests()
    );

    // Past the gate, the locators are free again.
    let before = race.hit_sparks_started_for_tests();
    for _ in 0..4 {
        race.tick(&PlayerInputs::none());
    }
    race.hit_sparks(&landed_on_player(), false, true);
    assert!(race.hit_sparks_started_for_tests() > before);
}

/// `ShipCollisionFx_Trigger` plays `.COLLISIONS` once per call that gets past
/// the locator's 0.8 s gate, the same gate that lets the spark through: every
/// spark has exactly one cue and every cue a spark, across a stream of hits.
#[test]
fn each_hit_spark_plays_one_collision_cue_behind_the_same_gate() {
    let mut race = race_with_locators(six_locators());
    let _ = race.core.sim.drain_cues();
    race.hit_sparks(&landed_on_player(), false, true);
    let first = collisions_on_the_player(&mut race);
    assert!(
        (1..=2).contains(&first),
        "{first} collision cues from one hit, not one or two"
    );
    assert_eq!(first as u32, race.hit_sparks_started_for_tests());

    let mut heard = first;
    let ticks = (oag_gameplay::cue::COLLISION_COOLDOWN / race.core.sim.dt()) as usize - 2;
    for _ in 0..ticks {
        race.tick(&PlayerInputs::none());
        let _ = race.core.sim.drain_cues();
        race.hit_sparks(&landed_on_player(), false, true);
        heard += collisions_on_the_player(&mut race);
    }
    assert_eq!(
        heard as u32,
        race.hit_sparks_started_for_tests(),
        "a spark and its cue came apart inside the gate"
    );
    assert!(heard <= 6, "a locator sounded twice inside its 0.8 s gate");

    // Past the gate the locators sound again.
    for _ in 0..4 {
        race.tick(&PlayerInputs::none());
    }
    let _ = race.core.sim.drain_cues();
    race.hit_sparks(&landed_on_player(), false, true);
    assert!(collisions_on_the_player(&mut race) > 0);
}

/// The cue is a sound, not a particle: it plays when the spark's own file did
/// not load, and a rival's hit is placed on the rival.
#[test]
fn the_collision_cue_needs_no_spark_effect_and_follows_the_struck_craft() {
    let mut handling = hulled_handling();
    handling.dimensions.shield = 100.0;
    let setup = setup(handling);
    let mut view = crate::tests::fixture_view();
    view.hit_spark_anchors = vec![six_locators()];
    let mut race = Race::start(setup, view, crate::extensions::Prepared::default());
    let _ = race.core.sim.drain_cues();
    race.hit_sparks(&landed_on_player(), false, true);
    assert_eq!(race.hit_sparks_started_for_tests(), 0);
    assert!(collisions_on_the_player(&mut race) > 0);

    let mut race = race_with_locators(six_locators());
    race.core.sim.world.ship_count = 2;
    race.core.sim.world.ships[1].active = true;
    set_locators(&mut race, vec![six_locators(), six_locators()]);
    let _ = race.core.sim.drain_cues();
    let mut on_rival = [WeaponHit::default(); MAX_SHIPS];
    on_rival[1].landed = true;
    race.hit_sparks(&on_rival, false, true);
    let cues = race.core.sim.drain_cues();
    assert!(
        cues.iter().any(|e| e.cue == Cue::Collision && e.slot == 1),
        "the rival's hit made no sound on the rival"
    );
    assert!(cues.iter().all(|e| e.cue != Cue::Collision || e.slot == 1));
}

/// A Quake wave reaching the player, launched by the rival through
/// `SimRace::force_quake` and ticked through `Race::tick`: one `QUAKEHIT` and the
/// hull's own one or two `.COLLISIONS`, one for every spark thrown.
#[test]
fn a_quake_hit_plays_quakehit_and_the_collision_pair() {
    let (mut setup, view) = setup_with_locators(six_locators());
    setup.mode = Mode::SingleRace;
    setup.weapons = Some(one_quake_table());
    let mut race = Race::start(setup, view, crate::extensions::Prepared::default());
    race.core.sim.world.ship_count = 2;
    race.core.sim.world.ships[1].active = true;
    race.core.sim.world.ships[1].handling = hulled_handling();
    race.tick(&PlayerInputs::none());
    let _ = race.core.sim.drain_cues();

    assert!(race.core.force_quake(1), "the rival's wave never launched");
    let (mut quake_hits, mut collisions) = (0, 0);
    // Twenty ticks, not the wave's five seconds: this fixture's synthetic
    // circuit is a 141-unit ring, so the wave laps it and strikes the
    // stationary craft again on tick 29.
    for _ in 0..20 {
        race.tick(&PlayerInputs::none());
        for cue in race.core.sim.drain_cues() {
            match cue.cue {
                Cue::QuakeHit if cue.slot == 0 => quake_hits += 1,
                Cue::Collision if cue.slot == 0 => collisions += 1,
                _ => {}
            }
        }
    }
    assert_eq!(quake_hits, 1, "the wave hit the player {quake_hits} times");
    assert!(
        (1..=2).contains(&collisions),
        "{collisions} collision cues from one Quake hit, not one or two"
    );
    assert_eq!(collisions as u32, race.hit_sparks_started_for_tests());
}

/// `--force-quake` launches a wave only for a rival that is racing, and only
/// one at a time.
#[test]
fn force_quake_launches_one_rivals_wave_and_nothing_else() {
    let mut setup = setup(hulled_handling());
    setup.mode = Mode::SingleRace;
    setup.weapons = Some(one_quake_table());
    let mut race = Race::start(
        setup,
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    );
    race.core.sim.world.ship_count = 2;
    race.core.sim.world.ships[1].active = true;
    race.core.sim.world.ships[1].handling = hulled_handling();
    race.tick(&PlayerInputs::none());
    assert!(
        !race.core.force_quake(0),
        "the player was made their own shooter"
    );
    assert!(
        !race.core.force_quake(5),
        "a craft not racing fired a Quake"
    );
    assert!(race.core.force_quake(1));
    assert_eq!(race.core.sim.world.quake.map(|wave| wave.owner), Some(1));
    assert!(!race.core.force_quake(1), "a second wave joined the first");
}

/// Nothing without a hit that landed, and nothing on a hull with no
/// locators - `Ship_Damage` tests the node count first and never falls back
/// to the craft's centre.
#[test]
fn an_absorbed_hit_or_a_bare_hull_throws_nothing() {
    let mut race = race_with_locators(six_locators());
    let mut hits = [WeaponHit::default(); MAX_SHIPS];
    hits[0].absorbed = true;
    let _ = race.core.sim.drain_cues();
    race.hit_sparks(&hits, false, true);
    assert_eq!(race.hit_sparks_started_for_tests(), 0);
    assert_eq!(collisions_on_the_player(&mut race), 0);

    let mut bare = race_with_locators(Vec::new());
    let _ = bare.core.sim.drain_cues();
    bare.hit_sparks(&landed_on_player(), true, true);
    assert_eq!(bare.hit_sparks_started_for_tests(), 0);
    assert_eq!(collisions_on_the_player(&mut bare), 0);
}

/// A spark rides the hull while it emits and is handed back to the stage
/// once it stops, so a long fight does not hold every stage slot.
#[test]
fn a_hit_spark_is_let_go_once_it_stops_emitting() {
    let mut race = race_with_locators(six_locators());
    race.hit_sparks(&landed_on_player(), true, true);
    assert!(race.hit_sparks_started_for_tests() > 0);
    for _ in 0..30 {
        race.tick(&PlayerInputs::none());
    }
    assert!(
        race.view.hit_sparks.riding_len() == 0,
        "a finished spark still holds its stage slot"
    );
}

/// The wiring, end to end: a Rocket that strikes the player in `Race::tick`
/// lands through `Ship_Damage`'s gate and throws the hull's sparks. The
/// weapon's own `WO_ROCKET_EXPLO` is a separate call and is not what is
/// counted here.
#[test]
fn a_rocket_striking_the_player_in_the_tick_throws_its_hull_sparks() {
    let mut race =
        race_with_weapon_table(Mode::SingleRace, enveloping_pad(), 1.0, one_rocket_table());
    set_locators(&mut race, vec![six_locators()]);
    let blob =
        super::respawn::one_emitter_pob(crate::tests::respawn::trigger_name(Trigger::HitSpark), 0);
    let effect = oag_fx::psys::Effect::parse(&blob, oag_fx::psys::ColourScale::Full)
        .expect("the hand-laid effect parses");
    race.view.handles.insert(Trigger::HitSpark, effect);
    // Past the countdown, so the craft is racing and the gate admits the hit.
    for _ in 0..oag_race::COUNTDOWN_TICKS + 2 {
        race.tick(&PlayerInputs::none());
    }
    let body = race.core.sim.world.ships[0].physics.body;
    let before = race.core.sim.world.ships[0].physics.shield;
    race.core.sim.world.projectiles.spawn(
        oag_tables::weapons::Weapon::Rocket,
        body.position - body.forward() * 3.0,
        body.forward() * 600.0,
        1,
    );
    for _ in 0..3 {
        race.tick(&PlayerInputs::none());
    }
    assert!(
        race.core.sim.world.ships[0].physics.shield < before,
        "the rocket never struck the player - not what this test means to check"
    );
    assert!(race.hit_sparks_started_for_tests() > 0);
}

/// A landed weapon hit shakes the local player's camera, and only theirs:
/// `Ship_Damage`'s `Camera_ArmShake` sits inside its `+0x368 == 0` block.
#[test]
fn a_weapon_hit_shakes_the_players_camera_and_nobody_elses() {
    let mut race = race_with_locators(six_locators());
    let mut on_rival = [WeaponHit::default(); MAX_SHIPS];
    on_rival[3].landed = true;
    race.hit_sparks(&on_rival, false, true);
    assert!(
        !race.view.contact.shake.active(),
        "a rival's hit shook our camera"
    );

    race.hit_sparks(&landed_on_player(), false, true);
    assert!(race.view.contact.shake.active());
    // Magnitude 0.6, as authored: the wall path's `severity * 0.3` at 2.0.
    assert!((race.view.contact.shake.magnitude() - 0.6).abs() < 1e-5);
}

/// The craft's `camera_shake_multiplier` scales the size of what the camera is armed with, not
/// its length.
#[test]
fn a_crafts_multiplier_scales_the_armed_shake() {
    let mut race = race_with_locators(six_locators());
    race.core.sim.hit_shake.craft_scale[0] = 0.2;
    race.core.lending_cues(|core, cues| {
        crate::stage::stage!(race).throw_hit_sparks(core, cues, &landed_on_player(), false)
    });
    assert!((race.view.contact.shake.magnitude() - 0.12).abs() < 1e-5);
    assert!((race.view.contact.shake.duration() - 0.6).abs() < 1e-5);
}

/// The shake a landed hit by `weapon` leaves on the player's camera, `(size, seconds)`, under a
/// table of `title` whose Rocket and Cannon carry the attributes given.
fn shake_of(
    title: &oag_title::Title,
    weapon: Weapon,
    rocket: &str,
    cannon: &str,
) -> Option<(f32, f32)> {
    let (mut setup, view) = setup_with_locators(six_locators());
    let mut table = oag_tables::weapons::parse(&format!(
        r#"<WeaponStats>
                 <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
                 <Weapon type="Rocket"><Stats absorb="1" blastforce="1" blastradius="1" damage="1"
                   slowdown_time="1" spread="1" speed="1" {rocket}/></Weapon>
                 <Weapon type="Cannon"><Stats absorb="1" rounds="1" rate="1" damage_per_bullet="1"
                   slowdown_time="1" {cannon}/></Weapon>
                 <Weapon type="Shuriken"><Stats absorb="1"/></Weapon>
               </WeaponStats>"#
    ))
    .expect("the fixture table must parse");
    crate::assets::keep_the_titles_hit_shakes(title, &mut table);
    setup.weapons = Some(table);
    setup.hit_shake.leach_shakes = title.weapons.leach_hit_shakes.value;
    let mut race = Race::start(setup, view, crate::extensions::Prepared::default());
    let mut hits = landed_on_player();
    hits[0].weapon = Some(weapon);
    race.hit_sparks(&hits, weapon == Weapon::LeachBeam, true);
    let shake = &race.view.contact.shake;
    shake
        .active()
        .then(|| (shake.magnitude(), shake.duration()))
}

/// A table that authors the shake is what a hit reads: each weapon its own pair, a weapon it
/// leaves out the program's literal, a LeachBeam none.
#[test]
fn a_hit_shakes_the_view_as_its_weapons_table_authors() {
    let of = |weapon| {
        shake_of(
            oag_omega::TITLE,
            weapon,
            r#"screen_shake_amount="0.3" screen_shake_time="0.7""#,
            r#"screen_shake_amount="0.2" screen_shake_time="0.4""#,
        )
    };
    assert_eq!(of(Weapon::Rocket), Some((0.3, 0.7)));
    assert_eq!(of(Weapon::Cannon), Some((0.2, 0.4)));
    assert_eq!(of(Weapon::Shuriken), Some((0.6, 0.6)));
    assert_eq!(of(Weapon::LeachBeam), None);
}

/// A table that authors none leaves every weapon the program's `0.6` for `0.6` s, a LeachBeam
/// included where the title's program arms one for it.
#[test]
fn a_hit_under_a_table_with_no_shakes_keeps_the_programs_literal() {
    for title in [oag_pulse::TITLE, oag_pure::TITLE] {
        for weapon in [Weapon::Rocket, Weapon::Cannon, Weapon::LeachBeam] {
            let shake = shake_of(title, weapon, "", "");
            assert_eq!(shake, Some((0.6, 0.6)), "{} {weapon:?}", title.name);
        }
    }
    for title in [oag_hd::TITLE, oag_omega::TITLE, oag_2048::TITLE] {
        assert_eq!(
            shake_of(title, Weapon::Rocket, "", ""),
            Some((0.6, 0.6)),
            "{}",
            title.name
        );
        assert_eq!(
            shake_of(title, Weapon::LeachBeam, "", ""),
            None,
            "{}",
            title.name
        );
    }
}

/// 2048 and Omega read the pair a table authors; the others keep the literal.
#[test]
fn only_2048_and_omega_shake_a_hit_by_its_table() {
    let authored = r#"screen_shake_amount="0.3" screen_shake_time="0.7""#;
    for title in [oag_hd::TITLE, oag_pulse::TITLE, oag_pure::TITLE] {
        let shake = shake_of(title, Weapon::Rocket, authored, authored);
        assert_eq!(shake, Some((0.6, 0.6)), "{}", title.name);
    }
    for title in [oag_2048::TITLE, oag_omega::TITLE] {
        let shake = shake_of(title, Weapon::Rocket, authored, authored);
        assert_eq!(shake, Some((0.3, 0.7)), "{}", title.name);
    }
}

/// A Cannon round striking a second craft, ticked through `Race::tick`, with
/// `weapon_anchors` as the title built them: HD's craft-hit spark count.
fn cannon_strikes_a_craft(weapon_anchors: Vec<Vec<SparkAnchor>>) -> u32 {
    let mut setup = setup(hulled_handling());
    let mut view = crate::tests::fixture_view();
    setup.mode = Mode::SingleRace;
    setup.weapons = Some(one_cannon_table());
    let blob = super::respawn::one_emitter_pob(
        crate::tests::respawn::trigger_name(Trigger::WeaponSpark),
        0,
    );
    let effect = oag_fx::psys::Effect::parse(&blob, oag_fx::psys::ColourScale::Full)
        .expect("the hand-laid effect parses");
    view.handles.insert(Trigger::WeaponSpark, effect);
    view.weapon_spark_anchors = weapon_anchors;
    let mut race = Race::start(setup, view, crate::extensions::Prepared::default());
    race.core.sim.world.ship_count = 2;
    race.core.sim.world.ships[1].active = true;
    race.core.sim.world.ships[1].handling = hulled_handling();
    race.core.sim.world.ships[0].pickup.weapon = Some(oag_tables::weapons::Weapon::Cannon);
    let mut buttons = Buttons::new();
    for _ in 0..60 {
        race.core.sim.world.ships[0].physics.body.position = Vec3::ZERO;
        let forward = race.core.sim.world.ships[0].physics.body.forward();
        race.core.sim.world.ships[1].physics.body.position = forward * 15.0;
        race.core.sim.world.ships[1].physics.body.linear_velocity = Vec3::ZERO;
        let snapshot = buttons.tick(SQUARE);
        race.tick(&PlayerInputs::single(snapshot));
    }
    race.weapon_sparks_started_for_tests()
}

/// HD's Cannon throws `WO_SHIP_SPARK_DAMAGE_WEAPON` on the craft it strikes
/// (`Cannon_ApplyCraftHit`, `Ship_DispatchCollisionFx` kind 1); a title that
/// builds no weapon anchors - Pulse, whose Cannon spawns nothing on a craft -
/// throws none.
#[test]
fn hds_cannon_sparks_the_struck_craft_and_pulses_does_not() {
    // Two craft slots: the struck one is slot 1.
    let locators = || vec![six_locators(), six_locators()];
    assert!(
        cannon_strikes_a_craft(locators()) > 0,
        "an HD Cannon round struck a craft and threw no weapon spark"
    );
    assert_eq!(
        cannon_strikes_a_craft(Vec::new()),
        0,
        "a title with no weapon anchors threw a weapon spark"
    );
}

/// The burst sits on the locator nearest the contact, not on a random one.
#[test]
fn the_weapon_spark_picks_the_locator_nearest_the_contact() {
    let model = Mat4::from_translation(Vec3::new(10.0, 0.0, 0.0));
    let at = crate::hit_sparks::nearest_locator(&six_locators(), model, Vec3::new(11.4, 0.2, 0.0))
        .expect("six locators");
    // The locator at x = 1.5 (model space) is the nearest of the six to 1.4.
    assert!(at.distance(Vec3::new(11.5, 0.0, 0.0)) < 1e-6, "{at:?}");
    assert!(crate::hit_sparks::nearest_locator(&[], model, Vec3::ZERO).is_none());
}

/// The title's `WeaponSpark` entry is the only thing keeping the other titles from firing the
/// Cannon's craft-hit spark: HD's, and 2048's and Omega's by inheritance from it.
#[test]
fn hd_2048_and_omega_throw_the_cannon_craft_hit_spark() {
    use crate::hit_sparks::throws_weapon_spark;
    for title in [oag_hd::TITLE, oag_2048::TITLE, oag_omega::TITLE] {
        assert!(throws_weapon_spark(title), "{} does not", title.name);
    }
    for other in [oag_pulse::TITLE, oag_pure::TITLE] {
        assert!(!throws_weapon_spark(other), "{} fires it", other.name);
    }
    let liveries: Vec<oag_livery::Livery> = Vec::new();
    assert!(crate::hit_sparks::weapon_anchors(oag_omega::TITLE, &liveries).is_empty());
}

/// Two craft that hit each other: both bodies' contact rings get the record, so each hull
/// throws one spark from its own nearest locator with its own `.COLLISIONS`, and the
/// locator's 0.8 s gate holds a second hit on the same pair.
#[test]
fn a_craft_to_craft_contact_sparks_both_hulls_once_per_gate() {
    let (mut setup, view) = setup_with_locators(six_locators());
    setup.mode = Mode::SingleRace;
    let mut race = Race::start(setup, view, crate::extensions::Prepared::default());
    race.core.sim.world.ship_count = 2;
    race.core.sim.world.ships[1].active = true;
    race.core.sim.world.ships[1].handling = hulled_handling();
    set_locators(&mut race, vec![six_locators(), six_locators()]);
    let at = race.core.sim.world.ships[0].physics.body.position;
    race.core.sim.world.ships[1].physics.body.position = at + Vec3::new(0.0, 0.0, 1.0);
    race.core.sim.world.ships[0].physics.body.linear_velocity = Vec3::new(0.0, 0.0, 8.0);
    race.core.sim.world.ships[1].physics.body.linear_velocity = Vec3::new(0.0, 0.0, -8.0);
    let _ = race.core.sim.drain_cues();

    race.resolve_craft_pairs();
    assert_eq!(race.hit_sparks_started_for_tests(), 2, "one spark per hull");
    let cues = race.core.sim.drain_cues();
    for slot in 0..2 {
        assert_eq!(
            cues.iter()
                .filter(|e| e.cue == Cue::Collision && e.slot == slot)
                .count(),
            1,
            "slot {slot} did not sound its contact once"
        );
    }

    race.core.sim.world.ships[1].physics.body.position =
        race.core.sim.world.ships[0].physics.body.position + Vec3::new(0.0, 0.0, 1.0);
    race.core.sim.world.ships[0].physics.body.linear_velocity = Vec3::new(0.0, 0.0, 8.0);
    race.core.sim.world.ships[1].physics.body.linear_velocity = Vec3::new(0.0, 0.0, -8.0);
    race.resolve_craft_pairs();
    assert_eq!(
        race.hit_sparks_started_for_tests(),
        2,
        "a locator fired again inside its 0.8 s gate"
    );

    let mut shielded = race_with_locators(six_locators());
    shielded.core.sim.world.ships[0].physics.shield_pickup_timer = 5.0;
    let at = shielded.core.sim.world.ships[0].physics.body.position;
    shielded.contact_spark(0, at, 100.0, true, true);
    assert_eq!(
        shielded.hit_sparks_started_for_tests(),
        0,
        "a shielded craft threw sparks"
    );
}

/// A posed capture's recorded contact spark: thrown `age` ticks before the frame and the stage
/// run on to it, so the frame holds live particles a capture that runs no tick would not.
/// The craft stays where it was posed.
#[test]
fn a_recorded_contact_spark_is_thrown_early_and_aged_to_the_frame() {
    let mut race = race_with_locators(six_locators());
    let posed = race.core.sim.world.ships[0].physics.body.position;
    let seed = crate::ContactSeed {
        slot: 0,
        node: 2,
        age: 5.0 / 60.0,
        severity: 0.7,
        trigger: oag_title::Trigger::HitSpark,
    };
    race.warm_up_contact_sparks(&[Vec3::new(0.0, 0.0, 100.0)], &[seed]);
    assert_eq!(race.hit_sparks_started_for_tests(), 1);
    assert!(
        race.view.stage.alive_count() > 0,
        "the spark is not alive at the frame it was aged to"
    );
    assert_eq!(race.core.sim.world.ships[0].physics.body.position, posed);
    assert_eq!(collisions_on_the_player(&mut race), 1);

    let mut none = race_with_locators(six_locators());
    none.warm_up_contact_sparks(&[Vec3::ZERO], &[]);
    assert_eq!(none.hit_sparks_started_for_tests(), 0);
}

/// A cage contact goes through the ring-loop dispatch with `damaged` clear: the no-damage
/// variant, from the locator nearest the boundary point, with its `.COLLISIONS` cue, and
/// nothing for a shielded craft.
#[test]
fn a_cage_contact_throws_the_no_damage_spark_from_the_nearest_locator() {
    let (setup, mut view) = setup_with_locators(six_locators());
    let blob = super::respawn::one_emitter_pob(
        super::respawn::trigger_name(oag_title::Trigger::CollisionSparkNoDamage),
        0,
    );
    let effect = oag_fx::psys::Effect::parse(&blob, oag_fx::psys::ColourScale::Full)
        .expect("the hand-laid effect parses");
    view.handles
        .insert(oag_title::Trigger::CollisionSparkNoDamage, effect);
    let mut race = Race::start(setup, view, crate::extensions::Prepared::default());
    let at = race.core.sim.world.ships[0].physics.body.position;
    let mut response = oag_physics::cage::CageResponse::default();
    response.resolved[0] = oag_physics::cage::CageContact {
        point: at + Vec3::new(2.0, 0.0, 0.0),
        impulse: 40.0,
    };
    response.contacts = 1;
    let _ = race.core.sim.drain_cues();

    race.cage_sparks(0, &response, true);
    assert_eq!(race.cage_sparks_started_for_tests(), 1);
    assert_eq!(collisions_on_the_player(&mut race), 1);

    race.cage_sparks(0, &response, true);
    assert_eq!(
        race.cage_sparks_started_for_tests(),
        1,
        "the locator's gate let a second one through"
    );

    race.core.sim.world.ships[0].physics.shield_pickup_timer = 5.0;
    for _ in 0..60 {
        race.tick(&PlayerInputs::none());
    }
    let before = race.cage_sparks_started_for_tests();
    race.cage_sparks(0, &response, true);
    assert_eq!(
        race.cage_sparks_started_for_tests(),
        before,
        "a shielded craft sparked"
    );
}

#[test]
fn only_the_damaged_spark_takes_the_impact_scale() {
    use crate::hit_sparks::spark_severity;
    assert_eq!(spark_severity(false, 53.0), 1.0);
    assert_eq!(spark_severity(false, 0.0), 1.0);
    assert_eq!(spark_severity(true, 53.0), oag_fx::sparks::severity(53.0));
    assert!(spark_severity(true, 53.0) > 1.0);
}

/// A race handed its locators raises the cue, the way a port's does; one handed none, and a title
/// with no hit spark, raise nothing and draw no pick.
#[test]
fn only_a_race_handed_locators_raises_the_contact_cue() {
    let positions = || vec![six_locators().iter().map(|a| a.position).collect()];
    let mut handling = hulled_handling();
    handling.dimensions.shield = 100.0;
    let mut race = Race::start(
        setup(handling),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    );
    let none = race.core.sim.contact_gates.clone();
    let _ = race.core.sim.drain_cues();
    race.hit_sparks(&landed_on_player(), false, true);
    assert_eq!(collisions_on_the_player(&mut race), 0);
    assert_eq!(race.core.sim.contact_gates, none);

    race.set_hull_locators(oag_omega::TITLE, positions());
    race.hit_sparks(&landed_on_player(), false, true);
    assert_eq!(collisions_on_the_player(&mut race), 0);

    race.set_hull_locators(oag_pulse::TITLE, positions());
    race.hit_sparks(&landed_on_player(), false, true);
    assert!(collisions_on_the_player(&mut race) > 0);
}

/// A client's correction over the tick a rocket lands leaves the gates and the picks as a race
/// that never rewound, sounds the hit once, and draws no second spark.
#[test]
fn a_correction_over_a_hit_keeps_the_gates_and_sounds_it_once() {
    const AFTER: usize = 3;
    let struck = || {
        let mut race =
            race_with_weapon_table(Mode::SingleRace, enveloping_pad(), 1.0, one_rocket_table());
        set_locators(&mut race, vec![six_locators()]);
        let blob = super::respawn::one_emitter_pob("WO_HITSPARK", 0);
        let effect = oag_fx::psys::Effect::parse(&blob, oag_fx::psys::ColourScale::Full)
            .expect("the hand-laid effect parses");
        race.view
            .handles
            .insert(oag_title::Trigger::HitSpark, effect);
        for _ in 0..oag_race::COUNTDOWN_TICKS + 2 {
            race.tick(&PlayerInputs::none());
        }
        let body = race.core.sim.world.ships[0].physics.body;
        race.core.sim.world.projectiles.spawn(
            oag_tables::weapons::Weapon::Rocket,
            body.position - body.forward() * 3.0,
            body.forward() * 600.0,
            1,
        );
        let _ = race.core.sim.drain_cues();
        race
    };

    let mut straight = struck();
    let mut straight_cues = 0;
    for _ in 0..AFTER {
        straight.tick(&PlayerInputs::none());
        straight_cues += collisions_on_the_player(&mut straight);
    }
    assert!(straight_cues > 0, "the rocket never struck");

    let mut corrected = struck();
    let snapshot = corrected.snapshot_sim();
    let mut heard = 0;
    for _ in 0..AFTER {
        corrected.tick(&PlayerInputs::none());
        heard += collisions_on_the_player(&mut corrected);
    }
    let sparks = corrected.hit_sparks_started_for_tests();
    assert!(sparks > 0, "the drawn run threw no spark");
    corrected.restore_sim(&snapshot);
    for _ in 0..AFTER {
        corrected.tick_sim_only(&PlayerInputs::none());
        heard += collisions_on_the_player(&mut corrected);
    }

    assert_eq!(heard, straight_cues, "the hit sounded twice or not at all");
    assert_eq!(
        corrected.core.sim.contact_gates,
        straight.core.sim.contact_gates
    );
    assert_eq!(
        corrected.hit_sparks_started_for_tests(),
        sparks,
        "the replay drew the spark again"
    );
}

/// A replayed tick decides a weapon hit's sparks but draws none at the locators, also where the
/// caller still draws the rest of the hit (the repulser and the LeachBeam).
#[test]
fn a_replayed_hit_gates_its_locator_and_draws_no_spark() {
    let mut race =
        race_with_weapon_table(Mode::SingleRace, enveloping_pad(), 1.0, one_rocket_table());
    set_locators(&mut race, vec![six_locators()]);
    let blob = super::respawn::one_emitter_pob("WO_HITSPARK", 0);
    let effect = oag_fx::psys::Effect::parse(&blob, oag_fx::psys::ColourScale::Full)
        .expect("the hand-laid effect parses");
    race.view
        .handles
        .insert(oag_title::Trigger::HitSpark, effect);
    let mut hits = [WeaponHit::default(); MAX_SHIPS];
    hits[0].landed = true;
    race.quiet = true;
    race.hit_sparks(&hits, false, true);
    assert!(
        collisions_on_the_player(&mut race) > 0,
        "the gate never ran"
    );
    assert_eq!(race.hit_sparks_started_for_tests(), 0);
}
