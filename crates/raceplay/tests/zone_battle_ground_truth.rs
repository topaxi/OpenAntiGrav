//! Zone Battle on Wipeout HD/Fury's own disc: the rules load from `DuelStats.xml`, a full grid
//! races, and each rule row does what `docs/ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md`
//! reads, with the numbers the original's frames showed (`rpcs3-capture.md`, "Zone Battle").
//!
//! One load serves every row: each check is a function over a race of its own started from the
//! one `Loaded`'s setup.

use oag_gameplay::{InputSnapshot, PlayerInputs};
use oag_raceplay as race;

fn load(target: Option<u16>) -> Option<race::Loaded> {
    let path = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso")?;
    Some(
        race::load(&race::Options {
            source: path.display().to_string(),
            class: "VENOM".to_string(),
            mode: oag_race::Mode::ZoneBattle,
            track: Some(oag_hd::race::DEFAULT_TRACK.to_string()),
            zone_battle_target: target,
            ..race::Options::default()
        })
        .expect("loading an HD Zone Battle race"),
    )
}

fn start(loaded: &race::Loaded) -> race::Race {
    let mut race = race::Race::start(
        loaded.setup.clone(),
        loaded.view.clone(),
        loaded.modules.clone(),
    );
    race.core.sim.set_autopilot(true);
    race
}

fn press(button: oag_gameplay::input::Button) -> PlayerInputs {
    let mut snapshot = InputSnapshot::new();
    snapshot.buttons.begin_frame(button.bit());
    PlayerInputs::single(snapshot)
}

/// Ticks past the countdown with nothing pressed.
fn past_the_grid(race: &mut race::Race) {
    while oag_race::RaceState::thrust_gated(race.core.sim.world.tick) {
        race.tick(&PlayerInputs::none());
    }
}

fn field(race: &race::Race) -> oag_gameplay::ZoneBattleField {
    *race.core.sim.zone_battle().expect("a Zone Battle field")
}

fn stats(race: &race::Race) -> oag_tables::duel_stats::GamePlay {
    *race.core.sim.zone_battle_stats().expect("DuelStats loaded")
}

fn set_bar(race: &mut race::Race, slot: usize, frac: f32) {
    let max = stats(race).max_bar as f32;
    let field = race.core.sim.world.zone_battle.as_mut().unwrap();
    field.rules.racers[slot].bar = (frac * max).round() as u32;
}

fn check_the_load(race: &race::Race) {
    let s = stats(race);
    assert_eq!(s.max_bar, 3500);
    assert_eq!(s.seconds_per_zone, 20.0);
    assert_eq!(race.core.sim.world.ship_count, 8, "a full grid");
    let f = field(race);
    assert_eq!(f.rules.target, 30, "the Racebox's default target");
    assert_eq!(f.rules.count, 8);
}

/// Passive: a racing craft gains a tenth every 2 s of thrust, so about one zone in 20 s.
fn check_passive_gain(loaded: &race::Loaded) {
    let mut race = start(loaded);
    past_the_grid(&mut race);
    for _ in 0..(21 * 60) {
        race.tick(&PlayerInputs::none());
    }
    let f = field(&race);
    let gained: Vec<f32> = (0..8).map(|slot| f.rules.racers[slot].zone).collect();
    let near_one = gained.iter().filter(|z| (0.9..=1.3).contains(*z)).count();
    assert!(
        near_one >= 6,
        "most of the grid is at about one zone after 21 s: {gained:?}"
    );
}

/// A racer's engine target is the Zone ladder at its whole zones (`start + increment * n`,
/// `<Zone start=34 increment=4.4>`), for the player and an opponent alike.
fn check_engine_target(loaded: &race::Loaded) {
    let mut race = start(loaded);
    past_the_grid(&mut race);
    {
        let f = race.core.sim.world.zone_battle.as_mut().unwrap();
        f.rules.racers[0].zone = 8.7;
        f.rules.racers[5].zone = 21.2;
    }
    let target = |slot| race.core.sim.zone_battle_auto_speed(slot).unwrap();
    assert_eq!(
        target(0),
        oag_race::zone::thrust(34.0, 4.4, 8),
        "n = trunc(8.7)"
    );
    assert_eq!(target(5), oag_race::zone::thrust(34.0, 4.4, 21));
}

/// A wall or a craft contact costs a fixed figure (`EnergyDamageWall` 0.15, `EnergyDamageShip`
/// 0.1), not the impulse law.
fn check_fixed_damage(race: &race::Race) {
    let fixed = race
        .core
        .sim
        .damage_rules()
        .fixed
        .expect("Zone Battle fixes contact damage");
    assert_eq!((fixed.wall, fixed.ship), (0.15, 0.1));
}

/// A zone crossed with no damage since the last is perfect: `ScorePerfectZone` on the bar.
fn check_perfect_zone(loaded: &race::Loaded) {
    let mut race = start(loaded);
    past_the_grid(&mut race);
    let mut energy = [0.0_f32; 8];
    let mut clean = [true; 8];
    for slot in 0..8 {
        energy[slot] = race.core.sim.world.ships[slot].physics.shield;
    }
    for _ in 0..(21 * 60) {
        race.tick(&PlayerInputs::none());
        for slot in 0..8 {
            let now = race.core.sim.world.ships[slot].physics.shield;
            clean[slot] &= now >= energy[slot];
            energy[slot] = now;
        }
    }
    let f = field(&race);
    let s = stats(&race);
    let mut seen = 0;
    for slot in (0..8).filter(|&slot| clean[slot] && f.rules.racers[slot].zone >= 1.0) {
        seen += 1;
        assert_eq!(f.rules.racers[slot].perfect_zones, 1, "slot {slot}");
        assert!(
            f.rules.racers[slot].bar >= s.score_perfect_zone,
            "slot {slot}"
        );
    }
    assert!(seen > 0, "a craft crossed its first zone undamaged");
}

/// BOOST on Triangle: `frac^2 * 8` zones, the bar emptied, a barrier dropped behind.
fn check_boost(loaded: &race::Loaded) {
    let mut race = start(loaded);
    past_the_grid(&mut race);
    set_bar(&mut race, 0, 0.894);
    let before = field(&race).rules.racers[0].zone;
    race.tick(&press(oag_gameplay::input::Button::Square));
    let after = field(&race);
    let gained = after.rules.racers[0].zone - before;
    assert!(
        (gained - 6.4).abs() < 0.05,
        "the +6.4 label at 89.4 %: gained {gained}"
    );
    assert_eq!(after.rules.racers[0].bar, 0);
    assert_eq!(after.barriers.count, 1, "a barrier dropped");
    assert_eq!(after.barriers.barriers[0].owner, 0);
    // 5.2 units behind the craft, following it for 0.5 s, then standing (measured on RPCS3).
    let behind = |race: &race::Race| {
        let body = race.core.sim.world.ships[0].physics.body;
        body.position - body.forward() * oag_weapons::light_barrier::DROP_BEHIND
    };
    let gap =
        |race: &race::Race| (field(race).barriers.barriers[0].position - behind(race)).length();
    for _ in 0..20 {
        race.tick(&PlayerInputs::none());
    }
    assert!(gap(&race) < 0.01, "follows at 5.2 behind: {}", gap(&race));
    for _ in 0..40 {
        race.tick(&PlayerInputs::none());
    }
    assert!(gap(&race) > 5.0, "stands after 0.5 s: {}", gap(&race));
}

/// ABSORB on Circle: energy `+frac * max`, the shield for `ShieldTime`.
fn check_absorb(loaded: &race::Loaded) {
    let mut race = start(loaded);
    past_the_grid(&mut race);
    let max = race.core.sim.world.ships[0].handling.dimensions.shield;
    race.core.sim.world.ships[0].physics.shield = 0.57 * max;
    set_bar(&mut race, 0, 0.894);
    race.tick(&press(oag_gameplay::input::Button::Circle));
    let ship = &race.core.sim.world.ships[0];
    assert_eq!(ship.physics.shield, max, "57 + 89.4 clamps to full");
    assert!(
        ship.physics.shield_pickup_timer > 4.9,
        "a 5 s shield: {}",
        ship.physics.shield_pickup_timer
    );
    assert_eq!(field(&race).rules.racers[0].bar, 0);
}

/// A death takes five zones and empties the bar (7.6 -> 2.6 captured).
fn check_death(loaded: &race::Loaded) {
    let mut race = start(loaded);
    past_the_grid(&mut race);
    {
        let f = race.core.sim.world.zone_battle.as_mut().unwrap();
        f.rules.racers[0].zone = 7.6;
    }
    set_bar(&mut race, 0, 0.5);
    oag_physics::damage::destroy(&mut race.core.sim.world.ships[0].physics);
    race.tick(&PlayerInputs::none());
    let f = field(&race);
    assert!(
        (f.rules.racers[0].zone - 2.6).abs() < 0.01,
        "7.6 -> 2.6: {}",
        f.rules.racers[0].zone
    );
    assert_eq!(f.rules.racers[0].bar, 0);
    // It comes back, as the Eliminator's craft does.
    for _ in 0..(4 * 60) {
        race.tick(&PlayerInputs::none());
    }
    assert_eq!(
        race.core.sim.world.ships[0].physics.craft_state,
        oag_physics::CraftState::Racing,
        "respawned"
    );
    let ship = &race.core.sim.world.ships[0];
    assert_eq!(
        ship.physics.shield, ship.handling.dimensions.shield,
        "RespawnInitialShield 1.0"
    );
}

/// A barrier hit: 40 energy, 1,020 bar points, a second of slowdown, the barrier consumed.
fn check_barrier_hit(loaded: &race::Loaded) {
    let mut race = start(loaded);
    past_the_grid(&mut race);
    let body = race.core.sim.world.ships[0].physics.body;
    let max = race.core.sim.world.ships[0].handling.dimensions.shield;
    race.core.sim.world.ships[0].physics.shield = max;
    set_bar(&mut race, 0, 0.5);
    let f = race.core.sim.world.zone_battle.as_mut().unwrap();
    f.barriers
        .drop_at(3, body.position, body.forward(), body.up(), 2);
    // Past its follow, so it stands where it was put rather than behind slot 3.
    f.barriers.barriers[0].age = oag_weapons::light_barrier::FOLLOW_SECONDS;
    f.energy[0] = max;
    race.tick(&PlayerInputs::none());
    let f = field(&race);
    let ship = &race.core.sim.world.ships[0];
    assert!(f.barriers.barriers[0].consumed, "the barrier is consumed");
    assert!(
        (max - ship.physics.shield - 40.0).abs() < 1.0,
        "40 energy: {} -> {}",
        max,
        ship.physics.shield
    );
    assert_eq!(f.rules.racers[0].bar, 1750 - 1020);
    assert!(
        ship.physics.slowdown_timer > 0.0 || ship.pending_slowdown > 0.0,
        "a second of slowdown queued"
    );
}

/// The target falls by one, 5 s after `target * 8` s of racing.
fn check_target_count_down(loaded: &race::Loaded) {
    let mut race = start(loaded);
    past_the_grid(&mut race);
    {
        let f = race.core.sim.world.zone_battle.as_mut().unwrap();
        f.rules.race_time = 239.9;
    }
    for _ in 0..(5 * 60 + 10) {
        race.tick(&PlayerInputs::none());
    }
    assert_eq!(field(&race).rules.target, 29, "30 -> 29 at 245 s");
}

/// Both Light Barrier models load off the disc, and a dropped barrier is drawn at its pose.
fn check_barrier_models(loaded: &race::Loaded) {
    let models = &loaded.bomb_blast_models.light_barrier;
    assert!(models.barrier.is_some(), "lightbarrier_new.vex");
    assert!(models.shockwave.is_some(), "lightbarrier_new_shockwave.vex");
    let mut race = start(loaded);
    past_the_grid(&mut race);
    assert_eq!(race.light_barrier_matrices().0.len(), 0);
    set_bar(&mut race, 0, 1.0);
    race.tick(&press(oag_gameplay::input::Button::Square));
    let (standing, blasting) = race.light_barrier_matrices();
    assert_eq!((standing.len(), blasting.len()), (1, 0));
}

/// Zone Battle wears Zone's look: Talon's Junction graded by `zonemode.effectsettings`, the
/// stage starting at 1 and stepping with each of the player's boosts.
/// BOOST and ABSORB through the path a window takes: the fire and absorb keys, `Controls`' own
/// tick, the race. A pad's buttons reach the same snapshot bits (`oag_input::pad::map_button`).
fn check_spends_by_key(loaded: &race::Loaded) {
    use oag_input::Controls;
    use winit::keyboard::Key;
    let press_key = |race: &mut race::Race, key: &str| {
        set_bar(race, 0, 1.0);
        let mut controls = Controls::without_pad();
        let idle = controls.player_snapshots();
        race.tick(&idle);
        controls.set_key(&Key::Character(key.into()), true);
        let pressed = controls.player_snapshots();
        let before = field(race).rules.racers[0].zone;
        race.tick(&pressed);
        (before, field(race).rules.racers[0])
    };
    let mut race = start(loaded);
    past_the_grid(&mut race);
    let (before, boosted) = press_key(&mut race, "c");
    assert_eq!(boosted.bar, 0, "the fire key spends the bar");
    assert!(boosted.zone - before >= 7.9, "{before} -> {}", boosted.zone);
    let mut race = start(loaded);
    past_the_grid(&mut race);
    let (before, absorbed) = press_key(&mut race, "z");
    assert_eq!(absorbed.bar, 0, "the absorb key spends the bar");
    assert!(absorbed.zone - before < 1.0, "and adds no zones");
    assert!(race.core.sim.world.ships[0].physics.shield_pickup_timer > 0.0);
    let shell = race.shield_of(0);
    assert!(shell.visible(), "ABSORB raises the hex shell");
}

/// Every craft, the player's included, flies its team's nitro hull.
fn check_hulls(loaded: &race::Loaded) {
    let teams = &loaded.setup.slot_teams;
    // Omega's `Tigron` ships no `_n1` directory.
    assert!(
        teams
            .iter()
            .all(|team| team == "Tigron" || team.ends_with("_n1")),
        "{teams:?}"
    );
}

/// The names of the HUD models up now.
fn shown(race: &race::Race) -> Vec<&'static str> {
    race.hud_models_shown()
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

/// `Duel_HUD_AttackBar.xml`'s seven `<ImageModel>`s load, rays nested in their parents
/// included, and each is up exactly when the reference frames show it.
fn check_bar_effects(loaded: &race::Loaded) {
    use oag_hud::zone_battle::{ABSORB_MODELS, BOOST_MODELS, FULL_MODELS, MODELS, TRIGGER_MODEL};
    use oag_mesh::mesh::{BlendFactor, slots};
    let loaded_names: Vec<&str> = loaded
        .medal_models
        .iter()
        .map(|(widget, _)| widget.name.as_str())
        .collect();
    for name in MODELS {
        assert!(
            loaded_names.contains(&name),
            "{name} loads: {loaded_names:?}"
        );
    }
    for (widget, model) in &loaded.medal_models {
        assert_eq!(
            widget.flip,
            widget.name.contains("Absorb"),
            "only the ABSORB end is mirrored: {}",
            widget.name
        );
        if !widget.additive {
            continue;
        }
        // Every batch adds, the glow body's at full weight and the ray material's by its alpha.
        assert!(!model.transparent_draws.is_empty() && model.draws.is_empty());
        assert!(model.transparent_draws.iter().all(|draw| {
            draw.blend_state
                .is_some_and(|blend| blend.colour.dst == BlendFactor::One)
        }));
        // The rays' material adds by its alpha, which the widget's `add` must not replace.
        if widget.name.ends_with("Rays") {
            assert!(model.transparent_draws.iter().all(|draw| {
                draw.blend_state
                    .is_some_and(|blend| blend.colour.src == BlendFactor::SrcAlpha)
            }));
        }
        assert!(
            model
                .vertices
                .iter()
                .all(|v| v.colour == widget.colour && v.slots & slots::EMISSIVE == slots::EMISSIVE)
        );
    }
    let mut race = start(loaded);
    past_the_grid(&mut race);
    set_bar(&mut race, 0, 0.0);
    race.tick(&PlayerInputs::none());
    assert_eq!(
        shown(&race),
        Vec::<&str>::new(),
        "an empty bar draws nothing"
    );
    set_bar(&mut race, 0, 0.5);
    race.tick(&PlayerInputs::none());
    assert_eq!(shown(&race), [TRIGGER_MODEL], "the hex alone on a part bar");
    set_bar(&mut race, 0, 1.0);
    race.tick(&PlayerInputs::none());
    assert_eq!(
        shown(&race),
        [TRIGGER_MODEL, FULL_MODELS[0], FULL_MODELS[1]]
    );
    for (button, effect) in [
        (oag_gameplay::input::Button::Square, BOOST_MODELS),
        (oag_gameplay::input::Button::Circle, ABSORB_MODELS),
    ] {
        let mut race = start(loaded);
        past_the_grid(&mut race);
        set_bar(&mut race, 0, 1.0);
        race.tick(&press(button));
        assert_eq!(shown(&race), effect, "the spend's end lights");
        for _ in 0..(2 * 60) {
            race.tick(&PlayerInputs::none());
        }
        assert!(shown(&race).contains(&effect[0]), "still up after 2 s");
        for _ in 0..(2 * 60) {
            race.tick(&PlayerInputs::none());
        }
        assert!(!shown(&race).contains(&effect[0]), "gone after 4 s");
    }
}

/// The bar's fill and each row's zone bar reach the draw list: a half bar is its two halves and
/// their two end caps over an empty one.
fn check_bar_draws(loaded: &race::Loaded) {
    let context = loaded.hud.context().expect("the Zone Battle layout loads");
    let mut race = start(loaded);
    past_the_grid(&mut race);
    let readout = race.readout();
    let drawn = |bar: f32, zone: f32| {
        let mut changed = readout.clone();
        let shown = changed.zone_battle.as_mut().expect("a readout");
        shown.bar = bar;
        for row in &mut shown.rows {
            row.zone = zone;
        }
        oag_hud::draw_list(&context, &changed).sprites.len()
    };
    let empty = drawn(0.0, 0.0);
    assert_eq!(drawn(0.5, 0.0) - empty, 4, "two halves and two caps");
    assert_eq!(
        drawn(0.0, 10.0) - empty,
        readout.zone_battle.as_ref().unwrap().rows.len(),
        "one zone bar a row"
    );
}

fn check_zone_look(loaded: &race::Loaded) {
    let mut grade = loaded.zone_grade.clone().expect("Zone's stage grade loads");
    let mut race = start(loaded);
    past_the_grid(&mut race);
    let origin = [0.0; 3];
    grade.follow_boosts(&field(&race).rules, 60.0, origin);
    assert_eq!(grade.blend().current, 1, "the counter starts at 1");
    set_bar(&mut race, 0, 1.0);
    race.tick(&press(oag_gameplay::input::Button::Square));
    assert!(
        grade.follow_boosts(&field(&race).rules, 60.0, origin),
        "a boost steps it"
    );
    assert_eq!(grade.blend().current, 2);
    assert!(grade.blend().weight < 1.0, "the step sweeps in");
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_zone_battle_rules_on_the_disc() {
    let Some(loaded) = load(None) else {
        return;
    };
    check_bar_effects(&loaded);
    check_bar_draws(&loaded);
    check_spends_by_key(&loaded);
    check_hulls(&loaded);
    check_barrier_models(&loaded);
    check_zone_look(&loaded);
    check_the_load(&start(&loaded));
    check_fixed_damage(&start(&loaded));
    check_engine_target(&loaded);
    check_passive_gain(&loaded);
    check_perfect_zone(&loaded);
    check_boost(&loaded);
    check_absorb(&loaded);
    check_death(&loaded);
    check_barrier_hit(&loaded);
    check_target_count_down(&loaded);
}

/// A race to a low target ends with a winner at the live target, and runs the same twice.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn an_hd_zone_battle_races_to_a_result_and_repeats_itself() {
    let Some(loaded) = load(Some(2)) else {
        return;
    };
    let run = || {
        let mut race = start(&loaded);
        let mut hashes = Vec::new();
        for tick in 0..(80 * 60) {
            race.tick(&PlayerInputs::none());
            if tick % 600 == 0 {
                hashes.push(race.core.sim.state_hash());
            }
            if race.core.sim.finished() {
                break;
            }
        }
        (race, hashes)
    };
    let (race, first) = run();
    assert!(race.core.sim.finished(), "the race ended");
    let f = field(&race);
    let ended = f.rules.winner().expect("a racer at the target ended it");
    assert!(f.rules.racers[ended].zone >= f32::from(f.rules.target));
    let zones: Vec<f32> = (0..8).map(|slot| f.rules.racers[slot].zone).collect();
    println!(
        "ended at {:.1} s by slot {ended}, standings {:?}, zones {zones:?}",
        f.rules.race_time, f.rules.order
    );
    // The board leads with the highest zone, which need not be the racer that ended it.
    let leader = usize::from(f.rules.order[0]);
    assert!(zones.iter().all(|&z| z <= zones[leader]), "{zones:?}");
    // Target 2: the count-down starts at 2 * 8 = 16 s and drops it to 1 at 21 s, which the field
    // reaches by passive gain alone at about 20.2 s: the falling target ends this race.
    assert_eq!(f.rules.target, 1, "the count-down lowered the target");
    assert!(
        (20.0..=22.0).contains(&f.rules.race_time),
        "{}",
        f.rules.race_time
    );
    let (_, second) = run();
    assert_eq!(first, second, "the same race twice hashes the same");
}

/// A Zone Battle race on `source` (and `track`, else the title's default) loads the mode's
/// rules, handling and barrier models off that title's own files.
fn check_loads_elsewhere(name: &str, source: &std::path::Path, track: Option<&str>) {
    let loaded = race::load(&race::Options {
        no_effects: true,
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::ZoneBattle,
        track: track.map(str::to_string),
        ..race::Options::default()
    })
    .unwrap_or_else(|e| panic!("{name}: loading a Zone Battle race: {e:#}"));
    let setup = loaded
        .setup
        .zone_battle
        .unwrap_or_else(|| panic!("{name}: DuelStats.xml loads"));
    assert_eq!(setup.stats.max_bar, 3500, "{name}");
    assert_eq!(setup.target, 30, "{name}");
    println!("{name}: barrier table {:?}", setup.barrier);
    let models = &loaded.bomb_blast_models.light_barrier;
    assert!(models.barrier.is_some(), "{name}: LightBarrier_New.vex");
    assert!(models.shockwave.is_some(), "{name}: the shockwave");
    let race = start(&loaded);
    assert!(race.core.sim.zone_battle().is_some(), "{name}");
    println!("{name}: grid {:?}", loaded.setup.slot_teams);
    // Omega's default team is HD-era and ships a nitro hull; 2048's own craft has none.
    if name == "Omega" {
        check_hulls(&loaded);
    }
    // Every bar effect the layout authors is loaded or named as absent, never silently lost.
    for widget in loaded.hud.layout.iter().flat_map(|l| &l.image_models) {
        let built = loaded
            .medal_models
            .iter()
            .any(|(w, _)| w.name == widget.name);
        let said = loaded
            .report
            .iter()
            .any(|line| line.contains(&format!("{} draws nothing", widget.name)));
        assert!(built || said, "{name}: {}", widget.name);
    }
}

/// Omega ships Zone Battle's files in its base package: the race loads off them.
#[test]
#[ignore = "needs data/images/omega-ps4-eu.pkg"]
fn an_omega_zone_battle_loads_its_own_files() {
    let Some(path) = oag_testdata::image("data/images/omega-ps4-eu.pkg") else {
        return;
    };
    check_loads_elsewhere("Omega", &path, None);
}

/// 2048 ships Zone Battle's files with its Fury pack (`patch-v104`): a race on one of the pack's
/// HD circuits loads off them.
#[test]
#[ignore = "needs the unpacked 2048 packages in data/extracted/"]
fn a_2048_zone_battle_loads_the_fury_packs_files() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/extracted/vita/PCSF00007");
    if !path.join("patch-v104").exists() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {} is missing",
            path.display()
        );
        return;
    }
    check_loads_elsewhere(
        "2048",
        &path,
        Some(r"Data\art\published\DLC1\environments\Vineta_K\track.vex"),
    );
}
