//! The official Trail Hit Sparks mod (`oag.trail-hits`) over real races: it takes the
//! trail-hit trigger over on the titles it names and leaves Wipeout HD's own burst alone
//! (`docs/formats/pulse-absent-effects.md`, "Trail hits as a mod").
//!
//! **The disc-backed tests are `#[ignore]`d and never run in CI.** They need game content,
//! which this project does not ship. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`. The claims test needs only the
//! official-mods submodule and skips without it.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^trail_hits_mod_ground_truth::/)'
//! ```

use oag_raceplay as race;
use oag_source::layers::{EnabledMod, Layering, ModFiles, TakenEffect};
use oag_title::Trigger;

const PULSE: &str = "data/images/pulse-psp-eu.chd";
const HD: &str = "data/images/hdfury-ps3-eu-dec.iso";
const VITA: &str = "data/extracted/vita/PCSF00007";

/// What the mod's takeover says in the loader report, whichever trigger.
const TAKEOVER: &str = "mod oag.trail-hits: effect trail-hit";

/// The mod as the composition root hands one that is on to a load. `None` when the
/// official-mods submodule is not checked out.
fn trail_hits_mod() -> Option<EnabledMod> {
    let manifest = oag_testdata::exact("assets/mods/official/trail-hits/oag-mod.toml")?;
    let module = oag_mod::Mod::open(manifest.parent()?).expect("the mod opens");
    let m = module.manifest;
    assert!(!m.default_enabled, "the mod starts off");
    let root = manifest.parent()?.to_path_buf();
    let files = ModFiles(std::sync::Arc::new(move |name| {
        std::fs::read(root.join(name)).map_err(|e| format!("{name}: {e}"))
    }));
    Some(EnabledMod {
        id: m.id,
        version: m.version.to_string(),
        titles: m.titles,
        psp_only: false,
        network: m.network_races,
        weapon_stats: m.weapon_stats,
        effects: m
            .effects
            .into_iter()
            .map(|(name, effect)| TakenEffect {
                name,
                file: effect.file,
                takes: effect.takes,
                files: files.clone(),
            })
            .collect(),
    })
}

fn layering(on: Option<EnabledMod>) -> Layering {
    Layering {
        enabled: on.into_iter().collect(),
        ..Layering::none()
    }
}

/// Which titles and triggers it claims: every one with no burst of its own or whose original
/// never fires it, and never Wipeout HD.
#[test]
fn it_claims_the_trail_hit_triggers_of_every_title_but_hd() {
    use oag_assets::Platform::{Ps2, Psp};
    let Some(on) = trail_hits_mod() else { return };
    let on = layering(Some(on));
    let claims = |title: &oag_title::Title, platform| -> Vec<Trigger> {
        on.effect_claims(title, platform)
            .iter()
            .map(|claim| claim.trigger)
            .collect()
    };
    let blue = [Trigger::TrailHitship];
    let both = [Trigger::TrailHitship, Trigger::TrailHitshipRed];
    assert_eq!(claims(oag_pulse::TITLE, Psp), blue);
    assert_eq!(claims(oag_pulse::TITLE, Ps2), blue);
    assert_eq!(claims(oag_pure::TITLE, Psp), blue);
    assert_eq!(claims(oag_2048::TITLE, Psp), both);
    assert_eq!(claims(oag_omega::TITLE, Psp), both);
    assert!(claims(oag_hd::TITLE, Psp).is_empty());
}

fn load(image: &str, on: Option<EnabledMod>) -> Option<race::Loaded> {
    let source = oag_testdata::image(image)?;
    let loaded = race::load(&race::Options {
        source: source.display().to_string(),
        mode: oag_race::Mode::SingleRace,
        race_layering: Some(layering(on)),
        ..race::Options::default()
    })
    .expect("loading the race");
    for line in &loaded.report {
        println!("{line}");
    }
    Some(loaded)
}

/// Slot 1 posed eight units behind slot 0 on slot 0's heading, both flying 60 units a second,
/// and the exhaust and trail-hit history of that flight replayed - `--field-warmup`'s path.
fn effects_playing_in_a_rivals_trail(loaded: race::Loaded) -> usize {
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    let lead = race.core.sim.world.ships[0].physics.body;
    let forward = lead.forward();
    race.core.sim.world.ships[1].physics.body.orientation = lead.orientation;
    race.core.sim.world.ships[1].physics.body.position = lead.position - forward * 8.0;
    let velocities = [forward * 60.0; 2];
    let ticks = race.core.sim.field_warm_up_ticks();
    race.warm_up_field(&velocities, ticks, None);
    race.stage().playing_count()
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn pulse_plays_the_mods_sparks_in_a_rivals_trail() {
    let Some(on) = trail_hits_mod() else { return };
    let Some(loaded) = load(PULSE, Some(on)) else {
        return;
    };
    assert!(
        loaded
            .report
            .iter()
            .any(|l| l.contains(TAKEOVER) && l.contains("plays on trail-hitship in place")),
        "the loader does not name the takeover"
    );
    let handles = &loaded.view.handles;
    assert!(handles.is_lent(Trigger::TrailHitship));
    let effect = handles
        .get(Trigger::TrailHitship)
        .expect("the mod's burst is on the trigger");
    assert_eq!(
        effect
            .emitters
            .iter()
            .map(|e| e.name.as_str())
            .collect::<Vec<_>>(),
        ["sparks"]
    );
    assert!(
        effects_playing_in_a_rivals_trail(loaded) > 0,
        "a craft eight units inside a rival's ribbon played no burst"
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn pulse_without_the_mod_draws_no_trail_hit() {
    let Some(loaded) = load(PULSE, None) else {
        return;
    };
    assert!(loaded.view.handles.get(Trigger::TrailHitship).is_none());
    assert!(loaded.report.iter().all(|l| !l.contains(TAKEOVER)));
    assert_eq!(effects_playing_in_a_rivals_trail(loaded), 0);
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_keeps_its_own_burst_with_the_mod_on() {
    let Some(on) = trail_hits_mod() else { return };
    let Some(loaded) = load(HD, Some(on)) else {
        return;
    };
    assert!(
        loaded.report.iter().all(|l| !l.contains(TAKEOVER)),
        "the mod took a trigger over on HD"
    );
    for trigger in [Trigger::TrailHitship, Trigger::TrailHitshipRed] {
        let handles = &loaded.view.handles;
        assert!(!handles.is_lent(trigger), "{trigger:?} was replaced");
        let effect = handles.get(trigger).expect("HD authors its own burst");
        assert!(
            effect.emitters.iter().all(|e| e.name != "sparks"),
            "{trigger:?} holds the mod's emitter"
        );
    }
}

/// 2048 authors a burst its original never fires, which the loader keeps off; the mod's takes
/// both triggers over it.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_mod_plays_on_both_triggers_of_2048() {
    let Some(on) = trail_hits_mod() else { return };
    let Some(loaded) = load(VITA, Some(on)) else {
        return;
    };
    for trigger in [Trigger::TrailHitship, Trigger::TrailHitshipRed] {
        let handles = &loaded.view.handles;
        assert!(handles.is_lent(trigger), "{trigger:?}");
        let effect = handles.get(trigger).expect("the mod's burst");
        assert!(effect.emitters.iter().all(|e| e.name == "sparks"));
    }
}
