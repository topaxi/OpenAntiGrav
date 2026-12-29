//! Eight craft, eight teams, off a real disc image.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! just test-data
//! # or only this file:
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all livery
//! ```
//!
//! # Why it needs the disc
//!
//! `oag_livery`'s unit tests cover which team lands in which slot, which is
//! arithmetic over a list of strings. What they cannot see is whether those
//! ids resolve to *different hulls* on a real source, and that is the whole
//! feature: before this landed, `race::load` read one `Ship.vex` and
//! `Scene::new` cloned it eight times, so a grid was one team's ship eight
//! times over.
//!
//! **The assertion is on geometry, and that is a deliberate choice.** Two hulls
//! could differ only in the texture painted on them - that is exactly what
//! Zone mode does, where every team's `Zone.vex` decodes to the same 1213
//! vertices and 1149 triangles. It is not what the race hulls do: the eight
//! teams the PSP disc declares range from 845 to 1,497 triangles. So counting
//! distinct triangle counts is a real test here, and would be a vacuous one if
//! pointed at Zone.

use std::path::{Path, PathBuf};

use oag_display::display::OpponentPaint;
use oag_raceplay as race;

fn image() -> Option<PathBuf> {
    oag_testdata::image("data/images/pulse-psp-usa.chd")
}

/// A single race, which is the mode that fields a grid.
fn load() -> Option<race::Loaded> {
    let image = image()?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        // Deliberately empty: `load` then reads the disc's own plugin
        // definition, which is the path `--race`, a capture and this test all
        // take. An entry point that forgot to pass a list is how the whole
        // grid ended up in one livery the first time.
        opponent_teams: Vec::new(),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    for line in &loaded.report {
        println!("{line}");
    }
    Some(loaded)
}

#[test]
#[ignore = "needs a disc image"]
fn every_grid_slot_gets_its_own_teams_hull() {
    let Some(loaded) = load() else {
        return;
    };
    assert_eq!(
        loaded.liveries.len(),
        oag_gameplay::MAX_SHIPS,
        "one livery per grid slot"
    );

    let teams: Vec<&str> = loaded
        .liveries
        .iter()
        .map(|livery| livery.team.as_str())
        .collect();
    let distinct: std::collections::BTreeSet<&&str> = teams.iter().collect();
    assert_eq!(
        distinct.len(),
        oag_gameplay::MAX_SHIPS,
        "the disc declares eight raceable teams and the grid is eight, so every \
         slot should fly its own: {teams:?}"
    );

    // The feature, not the plumbing: eight *different models*. Triangle counts
    // are the cheapest thing that cannot be equal by accident - see the module
    // docs on why this would be the wrong assertion for Zone.
    let shapes: std::collections::BTreeSet<usize> = loaded
        .liveries
        .iter()
        .map(|livery| livery.hull.indices.len() / 3)
        .collect();
    assert!(
        shapes.len() >= 6,
        "the grid drew {} distinct hull(s) across eight teams, so most craft are \
         wearing somebody else's ship: {:?}",
        shapes.len(),
        loaded
            .liveries
            .iter()
            .map(|livery| (livery.team.as_str(), livery.hull.indices.len() / 3))
            .collect::<Vec<_>>()
    );
}

/// The other half of a livery, and the one a shared hull hid: each team's
/// exhaust hangs off *its own* nozzle.
///
/// A single locator carried onto eight different hulls puts the flare inside
/// the fuselage on the ones it was not authored for, which is invisible in a
/// test that only counts triangles.
#[test]
#[ignore = "needs a disc image"]
fn every_hull_carries_its_own_nozzle_and_plume() {
    let Some(loaded) = load() else {
        return;
    };
    for livery in &loaded.liveries {
        assert!(
            livery.nozzle.is_some(),
            "{}: no Engine Flare locator, so this craft would burn nothing",
            livery.team
        );
        assert!(
            livery.boost.is_some(),
            "{}: no boost plume beside its hull",
            livery.team
        );
        // The weapon node a charging Plasma's head sits on: on the hull's centre line,
        // ahead of its origin (`docs/ghidra/functions/psp-pulse-usa/plasma.md`, "the
        // head's matrix and node").
        let muzzle = livery
            .muzzle
            .unwrap_or_else(|| panic!("{}: no Ship Muzzle locator", livery.team));
        assert!(
            muzzle.x.abs() < 0.05 && muzzle.z > 4.0,
            "{}: Ship Muzzle at {muzzle:?}",
            livery.team
        );
        if livery.team == "Assegai" {
            assert!(
                (muzzle - oag_core::math::Vec3::new(0.0, 0.0, 5.653)).length() < 1e-3,
                "Assegai's Ship Muzzle is {muzzle:?}, the probe read (0, 0, 5.653)"
            );
        }
    }

    let nozzles: std::collections::BTreeSet<[u32; 3]> = loaded
        .liveries
        .iter()
        .filter_map(|livery| livery.nozzle)
        .map(|at| [at.x.to_bits(), at.y.to_bits(), at.z.to_bits()])
        .collect();
    assert!(
        nozzles.len() > 1,
        "all eight nozzles are at the same point, which is what a single shared \
         locator looks like: {:?}",
        loaded
            .liveries
            .iter()
            .map(|livery| (livery.team.as_str(), livery.nozzle))
            .collect::<Vec<_>>()
    );
}

/// **Zone mode's hull is the one exception the module docs call out**: every
/// team's `Zone.vex` is the same 1213-vertex model with only its paint
/// varying, unlike the race hulls. That raises the question the race-mode
/// test above cannot answer: does `Zone.vex` carry an `Engine Flare` locator
/// at all?
///
/// The stakes are higher than a single craft's flare. `Scene::draw`'s exhaust
/// loop (`crates/raceplay/src/scene/frame.rs`) `break`s out of the whole
/// field the first time a slot's nozzle is `None`, reasoning that a shared
/// hull means a missing locator is missing for every craft - true for Zone,
/// where the hull really is shared. If `Zone.vex` authors no locator, that
/// `break` fires on slot 0 and **no craft's trail draws for the entire
/// race**, which is what a reported "the zone craft draws no exhaust trail"
/// symptom looks like from the outside.
#[test]
#[ignore = "needs a disc image"]
fn the_zone_hull_carries_its_own_nozzle_too() {
    let Some(image) = image() else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::Zone,
        opponent_teams: Vec::new(),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the zone race");
    for line in &loaded.report {
        println!("{line}");
    }

    for livery in &loaded.liveries {
        assert!(
            livery.nozzle.is_some(),
            "{}: no Engine Flare locator on Zone.vex, so this craft's exhaust \
             trail would not draw - and because the draw loop breaks on the \
             first missing nozzle, neither would anyone else's",
            livery.team
        );
    }
}

/// **A Pulse Detonator race draws this project's own hull on every craft**
/// (`oag_title::DetonatorCraft::own_hull`, `docs/formats/own-hull.md`): each livery's hull is
/// the file's parts on the team's `Zone.vex`, not the disc's eight-mesh Zone hull.
#[test]
#[ignore = "needs a disc image"]
fn a_pulse_detonator_race_flies_the_own_hull_on_every_craft() {
    let (Some(image), Some(mod_root)) = (image(), with_pulse_detonator_mod()) else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::Detonator,
        opponent_teams: Vec::new(),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading a Pulse Detonator race");
    let file = oag_pulse::race::OWN_HULL.replace('\\', "/");
    let bytes = std::fs::read(mod_root.join("fallback/wipeout-pulse").join(file))
        .expect("the committed hull");
    let own = oag_mesh::mesh::own_hull::parse(&bytes).expect("it parses");
    let (_, triangles) = own.counts();
    assert!(!loaded.liveries.is_empty());
    for livery in &loaded.liveries {
        assert_eq!(
            livery.hull.mesh_count,
            own.parts.len(),
            "{}: the own hull's parts, not the disc's meshes",
            livery.team
        );
        assert!(
            livery.hull.indices.len() / 3 >= triangles,
            "{}",
            livery.team
        );
        assert!(
            loaded
                .report
                .iter()
                .any(|line| line.contains(&format!(r"\{}\Zone.vex: own hull drawn", livery.team))),
            "{}: no own hull line in the load report",
            livery.team
        );
    }
    let shadows = loaded
        .report
        .iter()
        .filter(|line| line.contains("the own hull's shadow occluder"))
        .count();
    assert_eq!(
        shadows,
        loaded.liveries.len(),
        "every craft casts the own hull's shadow"
    );
}

/// The player flies what the player picked, whatever the grid does around them.
#[test]
#[ignore = "needs a disc image"]
fn slot_zero_is_the_team_the_options_asked_for() {
    let Some(image) = image() else {
        return;
    };
    let mut archives = oag_pulse::open(&image.display().to_string()).expect("mounting the disc");
    let blob = archives
        .read_name(oag_pulse::names::GAME_PLUGIN_DEFINITION)
        .expect("the game plugin definition");
    let definition = oag_tables::fexml::expand(&blob).expect("expanding it");
    let teams = oag_raceplay::catalogue::teams(&definition);
    assert!(teams.len() > 1, "the disc declares more than one team");

    // The *last* team, so a pass could not come from it happening to be first.
    let chosen = teams.last().expect("a team").id.clone();
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        team: Some(chosen.clone()),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");

    assert_eq!(loaded.liveries[0].team, chosen, "slot 0 is the player's");
    assert!(
        loaded.liveries[1..]
            .iter()
            .all(|livery| livery.team != chosen),
        "the player's own team should not also be flown by an opponent: {:?}",
        loaded
            .liveries
            .iter()
            .map(|livery| livery.team.as_str())
            .collect::<Vec<_>>()
    );
}

/// **The RACE page's Normal/Concept axis, off the real disc.** `--variant
/// extra` draws Assegai's `extra.vex` - a different hull from the baseline
/// `Ship.vex` - and the field flies its own teams' `extra.vex` too, as
/// `Ship_LoadModel` reads the player's model for every craft. See
/// `oag_title::race::HullVariant`.
#[test]
#[ignore = "needs a disc image"]
fn a_hull_variant_is_flown_by_the_player_and_the_field() {
    let Some(image) = image() else {
        return;
    };
    let baseline = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        team: Some("Assegai".to_string()),
        opponent_teams: Vec::new(),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the baseline race");

    let concept = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        team: Some("Assegai".to_string()),
        hull_variant: Some("extra".to_string()),
        opponent_teams: Vec::new(),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the Concept race");

    let triangles =
        |loaded: &race::Loaded, slot: usize| loaded.liveries[slot].hull.indices.len() / 3;
    assert_ne!(
        triangles(&baseline, 0),
        triangles(&concept, 0),
        "extra.vex should decode to a different triangle count from Ship.vex \
         for the player's own slot"
    );
    assert_eq!(
        baseline.liveries[0].team, concept.liveries[0].team,
        "the team's own identity is unaffected by the hull-file override"
    );

    for slot in 1..baseline.liveries.len() {
        assert_eq!(baseline.liveries[slot].team, concept.liveries[slot].team);
        assert_ne!(
            triangles(&baseline, slot),
            triangles(&concept, slot),
            "{} flies its own extra.vex",
            baseline.liveries[slot].team
        );
    }
    // The simulation releases a Plasma bolt from the hull each craft flies.
    for slot in 0..baseline.liveries.len() {
        assert_ne!(
            baseline.setup.muzzles[slot], concept.setup.muzzles[slot],
            "slot {slot}'s muzzle is its extra.vex's"
        );
    }
}

/// **Wipeout HD keeps its locator nodes in a file of their own.** Pulse and
/// the PS2 port put every `Engine Flare` and `Ship Collision Fx` node in the
/// hull's own `.vex`; HD's `Ship.vex` carries the class ids and no nodes of
/// either class, and `Locators.vex` beside it carries them.
///
/// This is the test that turns that into a run rather than a reading. Before
/// the sibling was read, HD's `WO_SHIP_ENGINEFLARE` loaded and then had no
/// nozzle to attach to, so the flare never drew - a missing asset and a
/// missing anchor look identical on screen, and only one of them was true.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn an_hd_hull_takes_its_locators_from_the_file_beside_it() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/images/hdfury-ps3-eu-dec.iso");
    if !path.exists() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {} is missing",
            path.display()
        );
        println!("skipping: {} not present", path.display());
        return;
    }

    let mut archives = oag_assets::Archives::open(&path.to_string_lossy(), oag_hd::TITLE)
        .expect("the archives open");
    let teams = vec!["Detonator".to_string()];
    let mut report = Vec::new();
    let liveries = oag_livery::load(
        &mut archives,
        &teams,
        &oag_livery::LoadContext {
            slot_paints: &[],
            store: Default::default(),
            race: oag_hd::TITLE.race,
            mode: oag_race::Mode::SingleRace,
            flare: oag_hd::TITLE.flare,
            hull_overlay: false,
            leach_overlay: false,
            hull_shine: false,
            hull_wreck: false,
            absorb_shell: false,
            own_shield: false,
            zone_liveries: &[],
            painted_field: false,
            circuit_hull: None,
            player_livery: None,
        },
        None,
        None,
        &[],
        &mut report,
    )
    .expect("the livery loads");
    for line in &report {
        println!("{line}");
    }

    let livery = &liveries[0];
    assert!(
        livery.nozzle.is_some(),
        "no Engine Flare locator, so nothing would anchor WO_SHIP_ENGINEFLARE"
    );
    // Ten, which is the count `Ship_DispatchCollisionFx` picks the nearest of
    // and the same number `oag_physics::wall::HULL_PROBES` samples.
    assert_eq!(
        livery.collision_fx.len(),
        10,
        "the Ship Collision Fx locators did not come through"
    );
    assert!(
        report
            .iter()
            .any(|line| line.contains("Locators.vex") && line.contains("engine_flare locator")),
        "the report does not say the sibling supplied them: {report:?}"
    );
}

/// **The RACE page's other axis: the paint, off the real disc.** `--skin
/// Alternative` repaints Assegai's own `Ship.vex` from
/// `Data\Ships\Assegai\ship_alt.dat` - the same geometry, different texels - and
/// every opponent takes its own team's `Alternative`.
///
/// # What this asserts that "a texture is bound" would not
///
/// Four separate things, because three of them can pass while the ship on
/// screen is still wrong:
///
/// 1. **The right team's file.** The `.dat`'s own `0x20` header holds the
///    team's *display* name, so parsing it and comparing to the team asked
///    for proves the path resolved to Assegai's skin and not merely to some
///    skin.
/// 2. **The right size.** The file declares no width or height anywhere -
///    the original reads them off the target texture's descriptor, and
///    `mesh::ship_skin::apply` reads them off the block. Those agree only if
///    the hull's own textures really are 128x128 and 64x64, and a mismatch
///    would stretch the paint across the hull rather than fail.
/// 3. **A visible amount of it.** A repaint that changes 0.1% of the texels
///    is a bug that passes every binding check there is. The fraction is
///    printed and asserted substantial, which is the closest a headless test
///    gets to looking at the ship.
/// 4. **The field follows.** Every opponent's paint changes too, which is
///    the property that says this is a per-slot override rather than a global
///    one - and it is only expressible because the renderer keys its uploads
///    on a texture's address rather than on its label.
///
/// **Which skin a race flies is this project's choice, not the original's**,
/// and no unlock is checked - see `oag_livery`'s `ship_skin` module.
#[test]
#[ignore = "needs a disc image"]
fn a_skin_repaints_the_players_hull_and_the_field_follows() {
    let Some(image) = image() else {
        return;
    };
    let options = |skin: Option<&str>| race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        team: Some("Assegai".to_string()),
        skin: skin.map(str::to_string),
        no_effects: true,
        ..race::Options::default()
    };
    let baseline = race::load(&options(None)).expect("loading the baseline race");
    let painted = race::load(&options(Some("Alternative"))).expect("loading the painted race");

    // 1. The right team's file, proved by the header the parser reads.
    let mut archives =
        oag_pulse::open(&image.display().to_string()).expect("mounting the disc again");
    let blob = archives
        .read_name(r"Data\Ships\Assegai\ship_alt.dat")
        .expect("the skin the definition names");
    let skin = oag_texture::ship_skin::parse(&blob).expect("it parses");
    assert_eq!(
        skin.team_name, "Assegai",
        "the resolved path must be this team's own skin, not some other team's"
    );

    // 2. The right size: the block's dimensions against the hull's own.
    let mut checked = 0;
    for slot in baseline.liveries[0].hull.textures.iter().flatten() {
        let Some(index) = oag_mesh::mesh::ship_skin::slot_of(&slot.label) else {
            continue;
        };
        let block = &skin.blocks[index];
        assert_eq!(
            (slot.width, slot.height),
            (block.width as u32, block.height as u32),
            "{} is {}x{} and its skin block is {}x{} - the paint would be stretched",
            slot.label,
            slot.width,
            slot.height,
            block.width,
            block.height
        );
        checked += 1;
    }
    assert!(
        checked > 0,
        "Ship.vex names no texture1.tga..texture4.tga slot, so nothing could be repainted"
    );
    println!("{checked} of Assegai's Ship.vex texture slot(s) take a skin block");

    // 3. A visible amount of the player's own paint actually changed.
    let texels = |loaded: &race::Loaded, slot: usize| -> Vec<(String, Vec<u8>)> {
        loaded.liveries[slot]
            .hull
            .textures
            .iter()
            .flatten()
            .map(|texture| {
                (
                    texture.label.clone(),
                    texture.rgba().map(<[u8]>::to_vec).unwrap_or_default(),
                )
            })
            .collect()
    };
    let (before, after) = (texels(&baseline, 0), texels(&painted, 0));
    assert_eq!(
        before.len(),
        after.len(),
        "the same hull, so the same slots"
    );
    let mut differing = 0u64;
    let mut total = 0u64;
    for ((label, before), (_, after)) in before.iter().zip(&after) {
        if oag_mesh::mesh::ship_skin::slot_of(label).is_none() {
            continue;
        }
        assert_eq!(before.len(), after.len(), "{label}: same size either way");
        differing += before
            .as_chunks::<4>()
            .0
            .iter()
            .zip(after.as_chunks::<4>().0)
            .filter(|(a, b)| a != b)
            .count() as u64;
        total += (before.len() / 4) as u64;
    }
    let fraction = differing as f64 / total.max(1) as f64;
    println!(
        "skin: {differing} of {total} texel(s) differ on the player's own hull ({:.1}%)",
        fraction * 100.0
    );
    assert!(
        fraction > 0.2,
        "only {:.2}% of the player's texels changed - a livery a player would notice \
         repaints far more of the hull than that",
        fraction * 100.0
    );

    // 4. The field follows on its own teams, as the original paints it
    // (`docs/ghidra/functions/psp-pulse-usa/ship-skin.md`, "The opponents' paint").
    let paints = |loaded: &race::Loaded| -> Vec<(String, u64)> {
        loaded.liveries[1..]
            .iter()
            .map(|livery| (livery.team.clone(), paint(&livery.hull)))
            .collect()
    };
    let (plain, followed) = (paints(&baseline), paints(&painted));
    assert!(!plain.is_empty(), "a single race fields opponents");
    for ((team, plain), (other, followed)) in plain.iter().zip(&followed) {
        assert_eq!(team, other, "the same grid");
        assert_ne!(plain, followed, "{team} flies its own Alternative");
    }
}

/// A Zone race flies a different hull that no `PI_ModelSkin` names a file
/// for, so a skin asked for there is refused out loud rather than painted
/// onto a surface the disc does not specify. See `livery::ship_skin::resolve`.
#[test]
#[ignore = "needs a disc image"]
fn a_zone_race_refuses_a_skin_and_says_so() {
    let Some(image) = image() else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::Zone,
        team: Some("Assegai".to_string()),
        skin: Some("Alternative".to_string()),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the Zone race");
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains("ignored on a Zone race")),
        "{:?}",
        loaded.report
    );
}

/// **An Eliminator race flies the plain hull in the `Eliminator` skin, on every craft, whatever
/// the player picked.** `Ship_LoadModel`'s `case 8` builds `%s\Ship.vex` and applies
/// `s_Eliminator_08a7ba58` with no unlock consulted (`docs/ghidra/functions/psp-pulse-usa/ship-skin.md`).
/// The test asks for the Concept hull and an `Alternative` skin and gets neither: the player's
/// hull is `Ship.vex`'s (the single race's triangle count), and every distinct team on the grid
/// reports its `ship_eliminator.dat` applied while a single race reports none.
#[test]
#[ignore = "needs a disc image"]
fn an_eliminator_race_forces_the_plain_hull_and_the_eliminator_skin_on_every_craft() {
    let Some(image) = image() else {
        return;
    };
    let load = |mode: oag_race::Mode, concept: bool| {
        race::load(&race::Options {
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            mode,
            team: Some("Assegai".to_string()),
            hull_variant: concept.then(|| "extra".to_string()),
            skin: concept.then(|| "Alternative".to_string()),
            opponent_teams: Vec::new(),
            no_effects: true,
            ..race::Options::default()
        })
        .expect("loading the race")
    };
    let single = load(oag_race::Mode::SingleRace, false);
    let eliminator = load(oag_race::Mode::Eliminator, true);
    let triangles = |loaded: &race::Loaded| loaded.liveries[0].hull.indices.len() / 3;
    assert_eq!(
        triangles(&single),
        triangles(&eliminator),
        "the Concept hull the player asked for must not fly in an Eliminator"
    );
    let skins = |loaded: &race::Loaded, name: &str| {
        loaded
            .report
            .iter()
            .filter(|line| line.contains(name))
            .count()
    };
    let teams: std::collections::BTreeSet<&str> = eliminator
        .liveries
        .iter()
        .map(|livery| livery.team.as_str())
        .collect();
    assert_eq!(skins(&single, "ship_eliminator.dat"), 0);
    assert!(
        skins(&eliminator, "ship_eliminator.dat") >= teams.len(),
        "every distinct craft on the grid is painted: {:#?}",
        eliminator.report
    );
    assert_eq!(
        skins(&eliminator, "ship_alt.dat"),
        0,
        "the picked skin is overridden"
    );
}

/// A hash of every texel the hull carries, so two hulls can be told apart by paint alone.
fn paint(hull: &oag_mesh::mesh::Model) -> u64 {
    use oag_mesh::mesh::Texels;
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut mix = |bytes: &[u8]| {
        for byte in bytes {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    for texture in hull.textures.iter().flatten() {
        match &texture.texels {
            Texels::Rgba8(bytes) => mix(bytes),
            Texels::Chain(levels) => levels.iter().for_each(|level| mix(level)),
            _ => {}
        }
    }
    hash
}

/// **The maintainer's report, 2026-10-26**: "when doing a zone race, I'm no longer able to select
/// my team ... the team matters for loyalty". The team a Zone race is launched with is the one
/// slot 0 flies (`Zone_Create` hands the picked team's name to the same race setup every mode
/// uses, `zone-mode.md`), on the Zone hull every team shares, in that team's own paint - the
/// eight `Zone.vex` texture blocks differ. Fails on a Zone load that falls back to one team's
/// hull whatever was picked, which is also what would send the loyalty credit to the wrong team.
#[test]
#[ignore = "needs a disc image"]
fn a_zone_race_flies_the_picked_team_in_its_own_paint() {
    let Some(image) = image() else {
        return;
    };
    let mut archives = oag_pulse::open(&image.display().to_string()).expect("mounting the disc");
    let blob = archives
        .read_name(oag_pulse::names::GAME_PLUGIN_DEFINITION)
        .expect("the game plugin definition");
    let definition = oag_tables::fexml::expand(&blob).expect("expanding it");
    let teams = oag_raceplay::catalogue::teams(&definition);
    let first = teams.first().expect("a team").id.clone();
    let last = teams.last().expect("a team").id.clone();
    assert_ne!(first, last);

    let fly = |team: &str| {
        let loaded = race::load(&race::Options {
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            mode: oag_race::Mode::Zone,
            team: Some(team.to_string()),
            opponent_teams: Vec::new(),
            no_effects: true,
            ..race::Options::default()
        })
        .expect("loading the zone race");
        assert_eq!(loaded.liveries[0].team, team, "slot 0 is the picked team");
        let hull = &loaded.liveries[0].hull;
        (hull.vertices.len(), hull.indices.len(), paint(hull))
    };
    let (vertices_a, indices_a, paint_a) = fly(&first);
    let (vertices_b, indices_b, paint_b) = fly(&last);
    assert_eq!(
        (vertices_a, indices_a),
        (vertices_b, indices_b),
        "one shared Zone hull"
    );
    assert_ne!(paint_a, paint_b, "{first} and {last} wear their own paint");
}

/// Mounts the official mod `oag.detonator-pulse`, which carries Pulse's Detonator data (ADR-0100):
/// `None` without the official-mods submodule, a failure under `OAG_REQUIRE_GAME_DATA=1`.
fn with_pulse_detonator_mod() -> Option<std::path::PathBuf> {
    let manifest = oag_testdata::exact("assets/mods/official/detonator-pulse/oag-mod.toml")?;
    let root = manifest.parent()?.to_path_buf();
    oag_source::layers::register_mod_folder(&root, "oag.detonator-pulse");
    Some(root)
}

/// The player's own picture reaches the textures the hull samples, on both Pulse discs.
///
/// Three solid quadrants, so the assertion is on which colour landed where rather than on a slot
/// count: the PSP hull's three textures, the PS2 hull's atlas quadrants.
fn a_picture_reaches_the_hull(path: &str) {
    let Some(image) = oag_testdata::image(path) else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::TimeTrial,
        team: Some("Feisar".to_string()),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut hull = loaded.liveries[0].hull.clone();

    const COLOURS: [[u8; 4]; 3] = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]];
    let mut picture = vec![0u8; 256 * 256 * 4];
    for (colour, (column, row)) in COLOURS.iter().zip([(0, 0), (1, 0), (0, 1)]) {
        for y in row * 128..(row + 1) * 128 {
            for x in column * 128..(column + 1) * 128 {
                picture[(y * 256 + x) * 4..][..4].copy_from_slice(colour);
            }
        }
    }
    let scratch = oag_testdata::scratch::dir("player-skin-hull");
    let file = scratch.join("Quadrants.png");
    let png = oag_texture::png::encode_rgba(256, 256, &picture);
    std::fs::write(&file, png).expect("writing the picture");

    let title = oag_source::title::open_source(&image.display().to_string(), vec![], vec![])
        .expect("opening the disc");
    let mut archives = title.archives;
    let mut report = Vec::new();
    oag_livery::ship_skin::apply(
        &mut archives,
        &oag_livery::user_skin::entry(&file),
        "Data\\Ships\\Feisar\\Ship.vex",
        &mut hull,
        title.title.race.player_skins,
        &mut report,
    );

    let ps2 = hull
        .textures
        .iter()
        .flatten()
        .any(|slot| oag_mesh::mesh::ship_skin::is_ps2_atlas(&slot.label));
    let at = |label: &dyn Fn(&str) -> bool, u: f32, v: f32| -> [u8; 4] {
        let slot = hull
            .textures
            .iter()
            .flatten()
            .find(|slot| label(&slot.label))
            .unwrap_or_else(|| panic!("no such slot on the hull: {report:?}"));
        let base = oag_mesh::mesh::ship_skin::base_level(slot).expect("an RGBA slot");
        let x = (u * base.width as f32) as usize;
        let y = (v * base.height as f32) as usize;
        base.rgba[(y * base.width as usize + x) * 4..][..4]
            .try_into()
            .expect("a pixel")
    };
    if ps2 {
        // Feisar's atlas order: texture1 bottom left, texture2 bottom right, texture3 top left.
        let atlas = |label: &str| oag_mesh::mesh::ship_skin::is_ps2_atlas(label);
        assert_eq!(at(&atlas, 0.25, 0.75), COLOURS[0], "{report:?}");
        assert_eq!(at(&atlas, 0.75, 0.75), COLOURS[1], "{report:?}");
        assert_eq!(at(&atlas, 0.25, 0.25), COLOURS[2], "{report:?}");
    } else {
        for (index, colour) in COLOURS.iter().enumerate() {
            let name = format!("texture{}", index + 1);
            let slot = |label: &str| label.to_ascii_lowercase().contains(&name);
            assert_eq!(at(&slot, 0.5, 0.5), *colour, "{name}: {report:?}");
        }
    }
}

#[test]
#[ignore = "needs a disc image"]
fn a_player_picture_reaches_a_psp_hull() {
    a_picture_reaches_the_hull("data/images/pulse-psp-eu.chd");
}

#[test]
#[ignore = "needs a disc image"]
fn a_player_picture_reaches_a_ps2_hull() {
    a_picture_reaches_the_hull("data/images/pulse-ps2-eu.chd");
}

/// RANDOM draws each opponent's paint off the race's seed: the field is not all in one paint,
/// the same race draws it again, and the player keeps the pick.
#[test]
#[ignore = "needs a disc image"]
fn a_random_field_is_mixed_and_a_restart_keeps_it() {
    let Some(image) = image() else {
        return;
    };
    let load = |choice: OpponentPaint| {
        race::load(&race::Options {
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            mode: oag_race::Mode::SingleRace,
            team: Some("Assegai".to_string()),
            opponent_paint: choice,
            no_effects: true,
            ..race::Options::default()
        })
        .expect("loading the race")
    };
    let paints = |loaded: &race::Loaded| -> Vec<u64> {
        loaded.liveries.iter().map(|l| paint(&l.hull)).collect()
    };
    let plain = paints(&load(OpponentPaint::Original));
    let random = paints(&load(OpponentPaint::Random));

    assert_eq!(
        random,
        paints(&load(OpponentPaint::Random)),
        "a restart keeps it"
    );
    assert_eq!(random[0], plain[0], "the player is not drawn for");
    let repainted = random[1..]
        .iter()
        .zip(&plain[1..])
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        repainted > 0 && repainted < random.len() - 1,
        "{repainted} of {} opponents repainted",
        random.len() - 1
    );
}

/// A picture whose info file names `eliminator` alone flies an Eliminator, where the field
/// keeps the mode's paint, and is refused by a single race.
#[test]
#[ignore = "needs a disc image"]
fn a_picture_flies_only_the_modes_its_info_file_names() {
    let Some(image) = image() else {
        return;
    };
    // The skin roots start at `data/skins` under the working directory; nextest gives each test
    // its own process.
    let scratch = oag_testdata::scratch::dir("player-skin-modes");
    let team = scratch.join("data/skins/wipeout-pulse/assegai");
    std::fs::create_dir_all(&team).expect("the skin folder");
    let picture = [200u8, 40, 220, 255].repeat(256 * 256);
    std::fs::write(
        team.join("OnlyElim.png"),
        oag_texture::png::encode_rgba(256, 256, &picture),
    )
    .expect("the picture");
    let info = oag_livery::user_skin::info::example("OnlyElim", "Assegai", "wipeout-pulse")
        .replace(r#"modes = ["normal"]"#, r#"modes = ["eliminator"]"#);
    std::fs::write(team.join("OnlyElim.toml"), info).expect("the info file");
    std::env::set_current_dir(&*scratch).expect("into the scratch folder");

    let load = |mode: oag_race::Mode, skin: Option<&str>| {
        race::load(&race::Options {
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            mode,
            team: Some("Assegai".to_string()),
            skin: skin.map(str::to_string),
            no_effects: true,
            ..race::Options::default()
        })
        .expect("loading the race")
    };
    let paints = |loaded: &race::Loaded| -> Vec<u64> {
        loaded.liveries.iter().map(|l| paint(&l.hull)).collect()
    };
    for (mode, flies) in [
        (oag_race::Mode::Eliminator, true),
        (oag_race::Mode::SingleRace, false),
    ] {
        let plain = paints(&load(mode, None));
        let picked = load(mode, Some("user:OnlyElim"));
        let painted = paints(&picked);
        assert_eq!(
            painted[0] != plain[0],
            flies,
            "{mode:?}: {:#?}",
            picked.report
        );
        assert_eq!(painted[1..], plain[1..], "{mode:?}: the field is untouched");
    }
}

/// A second person keeps their own paint, whichever way the field is painted, and a network
/// race paints no opponent at all.
#[test]
#[ignore = "needs a disc image"]
fn a_second_seat_keeps_its_paint_and_a_network_field_is_left_alone() {
    let Some(image) = image() else {
        return;
    };
    let load = |skin: Option<&str>, choice: OpponentPaint, seat: bool, network: bool| {
        let loaded = race::load(&race::Options {
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            mode: oag_race::Mode::SingleRace,
            team: Some("Assegai".to_string()),
            skin: skin.map(str::to_string),
            opponent_paint: choice,
            seat_picks: seat
                .then(|| race::SeatPick {
                    team: "Feisar".to_string(),
                    hull_variant: None,
                    skin: Some("Eliminator".to_string()),
                    livery: None,
                })
                .into_iter()
                .collect(),
            network,
            no_effects: true,
            ..race::Options::default()
        })
        .expect("loading the race");
        loaded
            .liveries
            .iter()
            .map(|l| paint(&l.hull))
            .collect::<Vec<u64>>()
    };
    let original = OpponentPaint::Original;

    let alone = load(Some("Alternative"), original, true, false);
    for choice in [original, OpponentPaint::Random] {
        assert_eq!(load(Some("Alternative"), choice, true, false)[1], alone[1]);
        assert_eq!(load(None, choice, true, false)[1], alone[1], "{choice:?}");
    }

    let plain = load(None, original, false, true);
    for choice in [original, OpponentPaint::Random] {
        let picked = load(Some("Alternative"), choice, false, true);
        assert_ne!(picked[0], plain[0], "the player keeps the pick");
        assert_eq!(picked[1..], plain[1..], "{choice:?}");
    }
}

/// A network race flies the team's normal paint whatever the player picked: nobody else holds
/// the file, so the loader does not even look for it.
#[test]
#[ignore = "needs a disc image"]
fn a_network_race_leaves_the_player_skin_alone() {
    let Some(image) = image() else {
        return;
    };
    let report = |network: bool| {
        race::load(&race::Options {
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            mode: oag_race::Mode::SingleRace,
            team: Some("Feisar".to_string()),
            skin: Some("user:no-such-picture".to_string()),
            network,
            no_effects: true,
            ..race::Options::default()
        })
        .expect("loading the race")
        .report
    };
    let looked_for = |report: &[String]| report.iter().any(|line| line.contains("player skin"));
    assert!(looked_for(&report(false)), "offline, the pick is resolved");
    assert!(!looked_for(&report(true)), "on the network it is dropped");
}

/// A Pure skin root in a scratch folder, the working directory moved into it: `Feisar` with a
/// picture for the Alpha hull and another for the Classic one, four solid quadrants each.
fn pure_skin_folder(label: &str) -> oag_testdata::scratch::TempDir {
    let scratch = oag_testdata::scratch::dir(label);
    let feisar = scratch.join("data/skins/wipeout-pure/feisar");
    std::fs::create_dir_all(feisar.join("classic")).expect("the skin folders");
    for (file, colours) in [
        (feisar.join("Loud.png"), PURE_QUADRANTS),
        (feisar.join("classic/Loud.png"), PURE_CLASSIC_QUADRANTS),
    ] {
        let mut picture = vec![0u8; 512 * 512 * 4];
        for (index, colour) in colours.iter().enumerate() {
            let (column, row) = (index % 2, index / 2);
            for y in row * 256..(row + 1) * 256 {
                for x in column * 256..(column + 1) * 256 {
                    picture[(y * 512 + x) * 4..][..4].copy_from_slice(colour);
                }
            }
        }
        let png = oag_texture::png::encode_rgba(512, 512, &picture);
        std::fs::write(file, png).expect("writing the picture");
    }
    for team in [
        "agsystems",
        "assegai",
        "auricom",
        "harimau",
        "piranha",
        "qirex",
        "triakis",
    ] {
        let folder = scratch.join("data/skins/wipeout-pure").join(team);
        std::fs::create_dir_all(&folder).expect("a rival's folder");
        std::fs::copy(feisar.join("Loud.png"), folder.join("Loud.png")).expect("a rival's picture");
    }
    std::env::set_current_dir(&*scratch).expect("into the scratch folder");
    scratch
}

const PURE_QUADRANTS: [[u8; 4]; 4] = [
    [255, 0, 0, 255],
    [0, 255, 0, 255],
    [0, 0, 255, 255],
    [255, 255, 0, 255],
];

const PURE_CLASSIC_QUADRANTS: [[u8; 4]; 4] = [
    [0, 255, 255, 255],
    [255, 0, 255, 255],
    [128, 64, 0, 255],
    [0, 64, 128, 255],
];

struct AlphaPlane {
    width: u32,
    height: u32,
    texels: Vec<u8>,
}

impl AlphaPlane {
    /// The alpha sampled on a `width` by `height` grid: a picture larger than the disc's keeps
    /// the disc's mask under it.
    fn sampled(&self, width: u32, height: u32) -> Vec<u8> {
        (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| {
                let at = (y * self.height / height) * self.width + x * self.width / width;
                self.texels[at as usize]
            })
            .collect()
    }
}

/// The middle texel of every hull texture a player's picture paints, in the order the picture's
/// quarters take them, beside its alpha channel.
fn painted_slots(hull: &oag_mesh::mesh::Model) -> Vec<([u8; 3], AlphaPlane)> {
    oag_mesh::mesh::ship_skin::paintable(hull)
        .into_iter()
        .map(|(_, slots)| {
            let slot = hull.textures[slots[0]].as_ref().expect("a slot");
            let base = oag_mesh::mesh::ship_skin::base_level(slot).expect("an RGBA slot");
            let middle = (base.height / 2 * base.width + base.width / 2) as usize * 4;
            let colour = base.rgba[middle..][..3].try_into().expect("a pixel");
            let alpha = AlphaPlane {
                width: base.width,
                height: base.height,
                texels: base.rgba.iter().skip(3).step_by(4).copied().collect(),
            };
            (colour, alpha)
        })
        .collect()
}

/// A PNG in `skins/wipeout-pure/<team>/` is painted on that team's hull, keeping the disc's
/// alpha (the shine mask), the Classic league takes the pictures under `classic/`, and
/// `OPPONENT PAINT` `ORIGINAL` leaves every rival as the disc authored it.
fn a_pure_picture_reaches_the_hull(path: &str) {
    let Some(image) = oag_testdata::image(path) else {
        return;
    };
    let _scratch = pure_skin_folder("pure-player-skin");
    let load = |track: &str, skin: Option<&str>, choice: OpponentPaint| {
        race::load(&race::Options {
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            mode: oag_race::Mode::SingleRace,
            team: Some("Feisar".to_string()),
            track: Some(track.to_string()),
            skin: skin.map(str::to_string),
            opponent_paint: choice,
            no_effects: true,
            ..race::Options::default()
        })
        .expect("loading the race")
    };
    for (track, colours) in [
        (r"Data\Environments\01_Vineta_K\track.vex", PURE_QUADRANTS),
        (
            r"Data\ClassicsNS\01_Karbonis\track.vex",
            PURE_CLASSIC_QUADRANTS,
        ),
    ] {
        let plain = load(track, None, OpponentPaint::Original);
        let picked = load(track, Some("user:Loud"), OpponentPaint::Original);
        let before = painted_slots(&plain.liveries[0].hull);
        let after = painted_slots(&picked.liveries[0].hull);
        assert!(!before.is_empty(), "{track}: no texture to paint");
        assert_eq!(before.len(), after.len(), "{track}");
        for (index, ((_, disc), (colour, alpha))) in before.iter().zip(&after).enumerate() {
            assert_eq!(
                *colour,
                colours[index][..3],
                "{track} texture {index}: {:#?}",
                picked.report
            );
            assert_eq!(
                alpha.sampled(disc.width, disc.height),
                disc.texels,
                "{track} texture {index}: the shine mask moved"
            );
        }
        for (slot, (a, b)) in plain
            .liveries
            .iter()
            .zip(&picked.liveries)
            .enumerate()
            .skip(1)
        {
            assert_eq!(paint(&a.hull), paint(&b.hull), "{track}: slot {slot}");
        }
    }
    let track = r"Data\Environments\01_Vineta_K\track.vex";
    let plain = load(track, None, OpponentPaint::Original);
    let random = load(track, None, OpponentPaint::Random);
    let repainted = plain.liveries[1..]
        .iter()
        .zip(&random.liveries[1..])
        .filter(|(a, b)| paint(&a.hull) != paint(&b.hull))
        .count();
    assert!(
        repainted > 0,
        "OPPONENT PAINT RANDOM drew no picture: {:#?}",
        random.report
    );
}

#[test]
#[ignore = "needs a disc image"]
fn a_pure_picture_reaches_the_eu_hull() {
    a_pure_picture_reaches_the_hull("data/images/pure-psp-eu.chd");
}

#[test]
#[ignore = "needs a disc image"]
fn a_pure_picture_reaches_the_usa_hull() {
    a_pure_picture_reaches_the_hull("data/images/pure-psp-usa.chd");
}
