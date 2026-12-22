//! The trail-hit trigger and mods over real races: the official Trail Hit Sparks mod
//! (`oag.trail-hits`) on Pulse and Pure, its sparks in the hue of the ribbon hit, and a
//! third-party mod taking HD's and 2048's own bursts over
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
const PS2: &str = "data/images/pulse-ps2-eu.chd";
const PURE: &str = "data/images/pure-psp-eu.chd";
const HD: &str = "data/images/hdfury-ps3-eu-dec.iso";
const VITA: &str = "data/extracted/vita/PCSF00007";
const OMEGA: &str = "data/extracted/ps4";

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
        only_platform: None,
        network: m.network_races,
        weapon_stats: m.weapon_stats,
        ai_aim: m.ai_aim,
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

/// The chroma direction of the colour the PSP's ribbon adds over its footprint, violet, and the
/// PS2's, pink-magenta (`docs/formats/pulse-absent-effects.md`, "The trail's colour").
const PSP_RIBBON: [f32; 3] = [0.345, -0.195, 0.918];
const PS2_RIBBON: [f32; 3] = [0.775, -0.287, 0.563];

/// The unit chroma (colour minus its Rec. 709 luma) of `rgb`, `None` for a grey.
fn chroma(rgb: [f32; 4]) -> Option<[f32; 3]> {
    let y = rgb[0] * 0.2126 + rgb[1] * 0.7152 + rgb[2] * 0.0722;
    let c = [rgb[0] - y, rgb[1] - y, rgb[2] - y];
    let length = c.iter().map(|v| v * v).sum::<f32>().sqrt();
    (length > 0.02).then(|| c.map(|v| v / length))
}

/// Every coloured entry of every emitter's colour table on `trigger`.
fn hues(loaded: &race::Loaded, trigger: Trigger) -> Vec<[f32; 3]> {
    let effect = loaded.view.handles.get(trigger).expect("a burst");
    let out: Vec<_> = effect
        .emitters
        .iter()
        .flat_map(|e| e.palette.iter().filter_map(|c| chroma(*c)))
        .collect();
    assert!(!out.is_empty(), "{trigger:?}: all grey");
    out
}

fn assert_hue(loaded: &race::Loaded, trigger: Trigger, want: [f32; 3]) {
    for got in hues(loaded, trigger) {
        let dot: f32 = (0..3).map(|c| got[c] * want[c]).sum();
        assert!(dot > 0.999, "{trigger:?}: {got:?} is not {want:?}");
    }
}

/// Which titles and triggers it claims: only those with no burst of their own.
#[test]
fn it_claims_only_the_titles_with_no_burst_of_their_own() {
    use oag_assets::Platform::{Ps2, Psp};
    let Some(on) = trail_hits_mod() else { return };
    let on = layering(Some(on));
    let claims = |title: &oag_title::Title, platform| -> Vec<Trigger> {
        on.effect_claims(title, platform)
            .iter()
            .map(|claim| claim.trigger)
            .collect()
    };
    let one = [Trigger::TrailHitship];
    assert_eq!(claims(oag_pulse::TITLE, Psp), one);
    assert_eq!(claims(oag_pulse::TITLE, Ps2), one);
    assert_eq!(claims(oag_pure::TITLE, Psp), one);
    for title in [oag_hd::TITLE, oag_2048::TITLE, oag_omega::TITLE] {
        assert!(claims(title, Psp).is_empty(), "{}", title.name);
    }
}

fn load(image: &str, on: Option<EnabledMod>) -> Option<race::Loaded> {
    let source = oag_testdata::image(image)?;
    let loaded = race::load(&race::Options {
        source: source.display().to_string(),
        mode: oag_race::Mode::SingleRace,
        race_layering: Some(layering(on)),
        no_effects: true,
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
    assert_hue(&loaded, Trigger::TrailHitship, PSP_RIBBON);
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

/// The PS2 leaves the ribbon's deep blue layer out, so its sparks are pink-magenta where the
/// PSP's are violet: the one effect file, tinted by the ribbon.
#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn the_sparks_take_the_ps2_ribbons_hue() {
    let Some(on) = trail_hits_mod() else { return };
    let Some(loaded) = load(PS2, Some(on)) else {
        return;
    };
    assert_hue(&loaded, Trigger::TrailHitship, PS2_RIBBON);
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn pure_plays_the_mods_sparks_in_its_ribbons_hue() {
    let Some(on) = trail_hits_mod() else { return };
    let Some(loaded) = load(PURE, Some(on)) else {
        return;
    };
    assert!(loaded.view.handles.is_lent(Trigger::TrailHitship));
    assert_hue(&loaded, Trigger::TrailHitship, PSP_RIBBON);
}

/// A mod of another author, taking HD's classic burst and 2048's and Omega's Fury one over,
/// tinted by the trail. Held in memory: nothing of it ships.
fn third_party() -> EnabledMod {
    const FILE: &str = r##"toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/effect.tosd", version = "1.0.0" }

[[emitter]]
name = "theirs"
duration = 1
lifetime = [10, 0]
size = 1.0
alpha = 1.0
colour = "#8038f0"
tint = "trail"
"##;
    let manifest = oag_mod::Manifest::parse(
        r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }
[mod]
id = "test.theirs"
name = "Theirs"
version = "1.0.0"
authors = ["x"]
license = "MIT"
description = "d"
titles = ["wipeout-hd", "wipeout-2048", "wipeout-omega-collection"]
[effects]
theirs = { file = "fx/theirs.toml", as = [
    { trigger = "trail-hitship", title = "wipeout-hd" },
    { trigger = "trail-hitship-red", title = "wipeout-2048" },
    { trigger = "trail-hitship-red", title = "wipeout-omega-collection" },
] }
"#,
        &|_| true,
    )
    .expect("the manifest");
    let files = ModFiles(std::sync::Arc::new(|_| Ok(FILE.as_bytes().to_vec())));
    EnabledMod {
        id: manifest.id,
        version: manifest.version.to_string(),
        titles: manifest.titles,
        only_platform: None,
        network: true,
        weapon_stats: Vec::new(),
        ai_aim: Vec::new(),
        effects: manifest
            .effects
            .into_iter()
            .map(|(name, effect)| TakenEffect {
                name,
                file: effect.file,
                takes: effect.takes,
                files: files.clone(),
            })
            .collect(),
    }
}

/// Whether `trigger` plays the third party's emitter alone.
fn plays_theirs(loaded: &race::Loaded, trigger: Trigger) -> bool {
    let effect = loaded.view.handles.get(trigger).expect("a burst");
    effect.emitters.iter().all(|e| e.name == "theirs")
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn another_mod_can_replace_hds_burst() {
    let Some(loaded) = load(HD, Some(third_party())) else {
        return;
    };
    assert!(loaded.view.handles.is_lent(Trigger::TrailHitship));
    assert!(plays_theirs(&loaded, Trigger::TrailHitship));
    // The trigger it did not claim keeps HD's own.
    assert!(!loaded.view.handles.is_lent(Trigger::TrailHitshipRed));
    assert!(!plays_theirs(&loaded, Trigger::TrailHitshipRed));
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn another_mod_can_replace_2048s_fury_burst_and_a_red_trail_gives_red_sparks() {
    let Some(loaded) = load(VITA, Some(third_party())) else {
        return;
    };
    assert!(loaded.view.handles.is_lent(Trigger::TrailHitshipRed));
    assert!(plays_theirs(&loaded, Trigger::TrailHitshipRed));
    for got in hues(&loaded, Trigger::TrailHitshipRed) {
        assert!(
            got[0] > 0.6 && got[0] > got[1] && got[0] > got[2],
            "a red trail, got {got:?}"
        );
    }
}

#[test]
#[ignore = "needs data/extracted/ps4"]
fn another_mod_can_replace_omegas_fury_burst() {
    let Some(loaded) = load(OMEGA, Some(third_party())) else {
        return;
    };
    assert!(loaded.view.handles.is_lent(Trigger::TrailHitshipRed));
    assert!(plays_theirs(&loaded, Trigger::TrailHitshipRed));
    for got in hues(&loaded, Trigger::TrailHitshipRed) {
        assert!(
            got[0] > got[1] && got[0] > got[2],
            "a red trail, got {got:?}"
        );
    }
}
