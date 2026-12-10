//! The official mod `oag.rebalance` on a real Pulse disc: what an Eliminator race reads with it
//! on and off, and what one full leech beam then takes (`docs/tools/mods.md`, "Weapon tuning").
//! The mod's four values are this project's; the disc's are the ones it replaces.

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;
use oag_tables::weapons::{Weapon, WeaponStats};

const IMAGE: &str = "data/images/pulse-psp-eu.chd";

/// Registers the mod as the composition root does for one that is on, or nothing.
/// `None` when the official-mods submodule is not checked out.
fn switch(on: bool) -> Option<()> {
    let manifest = oag_testdata::exact("assets/mods/official/rebalance/oag-mod.toml")?;
    let module = oag_mod::Mod::open(manifest.parent()?).expect("the mod opens");
    let m = module.manifest;
    oag_source::layers::register_enabled(if on {
        vec![oag_source::layers::EnabledMod {
            id: m.id,
            version: m.version.to_string(),
            titles: m.titles,
            only_platform: None,
            network: m.network_races,
            weapon_stats: m.weapon_stats,
            ai_aim: m.ai_aim,
            effects: Vec::new(),
        }]
    } else {
        Vec::new()
    });
    Some(())
}

fn load(mode: oag_race::Mode, campaign: bool) -> Option<race::Loaded> {
    let image = oag_testdata::image(IMAGE)?;
    Some(
        race::load(&race::Options {
            no_effects: true,
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            mode,
            campaign,
            opponents: true,
            ..race::Options::default()
        })
        .expect("loading the race"),
    )
}

fn table(loaded: &race::Loaded) -> &WeaponStats {
    loaded.setup.weapons.as_ref().expect("a weapon table")
}

/// LeachBeam `damage`, `active_time`, `slowShipFactor` and Shield `time`.
fn four(stats: &WeaponStats) -> [f32; 4] {
    let beam = stats.leach_beam().expect("a LeachBeam");
    let shield = stats.simple(Weapon::Shield).expect("a Shield");
    [
        beam.damage,
        beam.active_time,
        beam.slow_ship_factor,
        shield.time,
    ]
}

/// Every value but the mod's four is the disc's.
fn assert_only_the_four_moved(disc: &WeaponStats, modded: &WeaponStats) {
    let mut beam = disc.leach_beam().expect("a LeachBeam");
    let patched = modded.leach_beam().expect("a LeachBeam");
    beam.damage = patched.damage;
    beam.active_time = patched.active_time;
    beam.slow_ship_factor = patched.slow_ship_factor;
    assert_eq!(patched, beam);
    let mut shield = disc.simple(Weapon::Shield).expect("a Shield");
    shield.time = modded.simple(Weapon::Shield).expect("a Shield").time;
    assert_eq!(modded.simple(Weapon::Shield), Some(shield));
    assert_eq!(modded.slowdown_limit, disc.slowdown_limit);
    for weapon in [Weapon::Turbo, Weapon::Autopilot] {
        assert_eq!(modded.simple(weapon), disc.simple(weapon));
    }
    assert_eq!(modded.rocket(), disc.rocket());
    assert_eq!(modded.missile(), disc.missile());
    assert_eq!(modded.plasma(), disc.plasma());
    assert_eq!(modded.mine(), disc.mine());
    assert_eq!(modded.bomb(), disc.bomb());
    assert_eq!(modded.cannon(), disc.cannon());
    assert_eq!(modded.quake(), disc.quake());
    assert_eq!(modded.repulser(), disc.repulser());
    assert_eq!(modded.shuriken(), disc.shuriken());
    assert_eq!(modded.absorb, disc.absorb);
    assert_eq!(modded.pickups, disc.pickups);
    assert_eq!(modded.skipped, disc.skipped);
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_rebalance_mod_changes_an_eliminator_table_and_a_campaigns_and_no_other() {
    use oag_race::Mode::{Eliminator, SingleRace};
    if switch(false).is_none() {
        return;
    }
    let (Some(off), Some(off_race)) = (load(Eliminator, false), load(SingleRace, false)) else {
        return;
    };
    switch(true);
    let on = load(Eliminator, false).expect("the image");
    let campaign = load(Eliminator, true).expect("the image");
    let on_race = load(SingleRace, false).expect("the image");

    let disc = table(&off);
    assert_eq!(four(disc), [0.5, 10.0, 0.5, 1.0], "the disc's own");
    for (what, loaded) in [("a race", &on), ("a campaign race", &campaign)] {
        let modded = table(loaded);
        assert_eq!(four(modded), [0.2, 5.0, 0.6, 2.5], "{what}");
        assert_only_the_four_moved(disc, modded);
        let report = loaded.report.join("\n");
        assert!(
            report.contains("mod oag.rebalance sets LeachBeam damage to 0.2 (disc 0.5)"),
            "{what} does not say so:\n{report}"
        );
    }
    assert_eq!(
        table(&on_race),
        table(&off_race),
        "the ordinary race table is untouched"
    );
    assert!(!off.report.join("\n").contains("oag.rebalance"));
}

/// One leech beam on a craft with a full shield, flown through `Race::tick` on the grid with
/// both craft held where they stand so the link never breaks.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_full_rebalanced_beam_takes_about_70_energy_and_leaves_the_craft_alive() {
    if switch(true).is_none() {
        return;
    }
    let Some(loaded) = load(oag_race::Mode::Eliminator, false) else {
        return;
    };
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    let held = [0, 1].map(|slot| race.core.sim.world.ships[slot].physics.body);
    let full = race.core.sim.world.ships[1].physics.shield;
    assert!(race.core.sim.force_leach_lock(0, 1), "the beam arms");
    let beam = race
        .core
        .sim
        .world
        .leach_beams_iter()
        .next()
        .copied()
        .expect("the beam");
    assert_eq!(
        (beam.damage, beam.active_time, beam.slow_ship_factor),
        (0.2, 5.0, 0.6),
        "the beam is built off the patched table"
    );

    // Every tick the link holds, to the one it lets go on, which drains nothing.
    let mut drains = Vec::new();
    let mut age = 0.0;
    for _ in 0..600 {
        let before = race.core.sim.world.ships[1].physics.shield;
        race.tick(&PlayerInputs::single(oag_gameplay::InputSnapshot::new()));
        for (slot, body) in held.iter().enumerate() {
            race.core.sim.world.ships[slot].physics.body = *body;
        }
        let lost = before - race.core.sim.world.ships[1].physics.shield;
        let beam = race.core.sim.world.leach_beams_iter().next().copied();
        let beam = beam.expect("the beam lingers after it lets go");
        age = beam.age;
        if !beam.connected() {
            assert_eq!(lost, 0.0, "the tick it lets go drains nothing");
            break;
        }
        drains.push(lost);
    }
    let after = race.core.sim.world.ships[1].physics.shield;
    let ticks = drains.len();
    println!(
        "full shield {full}, first drain {}, {} more of 0.2, took {}, left {after}, let go at \
         {age} s",
        drains[0],
        ticks - 1,
        full - after
    );
    assert!(
        age >= 5.0,
        "it let go at {age} s, not on its own active_time"
    );
    assert!((drains[0] - 10.0).abs() < 1e-3, "first tick {}", drains[0]);
    assert!(drains[1..].iter().all(|d| (d - 0.2).abs() < 1e-3));
    assert!((298..=299).contains(&(ticks - 1)), "{ticks}");
    assert!((full - after - 69.8).abs() < 0.3, "took {}", full - after);
    assert!(after > 0.0, "one beam killed it");
}
