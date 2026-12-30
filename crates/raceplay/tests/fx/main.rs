//! The craft effects and weapon models of a Pulse race are the same with and without the `view`
//! feature: one committed digest each, asserted by both builds. `#[ignore]`d: needs the disc image.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --test fx_ground_truth --run-ignored all
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --no-default-features --features fx \
//!     --test fx_ground_truth --run-ignored all
//! ```
//!
//! With `view` the race is loaded as the desktop loads it, nozzles off its liveries. Without
//! it the test does what a port does: [`Race::set_nozzle`] from each hull's own locator.

use oag_core::math::Vec3;
use oag_fx::exhaust::{TrailHead, TrailLaw};
use oag_fx::psys::Cull;
use oag_gameplay::input::Button;
use oag_gameplay::{InputSnapshot, PlayerInputs};
use oag_raceplay::craft_edges::CraftModel;
use oag_raceplay::{Options, Race, craft_fx, craft_fx::SparkArt};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeSet;

/// Past the countdown and well into the first lap, over a speed pad or two.
const TICKS: u64 = 1_200;

const SPARK_DIGEST: &str = "79bd2262eae6d9c047d5e01eab3654a1ae67de837ec4a1ea3860661639891586";

const EXHAUST_DIGEST: &str = "822ff5b7a1fb4d216f83770ab04be35293801fd27b5652925ca2918f135997c4";

fn options(source: String) -> Options {
    Options {
        source,
        mode: oag_race::Mode::SingleRace,
        track: Some(r"Data\Environments\16_Track\track.vex".to_string()),
        opponents: true,
        weapons_override: Some(false),
        no_overrides: true,
        seed: Some(1),
        ..Options::default()
    }
}

#[cfg(feature = "view")]
fn started(options: &Options) -> (Race, Vec<String>) {
    let loaded = oag_raceplay::load(options).expect("loading");
    let teams = loaded.setup.slot_teams.clone();
    (
        Race::start(loaded.setup, loaded.view, loaded.modules),
        teams,
    )
}

#[cfg(not(feature = "view"))]
fn started(options: &Options) -> (Race, Vec<String>) {
    let loaded = oag_raceplay::load_sim(options).expect("loading");
    let view = oag_raceplay::ViewSetup::headless_on(options, &loaded.circuit);
    let teams = loaded.setup.slot_teams.clone();
    let mut race = Race::start(loaded.setup, view, loaded.modules);
    let mut disc =
        oag_source::title::open_source(&options.source, Vec::new(), Vec::new()).expect("opening");
    for (slot, team) in teams.iter().enumerate() {
        let blob = disc
            .archives
            .read_name(&format!(r"Data\Ships\{team}\Ship.vex"))
            .expect("hull");
        let nozzle = oag_mesh::locators::engine_flare(&blob).map(|(position, _)| position);
        race.set_nozzle(slot, nozzle);
    }
    (race, teams)
}

/// The collision spark's vertices of the player's pool, fed to `digest`.
fn feed_sparks(race: &Race, art: &SparkArt, digest: &mut Sha256) -> usize {
    let Some(spark) = &art.spark else { return 0 };
    let (mut additive, mut alpha_over) = (Vec::new(), Vec::new());
    race.sparks().extend_vertices(
        &mut additive,
        &mut alpha_over,
        spark,
        Vec3::X,
        Vec3::Y,
        Cull::default(),
    );
    digest.update(format!("{additive:?}{alpha_over:?}"));
    additive.len() + alpha_over.len()
}

/// This tick's inputs with thrust held and no steering.
fn thrusting(held: &mut InputSnapshot) -> PlayerInputs {
    held.buttons.begin_frame(Button::Cross.bit());
    PlayerInputs::single(*held)
}

/// A race with its wall sparks armed, as each build arms them.
fn sparking(options: &Options) -> (Race, SparkArt) {
    let mut disc =
        oag_source::title::open_source(&options.source, Vec::new(), Vec::new()).expect("opening");
    let track = options.track.clone().expect("a track");
    let art = craft_fx::spark_art(
        &mut disc.archives,
        disc.title,
        &track,
        true,
        options.mode,
        &mut Vec::new(),
    );
    assert!(art.spark.is_some(), "the collision spark did not load");
    let (mut race, teams) = started(options);
    #[cfg(feature = "view")]
    let _ = (teams, &mut race);
    #[cfg(not(feature = "view"))]
    {
        let blob = disc
            .archives
            .read_name(&format!(
                r"Data\Ships\{}\Ship.vex",
                teams[race.core.player_slot()]
            ))
            .expect("hull");
        race.set_collision_sparks(
            art.spark.clone(),
            oag_mesh::locators::collision_fx_locators(&blob),
        );
    }
    (race, art)
}

/// The texels each emitter of `art`'s spark samples, in emitter order.
fn spark_texels(art: &SparkArt) -> Vec<Vec<u8>> {
    let pixels = art.library.sheet().pixels().expect("a sheet");
    let side = oag_fx::psys::sprite::SHEET_SIZE as f32;
    let row = oag_fx::psys::sprite::SHEET_SIZE as usize * 4;
    art.spark
        .as_ref()
        .expect("a spark")
        .emitters
        .iter()
        .filter_map(|emitter| emitter.sheet_rect)
        .map(|rect| {
            let [u0, v0, u1, v1] = rect.map(|edge| (edge * side) as usize);
            (v0..v1)
                .flat_map(|line| pixels[line * row + u0 * 4..line * row + u1 * 4].to_vec())
                .collect()
        })
        .collect()
}

/// A console that loads the spark alone draws it from the same pictures.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_races_spark_alone_has_the_pictures_the_full_load_gives_it() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let options = options(image.display().to_string());
    let mut disc =
        oag_source::title::open_source(&options.source, Vec::new(), Vec::new()).expect("opening");
    let track = options.track.clone().expect("a track");
    let full = craft_fx::spark_art(
        &mut disc.archives,
        disc.title,
        &track,
        true,
        options.mode,
        &mut Vec::new(),
    );
    let alone =
        craft_fx::collision_spark_art(&mut disc.archives, disc.title, &track, &mut Vec::new());
    let texels = spark_texels(&alone);
    assert!(!texels.is_empty(), "the spark samples no sprite");
    assert_eq!(texels, spark_texels(&full));
}

/// Thrust held and no steering: the craft runs into the first corner's wall and scrapes on.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_races_wall_sparks_are_the_same_vertices_with_and_without_the_view() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let options = options(image.display().to_string());
    let (mut race, art) = sparking(&options);
    let mut held = InputSnapshot::new();
    let mut digest = Sha256::new();
    let mut vertices = 0;
    for _ in 0..TICKS {
        race.tick(&thrusting(&mut held));
        vertices += feed_sparks(&race, &art, &mut digest);
    }
    assert!(race.spark_ignitions() > 0, "no wall hit");
    assert!(vertices > 0, "no spark particle drawn");
    let digest: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        digest,
        SPARK_DIGEST,
        "state hash {:?}",
        race.core.sim.state_hash()
    );
}

/// Three minutes of race: long enough for the field to fire and lay each weapon the digest covers.
const WEAPON_TICKS: u64 = 10_800;

const WEAPON_DIGEST: &str = "6d8e5228c58b7a421cf03b6a3a8845f33f75be2c05a5495ae0bb5401aefd23cb";

/// Every weapon model of this tick, fed to `digest`: each kind's matrices, and each Missile's
/// slot, position and heading (Pulse gives it no model; its flares hang on these). Returns how
/// many stand of each, Rocket, Mine, Bomb, Missile.
fn feed_weapons(race: &Race, digest: &mut Sha256) -> [usize; 4] {
    let kinds = [
        race.rocket_model_matrices(),
        race.mine_model_matrices(),
        race.bomb_model_matrices(),
    ];
    for matrices in &kinds {
        digest.update((matrices.len() as u64).to_le_bytes());
        for value in matrices.iter().flat_map(|m| m.to_cols_array()) {
            digest.update(value.to_bits().to_le_bytes());
        }
    }
    let mut missiles = 0;
    for (slot, shot) in race.core.sim.world.projectiles.slots.iter().enumerate() {
        if shot.kind == Some(oag_tables::weapons::Weapon::Missile) {
            missiles += 1;
            digest.update((slot as u64).to_le_bytes());
            for value in shot
                .position
                .to_array()
                .into_iter()
                .chain(shot.velocity.to_array())
            {
                digest.update(value.to_bits().to_le_bytes());
            }
        }
    }
    [kinds[0].len(), kinds[1].len(), kinds[2].len(), missiles]
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_races_weapon_models_stand_where_they_do_with_and_without_the_view() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let mut options = options(image.display().to_string());
    options.weapons_override = None;
    // A seed whose field fires and lays all four within the run.
    options.seed = Some(7);
    let (mut race, _) = started(&options);
    race.core.sim.set_autopilot(true);
    let mut digest = Sha256::new();
    let mut seen = [0; 4];
    for _ in 0..WEAPON_TICKS {
        race.tick(&PlayerInputs::none());
        for (total, now) in seen.iter_mut().zip(feed_weapons(&race, &mut digest)) {
            *total += now;
        }
    }
    assert!(
        seen.iter().all(|&n| n > 0),
        "rocket, mine, bomb, missile ticks: {seen:?}"
    );
    let digest: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        digest,
        WEAPON_DIGEST,
        "state hash {:?}, ticks {seen:?}",
        race.core.sim.state_hash()
    );
}

const FLARE_DIGEST: &str = "0883411c4cb6b97143a139dd9e7aea522913574d1635acf25adf3b6e6d3eb890";

/// The effects a port arms and the desktop loads, off the same archive.
fn armed(options: &Options) -> Race {
    let mut disc =
        oag_source::title::open_source(&options.source, Vec::new(), Vec::new()).expect("opening");
    let track = options.track.clone().expect("a track");
    let art = craft_fx::spark_art(
        &mut disc.archives,
        disc.title,
        &track,
        true,
        options.mode,
        &mut Vec::new(),
    );
    let (mut race, teams) = started(options);
    #[cfg(feature = "view")]
    let _ = (art, teams, &mut race);
    #[cfg(not(feature = "view"))]
    {
        race.set_weapon_effects(disc.title, &art.library, oag_fx::psys::MAX_INSTANCES);
        let palette = disc
            .title
            .looks
            .shield_palette
            .on(disc.archives.layout.platform);
        race.set_shields(oag_raceplay::weapon_fx::shield::palette_of(palette), &[]);
        set_anchors(&mut disc, &mut race, &teams);
        race.set_screen_flash(disc.title, disc.archives.layout.platform);
        let wrecks = teams
            .iter()
            .map(|team| {
                let blob = disc
                    .archives
                    .read_name(&format!(r"Data\Ships\{team}\shipwreck.vex"))
                    .expect("wreck");
                oag_mesh::locators::collision_fx_locators(&blob)
            })
            .collect();
        race.set_wreck_locators(disc.title, wrecks);
    }
    race
}

/// The hulls' `Ship Collision Fx` locators, as a port hands them over.
#[cfg(not(feature = "view"))]
fn set_anchors(disc: &mut oag_source::title::Opened, race: &mut Race, teams: &[String]) {
    let anchors: Vec<_> = teams
        .iter()
        .map(|team| {
            let blob = disc
                .archives
                .read_name(&format!(r"Data\Ships\{team}\Ship.vex"))
                .expect("hull");
            oag_mesh::locators::collision_fx_locators(&blob)
        })
        .collect();
    race.set_hull_locators(
        disc.title,
        anchors
            .iter()
            .map(|slot| slot.iter().map(|anchor| anchor.position).collect())
            .collect(),
    );
    race.set_effect_anchors(disc.title, anchors);
}

/// Every flare instance riding a projectile this tick: which effect, where, its frame and its
/// size, fed to `digest`. Returns how many there are.
fn feed_flares(race: &Race, digest: &mut Sha256, names: &mut BTreeSet<String>) -> usize {
    let stage = race.stage();
    let mut riding = 0;
    for (slot, handles) in race.flare_handles_for_tests().into_iter().enumerate() {
        for (anchor, playing) in handles.into_iter().enumerate() {
            let Some(playing) = playing else { continue };
            let (Some(name), Some(at), Some(up), Some(scale)) = (
                stage.effect_name_of(playing),
                stage.anchor_of(playing),
                stage.up_of(playing),
                stage.scale(playing),
            ) else {
                continue;
            };
            riding += 1;
            names.insert(name.to_string());
            digest.update((slot as u64).to_le_bytes());
            digest.update([anchor as u8]);
            digest.update(name.as_bytes());
            for value in at
                .to_array()
                .into_iter()
                .chain(up.to_array())
                .chain([scale])
            {
                digest.update(value.to_bits().to_le_bytes());
            }
        }
    }
    riding
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_races_weapon_flares_ride_the_same_places_with_and_without_the_view() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let mut options = options(image.display().to_string());
    options.weapons_override = None;
    options.seed = Some(7);
    let mut race = armed(&options);
    race.core.sim.set_autopilot(true);
    let mut digest = Sha256::new();
    let mut names = BTreeSet::new();
    let mut ticks = 0;
    for _ in 0..WEAPON_TICKS {
        race.tick(&PlayerInputs::none());
        ticks += feed_flares(&race, &mut digest, &mut names);
    }
    for rider in ["WO_ROCKET_FLARE", "WO_MISSILE_HEAD"] {
        assert!(names.contains(rider), "no {rider} rode anything: {names:?}");
    }
    let digest: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        digest,
        FLARE_DIGEST,
        "state hash {:?}, {ticks} flare-ticks of {names:?}",
        race.core.sim.state_hash()
    );
}

const BLAST_DIGEST: &str = "23a53144de601966a3aa1592194686216d915a0c29b29a265bc2dd0bd64d53a7";

/// Every explosion, wall burst and Bomb smoke ring effect this tick claimed, and every Bomb
/// blast model pose, fed to `digest`.
/// Whether this picture has a screen wash. A port feeds it the eye; the desktop's own camera is it.
fn washed(race: &mut Race) -> bool {
    #[cfg(not(feature = "view"))]
    {
        let player = race.core.player_slot();
        let eye = race.core.sim.world.ships[player].physics.body.position;
        race.set_effect_camera_eye(eye);
    }
    race.screen_flash_colour().is_some()
}

fn feed_blasts(
    race: &Race,
    claims: &mut u64,
    digest: &mut Sha256,
    seen: &mut std::collections::BTreeMap<String, usize>,
) {
    let (now, claimed) = race.stage().claimed_after(*claims);
    *claims = now;
    for (name, at, up) in claimed {
        if ![
            "ROCKET_EXPLO",
            "MISSILE_EXPLO",
            "MINE_EXPLO",
            "BOMB_",
            "_BOUNCE",
            "_EXPIRE",
        ]
        .iter()
        .any(|part| name.contains(part))
        {
            continue;
        }
        *seen.entry(name.to_string()).or_default() += 1;
        digest.update(name.as_bytes());
        for value in at.to_array().into_iter().chain(up.to_array()) {
            digest.update(value.to_bits().to_le_bytes());
        }
    }
    for draw in race
        .bomb_blast_draws_seen_from(oag_core::math::Vec3::ZERO)
        .into_iter()
        .flatten()
        .filter(|draw| draw.hemisphere_matrix != oag_core::math::Mat4::IDENTITY)
    {
        *seen.entry("bomb blast models".to_string()).or_default() += 1;
        for value in draw
            .hemisphere_matrix
            .to_cols_array()
            .into_iter()
            .chain(draw.shockwave_matrix.to_cols_array())
            .chain([draw.shockwave_alpha, draw.age])
        {
            digest.update(value.to_bits().to_le_bytes());
        }
    }
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_races_explosions_stand_where_they_do_with_and_without_the_view() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let mut options = options(image.display().to_string());
    options.weapons_override = None;
    options.seed = Some(4);
    let mut race = armed(&options);
    race.core.sim.set_autopilot(true);
    let mut digest = Sha256::new();
    let mut seen = std::collections::BTreeMap::new();
    let mut claims = race.stage().claimed_after(u64::MAX).0;
    let mut washes = 0;
    for _ in 0..WEAPON_TICKS {
        race.tick(&PlayerInputs::none());
        washes += usize::from(washed(&mut race));
        feed_blasts(&race, &mut claims, &mut digest, &mut seen);
    }
    assert!(washes > 0, "no detonation or wreck washed the screen");
    for kind in [
        "WO_ROCKET_EXPLO",
        "WO_ROCKET_EXPLO_TRACK",
        "WO_MISSILE_EXPLO",
        "WO_MINE_EXPLO",
        "WO_BOMB_SMOKERING",
        "bomb blast models",
    ] {
        assert!(seen.contains_key(kind), "no {kind}: {seen:?}");
    }
    let digest: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        digest,
        BLAST_DIGEST,
        "state hash {:?}, {seen:?}",
        race.core.sim.state_hash()
    );
}

const WRECK_DIGEST: &str = "eb2bf9af66093244a418d2ab800521090ae8d907d13ac24f7bd9f719186c44a0";

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_races_wrecks_throw_the_same_with_and_without_the_view() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let mut options = options(image.display().to_string());
    options.weapons_override = None;
    let mut race = armed(&options);
    race.core.sim.set_autopilot(true);
    let player = race.core.player_slot();
    let others: Vec<usize> = (0..usize::from(race.core.sim.world.ship_count))
        .filter(|&slot| slot != player)
        .collect();
    let mut digest = Sha256::new();
    let mut claims = race.stage().claimed_after(u64::MAX).0;
    let mut seen = std::collections::BTreeMap::new();
    for tick in 0..800 {
        match tick {
            300 => race.core.sim.force_destroy(others[0]),
            360 => race.core.sim.force_destroy(others[1]),
            _ => {}
        }
        race.tick(&PlayerInputs::none());
        let (now, claimed) = race.stage().claimed_after(claims);
        claims = now;
        for (name, at, up) in claimed {
            if !name.starts_with("WO_SHIP_") || name.contains("COLL_SPARK") {
                continue;
            }
            *seen.entry(name.to_string()).or_insert(0_usize) += 1;
            digest.update(name.as_bytes());
            for value in at.to_array().into_iter().chain(up.to_array()) {
                digest.update(value.to_bits().to_le_bytes());
            }
        }
        for draw in race
            .bomb_blast_draws_seen_from(Vec3::ZERO)
            .into_iter()
            .flatten()
            .filter(|draw| draw.shockwave_visible)
        {
            *seen.entry("shockwave".to_string()).or_insert(0) += 1;
            for value in draw.shockwave_matrix.to_cols_array() {
                digest.update(value.to_bits().to_le_bytes());
            }
        }
    }
    for kind in [
        "WO_SHIP_FXNODE_EXPLO",
        "WO_SHIP_DEATH_SPARKS",
        "WO_SHIP_EXPLOSION",
        "shockwave",
    ] {
        assert!(seen.contains_key(kind), "no {kind}: {seen:?}");
    }
    let digest: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(digest, WRECK_DIGEST, "{seen:?}");
}

const BOUNCE_DIGEST: &str = "3140a736a02d063afc73d9684246a275d34e4840185d6afcb6f97780e796ffba";

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_missiles_wall_bursts_stand_where_they_do_with_and_without_the_view() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let mut race = armed(&options(image.display().to_string()));
    let body = race.core.sim.world.ships[0].physics.body;
    let side = body.orientation * oag_core::math::Vec3::X;
    let slot = &mut race.core.sim.world.projectiles.slots[0];
    slot.kind = Some(oag_tables::weapons::Weapon::Missile);
    // Clear of its own hull, thrown at the wall on the craft's right.
    slot.position = body.position + oag_core::math::Vec3::Y * 2.0 + side * 5.0;
    slot.velocity = side * 100.0;
    slot.lifetime = 10.0;
    let mut digest = Sha256::new();
    let mut seen = std::collections::BTreeMap::new();
    let mut claims = race.stage().claimed_after(u64::MAX).0;
    for _ in 0..120 {
        race.tick(&PlayerInputs::none());
        feed_blasts(&race, &mut claims, &mut digest, &mut seen);
    }
    assert!(
        seen.keys().any(|name| name.contains("_BOUNCE")),
        "no burst: {seen:?}"
    );
    let digest: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(digest, BOUNCE_DIGEST, "{seen:?}");
}

const SHIELD_DIGEST: &str = "a82e07374fd49aa51e6c15d20eb2017ce1c330c7da1612317d358dfe38c981e0";

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_races_shield_shells_breathe_the_same_with_and_without_the_view() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let mut options = options(image.display().to_string());
    options.weapons_override = None;
    options.seed = Some(4);
    let mut race = armed(&options);
    race.core.sim.set_autopilot(true);
    let mut digest = Sha256::new();
    let mut shell_ticks = 0;
    let mut bulged = 0;
    for _ in 0..WEAPON_TICKS {
        race.tick(&PlayerInputs::none());
        for slot in 0..oag_gameplay::MAX_SHIPS {
            let shell = race.shield_of(slot);
            if !shell.visible() {
                continue;
            }
            let colour = shell.shell_colour();
            shell_ticks += 1;
            if race.core.sim.world.ships[slot].physics.shield_pickup_timer > 0.0
                && shell.swell() > 1.05
            {
                bulged += 1;
            }
            digest.update([slot as u8]);
            for value in colour.into_iter().chain([shell.scale()]) {
                digest.update(value.to_bits().to_le_bytes());
            }
        }
    }
    assert!(
        shell_ticks > 0 && bulged > 0,
        "{shell_ticks} shell ticks, {bulged} bulged"
    );
    let digest: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        digest, SHIELD_DIGEST,
        "{shell_ticks} shell ticks, {bulged} bulged"
    );
}

const SHURIKEN_DIGEST: &str = "fdda7faf454b11df789b762a0a8d30eeadf3082c08374ca302a1045283a43183";

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_shurikens_flare_and_endings_stand_where_they_do_with_and_without_the_view() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let mut race = armed(&options(image.display().to_string()));
    let body = race.core.sim.world.ships[0].physics.body;
    let side = body.orientation * oag_core::math::Vec3::X;
    let slot = &mut race.core.sim.world.projectiles.slots[0];
    slot.kind = Some(oag_tables::weapons::Weapon::Shuriken);
    slot.position = body.position + oag_core::math::Vec3::Y * 2.0 + side * 5.0;
    slot.velocity = side * 100.0;
    slot.lifetime = 1.0;
    let mut digest = Sha256::new();
    let mut names = BTreeSet::new();
    let mut seen = std::collections::BTreeMap::new();
    let mut claims = race.stage().claimed_after(u64::MAX).0;
    for _ in 0..120 {
        race.tick(&PlayerInputs::none());
        feed_flares(&race, &mut digest, &mut names);
        feed_blasts(&race, &mut claims, &mut digest, &mut seen);
    }
    assert!(
        names
            .iter()
            .chain(seen.keys())
            .any(|name| name.contains("SHURIKEN")),
        "nothing of the blade's: {names:?} {seen:?}"
    );
    let digest: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(digest, SHURIKEN_DIGEST, "{names:?} {seen:?}");
}

const HUD_DIGEST: &str = "b2993f64e913b3aae5355eff5ac4b64db449c12e1a8e9aa215dcad29c0eae92a";

/// The speed bar's glow and the energy bar's absorb blink read the same with and without the view.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_races_boost_phase_and_absorb_window_are_the_same_with_and_without_the_view() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let mut options = options(image.display().to_string());
    options.weapons_override = None;
    let (mut race, _) = started(&options);
    race.core.sim.set_autopilot(true);
    let player = race.core.player_slot();
    let mut held = InputSnapshot::new();
    let mut digest = Sha256::new();
    let (mut boosting, mut absorbing) = (0, 0);
    for tick in 0..TICKS {
        // A pickup in hand and the absorb button, twice over the run.
        let press = tick % 600 == 500;
        if press {
            race.core.sim.world.ships[player].pickup.weapon =
                Some(oag_tables::weapons::Weapon::Rocket);
        }
        held.buttons
            .begin_frame(if press { Button::Circle.bit() } else { 0 });
        race.tick(&PlayerInputs::single(held));
        let phase = race.exhaust_of(player).boost_phase();
        let window = race.absorb_window_active(player);
        boosting += u64::from(phase > 0.0);
        absorbing += u64::from(window);
        digest.update(phase.to_bits().to_le_bytes());
        digest.update([u8::from(window)]);
    }
    assert!(boosting > 0, "no boost");
    assert!(absorbing > 0, "no absorb");
    let digest: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        digest,
        HUD_DIGEST,
        "boosting {boosting}, absorbing {absorbing}, state hash {:?}",
        race.core.sim.state_hash()
    );
}

const PLASMA_DIGEST: &str = "8440267808dbd9179e38e35f33ad3ef356439165a75de300a5079225337b1b4d";

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_plasma_blast_stands_where_it_does_with_and_without_the_view() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let mut options = options(image.display().to_string());
    options.weapons_override = None;
    let mut race = armed(&options);
    race.core.sim.set_autopilot(true);
    let player = race.core.player_slot();
    let camera = oag_core::math::Mat4::IDENTITY;
    let mut held = InputSnapshot::new();
    let mut digest = Sha256::new();
    let mut blasts = 0;
    for tick in 0..WEAPON_TICKS {
        let press = tick % 600 == 500;
        if press {
            race.core.sim.world.ships[player].pickup.weapon =
                Some(oag_tables::weapons::Weapon::Plasma);
        }
        held.buttons
            .begin_frame(if press { Button::Square.bit() } else { 0 });
        race.tick(&PlayerInputs::single(held));
        for draw in race.plasma_blast_draws(camera).into_iter().flatten() {
            blasts += 1;
            for value in draw
                .matrices
                .iter()
                .flat_map(|matrix| matrix.to_cols_array())
                .chain(draw.tints)
                .chain([draw.clock])
            {
                digest.update(value.to_bits().to_le_bytes());
            }
        }
    }
    assert!(blasts > 0, "no Plasma blast");
    let digest: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        digest,
        PLASMA_DIGEST,
        "{blasts} draws, state hash {:?}",
        race.core.sim.state_hash()
    );
}

const ABSORB_DIGEST: &str = "efbe539bc06cb7aa3fcef29358f660cfe313556e1199b0a926efde1672f47de0";

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_races_absorb_bursts_stand_where_they_do_with_and_without_the_view() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let mut options = options(image.display().to_string());
    options.weapons_override = None;
    let mut race = armed(&options);
    race.core.sim.set_autopilot(true);
    let player = race.core.player_slot();
    let mut held = InputSnapshot::new();
    let mut digest = Sha256::new();
    let mut claims = race.stage().claimed_after(u64::MAX).0;
    let mut bursts = 0;
    for tick in 0..TICKS {
        let press = tick % 300 == 250;
        if press {
            race.core.sim.world.ships[player].pickup.weapon =
                Some(oag_tables::weapons::Weapon::Rocket);
        }
        held.buttons
            .begin_frame(if press { Button::Circle.bit() } else { 0 });
        race.tick(&PlayerInputs::single(held));
        let (now, claimed) = race.stage().claimed_after(claims);
        claims = now;
        for (name, at, _) in claimed {
            if !name.contains("WEAPON_ABSORB") {
                continue;
            }
            bursts += 1;
            digest.update(tick.to_le_bytes());
            for value in at.to_array() {
                digest.update(value.to_bits().to_le_bytes());
            }
        }
    }
    assert!(bursts > 0, "no absorb burst");
    let digest: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        digest,
        ABSORB_DIGEST,
        "{bursts} instances, state hash {:?}",
        race.core.sim.state_hash()
    );
}

/// The craft effects' state: every exhaust and the player's spark vertices.
fn effects_of(race: &Race, art: &SparkArt) -> (String, String, u32) {
    let exhausts = (0..race.core.sim.world.ship_count as usize)
        .map(|slot| format!("{:?}", race.exhaust_of(slot)))
        .collect();
    let mut digest = Sha256::new();
    feed_sparks(race, art, &mut digest);
    let sparks = format!("{:?}", digest.finalize());
    (exhausts, sparks, race.spark_ignitions())
}

/// A tick that only simulates (`Race::tick_sim_only`, a client's correction replay) advances
/// no effect.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_sim_only_tick_leaves_the_craft_effects_alone() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let options = options(image.display().to_string());
    let (mut race, art) = sparking(&options);
    let mut held = InputSnapshot::new();
    for _ in 0..560 {
        race.tick(&thrusting(&mut held));
    }
    assert!(race.spark_ignitions() > 0, "no wall hit");
    let before = effects_of(&race, &art);
    for _ in 0..90 {
        race.tick_sim_only(&thrusting(&mut held));
    }
    assert!(
        effects_of(&race, &art) == before,
        "a sim-only tick moved an effect"
    );
}

/// The textures, blend and sprite sheet a port loads are the desktop's loader's.
#[cfg(feature = "view")]
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_ports_art_is_the_desktop_loads_art() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let options = options(image.display().to_string());
    let loaded = oag_raceplay::load(&options).expect("loading");
    let mut disc =
        oag_source::title::open_source(&options.source, Vec::new(), Vec::new()).expect("opening");
    let exhaust = craft_fx::exhaust_art(&mut disc.archives, disc.title, &mut Vec::new());
    assert!(exhaust.flare.is_some() && exhaust.ribbon.is_some());
    assert!(exhaust.flare == loaded.flare, "flare sprite");
    assert!(exhaust.ribbon == loaded.noise, "ribbon texture");
    assert_eq!(exhaust.ribbon_blend, loaded.trail_blend);
    assert_eq!(exhaust.ps2_trail, loaded.view.ps2_trail);
    let track = options.track.clone().expect("a track");
    let sparks = craft_fx::spark_art(
        &mut disc.archives,
        disc.title,
        &track,
        true,
        options.mode,
        &mut Vec::new(),
    );
    let sheet = sparks.library.sheet().pixels();
    assert!(sheet.is_some(), "an empty sheet");
    assert!(
        sheet == loaded.view.effects.sheet().pixels(),
        "sprite sheet"
    );
}

/// The flare quad and ribbon of every craft in the world this tick, fed to `digest`.
/// Returns how many vertices, and whether any craft's boost was running.
fn feed(race: &Race, digest: &mut Sha256) -> (usize, bool) {
    let (mut vertices, mut boosting) = (0, false);
    let mut trail = Vec::new();
    for slot in 0..race.core.sim.world.ship_count as usize {
        let exhaust = race.exhaust_of(slot);
        boosting |= exhaust.boost_timer() > 0.0;
        let Some(nozzle) = race.nozzle_of(slot) else {
            continue;
        };
        let flare = exhaust.vertices(nozzle, Vec3::X, Vec3::Y);
        trail.clear();
        let head = TrailHead {
            position: nozzle,
            alpha: 1.0,
        };
        exhaust.extend_trail_vertices(
            &mut trail,
            Some(head),
            Vec3::X,
            Vec3::Y,
            TrailLaw::for_ps2(false),
        );
        vertices += flare.len() + trail.len();
        digest.update(format!("{flare:?}{trail:?}"));
    }
    (vertices, boosting)
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_races_exhaust_is_the_same_vertices_with_and_without_the_view() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let (mut race, _) = started(&options(image.display().to_string()));
    race.core.sim.set_autopilot(true);
    let mut digest = Sha256::new();
    let (mut vertices, mut boosted) = (0, 0);
    for _ in 0..TICKS {
        race.tick(&PlayerInputs::none());
        let (count, boosting) = feed(&race, &mut digest);
        vertices += count;
        boosted += u64::from(boosting);
    }
    assert!(vertices > 100_000, "the ribbons filled: {vertices}");
    assert!(
        boosted > 0,
        "no craft was boosted, so no trigger is covered"
    );
    let digest: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        digest,
        EXHAUST_DIGEST,
        "state hash {:?}",
        race.core.sim.state_hash()
    );
}

/// Where a race's stage stands this tick, without the places of its sprites on the sheet.
fn stage_shape(race: &Race) -> String {
    let (mut additive, mut alpha_over) = (Vec::new(), Vec::new());
    race.stage()
        .extend_vertices(&mut additive, &mut alpha_over, Vec3::X, Vec3::Y, Cull::NONE);
    additive
        .iter()
        .chain(&alpha_over)
        .map(|v| format!("{:?}{:?}", v.position, v.colour))
        .collect()
}

/// A console draws a race's effects from a sheet of its own size, loading only what the craft
/// can throw.
#[cfg(not(feature = "view"))]
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_consoles_art_places_every_sprite_on_512_and_plays_as_the_full_load() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let mut options = options(image.display().to_string());
    options.weapons_override = None;
    let mut disc =
        oag_source::title::open_source(&options.source, Vec::new(), Vec::new()).expect("opening");
    let track = options.track.clone().expect("a track");
    let art = craft_fx::console_art(
        &mut disc.archives,
        disc.title,
        &track,
        (options.mode, true),
        512,
        &mut Vec::new(),
    );
    let full = craft_fx::spark_art(
        &mut disc.archives,
        disc.title,
        &track,
        true,
        options.mode,
        &mut Vec::new(),
    );
    assert!(art.spark.is_some() && art.psp_strips);
    let pixels = art.library.sheet().pixels().expect("a sheet");
    let wide = full.library.sheet().pixels().expect("a sheet");
    let at = |u: f32, v: f32, side: usize| {
        let (x, y) = ((u * side as f32) as usize, (v * side as f32) as usize);
        (y * side + x) * 4
    };
    for name in art.library.names() {
        assert!(!name.contains("RAIN") && !name.contains("SNOW"), "{name}");
        let there = full.library.get(name).expect("the full load has it");
        for (spec, other) in art
            .library
            .get(name)
            .expect("named")
            .emitters
            .iter()
            .zip(&there.emitters)
        {
            assert!(spec.sprite.is_none(), "{name} {}", spec.name);
            let [u0, v0, u1, v1] = spec.sheet_rect.expect("placed");
            let [a0, b0, ..] = other.sheet_rect.expect("placed");
            assert!(u1 <= 1.0 && v1 <= 1.0 && u0 >= 0.0 && v0 >= 0.0);
            let here = at(u0, v0, 512);
            let want = at(a0, b0, oag_fx::psys::sprite::SHEET_SIZE as usize);
            assert_eq!(
                pixels[here..here + 4],
                wide[want..want + 4],
                "{name} {}",
                spec.name
            );
        }
    }

    let mut played = 0;
    let (mut race, teams) = started(&options);
    race.set_weapon_effects(disc.title, &art.library, oag_fx::psys::MAX_INSTANCES);
    set_anchors(&mut disc, &mut race, &teams);
    let mut desktop = armed(&options);
    for tick in 0..3600 {
        race.tick(&PlayerInputs::none());
        desktop.tick(&PlayerInputs::none());
        let shape = stage_shape(&race);
        assert_eq!(shape, stage_shape(&desktop), "tick {tick}");
        played += usize::from(!shape.is_empty());
    }
    assert!(played > 100, "{played} ticks with particles");
}

const QUAKE_DIGEST: &str = "47a585e0d13691d3a2711676879553eea89be57dfbc49d3b6ebd4f28b93ea56c";

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_quake_fire_rides_the_road_where_it_does_with_and_without_the_view() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let mut options = options(image.display().to_string());
    options.weapons_override = None;
    let mut race = armed(&options);
    race.core.sim.set_autopilot(true);
    let player = race.core.player_slot();
    let mut held = InputSnapshot::new();
    let mut digest = Sha256::new();
    let mut fires = 0;
    for tick in 0..WEAPON_TICKS {
        let press = tick % 900 == 500;
        if press {
            race.core.sim.world.ships[player].pickup.weapon =
                Some(oag_tables::weapons::Weapon::Quake);
        }
        held.buttons
            .begin_frame(if press { Button::Square.bit() } else { 0 });
        race.tick(&PlayerInputs::single(held));
        for playing in race.quake_handles_for_tests().into_iter().flatten() {
            let stage = race.stage();
            let (Some(at), Some(up)) = (stage.anchor_of(playing), stage.up_of(playing)) else {
                continue;
            };
            fires += 1;
            for value in at.to_array().into_iter().chain(up.to_array()) {
                digest.update(value.to_bits().to_le_bytes());
            }
        }
    }
    assert!(fires > 0, "no Quake fire");
    let digest: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        digest,
        QUAKE_DIGEST,
        "{fires} fire ticks, state hash {:?}",
        race.core.sim.state_hash()
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_weapon_hit_throws_the_same_sparks_with_and_without_the_view() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let mut options = options(image.display().to_string());
    options.weapons_override = None;
    let mut race = armed(&options);
    let player = race.core.player_slot();
    let mut digest = Sha256::new();
    let mut hits = 0;
    for tick in 0..600 {
        if tick % 120 == 100 {
            race.force_weapon_hit(player);
            hits += 1;
        }
        race.tick(&PlayerInputs::none());
        digest.update(stage_shape(&race).as_bytes());
    }
    assert_eq!(hits, 5);
    let digest: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        digest,
        SPARKS_DIGEST,
        "state hash {:?}",
        race.core.sim.state_hash()
    );
}

const SPARKS_DIGEST: &str = "2288275d344ad33d60ec77047818540a944cffd5aaa7f5c8563c9e1f895aab77";

const REPULSOR_DIGEST: &str = "af2e2adbb4359fc2def60c0de2b2fbc9ea8b84b982ae33bebd1ad135119e8c20";

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_repulsor_looks_the_same_with_and_without_the_view() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let mut options = options(image.display().to_string());
    options.weapons_override = None;
    let mut race = armed(&options);
    race.core.sim.set_autopilot(true);
    let player = race.core.player_slot();
    let mut held = InputSnapshot::new();
    let mut digest = Sha256::new();
    let mut rings = 0;
    let mut instances = 0;
    let mut washes = 0;
    for tick in 0..1800 {
        let press = tick % 600 == 500;
        if press {
            race.core.sim.world.ships[player].pickup.weapon =
                Some(oag_tables::weapons::Weapon::Repulser);
        }
        held.buttons
            .begin_frame(if press { Button::Square.bit() } else { 0 });
        race.tick(&PlayerInputs::single(held));
        washes += usize::from(washed(&mut race));
        for (matrix, alpha, age) in race.repulsor_field_draws().into_iter().flatten() {
            rings += 1;
            for value in matrix.to_cols_array().into_iter().chain([alpha, age]) {
                digest.update(value.to_bits().to_le_bytes());
            }
        }
        let stage = race.stage();
        for playing in race
            .repulsor_handles_for_tests()
            .into_iter()
            .flatten()
            .flatten()
        {
            if let (Some(at), Some(up)) = (stage.anchor_of(playing), stage.up_of(playing)) {
                instances += 1;
                for value in at.to_array().into_iter().chain(up.to_array()) {
                    digest.update(value.to_bits().to_le_bytes());
                }
            }
        }
    }
    assert!(
        rings > 0 && instances > 0,
        "{rings} rings, {instances} instances"
    );
    assert!(washes > 0, "no wave washed the screen");
    let digest: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        digest,
        REPULSOR_DIGEST,
        "{rings} ring ticks, state hash {:?}",
        race.core.sim.state_hash()
    );
}

const LEECH_DIGEST: &str = "edf416704d9c70a9da53798b623b3e3eac3cb99ee70451a20bd15b8dc777f44c";

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_leech_beam_looks_the_same_with_and_without_the_view() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let mut options = options(image.display().to_string());
    options.weapons_override = None;
    let mut race = armed(&options);
    race.core.sim.set_autopilot(true);
    let player = race.core.player_slot();
    let mut held = InputSnapshot::new();
    let mut digest = Sha256::new();
    let mut ribbons = 0;
    for tick in 0..3600 {
        let press = tick % 600 == 500;
        if tick % 600 == 400 {
            race.core.sim.world.ships[player].pickup.weapon =
                Some(oag_tables::weapons::Weapon::LeachBeam);
        }
        held.buttons
            .begin_frame(if press { Button::Square.bit() } else { 0 });
        race.tick(&PlayerInputs::single(held));
        let right = oag_core::math::Vec3::X;
        let up = oag_core::math::Vec3::Y;
        let ribbon = race.leach_ribbon_vertices(right, up);
        ribbons += usize::from(!ribbon.is_empty());
        for vertex in ribbon {
            for value in vertex
                .position
                .into_iter()
                .chain(vertex.colour)
                .chain(vertex.texcoord)
            {
                digest.update(value.to_bits().to_le_bytes());
            }
        }
        let stage = race.stage();
        for playing in race.leach_handles_for_tests().into_iter().flatten() {
            if let (Some(at), Some(up)) = (stage.anchor_of(playing), stage.up_of(playing)) {
                for value in at.to_array().into_iter().chain(up.to_array()) {
                    digest.update(value.to_bits().to_le_bytes());
                }
            }
        }
    }
    assert!(ribbons > 0, "no beam locked");
    let digest: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        digest,
        LEECH_DIGEST,
        "{ribbons} ribbon ticks, state hash {:?}",
        race.core.sim.state_hash()
    );
}

/// What a port draws for a destroyed craft: its hull through the explosion, then the wreck,
/// then nothing once the big blast has squashed it. A craft with no wreck packed keeps its hull.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_craft_becomes_its_wreck_and_the_big_blast_takes_it_away() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let mut race = armed(&options(image.display().to_string()));
    race.core.sim.set_autopilot(true);
    let slot = (race.core.player_slot() + 1) % usize::from(race.core.sim.world.ship_count);
    let mut shown: Vec<CraftModel> = Vec::new();
    for tick in 0..400 {
        if tick == 10 {
            race.core.sim.force_destroy(slot);
        }
        race.tick(&PlayerInputs::none());
        assert_eq!(race.craft_model(slot, false), CraftModel::Hull);
        let model = race.craft_model(slot, true);
        let dressing = race.craft_dressing(slot, true);
        let wreck = model != CraftModel::Hull;
        assert_eq!(dressing.flare, !wreck, "a wreck has no engine flare");
        assert!(dressing.ribbon, "a wreck keeps its trail");
        assert!(dressing.shield, "a wreck keeps a raised shield's shell");
        assert_eq!(dressing.flaps, !wreck, "a wreck has no flaps");
        if shown.last() != Some(&model) {
            shown.push(model);
        }
    }
    assert_eq!(
        shown,
        [CraftModel::Hull, CraftModel::Wreck, CraftModel::Gone]
    );
}

/// Past the countdown, long enough for both magazines to be fired off.
const CANNON_TICKS: u64 = 1_200;

const CANNON_DIGEST: &str = "13be8b9aab3075f9150b10924e184af2a00d93e5d055a3ed365ff9cdebc2a37c";

/// Both quads of every Cannon round of this tick, fed to `digest`. Returns the vertex counts.
fn feed_cannon(race: &Race, digest: &mut Sha256) -> [usize; 2] {
    let (mut bolt, mut flash) = (Vec::new(), Vec::new());
    race.port_cannon_quads(Vec3::X, Vec3::Y, |_| true, &mut bolt, &mut flash);
    for vertex in bolt.iter().chain(&flash) {
        for value in vertex
            .position
            .iter()
            .chain(&vertex.colour)
            .chain(&vertex.texcoord)
        {
            digest.update(value.to_bits().to_le_bytes());
        }
    }
    [bolt.len(), flash.len()]
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_cannons_rounds_are_the_same_quads_with_and_without_the_view() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let mut options = options(image.display().to_string());
    options.weapons_override = None;
    let mut race = armed(&options);
    let mut held = InputSnapshot::new();
    let mut digest = Sha256::new();
    let mut seen = [0; 2];
    for tick in 0..CANNON_TICKS {
        if tick % 300 == 0 {
            for slot in [race.core.player_slot(), 1] {
                race.core.sim.world.ships[slot].pickup.weapon =
                    Some(oag_tables::weapons::Weapon::Cannon);
            }
        }
        held.buttons
            .begin_frame(Button::Cross.bit() | Button::Square.bit());
        race.tick(&PlayerInputs::single(held));
        for (total, now) in seen.iter_mut().zip(feed_cannon(&race, &mut digest)) {
            *total += now;
        }
    }
    assert!(
        seen.iter().all(|&n| n > 0),
        "bolt, flash vertices: {seen:?}"
    );
    let digest: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        digest,
        CANNON_DIGEST,
        "state hash {:?}, vertices {seen:?}",
        race.core.sim.state_hash()
    );
}

/// A console's sheet holds the glow of every particle without a sprite wherever one is loaded,
/// in room no sprite of the disc's takes and without another row for the GPU to hold.
#[cfg(not(feature = "view"))]
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd and pulse-psp-eu.chd"]
fn a_consoles_sheet_has_the_glow_of_its_bare_particles() {
    for (image, track, streaks) in [
        (
            "data/images/pure-psp-eu.chd",
            "08_Sinucit",
            &["WO_QUAKE", "WO_MISSILE_EXPLO", "WO_TRACK_ROCK_DEBRIS"][..],
        ),
        ("data/images/pulse-psp-eu.chd", "07_Track", &[]),
    ] {
        let Some(image) = oag_testdata::image(image) else {
            return;
        };
        let source = image.display().to_string();
        let mut disc =
            oag_source::title::open_source(&source, Vec::new(), Vec::new()).expect("opening");
        let track = format!(r"Data\Environments\{track}\track.vex");
        for weapons in [true, false] {
            let mut report = Vec::new();
            let what = (oag_race::Mode::SingleRace, weapons);
            let art = craft_fx::console_art(
                &mut disc.archives,
                disc.title,
                &track,
                what,
                512,
                &mut report,
            );
            let sheet = art.library.sheet();
            let bare: BTreeSet<_> = (art.library.bare_emitters())
                .map(|(name, spec)| format!("{name} {}", spec.name))
                .collect();
            assert!(report.iter().all(|line| !line.contains("no room")));
            assert_eq!(art.library.profile_cell().is_some(), !bare.is_empty());
            if weapons {
                for name in streaks {
                    assert!(bare.iter().any(|b| b.starts_with(name)), "{name}: {bare:?}");
                }
            }
            let placed = (art.library.names())
                .flat_map(|name| &art.library.get(name).expect("named").emitters)
                .filter_map(|spec| spec.sheet_rect)
                .fold(0.0_f32, |rows, rect| rows.max(rect[3] * 512.0));
            assert_eq!(
                sheet.rows().next_power_of_two(),
                (placed as u32).next_power_of_two()
            );
        }
    }
}
