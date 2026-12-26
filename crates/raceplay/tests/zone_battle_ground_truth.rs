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

/// One tick with every AI craft's wait held at its start, so none spends its bar.
fn tick_without_spends(race: &mut race::Race) {
    for ai in &mut race.core.sim.world.zone_battle.as_mut().unwrap().ai {
        ai.timer = 0.0;
    }
    race.tick(&PlayerInputs::none());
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
        tick_without_spends(&mut race);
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
    // Each racer starts just short of its first zone, so it crosses before the first corner: no
    // craft has to stay off the walls for a whole zone.
    for racer in &mut race
        .core
        .sim
        .world
        .zone_battle
        .as_mut()
        .unwrap()
        .rules
        .racers
    {
        racer.zone = 0.9;
    }
    let mut energy = [0.0_f32; 8];
    let mut clean = [true; 8];
    for slot in 0..8 {
        energy[slot] = race.core.sim.world.ships[slot].physics.shield;
    }
    for _ in 0..(3 * 60) {
        tick_without_spends(&mut race);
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

/// Slot `slot`'s bar at `frac`, its wait over and its next boost waiting for `threshold`.
fn ready(race: &mut race::Race, slot: usize, frac: f32, threshold: f32) {
    set_bar(race, slot, frac);
    race.core.sim.world.zone_battle.as_mut().unwrap().ai[slot] = oag_race::zone_battle::ai::AiBar {
        timer: 10.0,
        threshold,
        last_bar: 0.0,
    };
}

/// An AI craft spends by the original's law, not on a full bar, and no person's craft is decided
/// for: not the player's, not a remote person's, not one whose person is away.
fn check_ai_spends(loaded: &race::Loaded) {
    use oag_gameplay::Controller;
    let mut race = start(loaded);
    race.core.sim.world.controllers[1] = Controller::Remote;
    race.core.sim.world.controllers[2] = Controller::Away;
    assert_eq!(
        field(&race).ai[3],
        oag_race::zone_battle::ai::AiBar::default()
    );
    past_the_grid(&mut race);
    for slot in 0..4 {
        ready(&mut race, slot, 0.5, 0.4);
    }
    let before = field(&race);
    let hash = race.core.sim.state_hash();
    race.tick(&PlayerInputs::none());
    let after = field(&race);
    for slot in 0..3 {
        assert!(
            after.rules.racers[slot].bar >= 1750,
            "slot {slot} is a person's"
        );
        assert_eq!(after.ai[slot], before.ai[slot], "slot {slot}");
    }
    let gained = after.rules.racers[3].zone - before.rules.racers[3].zone;
    assert_eq!(after.rules.racers[3].bar, 0, "half a bar boosts");
    assert!((2.0..2.2).contains(&gained), "0.5^2 * 8: {gained}");
    assert_eq!(after.barriers.barriers[0].owner, 3, "and drops a barrier");
    assert!(after.ai[3].threshold < 0.0 && after.ai[3].timer == 0.0);
    race.core.sim.world.zone_battle = Some(before);
    let undecided = race.core.sim.state_hash();
    race.core.sim.world.zone_battle.as_mut().unwrap().ai[3].timer += 1.0;
    assert_ne!(race.core.sim.state_hash(), undecided, "the wait is hashed");
    assert_ne!(hash, undecided);

    // At 15 energy it absorbs, 0.4 a try and a try every 2 s, on a bar no boost would take.
    let mut race = start(loaded);
    past_the_grid(&mut race);
    let mut tries = 0;
    let absorbed = (0..(20 * 60)).any(|_| {
        set_bar(&mut race, 3, 0.5);
        race.core.sim.world.ships[3].physics.shield = 15.0;
        let f = race.core.sim.world.zone_battle.as_mut().unwrap();
        f.ai[3].threshold = 1.0;
        f.ai[3].last_bar = 0.0;
        let waited = f.ai[3].timer;
        race.tick(&PlayerInputs::none());
        let f = field(&race);
        tries += u32::from(f.ai[3].timer < waited);
        f.rules.racers[3].bar == 0
    });
    let ship = &race.core.sim.world.ships[3];
    assert!(absorbed, "no absorb in {tries} tries");
    println!("absorbed on try {tries}, energy {}", ship.physics.shield);
    assert!(ship.physics.shield > 60.0, "half a bar of energy");
    assert!(ship.physics.shield_pickup_timer > 4.9, "and the shield");
}

/// Every bar award takes the race's `AttackBarMultiplier` on an AI craft and 1 on a person's.
fn check_bar_multiplier(loaded: &race::Loaded) {
    let multiplier = loaded.setup.zone_battle.unwrap().skill.bar_multiplier;
    assert_eq!(multiplier, 1.5, "the default difficulty is Elite");
    let mut race = start(loaded);
    past_the_grid(&mut race);
    let s = stats(&race);
    let paid = [
        s.score_speed_pad,
        s.score_barrel_roll,
        s.score_perfect_lap,
        s.score_perfect_zone,
    ];
    let (mut person, mut ai) = (0, 0);
    for _ in 0..(40 * 60) {
        let before = field(&race).rules;
        race.tick(&PlayerInputs::none());
        let after = field(&race).rules;
        for slot in 0..8 {
            let Some(rise) = after.racers[slot].bar.checked_sub(before.racers[slot].bar) else {
                continue;
            };
            if rise == 0 || after.racers[slot].bar == s.max_bar {
                continue;
            }
            let (factor, seen) = if slot == 0 {
                (1.0, &mut person)
            } else {
                (multiplier, &mut ai)
            };
            // One award, or two on the same tick.
            let award = |score: u32| (score as f32 * factor).round() as u32;
            assert!(
                paid.iter().any(|&a| {
                    rise == award(a) || paid.iter().any(|&b| rise == award(a) + award(b))
                }),
                "slot {slot}: {rise} points"
            );
            *seen += 1;
        }
    }
    assert!(person > 0 && ai > 0, "{person} and {ai} awards");
}

/// A barrier on the road ahead makes an AI craft try to absorb; one behind it, or a consumed
/// one, does not. Seen as the wait restarting on a bar and an energy that try nothing else.
fn check_barrier_ahead(loaded: &race::Loaded) {
    let mut race = start(loaded);
    past_the_grid(&mut race);
    for _ in 0..(5 * 60) {
        race.tick(&PlayerInputs::none());
    }
    // Slot 3's own road over the next stretch, half a second (about 60 units) between probes.
    let path: Vec<_> = (0..60)
        .map(|_| {
            // The whole simulation: what it keeps beside the world would carry one probe into the next.
            let sim = race.core.sim.clone();
            for _ in 0..30 {
                race.tick(&PlayerInputs::none());
            }
            sim
        })
        .collect();
    let mut tried = |from: usize, at: usize, consumed: bool| {
        let there = path[at].world.ships[3].physics.body;
        race.core.sim = path[from].clone();
        let ship = &mut race.core.sim.world.ships[3];
        ship.physics.shield = ship.handling.dimensions.shield;
        let energy = ship.physics.shield;
        let f = race.core.sim.world.zone_battle.as_mut().unwrap();
        f.energy[3] = energy;
        f.barriers = oag_weapons::light_barrier::Pool::default();
        f.barriers
            .drop_at(5, there.position, there.forward(), there.up(), 2);
        f.barriers.barriers[0].age = oag_weapons::light_barrier::FOLLOW_SECONDS;
        f.barriers.barriers[0].consumed = consumed;
        ready(&mut race, 3, 0.5, 1.0);
        race.tick(&PlayerInputs::none());
        field(&race).ai[3].timer < 1.0
    };
    let probes = 1..path.len() - 1;
    let mut count = |ahead: bool, consumed: bool| {
        probes
            .clone()
            .filter(|&from| tried(from, if ahead { from + 1 } else { from - 1 }, consumed))
            .count()
    };
    let seen = count(true, false);
    println!(
        "a barrier half a second ahead seen at {seen} of {}",
        probes.len()
    );
    assert!(seen > 0);
    assert_eq!(count(true, true), 0, "a consumed one");
    assert_eq!(count(false, false), 0, "one behind");
}

/// Opponents the original's driver flies leave the rail now and then, each on its own roll.
fn check_rail_switch(loaded: &race::Loaded) {
    let mut race = start(loaded);
    assert!(race.core.sim.use_original_ai(None, 2));
    past_the_grid(&mut race);
    let mut off = [0; 8];
    for _ in 0..(40 * 60) {
        race.tick(&PlayerInputs::none());
        let drivers = &race.core.sim.original_ai_field().unwrap().drivers;
        for (ticks, driver) in off.iter_mut().zip(drivers) {
            *ticks += u32::from(driver.rail_switch.off_for > 0.0);
        }
    }
    println!("ticks off the rail in 40 s: {off:?}");
    assert_eq!(
        off[0], 0,
        "the player's driver is not the original's opponent"
    );
    let left = off[1..].iter().filter(|&&ticks| ticks > 0).count();
    assert!(left >= 4, "even odds every seven seconds: {off:?}");

    // At zone 45 they steer by the file's last `<Input>` row: without it the race goes elsewhere
    // (the rows below zone 30 repeat Venom's own controller).
    let steered = |rows: bool| {
        let mut setup = loaded.setup.clone();
        if !rows {
            setup.zone_battle.as_mut().unwrap().skill.input = Default::default();
        }
        let mut race = race::Race::start(setup, loaded.view.clone(), loaded.modules.clone());
        assert!(race.core.sim.use_original_ai(None, 2));
        past_the_grid(&mut race);
        for racer in &mut (race.core.sim.world.zone_battle.as_mut().unwrap().rules).racers {
            racer.zone = 45.0;
        }
        for _ in 0..60 {
            race.tick(&PlayerInputs::none());
        }
        race.core.sim.world.ships[3].physics.body.position
    };
    assert_ne!(steered(true), steered(false), "the rows reach the driver");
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
    // `ZoneBattle_ApplyAbsorb` plays the absorb feedback: the cue, the hull's own shell and the
    // six bursts, once.
    assert!(race.absorb_shell_fader(0).is_some(), "the absorb shell");
    for _ in 0..60 {
        race.tick(&PlayerInputs::none());
    }
    let cues = race
        .core
        .sim
        .drain_cues()
        .into_iter()
        .filter(|event| event.cue == oag_gameplay::cue::Cue::Absorb && event.slot == 0)
        .count();
    assert_eq!(cues, 1, "one absorb cue for one press");
    assert_eq!(race.absorb_started_for_tests(), 6, "three mirrored pairs");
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
        .map(|model| model.name)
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
        use oag_mesh::mesh::material::Surface;
        let gauges = model
            .materials
            .iter()
            .filter(|m| matches!(m.surface, Surface::HudGauge { .. }))
            .count();
        let rays = model
            .materials
            .iter()
            .filter(|m| matches!(m.surface, Surface::HudRays { .. }))
            .count();
        // The hex has a body and a rim of the rays' material.
        let own_rays = widget.name.ends_with("Rays");
        assert_eq!(
            (gauges > 0, rays > 0),
            (!own_rays, own_rays || widget.name == TRIGGER_MODEL),
            "{}",
            widget.name
        );
        if !widget.additive {
            // No `BlendMode`: the body lies over the HUD by its mask.
            assert!(model.draws.is_empty());
            assert!(model.transparent_draws.iter().all(|draw| {
                draw.blend_state.is_some_and(|blend| {
                    blend.colour.src == BlendFactor::SrcAlpha
                        && blend.colour.dst == BlendFactor::OneMinusSrcAlpha
                })
            }));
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
    use oag_hud::zone_battle::effects::{ABSORB_COLOUR, BOOST_COLOUR, FULL_COLOUR};
    let look = race.hud_models_shown()[1].look.expect("the strip's look");
    assert_eq!((look.colour, look.flow), (FULL_COLOUR, 2.0));
    for (button, effect, colour) in [
        (
            oag_gameplay::input::Button::Square,
            BOOST_MODELS,
            BOOST_COLOUR,
        ),
        (
            oag_gameplay::input::Button::Circle,
            ABSORB_MODELS,
            ABSORB_COLOUR,
        ),
    ] {
        let mut race = start(loaded);
        past_the_grid(&mut race);
        set_bar(&mut race, 0, 1.0);
        // The bar's drawn length eases up to a full one first.
        for _ in 0..(3 * 60) {
            set_bar(&mut race, 0, 1.0);
            race.tick(&PlayerInputs::none());
        }
        race.tick(&press(button));
        race.tick(&PlayerInputs::none());
        assert_eq!(shown(&race), effect, "the spend's end lights");
        assert!(
            race.hud_models_shown()
                .iter()
                .all(|model| model.look.is_some_and(|look| look.colour == colour)),
            "in its own colour"
        );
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

/// The bar's strip and each row's zone bar reach the draw list: a half bar, eased up to its
/// length, is its two halves and their two end caps over an empty one.
fn check_bar_draws(loaded: &race::Loaded) {
    let context = loaded.hud.context().expect("the Zone Battle layout loads");
    let mut race = start(loaded);
    past_the_grid(&mut race);
    let mut after = |bar: f32, ticks: u32| {
        for _ in 0..ticks {
            set_bar(&mut race, 0, bar);
            tick_without_spends(&mut race);
        }
        race.readout()
    };
    let empty = after(0.0, 60);
    let first = after(0.5, 1);
    let full = after(0.5, 120);
    let drawn = |readout: &oag_hud::Readout, zone: f32| {
        let mut changed = readout.clone();
        for row in &mut changed.zone_battle.as_mut().expect("a readout").rows {
            row.zone = zone;
        }
        oag_hud::draw_list(&context, &changed).sprites.len()
    };
    let none = drawn(&empty, 0.0);
    assert_eq!(drawn(&first, 0.0) - none, 2, "the caps come first");
    assert_eq!(drawn(&full, 0.0) - none, 4, "two halves and two caps");
    assert_eq!(
        drawn(&empty, 10.0) - none,
        empty.zone_battle.as_ref().unwrap().rows.len(),
        "one zone bar a row"
    );
    // A BOOST: the four pieces turn cyan and the whole strip runs to the left.
    let cyan = |readout: &oag_hud::Readout| -> Vec<f32> {
        oag_hud::draw_list(&context, readout)
            .sprites
            .iter()
            .filter_map(|draw| match draw {
                oag_ui::frontend::Draw::Sprite { rect, color, .. }
                    if color[0] < 0.2 && color[1] > 0.7 && color[2] > 0.8 =>
                {
                    Some(rect[0])
                }
                _ => None,
            })
            .collect()
    };
    assert!(cyan(&full).is_empty());
    race.tick(&press(oag_gameplay::input::Button::Square));
    let pressed = race.readout();
    for _ in 0..5 {
        race.tick(&PlayerInputs::none());
    }
    let later = race.readout();
    let left = |xs: Vec<f32>| xs.into_iter().fold(f32::MAX, f32::min);
    assert_eq!(cyan(&pressed).len(), 4);
    assert!(left(cyan(&later)) < left(cyan(&pressed)) - 50.0);
}

/// A second view's HUD steps its own strip.
fn check_bar_seats(loaded: &race::Loaded) {
    let mut race = start(loaded);
    assert_eq!(race.set_viewport_count(2), 2);
    past_the_grid(&mut race);
    for _ in 0..60 {
        set_bar(&mut race, 0, 0.0);
        set_bar(&mut race, 1, 0.5);
        tick_without_spends(&mut race);
    }
    let strip = |slot: usize| race.readout_for(slot).zone_battle.expect("a readout").strip;
    assert_eq!(strip(0).cap, 0.0);
    assert!(strip(1).bodies[0] > 100.0, "{:?}", strip(1));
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
    check_bar_seats(&loaded);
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
    check_ai_spends(&loaded);
    check_bar_multiplier(&loaded);
    check_barrier_ahead(&loaded);
    check_rail_switch(&loaded);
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
    // A boost on a part bar ends it: passive gain alone reaches the target, lowered to 1 by then,
    // at about 20.2 s.
    assert_eq!(f.rules.target, 2, "before the count-down's first step");
    assert!(f.rules.race_time < 20.0, "{}", f.rules.race_time);
    // The built-in table reads each craft's zones off the board.
    let board = race.core.results().expect("a finished race has a board");
    for row in &board.rows {
        let racer = &f.rules.racers[usize::from(row.slot)];
        let zone = row.zone.expect("a Zone Battle row has zones");
        assert_eq!(zone.tenths, (racer.zone * 10.0).round() as u32, "{row:?}");
        assert_eq!(zone.perfect, u32::from(racer.perfect_zones), "{row:?}");
    }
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
    let mut race = start(&loaded);
    assert!(race.core.sim.zone_battle().is_some(), "{name}");
    // The AI's bar law runs on the title's own skill rows.
    assert_eq!(setup.skill.bar_multiplier, 1.5, "{name}: Elite's row");
    past_the_grid(&mut race);
    ready(&mut race, 3, 0.5, 0.4);
    race.tick(&PlayerInputs::none());
    assert_eq!(field(&race).rules.racers[3].bar, 0, "{name}: half a bar");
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
    check_strip_elsewhere(name, &loaded);
    check_board_rows(name, &loaded);
}

/// Each board row draws its authored zone box, with the craft's name ending short of it. HD's
/// lineage authors `ZoneBarBg` with art and 2048 with a colour alone.
fn check_board_rows(name: &str, loaded: &race::Loaded) {
    let context = loaded.hud.context().expect("the Zone Battle layout loads");
    let layout = loaded.hud.layout.as_ref().expect("the Zone Battle layout");
    let mut race = start(loaded);
    past_the_grid(&mut race);
    let readout = race.readout();
    let rows = readout.zone_battle.as_ref().expect("a readout").rows.len();
    assert!(rows > 1, "{name}: a board");
    let frame = oag_hud::draw_list(&context, &readout);
    let words: Vec<&str> = [&frame.hud_text, &frame.small_text, &frame.default_text]
        .into_iter()
        .flatten()
        .filter_map(|draw| match draw {
            oag_ui::frontend::Draw::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        words.iter().all(|word| !word.contains('_')),
        "{name}: a string id is drawn: {words:?}"
    );
    // Zone 0 reads the first rung of HD's fourteen, in the title's own word.
    let class = context.strings.get("MSC_SVENOM").expect("a first rung");
    assert!(words.contains(&class), "{name}: {class} in {words:?}");
    let texts: Vec<f32> = [&frame.hud_text, &frame.small_text, &frame.default_text]
        .into_iter()
        .flatten()
        .filter_map(|draw| match draw {
            oag_ui::frontend::Draw::Text {
                x,
                align: oag_ui::frontend::Align::Right,
                text,
                ..
            } if text.chars().any(char::is_alphabetic) => Some(*x),
            _ => None,
        })
        .collect();
    for row in 0..rows {
        let back = format!("ZoneBarBg{row}");
        let rect = match layout.fill(&back) {
            // Found by its row: the draw list anchors `x` to the screen's edge.
            Some(fill) => frame
                .sprites
                .iter()
                .find_map(|draw| match draw {
                    oag_ui::frontend::Draw::Fill { rect, .. } if rect[1..] == fill.rect[1..] => {
                        Some(*rect)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{name}: {back} is drawn")),
            None => layout.sprite(&back).expect("a zone box").rect,
        };
        assert!(
            texts.iter().any(|x| *x < rect[0] && *x > rect[0] - 40.0),
            "{name}: row {row}'s name ends short of {back} at {}: {texts:?}",
            rect[0]
        );
    }
}

/// Omega's `Duel_HUD.xml` authors the strip's four sprites; 2048's `ZoneBattle_HUD_HD.xml`
/// authors none, so a half bar adds nothing there.
fn check_strip_elsewhere(name: &str, loaded: &race::Loaded) {
    let context = loaded.hud.context().expect("the Zone Battle layout loads");
    let mut race = start(loaded);
    past_the_grid(&mut race);
    let mut sprites_at = |bar: f32| {
        for _ in 0..90 {
            set_bar(&mut race, 0, bar);
            tick_without_spends(&mut race);
        }
        let mut readout = race.readout();
        // The rows' zones climb on their own and add their bars.
        for row in &mut readout.zone_battle.as_mut().expect("a readout").rows {
            row.zone = 0.0;
        }
        oag_hud::draw_list(&context, &readout).sprites.len()
    };
    let empty = sprites_at(0.0);
    let half = sprites_at(0.5);
    let pieces = if name == "2048" { 0 } else { 4 };
    assert_eq!(half.abs_diff(empty), pieces, "{name}: the strip's pieces");
    check_labels_hold(name, &mut race);
}

/// The BOOST and ABSORB labels hold their figures while a spend plays and read the empty bar
/// after it, on a title that draws no strip too.
fn check_labels_hold(name: &str, race: &mut race::Race) {
    let labels = |race: &race::Race| {
        let shown = race.readout().zone_battle.expect("a readout");
        (shown.boost, shown.absorb)
    };
    let held = labels(race);
    assert!(held.0 > 0.0 && held.1 == 50.0, "{name}: {held:?}");
    race.tick(&press(oag_gameplay::input::Button::Square));
    for _ in 0..5 {
        race.tick(&PlayerInputs::none());
    }
    assert_eq!(field(race).rules.racers[0].bar, 0, "{name}: spent");
    assert_eq!(labels(race), held, "{name}: held while the spend plays");
    for _ in 0..120 {
        set_bar(race, 0, 0.0);
        tick_without_spends(race);
    }
    assert_eq!(labels(race), (0.0, 0.0), "{name}: released");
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
