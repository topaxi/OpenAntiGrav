//! Wipeout: Omega Collection's weapon bodies and magstrip arc wake, loaded
//! through a race off the extracted package pair.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^omega_weapon_bodies_ground_truth::/)'
//! ```
//!
//! What it pins that `oag-omega`'s own archive test cannot: that the loader's
//! Vita/PS4 branch builds each body at all. The same names behind HD's PS3
//! path fail on Omega with `version 0xedad5cca, expected 0x000a0000` (the
//! shield shell still does), so a title table that names the right files is
//! not a body that draws.

use oag_gameplay::PlayerInputs;
use oag_mesh_render::mesh_render::encode::Program;

fn source() -> Option<String> {
    Some(
        oag_testdata::exact("data/extracted/ps4")?
            .display()
            .to_string(),
    )
}

fn loaded() -> Option<oag_raceplay::Loaded> {
    let source = source()?;
    Some(
        oag_raceplay::load(&oag_raceplay::Options {
            source,
            class: "venom".to_string(),
            mode: oag_race::Mode::SingleRace,
            track: Some(r"Data\environments\talons_junction\track.vex".to_string()),
            seed: Some(1),
            no_effects: true,
            ..oag_raceplay::Options::default()
        })
        .unwrap_or_else(|e| panic!("loading Talon's Junction: {e:#}")),
    )
}

/// Every body the table names builds, and none is reported absent.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn every_body_omega_names_builds_from_its_own_archives() {
    let Some(loaded) = loaded() else {
        return;
    };
    let wired = [
        ("rocket", loaded.rocket_model.is_some()),
        ("mine", loaded.mine_model.is_some()),
        ("bomb", loaded.bomb_model.is_some()),
        ("cannon muzzle flash", loaded.cannon_model.is_some()),
        ("plasma ring", loaded.plasma_blast_models.halo.is_some()),
        (
            "plasma sphere",
            loaded.plasma_blast_models.hemisphere2.is_some(),
        ),
        (
            "plasma halo",
            loaded.plasma_blast_models.hemisphere1.is_some(),
        ),
        ("missile blast", loaded.bomb_blast_models.hd[5].is_some()),
    ];
    let missing: Vec<_> = wired.iter().filter(|(_, ok)| !ok).map(|(n, _)| n).collect();
    assert!(missing.is_empty(), "built nothing for: {missing:?}");

    let absent: Vec<_> = loaded
        .report
        .iter()
        .filter(|line| {
            line.contains(r"Data\Weapons\") && oag_raceplay::loader_log::is_absence(line)
        })
        .collect();
    assert!(
        absent.is_empty(),
        "a weapon body is reported absent: {absent:?}"
    );
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.starts_with(r"Data\Weapons\hd_Rocket.vex")
                && line.contains("Vita/PS4 container")),
        "the rocket did not take the Vita/PS4 branch"
    );
}

/// The glowing bodies an HD-lineage mode builds (`0x0138fca0`, `0x01388130`, `0x0137bb70`,
/// `0x0136d190`), each carrying a glow-table entry for its own program. Omega's table naming
/// none of them, or the builder reading no program, fails here.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn the_glowing_bodies_load_with_their_own_programs() {
    let Some(loaded) = loaded() else {
        return;
    };
    let blast = &loaded.bomb_blast_models.hd;
    let bodies = [
        ("plasma head", &loaded.plasma_blast_models.ball),
        ("leachbeam ball", &loaded.leach_ball_model),
        ("missile heads", &loaded.plasma_blast_models.missile_head),
        ("bomb sphere", &blast[0]),
        ("bomb white sphere", &blast[1]),
        ("bomb bloom ring", &blast[2]),
        ("bomb shockwaves", &blast[3]),
        ("bomb halo", &blast[4]),
    ];
    for (name, model) in bodies {
        let model = model.as_ref().unwrap_or_else(|| panic!("no {name}"));
        assert!(
            oag_mesh_render::mesh_render::encode::rows(&model.materials)
                .iter()
                .any(|e| e.program[0] == Program::WeaponGlow.lane()),
            "{name} draws generically"
        );
    }
    // The core (10), the rays with the bloom disc (11) and the rings (12) of the `Data/Weapons2048`
    // model. `Data/Weapons`' model has no core.
    let missile = blast[5].as_ref().expect("the missile blast");
    let programs: std::collections::BTreeSet<u32> =
        oag_mesh_render::mesh_render::encode::rows(&missile.materials)
            .iter()
            .filter(|e| e.program[0] == Program::WeaponGlow.lane())
            .map(|e| e.program[1] as u32)
            .collect();
    assert_eq!(
        programs,
        [10, 11, 12].into(),
        "the missile blast's programs"
    );
}

/// The Rocket's smoke and the Missile's ribbons load from Omega's own files, on the
/// red pair and the computed ramp its executable builds
/// (`docs/ghidra/functions/vita-2048-eu-v104/weapon-ribbons.md`, "Omega").
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn omegas_weapon_ribbons_load() {
    let Some(loaded) = loaded() else {
        return;
    };
    let textures = &loaded.ribbon_textures;
    let rocket = textures.rocket_smoke.as_ref().expect("the Rocket's smoke");
    assert_eq!(rocket.ramp, oag_fx::rocket_smoke::OpacityRamp::cubed());
    let missile = textures
        .missile_smoke
        .as_ref()
        .expect("the Missile's ribbons");
    assert_eq!(missile.trail.helix.chains, 3, "the red helix");
    assert!(missile.streak_texture.is_some(), "the explosion's streaks");
    let leach = textures.leach_strip.as_ref().expect("the LeachBeam strip");
    assert_eq!(leach.alpha_gain, Some(8.0));
    assert_eq!((leach.glow.width, leach.glow.height), (128, 32));
}

/// An HD-lineage mode builds the arc wake, and a craft that meets a magstrip
/// draws it: the atlas and contact textures decode from `.gnf`, and the wake's
/// draw list is non-empty while a craft is over the strip.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn a_craft_over_a_magstrip_draws_the_arc_wake() {
    let Some(loaded) = loaded() else {
        return;
    };
    assert!(
        loaded.ribbon_textures.magstrip.is_some(),
        "HD_electric_arc_8x8.gnf and HD_ElectricArc_Contact.gnf must both decode"
    );
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.core.sim.set_autopilot(true);
    assert!(race.has_magstrip_wake(), "Omega builds the wake");
    let slots = usize::from(race.core.sim.ship_count());
    let mut drawn = None;
    for tick in 0..2400_u64 {
        race.tick(&PlayerInputs::none());
        race.core.sim.drain_cues();
        let (atlas, _) = race.magstrip_wake_vertices();
        if (0..slots).any(|slot| race.over_magstrip(slot)) && !atlas.is_empty() {
            drawn = Some(tick);
            break;
        }
    }
    println!("first tick a craft is over a strip with the wake drawn: {drawn:?}");
    assert!(drawn.is_some(), "no craft drew an arc within 2400 ticks");
    check_a_beam_raises_its_bursts(&mut race);
    check_hits_smoke_and_a_blast_throws_its_rays_late(&mut race);
}

/// `LeachBeam_Update` (`0x0136a490`) raises the launch, both hits and the break in an HD-lineage
/// mode too, and each plays Omega's own file.
fn check_a_beam_raises_its_bursts(race: &mut oag_raceplay::Race) {
    use oag_title::Trigger;
    race.core.sim.world.leach_beams = Default::default();
    for _ in 0..60 {
        race.tick(&PlayerInputs::none());
    }
    let before = race.leach_bursts_for_tests();
    assert!(race.core.sim.force_leach_lock(0, 1), "a locked beam arms");
    let triggers = [
        Trigger::LeachbeamLaunch,
        Trigger::LeachbeamHitTarget,
        Trigger::LeachbeamBreak,
        Trigger::LeachHitSpark,
    ];
    let mut particles = [0; 4];
    for tick in 0..140 {
        if tick == 120 {
            race.core.sim.world.leach_beams = Default::default();
        }
        // Held ahead of the shooter: a beam out of range or sight breaks before it drains.
        let body = race.core.sim.world.ships[0].physics.body;
        let target = &mut race.core.sim.world.ships[1];
        target.physics.body.position = body.position + body.forward() * 12.0;
        // Its driver answers a beam with a Shield it holds, which swallows the drain and ends it.
        target.pickup.weapon = None;
        target.physics.shield_pickup_timer = 0.0;
        race.tick(&PlayerInputs::none());
        for (most, trigger) in particles.iter_mut().zip(triggers) {
            *most = race.effect_places_for_tests(trigger).1.max(*most);
        }
    }
    let after = race.leach_bursts_for_tests();
    assert!(
        after
            .iter()
            .zip(before)
            .zip([1, 2, 1])
            .all(|((now, then), due)| now - then >= due),
        "{before:?} to {after:?}"
    );
    assert!(particles.iter().all(|most| *most > 0), "{particles:?}");
}

/// `0x0173c810` smokes a hit craft by its shield, and the blast (`0x01385830`) raises its rays
/// half a second in, where 2048's own events raise them with the ring.
fn check_hits_smoke_and_a_blast_throws_its_rays_late(race: &mut oag_raceplay::Race) {
    use oag_core::math::{Quat, Vec3};
    use oag_tables::weapons::Weapon;
    use oag_title::Trigger;
    let seen =
        |race: &oag_raceplay::Race, trigger| !race.effect_places_for_tests(trigger).0.is_empty();
    for (shield, trigger) in [
        (90.0, Trigger::DamageMild),
        (55.0, Trigger::DamageModerate),
        (20.0, Trigger::DamageCritical),
    ] {
        race.core.sim.world.ships[1].physics.shield = shield;
        race.core.sim.world.ships[1].physics.shield_pickup_timer = 0.0;
        race.force_weapon_hit(1);
        assert!(seen(race, trigger), "{trigger:?} at {shield}");
    }
    let at = race.core.sim.world.ships[0].physics.body.position + Vec3::Y * 40.0;
    assert!(
        race.core
            .sim
            .world
            .projectiles
            .lay(Weapon::Bomb, at, 7, 20.0, Quat::IDENTITY)
    );
    let home = race.core.sim.world.ships[1].physics.body;
    race.core.sim.world.ships[1].physics.body.position = at;
    race.tick(&PlayerInputs::none());
    race.core.sim.world.ships[1].physics.body = home;
    let mut after = 0;
    while !seen(race, Trigger::BombRays) {
        assert!(after < 60, "no rays a second after the blast");
        race.tick(&PlayerInputs::none());
        after += 1;
    }
    assert!((28..=32).contains(&after), "the rays came {after} ticks in");
}

/// The Missile blast's nodes play the scale keys their file authors, and those are front-loaded,
/// not a line from 1 to 18: the three glow meshes (`sphere`, `bloom`, `rays`) stand at `1.0` on the
/// first key (frame 1), `3.04` a frame on, `6.53` at frame 4, `12.93` at 10, `15.0` at 15 and `18.0`
/// at 60, and the `shockwave` mesh runs `0.0977`, `1.0` at frame 4 and `44.0` at 60
/// (`docs/ghidra/functions/ps3-hdfury-eu/missile-explosion.md`, "Which node draws which material").
/// A clock that read the keys at another rate, or a table that ignored them, moves every row.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn the_missile_blast_scales_on_the_keys_its_file_authors() {
    let Some(loaded) = loaded() else {
        return;
    };
    let missile = loaded.bomb_blast_models.hd[5]
        .as_ref()
        .expect("the missile blast");
    // The node a mesh object hangs under: the table slot its first vertex names, less one.
    let node_of = |chunk: u32| -> usize {
        let draw = (missile.draws.iter())
            .chain(&missile.alpha_tested_draws)
            .chain(&missile.transparent_draws)
            .find(|draw| draw.chunk == Some(chunk))
            .unwrap_or_else(|| panic!("no draw of mesh {chunk}"));
        let vertex = missile.vertices[missile.indices[draw.range.start as usize] as usize];
        (vertex.xform as usize)
            .checked_sub(1)
            .unwrap_or_else(|| panic!("mesh {chunk} hangs under no node"))
    };
    let nodes: Vec<usize> = (0..4).map(node_of).collect();
    let scale_of = |frame: f32, mesh: usize| -> f32 {
        let m = missile.sample_anim_nodes(frame / 60.0)[nodes[mesh]];
        (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt()
    };
    // (frame, the glow meshes, the shockwave); frame 0 is before the first key, which holds.
    let authored = [
        (0.0, 1.0, 0.0977),
        (1.0, 1.0, 0.0977),
        (2.0, 3.043, 0.3985),
        (4.0, 6.527, 1.0),
        (10.0, 12.934, 5.607),
        (15.0, 15.0, 9.446),
        (60.0, 18.0, 44.0),
        (90.0, 18.0, 44.0),
    ];
    for (frame, glow, shockwave) in authored {
        for mesh in 0..3 {
            let got = scale_of(frame, mesh);
            assert!(
                (got - glow).abs() < 0.01,
                "mesh {mesh} at frame {frame}: {got}, authored {glow}"
            );
        }
        let got = scale_of(frame, 3);
        assert!(
            (got - shockwave).abs() < 0.01,
            "the shockwave at frame {frame}: {got}, authored {shockwave}"
        );
    }
}
