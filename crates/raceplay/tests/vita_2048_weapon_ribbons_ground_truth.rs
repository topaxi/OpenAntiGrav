//! 2048's weapon ribbons on the Vita package: a race loads the Rocket's smoke, the
//! Missile's `FatLine` pair and streaks and the LeachBeam's strip from 2048's own
//! `data/ribboneffects` and `data/Tex`, and a fired weapon lays them.
//!
//! **`#[ignore]`d and never run in CI**: it needs the extracted Vita package. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`. The read is
//! `docs/ghidra/functions/vita-2048-eu-v104/weapon-ribbons.md`.

use oag_core::math::{Quat, Vec3};
use oag_fx::rocket_smoke::OpacityRamp;
use oag_gameplay::{InputSnapshot, PlayerInputs};
use oag_raceplay as race;
use oag_tables::weapons::Weapon;
use oag_title::Trigger;

/// The tick the first shot is fired on, after the countdown.
const FIRE: u64 = 421;

/// The tick the Rocket is fired on, after the Missile's streaks have been seen.
const FIRE_ROCKET: u64 = FIRE + 600;

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_2048_race_loads_its_own_ribbons_and_a_shot_lays_them() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        seed: Some(1),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");

    the_ribbons_load_from_2048s_own_files(&loaded);
    the_cockpit_shield_loads_from_the_2048_folder(&loaded);

    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    let mut buttons = oag_core::buttons::Input::new();
    let mut missile_ribbons = 0;
    let mut streaks = 0;
    let mut rocket = 0;
    for tick in 1..=FIRE_ROCKET + 30 {
        if tick == FIRE - 1 {
            race.core.sim.world.ships[0].pickup.weapon = Some(Weapon::Missile);
        }
        if tick == FIRE_ROCKET - 1 {
            race.core.sim.world.ships[0].pickup.weapon = Some(Weapon::Rocket);
        }
        let held = if tick == FIRE || tick == FIRE_ROCKET {
            1 << oag_core::buttons::Button::Square as u32
        } else {
            0
        };
        buttons.begin_frame(held);
        race.tick(&PlayerInputs::single(InputSnapshot {
            buttons,
            ..InputSnapshot::EMPTY
        }));
        // While the player's own Missile flies: its helix fades for seconds after it ends, into
        // an opponent's launch.
        let slots = &race.core.sim.world.projectiles.slots;
        if slots
            .iter()
            .any(|shot| shot.kind == Some(Weapon::Missile) && shot.owner == 0)
        {
            missile_ribbons = missile_ribbons.max(race.missile_smoke_live());
        }
        if streaks == 0 {
            streaks = race.missile_streaks_live();
        }
        rocket = rocket.max(race.rocket_smoke_live());
    }
    assert_eq!(
        missile_ribbons, 4,
        "a stub and a helix at each of the two heads"
    );
    assert_eq!(
        streaks, 10,
        "2048's explosion takes ten streaks, HD's sixteen"
    );
    assert!(rocket > 0, "the Rocket laid no smoke ribbon");
}

fn the_ribbons_load_from_2048s_own_files(loaded: &race::Loaded) {
    let textures = &loaded.ribbon_textures;
    let rocket = textures.rocket_smoke.as_ref().expect("the Rocket's smoke");
    assert_eq!(rocket.ramp, OpacityRamp::cubed(), "2048 computes its ramp");
    let missile = textures
        .missile_smoke
        .as_ref()
        .expect("the Missile's ribbons");
    assert_eq!(
        missile.trail.helix.chains, 1,
        "the yellow helix, not HD's three"
    );
    assert!(missile.streak_texture.is_some(), "the explosion's streaks");
    assert_eq!(
        missile.trail.colours, [[1.0; 3]; 2],
        "the yellow pair's pool vectors are white"
    );
    assert!(
        missile.trail.head_orbit.is_some(),
        "2048's heads circle the path"
    );
    assert_eq!(
        missile.trail.blast_streak.map(|streak| streak.colour),
        Some([1.0, 0.25, 0.1])
    );
    let leach = textures.leach_strip.as_ref().expect("the LeachBeam strip");
    assert_eq!(leach.alpha_gain, Some(8.0));
    assert_eq!((leach.glow.width, leach.glow.height), (128, 32));

    assert!(
        !loaded
            .report
            .iter()
            .any(|line| line.contains("HD_missile_explosion")),
        "2048's own events build no Missile explosion model: {:#?}",
        loaded.report
    );
    for named in [
        "rocket smoke ribbon: Data/RibbonEffects/textures/smoke_trails_frame2_ALPHA.gxt",
        "missile ribbons: Data/Tex/ThickLine_Yellow.gxt",
        "missile explosion streaks: Data/Tex/ThickLine_bighalo.gxt",
        "leach strip: glow Data/RibbonEffects/textures/hd_leechbeam.gxt",
    ] {
        assert!(
            loaded.report.iter().any(|line| line.starts_with(named)),
            "the report does not name: {named}"
        );
    }
}

/// `ShipShield_Construct` takes `Data/Weapons2048` in 2048's modes. Shell and sphere author alpha
/// `0` there, which no program reads, so the raised colour settles at `0` and a Shield that ends
/// takes its shell with it.
fn the_cockpit_shield_loads_from_the_2048_folder(loaded: &race::Loaded) {
    assert!(
        loaded.report.iter().any(|line| {
            line.starts_with(r"Data\Weapons2048\vr_shield_cockpit.vex:")
                && line.contains("the shield seen from inside the cockpit")
        }),
        "the cockpit sphere is not 2048's"
    );
    let targets: Vec<_> = loaded.view.shield_targets.iter().flatten().collect();
    assert!(!targets.is_empty(), "no craft's shell authors a colour");
    assert!(
        targets.iter().all(|colour| colour[3] == 0.0),
        "an alpha the files do not author: {targets:?}"
    );
    assert_eq!(
        loaded.view.shield_palette.colour_rate,
        oag_fx::shield::CONTENT_2048_COLOUR_RATE
    );
}

/// A LeachBeam's ball flies for 0.4 s and lays the launch element at its place, one node a
/// tick along the strip from the shooter out to the target; the node ages out after the ball.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_2048_leach_beam_lays_its_launch_element_while_the_ball_flies() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        seed: Some(1),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.starts_with("leach launch element: Data/Tex/LeachBeam.gxt")),
        "the launch element's texture is not named: {:#?}",
        loaded.report
    );
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    for _ in 0..oag_race::COUNTDOWN_TICKS + 60 {
        race.tick(&PlayerInputs::single(InputSnapshot::EMPTY));
    }
    check_a_held_ball_grows_and_goes(&mut race);
    check_a_mines_glows(&mut race);
    check_a_bombs_effects(&mut race);
    check_a_plasmas_rings(&mut race);
    check_a_plasmas_sprite_templates(&race);
    check_a_plasmas_release_stays_where_it_left(&mut race);
    check_a_hit_smokes_by_the_shield_left(&mut race);
    let sparks = race.damage_smokes_started_for_tests();
    let mut drained = 0;
    assert!(race.core.sim.force_leach_lock(0, 1), "a locked beam arms");
    let (mut laid_ticks, mut after_ball) = (0, false);
    let mut balls = std::collections::BTreeMap::new();
    let mut bursts = LeachBursts::default();
    for _ in 0..120 {
        // The grid is longer than the beam's range: the target is held ahead of the shooter.
        let body = race.core.sim.world.ships[0].physics.body;
        race.core.sim.world.ships[1].physics.body.position = body.position + body.forward() * 40.0;
        // The target's own driver may have raised a Shield, which takes the drain.
        race.core.sim.world.ships[1].physics.shield_pickup_timer = 0.0;
        race.tick(&PlayerInputs::single(InputSnapshot::EMPTY));
        bursts.check(&race);
        drained = drained.max(race.damage_smokes_started_for_tests() - sparks);
        let (on_beams, _, particles) = race.leach_balls_for_tests();
        let Some(beam) = race.core.sim.world.leach_beams.iter().flatten().next() else {
            continue;
        };
        if beam.disconnected_at.is_none() {
            let state = match beam.age {
                age if age < 0.4 => "flight",
                age if age < 0.7 => "return",
                _ => "held",
            };
            balls.entry(state).or_insert((on_beams, 0)).1 += particles;
        }
        if beam.age < 0.4 && race.leach_launch_live() {
            laid_ticks += 1;
        }
        after_ball |= beam.age > 0.45 && race.leach_launch_live();
    }
    assert!(
        laid_ticks > 10,
        "the ball laid the element on {laid_ticks} ticks"
    );
    assert!(after_ball, "the element is gone when the ball lands");
    // `0x811ebda8`: the flying ball, then the returning one with a ball at each end of the strip,
    // then the drain trip's with the same two.
    let count = |state| balls.get(state).map(|(count, _)| *count);
    assert_eq!(
        ["flight", "return", "held"].map(count),
        [Some(1), Some(3), Some(3)]
    );
    assert!(
        balls.values().all(|(_, p)| *p > 0),
        "no particles: {balls:?}"
    );
    race.core.sim.world.leach_beams = Default::default();
    race.tick(&PlayerInputs::single(InputSnapshot::EMPTY));
    let (on_beams, _, particles) = race.leach_balls_for_tests();
    assert_eq!((on_beams, particles), (0, 0), "the balls die with the beam");
    for _ in 0..10 {
        bursts.check(&race);
        race.tick(&PlayerInputs::single(InputSnapshot::EMPTY));
    }
    assert_eq!(race.leach_bursts_for_tests(), [1, 2, 1]);
    assert!(
        drained > 0
            && !race
                .effect_places_for_tests(Trigger::LeachHitSpark)
                .0
                .is_empty(),
        "a drained craft shows no hit spark"
    );
    assert!(
        bursts.particles.iter().all(|most| *most > 0),
        "a burst with no particles: {:?}",
        bursts.particles
    );
}

/// A laid Bomb wears `WO_BOMB_HALO`, past 18 s `WO_BOMB_HALO_FAST` alone, and its blast raises
/// the ring 2.75 under itself along the bomb's up and the rays at itself, on one tick.
fn check_a_bombs_effects(race: &mut race::Race) {
    let idle = PlayerInputs::single(InputSnapshot::EMPTY);
    let at = race.core.sim.world.ships[0].physics.body.position + Vec3::new(0.0, 40.0, 0.0);
    let pose = Quat::from_rotation_z(0.5);
    let up = pose * Vec3::Y;
    let seen = |race: &race::Race, trigger, at: Vec3| {
        let (places, live) = race.effect_places_for_tests(trigger);
        (places.iter().any(|place| place.distance(at) < 0.01), live)
    };
    assert!(
        race.core
            .sim
            .world
            .projectiles
            .lay(Weapon::Bomb, at, 7, 20.0, pose),
        "a free slot"
    );
    for _ in 0..30 {
        race.tick(&idle);
    }
    let (worn, live) = seen(race, Trigger::BombGlow, at);
    assert!(worn && live > 0, "the glow: {worn}, {live} particles");
    assert_eq!(seen(race, Trigger::BombGlowFast, at), (false, 0));
    for shot in &mut race.core.sim.world.projectiles.slots {
        if shot.kind == Some(Weapon::Bomb) && shot.position == at {
            shot.age = 18.0;
        }
    }
    for _ in 0..30 {
        race.tick(&idle);
    }
    let (worn, live) = seen(race, Trigger::BombGlowFast, at);
    assert!(worn && live > 0, "the fast glow: {worn}, {live} particles");

    let home = race.core.sim.world.ships[1].physics.body;
    race.core.sim.world.ships[1].physics.body.position = at;
    race.tick(&idle);
    race.core.sim.world.ships[1].physics.body = home;
    // The blast's two shockwave rings stand at the blast itself.
    let laws = oag_2048::TITLE.effects.shockwaves.expect("2048's rings");
    let rings = race.shockwaves_for_tests();
    let here: Vec<_> = rings
        .iter()
        .filter(|(_, _, place)| place.distance(at) < 0.01)
        .map(|&(law, elapsed, _)| (law, elapsed))
        .collect();
    assert_eq!(
        here,
        [(laws.bomb[0], 0.0), (laws.bomb[1], 0.0)],
        "{rings:?}"
    );
    assert!(
        seen(race, Trigger::BombSmokering, at - up * 2.75).0,
        "the ring: {:?}, due at {}",
        race.effect_places_for_tests(Trigger::BombSmokering),
        at - up * 2.75
    );
    assert!(seen(race, Trigger::BombRays, at).0, "the rays' place");
    race.tick(&idle);
    assert!(seen(race, Trigger::BombRays, at).1 > 0, "no rays live");
}

/// A fired Plasma raises its launch pair on the bolt, once, and its hit one ring where it lands.
fn check_a_plasmas_rings(race: &mut race::Race) {
    let laws = oag_2048::TITLE.effects.shockwaves.expect("2048's rings");
    let idle = PlayerInputs::single(InputSnapshot::EMPTY);
    for _ in 0..90 {
        race.tick(&idle);
    }
    let body = race.core.sim.world.ships[0].physics.body;
    let (forward, up) = (body.forward(), body.up());
    let sky = body.position + up * 60.0;
    assert!(
        race.core
            .sim
            .world
            .projectiles
            .charge_up(sky, forward * 80.0, 7, 0.2),
        "a free slot"
    );
    let count = |race: &race::Race, law| {
        let rings = race.shockwaves_for_tests();
        rings.iter().filter(|(of, _, _)| *of == law).count()
    };
    race.tick(&idle);
    race.tick(&idle);
    assert_eq!(
        laws.plasma_launch.map(|law| count(race, law)),
        [1, 1],
        "the launch pair"
    );
    let mut hit = None;
    for _ in 0..600 {
        let bolts = race.core.sim.world.projectiles.slots.iter();
        let last = bolts
            .filter(|shot| shot.kind == Some(Weapon::Plasma))
            .map(|shot| shot.position)
            .next();
        race.tick(&idle);
        let rings = race.shockwaves_for_tests();
        if let Some(&(_, elapsed, at)) = rings.iter().find(|(of, _, _)| *of == laws.plasma_hit[0]) {
            hit = Some((elapsed, at, last.expect("it flew until now")));
            break;
        }
    }
    let (elapsed, at, last) = hit.expect("the bolt hit nothing in ten seconds");
    assert_eq!(elapsed, 0.0);
    assert_eq!(count(race, laws.plasma_hit[0]), 1);
    assert!(at.distance(last) < 20.0, "{at} against the bolt at {last}");
}

/// The Plasma's three effects play their files' own sprite templates, beside their emitters.
fn check_a_plasmas_sprite_templates(race: &race::Race) {
    for (trigger, templates) in [
        (Trigger::PlasmaFlare, &["glow3", "glow2"][..]),
        (Trigger::PlasmaCharging, &["GLOW"][..]),
        (Trigger::PlasmaLaunch, &["RING", "FLASH"][..]),
    ] {
        let effect = race.effect_for_tests(trigger).expect("the effect loaded");
        for template in templates {
            assert!(
                effect
                    .emitters
                    .iter()
                    .any(|emitter| emitter.name == *template),
                "{trigger:?} draws no {template}"
            );
        }
    }
}

/// 2048's release effect is spawned on a copy of the muzzle's matrix: it does not follow a
/// craft that moves on.
fn check_a_plasmas_release_stays_where_it_left(race: &mut race::Race) {
    let idle = PlayerInputs::single(InputSnapshot::EMPTY);
    for _ in 0..300 {
        race.tick(&idle);
    }
    let body = race.core.sim.world.ships[0].physics.body;
    let sky = body.position + body.up() * 60.0;
    assert!(
        race.core
            .sim
            .world
            .projectiles
            .charge_up(sky, body.forward() * 80.0, 0, 0.05),
        "a free slot"
    );
    let places = |race: &race::Race| race.effect_places_for_tests(Trigger::PlasmaLaunch).0;
    let left = (0..30).find_map(|_| {
        race.tick(&idle);
        places(race).first().copied()
    });
    let left = left.expect("the bolt was released");
    race.core.sim.world.ships[0].physics.body.position += body.forward() * 25.0;
    race.tick(&idle);
    let now = places(race).first().copied().expect("still emitting");
    assert!(
        now.distance(left) < 0.01,
        "{now} followed the craft from {left}"
    );
}

/// A laid Mine wears `WO_MINE_HALO`, and `WO_MINE_HALO_FAST` alone in the last second of its life.
fn check_a_mines_glows(race: &mut race::Race) {
    let idle = PlayerInputs::single(InputSnapshot::EMPTY);
    let at = race.core.sim.world.ships[0].physics.body.position + Vec3::new(0.0, 45.0, 0.0);
    assert!(
        race.core
            .sim
            .world
            .projectiles
            .lay(Weapon::Mine, at, 7, 1.5, Quat::IDENTITY),
        "a free slot"
    );
    let seen = |race: &race::Race, trigger| {
        let (places, live) = race.effect_places_for_tests(trigger);
        (places.iter().any(|place| place.distance(at) < 0.01), live)
    };
    for _ in 0..25 {
        race.tick(&idle);
    }
    let (worn, live) = seen(race, Trigger::MineGlow);
    assert!(worn && live > 0, "the glow: {worn}, {live} particles");
    assert_eq!(seen(race, Trigger::MineGlowFast), (false, 0));
    for _ in 0..40 {
        race.tick(&idle);
    }
    let (worn, live) = seen(race, Trigger::MineGlowFast);
    assert!(worn && live > 0, "the fast glow: {worn}, {live} particles");
    for _ in 0..40 {
        race.tick(&idle);
    }
    check_a_gone_mines_glows(race, at);
}

/// A Mine takes both of its glows with it, the one it wears and the one fading from the swap.
fn check_a_gone_mines_glows(race: &mut race::Race, at: Vec3) {
    let idle = PlayerInputs::single(InputSnapshot::EMPTY);
    let live = |race: &race::Race| {
        [Trigger::MineGlow, Trigger::MineGlowFast].map(|glow| race.effect_places_for_tests(glow).1)
    };
    assert_eq!(live(race), [0, 0], "the expired mine's glows");
    assert!(
        race.core
            .sim
            .world
            .projectiles
            .lay(Weapon::Mine, at, 7, 3.0, Quat::IDENTITY),
        "a free slot"
    );
    let mine = |race: &mut race::Race, lifetime| {
        let slots = &mut race.core.sim.world.projectiles.slots;
        let mine = slots.iter_mut().find(|s| s.kind == Some(Weapon::Mine));
        mine.expect("the mine lies").lifetime = lifetime;
    };
    for _ in 0..30 {
        race.tick(&idle);
    }
    mine(race, 0.99);
    for _ in 0..3 {
        race.tick(&idle);
    }
    let [slow, fast] = live(race);
    assert!(
        slow > 0 && fast > 0,
        "both glows at the swap: {slow}, {fast}"
    );
    mine(race, 0.0);
    race.tick(&idle);
    assert_eq!(live(race), [0, 0], "the glows outlived the mine");
}

/// `0x81271a50`: above 70 one mild smoke, above 40 one moderate, under it the critical one and
/// the moderate beside it.
fn check_a_hit_smokes_by_the_shield_left(race: &mut race::Race) {
    let mut smokes = |shield: f32| {
        let before = race.damage_smokes_started_for_tests();
        race.core.sim.world.ships[1].physics.shield = shield;
        race.core.sim.world.ships[1].physics.shield_pickup_timer = 0.0;
        race.force_weapon_hit(1);
        let started = race.damage_smokes_started_for_tests() - before;
        let live = |trigger| !race.effect_places_for_tests(trigger).0.is_empty();
        let seen = [
            Trigger::DamageMild,
            Trigger::DamageModerate,
            Trigger::DamageCritical,
        ]
        .map(live);
        (started, seen)
    };
    // The blast that came before left a state of its own: each shield here changes it.
    let (started, seen) = smokes(55.0);
    assert_eq!((started, seen[1]), (1, true), "moderate");
    let (started, seen) = smokes(90.0);
    assert_eq!((started, seen[0]), (1, true), "mild");
    let (started, seen) = smokes(20.0);
    assert_eq!((started, seen[2]), (2, true), "critical");
    race.core.sim.world.ships[1].physics.shield = 90.0;
}

/// A craft that takes a LeachBeam carries a ball until 0.6 s after the weapon is gone
/// (`0x811eacf0`, `0x811ec0ae`).
fn check_a_held_ball_grows_and_goes(race: &mut race::Race) {
    let held = |race: &race::Race| race.leach_balls_for_tests().1;
    let others = held(race);
    race.core.sim.world.ships[0].pickup.weapon = Some(oag_tables::weapons::Weapon::LeachBeam);
    let step = |race: &mut race::Race, ticks: usize| {
        for _ in 0..ticks {
            race.tick(&PlayerInputs::single(InputSnapshot::EMPTY));
        }
    };
    step(race, 30);
    assert_eq!(held(race), others + 1, "the held ball");
    assert!(race.leach_balls_for_tests().2 > 0, "the held ball emits");
    race.core.sim.world.ships[0].pickup.weapon = None;
    step(race, 30);
    assert_eq!(held(race), others + 1, "still shrinking at 0.5 s");
    step(race, 10);
    assert_eq!(held(race), others, "gone after 0.6 s");
}

/// Where each LeachBeam burst is the tick it is raised: the launch at the firing craft's muzzle,
/// the first hit on the target, the second back on the shooter, the break on the strip between
/// them (`LeachBeam_Update`, `0x811e9984`).
#[derive(Default)]
struct LeachBursts {
    raised: [u32; 3],
    /// The most live particles of each seen at once.
    particles: [usize; 3],
}

impl LeachBursts {
    fn check(&mut self, race: &race::Race) {
        let raised = race.leach_bursts_for_tests();
        let ships = &race.core.sim.world.ships;
        let (shooter, target) = (
            ships[0].physics.body.position,
            ships[1].physics.body.position,
        );
        let near = |trigger, at: oag_core::math::Vec3, within: f32| {
            let (places, _) = race.effect_places_for_tests(trigger);
            assert!(
                places.iter().any(|place| place.distance(at) < within),
                "{trigger:?}: {places:?}, due within {within} of {at}"
            );
        };
        if raised[0] != self.raised[0] {
            near(Trigger::LeachbeamLaunch, shooter, 10.0);
        }
        if raised[1] != self.raised[1] {
            let on = if raised[1] == 1 { target } else { shooter };
            near(Trigger::LeachbeamHitTarget, on, 0.01);
        }
        if raised[2] != self.raised[2] {
            let middle = (shooter + target) * 0.5;
            near(
                Trigger::LeachbeamBreak,
                middle,
                shooter.distance(target) * 0.5 + 10.0,
            );
        }
        self.raised = raised;
        for (most, trigger) in self.particles.iter_mut().zip([
            Trigger::LeachbeamLaunch,
            Trigger::LeachbeamHitTarget,
            Trigger::LeachbeamBreak,
        ]) {
            *most = race.effect_places_for_tests(trigger).1.max(*most);
        }
    }
}
