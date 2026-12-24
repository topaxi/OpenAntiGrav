//! Wipeout: Omega Collection's own `.pob` effects and `.gnf` sprites, off the
//! user's decrypted PS4 extraction.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship.
//!
//! ```sh
//! just test-data
//! ```
//!
//! Measured 2026-10-05: `data00.psarc` and the patch's `data05.psarc` each
//! carry the same 97 `Data/particles` effects and 112 `Data/particles2048`
//! effects; the base alone adds 2 in each `Get` subdirectory, whose `Get\Tex`
//! sprites ship nowhere, and nothing loads them. The existing reader takes the PS4
//! dialect unchanged; what it refuses, it refuses by name: `WO_NITRO_SHIP_DEATH`
//! (blend class 4) and `WO_BARRIER_COLLISION` (render mode 3), in each directory.
//! The one thing Omega adds, blend class 8 (the heat-haze and shock-distortion
//! emitters its `psys_normal_heathaze` shader draws), is read as
//! [`Blend::Distort`] and drawn into the offset target the composite reads
//! (`psys/distort.rs`, `heat-haze.md`): the strength is the emitter's own
//! `+0xc84` float.

use std::collections::{BTreeMap, BTreeSet};

use oag_assets::psarc::Archive;
use oag_fx::psys::sprite::Sprite;
use oag_fx::psys::{Blend, ColourScale, Effect, Render};
use oag_pob as pob;

const ARCHIVES: [&str; 2] = [
    "data/extracted/ps4/omega-eu/uroot/data00.psarc",
    "data/extracted/ps4/omega-eu-patch/uroot/data05.psarc",
];

/// Each directory with its file count and how many parse, in both archives.
const DIRECTORIES: [(&str, usize, usize); 2] =
    [("Data/particles", 97, 95), ("Data/particles2048", 112, 110)];

/// The `Get` subdirectories only the base archive has: 2 effects each, both parse.
const GET: [&str; 2] = ["Data/particles/Get", "Data/particles2048/Get"];

fn open(rel: &str) -> Option<Archive> {
    let path = oag_testdata::exact(rel)?;
    Some(Archive::open_file(&path).expect("the archive opens"))
}

/// Every billboard emitter authors the near law's size cap (`+0xc80`) as a positive fraction of
/// its depth, as this title's builder reads it.
fn check_near_caps(effect: &Effect) {
    for spec in &effect.emitters {
        if spec.template || !matches!(spec.render, Render::Billboard) {
            continue;
        }
        let cap = spec.near_cap.expect("the record reaches +0xc80");
        assert!(
            (0.01..=4.0).contains(&cap),
            "{}/{}: near cap {cap}",
            effect.name,
            spec.name
        );
    }
}

/// The counts above hold in both archives, and every refusal is a known one.
#[test]
#[ignore = "needs the PS4 extraction in data/extracted/ps4/"]
fn every_omega_effect_parses_or_is_refused_by_name() {
    for rel in ARCHIVES {
        let Some(mut archive) = open(rel) else {
            return;
        };
        let mut tally: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        let mut words = BTreeMap::<u32, usize>::new();
        let mut template_words = BTreeMap::<u32, usize>::new();
        let entries: Vec<String> = archive
            .paths()
            .iter()
            .filter(|p| p.to_ascii_lowercase().ends_with(".pob"))
            .cloned()
            .collect();
        for entry in &entries {
            let blob = archive.read_path(entry).expect("the entry reads");
            assert!(
                pob::looks_like_particle_system(&blob),
                "{rel}: {entry}: not a particle system"
            );
            let dir = entry.rsplit_once('/').expect("a directory").0.to_string();
            let row = tally.entry(dir).or_default();
            row.0 += 1;
            match Effect::parse(&blob, ColourScale::Full) {
                Ok(effect) => {
                    check_near_caps(&effect);
                    row.1 += 1;
                    for spec in &effect.emitters {
                        *words.entry(spec.authored_colour_mode).or_default() += 1;
                    }
                    // A template's update walks its table from the end where the word is neither
                    // 0 nor 2, and a 2 is never coloured
                    // (`docs/ghidra/functions/vita-2048-eu-v104/particle-colour.md`).
                    let system = pob::ParticleSystem::parse(&blob).expect("a particle system");
                    for record in system.emitters(&blob).expect("its emitters read") {
                        for template in &record.initial_particles {
                            *template_words.entry(template.colour_mode).or_default() += 1;
                        }
                    }
                }
                Err(error) => {
                    let why = error.to_string();
                    assert!(
                        (entry.contains("WO_NITRO_SHIP_DEATH") && why.contains("blend class 4"))
                            || (entry.contains("WO_BARRIER_COLLISION")
                                && why.contains("render mode 3")),
                        "{rel}: {entry}: an unknown refusal: {why}"
                    );
                }
            }
        }
        let mut want: BTreeMap<String, (usize, usize)> = DIRECTORIES
            .iter()
            .map(|&(dir, files, parsed)| (dir.to_string(), (files, parsed)))
            .collect();
        if rel == ARCHIVES[0] {
            want.extend(GET.iter().map(|dir| (dir.to_string(), (2, 2))));
        }
        assert_eq!(tally, want, "{rel}");
        // Modes 0, 2 and 3 only, as in 2048: no mode-1 emitter in either archive.
        let want_words = if rel == ARCHIVES[0] {
            [(0, 467), (2, 108), (3, 29)]
        } else {
            [(0, 449), (2, 105), (3, 27)]
        };
        assert_eq!(
            words,
            want_words.into(),
            "{rel}: authored colour-mode words"
        );
        assert_eq!(
            template_words,
            [(0, if rel == ARCHIVES[0] { 54 } else { 52 }), (2, 4)].into(),
            "{rel}: the templates' own"
        );
    }
}

/// Every emitter names a sprite, and the `.gnf` at the authored path - under
/// `Data/` whichever directory the effect itself sits in - ships and decodes.
#[test]
#[ignore = "needs the PS4 extraction in data/extracted/ps4/"]
fn every_emitter_names_a_gnf_that_ships_and_decodes() {
    let Some(mut archive) = open(ARCHIVES[0]) else {
        return;
    };
    let entries: Vec<String> = archive
        .paths()
        .iter()
        .filter(|p| p.to_ascii_lowercase().ends_with(".pob"))
        .cloned()
        .collect();
    let mut sprites = BTreeSet::new();
    let mut templates = (0usize, 0usize);
    for entry in entries.iter().filter(|e| !e.contains("/Get/")) {
        let blob = archive.read_path(entry).expect("reads");
        let Ok(system) = pob::ParticleSystem::parse(&blob) else {
            continue;
        };
        for emitter in system.emitters(&blob).expect("walks") {
            for template in &emitter.initial_particles {
                templates.0 += 1;
                templates.1 += usize::from(
                    system
                        .template_texture_path(&blob, template)
                        .is_some_and(|path| path.to_ascii_lowercase().ends_with(".tga")),
                );
            }
            let authored = system
                .texture_path(&blob, &emitter)
                .unwrap_or_else(|| panic!("{entry}: {} names no texture", emitter.name));
            let at = authored
                .to_ascii_lowercase()
                .find("data\\")
                .expect("under Data");
            let name = authored[at..].replace('\\', "/");
            sprites.insert(name.trim_end_matches(".tga").to_string() + ".gnf");
        }
    }
    assert!(sprites.len() > 100, "{} sprite names", sprites.len());
    // A sprite template names its own texture at `+0x87c` here as on HD
    // (`oag_pob::texture::TEMPLATE_TEXTURE_PATH_FIELD`): every record, none wired.
    assert_eq!(
        templates,
        (58, 58),
        "template records, and those naming a .tga"
    );
    let mut absent = Vec::new();
    for name in &sprites {
        match archive.read_path(name) {
            Ok(blob) => assert!(Sprite::from_gnf(&blob).is_some(), "{name}: does not decode"),
            Err(_) => absent.push(name.clone()),
        }
    }
    // `WO_START_LASER` names a sprite that ships in no archive, under any
    // directory - an honest absence, drawn procedurally if it were ever wired.
    assert_eq!(
        absent,
        ["Data/particles2048/Tex/WO2048_Start_Laser.gnf"],
        "of {} sprites",
        sprites.len()
    );
}

/// The five explosions the player sees parse, their `shockdistort` emitter is
/// the one that draws nothing **until its sprite reads** (`Effect::parse` takes
/// none), and every other emitter keeps a drawn blend.
#[test]
#[ignore = "needs the PS4 extraction in data/extracted/ps4/"]
fn the_explosions_play_with_only_their_distortion_emitter_undrawn() {
    let Some(mut archive) = open(ARCHIVES[1]) else {
        return;
    };
    for name in [
        "WO_ROCKET_EXPLO",
        "WO_ROCKET_EXPLO_TRACK",
        "WO_MISSILE_EXPLO",
        "WO_BOMB_SMOKERING",
        "WO_PLASMA_LIGHTNING_EXPAND",
    ] {
        let blob = archive
            .read_path(&format!("Data/particles/{name}.pob"))
            .expect("the effect ships");
        let effect = Effect::parse(&blob, ColourScale::Full).expect("it parses");
        assert_eq!(
            effect.undrawn_emitters().collect::<Vec<_>>(),
            ["shockdistort"],
            "{name}"
        );
        assert!(
            effect
                .emitters
                .iter()
                .filter(|spec| spec.blend != Blend::Distort)
                .count()
                >= 1,
            "{name}: the effect has a drawn emitter besides the distortion"
        );
    }
}

/// The explosions' 1024x1024 and 512x512 sprites all fit one sheet: at 1024
/// the fireball and smoke emitters did not place and drew a white disc.
#[test]
#[ignore = "needs the PS4 extraction in data/extracted/ps4/"]
fn the_explosions_sprites_all_fit_the_sheet() {
    let Some(mut archive) = open(ARCHIVES[0]) else {
        return;
    };
    let mut library = oag_fx::psys::Library::new();
    for name in [
        "WO_ROCKET_EXPLO",
        "WO_ROCKET_EXPLO_TRACK",
        "WO_MISSILE_EXPLO",
        "WO_MINE_EXPLO",
    ] {
        let blob = archive
            .read_path(&format!("Data/particles/{name}.pob"))
            .expect("the effect ships");
        let effect = Effect::parse_with(&blob, ColourScale::Full, &mut |authored| {
            let stem = authored.rsplit(['\\', '/']).next()?.rsplit_once('.')?.0;
            let blob = archive
                .read_path(&format!("Data/particles/Tex/{stem}.gnf"))
                .ok()?;
            Sprite::from_gnf(&blob)
        })
        .expect("it parses");
        library.insert(name, effect);
        let placed = library.get(name).expect("inserted");
        let unplaced: Vec<&str> = placed.unplaced_sprites().collect();
        assert!(unplaced.is_empty(), "{name}: {unplaced:?} did not fit");
    }
    let blob = archive
        .read_path("Data/particles/Tex/yellow_glow_hemi.gnf")
        .expect("Omega ships HD's hemisphere");
    crate::psys_ground_truth::check_the_hemisphere_sits_in_the_top_half(
        "Omega .gnf",
        &Sprite::from_gnf(&blob).expect("decodes"),
    );
}

/// The strength each `shockdistort` emitter authors at `+0xc84`, read off both
/// archives: the base's `10.0` on every explosion and the patch's retune to `2.0`,
/// with the missile's `1.0` - `heat-haze.md`, "`kColourScale` is authored per
/// emitter". Dropping the field, or reading another word, fails this.
#[test]
#[ignore = "needs the PS4 extraction in data/extracted/ps4/"]
fn the_distortion_strength_is_the_emitters_own_float() {
    for (rel, expect) in [
        (
            ARCHIVES[0],
            [("WO_ROCKET_EXPLO", 10.0), ("WO_MISSILE_EXPLO", 10.0)],
        ),
        (
            ARCHIVES[1],
            [("WO_ROCKET_EXPLO", 2.0), ("WO_MISSILE_EXPLO", 1.0)],
        ),
    ] {
        let Some(mut archive) = open(rel) else {
            return;
        };
        for (name, strength) in expect {
            let blob = archive
                .read_path(&format!("Data/particles/{name}.pob"))
                .expect("the effect ships");
            let effect = Effect::parse(&blob, ColourScale::Full).expect("it parses");
            let distort: Vec<f32> = effect
                .emitters
                .iter()
                .filter(|spec| spec.blend == Blend::Distort)
                .map(|spec| spec.distort_strength)
                .collect();
            assert_eq!(distort, [strength], "{rel}: {name}");
        }
    }
}

/// Detonator's four effects (`WO_MINE_EXPLO_DETONATOR[_DEAD]`, `WO_BOMB_EXPLO_DETONATOR`,
/// `WO_CANNON_SPARKS_DETONATOR`) ship in both archives and parse: "checked, applies" for the
/// names HD's table plays (`docs/formats/pob.md`, "Detonator's explosions").
#[test]
#[ignore = "needs the PS4 extraction in data/extracted/ps4/"]
fn omegas_detonator_effects_ship_in_both_archives_and_parse() {
    for rel in ARCHIVES {
        let Some(mut archive) = open(rel) else {
            return;
        };
        for name in oag_fx_names() {
            let stem = format!("/{}.pob", name.to_ascii_lowercase());
            let path = archive
                .paths()
                .iter()
                .find(|p| p.to_ascii_lowercase().ends_with(&stem))
                .cloned()
                .unwrap_or_else(|| panic!("{rel}: {name} ships"));
            let blob = archive.read_path(&path).expect("the entry reads");
            Effect::parse(&blob, ColourScale::Full)
                .unwrap_or_else(|e| panic!("{rel}: {path}: {e:?}"));
        }
    }
}

fn oag_fx_names() -> [&'static str; 4] {
    [
        "WO_MINE_EXPLO_DETONATOR",
        "WO_MINE_EXPLO_DETONATOR_DEAD",
        "WO_BOMB_EXPLO_DETONATOR",
        "WO_CANNON_SPARKS_DETONATOR",
    ]
}
