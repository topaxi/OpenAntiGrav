//! Wipeout 2048's downloadable circuits reach the catalogue from the packages'
//! own circuit list, and only for the packages the player owns.
//!
//! **`#[ignore]`d and never run in CI.** It needs the decrypted EU and USA
//! packages under `data/extracted/vita/` (`PCSF00007`: base, patch, `dlc1`,
//! `dlc2`; `PCSA00015`: base, patch, `dlc1`). Run with `just test-data`.
//!
//! The trap this holds the line on: `data.psarc` ships a sixteen-circuit,
//! forward-only copy of `Data\art\published\DLC1\plugins\tracks\Definition.xml`
//! and wins that name, and it also ships the geometry of four of the circuits
//! (`Vineta_K`, `Anulpha_Pass`, `Moa_Therma`, `Chenghou_Project`). Reading by
//! name, or keeping whatever has geometry, offers circuits with no package
//! mounted at all.

use std::path::{Path, PathBuf};

use oag_assets::Archives;
use oag_raceplay::catalogue::{self, Track};

const DEFINITION: &str = oag_2048::names::DLC_TRACK_DEFINITION;

fn package(name: &str) -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita")
        .join(name);
    if path.join("base/PSP2/data.psarc").exists() {
        return Some(path);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but {} is missing",
        path.display()
    );
    println!("skipping: {} not present", path.display());
    None
}

/// The EU package with its two downloadable archives left out: real folders
/// holding links to the base archive and the patch's two, because the source
/// walk does not follow a linked folder.
struct WithoutPacks(oag_testdata::scratch::TempDir);

impl WithoutPacks {
    fn of(package: &Path, tag: &str) -> Self {
        let root = oag_testdata::scratch::dir(&format!("2048-no-packs-{tag}"));
        for archive in [
            "base/PSP2/data.psarc",
            "patch-v104/PSP2/data1.psarc",
            "patch-v104/PSP2/data2.psarc",
        ] {
            let link = root.join(archive);
            std::fs::create_dir_all(link.parent().expect("a folder")).expect("a scratch folder");
            std::os::unix::fs::symlink(
                package
                    .join(archive)
                    .canonicalize()
                    .expect("a package archive"),
                link,
            )
            .expect("a link");
        }
        Self(root)
    }
}

/// What the boot's catalogue offers: every circuit declared by the title's
/// definitions and the mounted packages, whose geometry is mounted.
fn offered(archives: &mut Archives) -> Vec<Track> {
    let documents = catalogue::documents(
        archives,
        &[
            oag_2048::TITLE.plugin_definition,
            oag_2048::TITLE
                .track_plugin_definition
                .expect("2048 splits its circuits out"),
        ],
    );
    catalogue::all_tracks(&documents)
        .into_iter()
        .filter(|track| archives.locate(&track.entry_name()).is_some())
        .collect()
}

fn ids(tracks: &[Track]) -> Vec<&str> {
    tracks.iter().map(|track| track.id.as_str()).collect()
}

const NATIVE: [&str; 10] = [
    "square",
    "park",
    "tower",
    "mall",
    "bridge",
    "arena",
    "subway",
    "cathedral",
    "sol",
    "altima",
];

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn both_packages_add_every_circuit_in_both_directions() {
    let Some(eu) = package("PCSF00007") else {
        return;
    };
    let mut archives = Archives::open(&eu.display().to_string(), oag_2048::TITLE).expect("EU");
    let labels: Vec<&str> = archives.add_ons.iter().map(|a| a.archive).collect();
    assert_eq!(labels, ["dlc1.psarc", "dlc2.psarc"]);

    let tracks = offered(&mut archives);
    let ids = ids(&tracks);
    assert_eq!(
        ids.len(),
        10 + 28,
        "ten native circuits and the twenty-eight"
    );
    assert_eq!(ids[..10], NATIVE);
    for id in [
        "Metropia",
        "Sol_2",
        "Vineta_K_R",
        "Ubermall_R",
        "Talons_Junction",
        "Tech_De_Ra_R",
        "Zone_1",
    ] {
        assert!(ids.contains(&id), "{id} is offered: {ids:?}");
    }
    let reversed = tracks
        .iter()
        .find(|track| track.id == "Vineta_K_R")
        .expect("Vineta_K_R");
    assert!(reversed.reversed, "the package's own lower-case `reversed`");
    assert!(
        reversed
            .entry_name()
            .ends_with(r"DLC1\environments\Vineta_K\track_reversed.vex"),
        "{}",
        reversed.entry_name()
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSA00015"]
fn one_package_offers_only_the_circuits_it_holds() {
    let Some(usa) = package("PCSA00015") else {
        return;
    };
    let mut archives = Archives::open(&usa.display().to_string(), oag_2048::TITLE).expect("USA");
    let labels: Vec<&str> = archives.add_ons.iter().map(|a| a.archive).collect();
    assert_eq!(labels, ["dlc1.psarc"], "the USA store sold no second pack");

    let tracks = offered(&mut archives);
    let ids = ids(&tracks);
    for id in ["Vineta_K", "Metropia", "Sol_2_R"] {
        assert!(ids.contains(&id), "{id} is in dlc1: {ids:?}");
    }
    for id in ["Talons_Junction", "Amphiseum_R", "Zone_1", "Tech_De_Ra"] {
        assert!(!ids.contains(&id), "{id} is in dlc2, not mounted: {ids:?}");
    }
    assert_eq!(ids.len(), 10 + 16, "eight circuits in both directions");
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn no_package_offers_the_native_circuits_though_the_base_holds_four_more() {
    let Some(eu) = package("PCSF00007") else {
        return;
    };
    let bare = WithoutPacks::of(&eu, "catalogue");
    let mut archives =
        Archives::open(&bare.0.display().to_string(), oag_2048::TITLE).expect("no packs");
    assert!(archives.add_ons.is_empty());

    // The geometry is mounted: the base archive carries it. That alone does not
    // offer it, which is the point of gating on the package.
    assert!(
        archives
            .locate(r"Data\art\published\DLC1\environments\Vineta_K\track.vex")
            .is_some()
    );
    assert_eq!(ids(&offered(&mut archives)), NATIVE);
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_package_is_read_for_its_own_list_not_the_skeleton_the_base_wins() {
    let Some(eu) = package("PCSF00007") else {
        return;
    };
    let mut archives = Archives::open(&eu.display().to_string(), oag_2048::TITLE).expect("EU");
    let by_name =
        String::from_utf8(archives.read_name(DEFINITION).expect("served by name")).expect("text");
    assert!(
        !by_name.contains("Vineta_K_R"),
        "the base's copy has no reversed entries, or this test proves nothing"
    );
    let declared = catalogue::all_tracks(&archives.manifests);
    assert!(
        declared.iter().any(|track| track.id == "Vineta_K_R"),
        "the package's own copy reached the manifests"
    );
}

/// The bytes `path` holds in one archive of the EU package.
fn copy_in(package: &Path, archive: &str, path: &str) -> Vec<u8> {
    oag_assets::psarc::Archive::open_file(&package.join(archive))
        .expect("a package archive")
        .read_path(path)
        .unwrap_or_else(|e| panic!("{path} in {archive}: {e}"))
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_circuit_the_base_and_a_package_both_ship_is_read_from_the_package() {
    let Some(eu) = package("PCSF00007") else {
        return;
    };
    let mut archives = Archives::open(&eu.display().to_string(), oag_2048::TITLE).expect("EU");
    const BASE: &str = "base/PSP2/data.psarc";
    const PACK: &str = "dlc1/PSP2/dlc1.psarc";
    // Moa's lightmap in the spelling its material names it (lower-case `dlc1`), and each
    // circuit's model in the path the loader builds.
    for path in [
        "data/art/published/dlc1/environments/moa_therma/lmaps/nova_mesh_combine_track_34-lmap.gxt",
        r"Data\art\published\DLC1\environments\Moa_Therma\track.rcsmodel",
        r"Data\art\published\DLC1\environments\Vineta_K\track.vex",
        r"Data\art\published\DLC1\environments\Anulpha_Pass\track.pvs",
        r"Data\art\published\DLC1\environments\Chenghou_Project\track_reversed.rcsmodel",
    ] {
        let entry = path.replace('\\', "/");
        let pack = copy_in(&eu, PACK, &entry);
        assert_ne!(
            pack,
            copy_in(&eu, BASE, &entry),
            "{path}: the copies differ"
        );
        assert!(
            archives.holder_label(path).ends_with("dlc1.psarc"),
            "{path}: {}",
            archives.holder_label(path)
        );
        assert_eq!(archives.read_name(path).expect("held"), pack, "{path}");
        assert!(
            archives.read_every_name(path)[0].0.ends_with("dlc1.psarc"),
            "{path}: the first of every copy is the one read"
        );
    }

    // The update archives stay ahead of the package.
    let material = "data/art/published/DLC1/environments/Moa_Therma/materials/\
                    diffuse_normal_specular.rcsmaterial";
    assert!(
        !archives.holder_label(material).ends_with("dlc1.psarc"),
        "{}",
        archives.holder_label(material)
    );
    // Outside the circuits the base still answers: the sound banks and the circuit list.
    for path in [DEFINITION, r"Data\Audio\DLC1\speech_det.bnk"] {
        assert!(
            archives.holder_label(path).ends_with("data.psarc"),
            "{path}: {}",
            archives.holder_label(path)
        );
    }

    let bare = WithoutPacks::of(&eu, "shadow");
    let mut without =
        Archives::open(&bare.0.display().to_string(), oag_2048::TITLE).expect("no packs");
    let path = r"Data\art\published\DLC1\environments\Vineta_K\track.vex";
    assert_eq!(
        without.read_name(path).expect("the base ships it"),
        copy_in(&eu, BASE, &path.replace('\\', "/")),
    );
}

/// The base's copy of these two reversed circuits' `.vex` decodes to no triangles; the
/// package's is the one a race loads.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_reversed_circuits_the_base_cannot_draw_load_from_the_package() {
    let Some(eu) = package("PCSF00007") else {
        return;
    };
    for circuit in ["Moa_Therma", "Chenghou_Project"] {
        let entry = format!(r"Data\art\published\DLC1\environments\{circuit}\track_reversed.vex");
        oag_raceplay::load(&oag_raceplay::Options {
            source: eu.display().to_string(),
            mode: oag_race::Mode::TimeTrial,
            track: Some(entry.clone()),
            no_effects: true,
            ..oag_raceplay::Options::default()
        })
        .unwrap_or_else(|e| panic!("loading {entry}: {e:#}"));
    }
}

/// Asserts the player's slot 8 on the 2048 circuit `environment` within `reach` units, in
/// xz, of where the original's eighth grid craft stands, read out of Vita3K. The Vita blends
/// its located records with a whole sixth; PSP's 8190/8192 puts every one of these slots
/// past its `reach` (`docs/ghidra/functions/vita-2048-eu-v104/ai-locate.md`, "The record's
/// weights are a whole sixth"), and so does a drop along the road's own axis instead of straight
/// down (`docs/ghidra/functions/ps4-omega-eu/grid-layout.md`, "The other titles").
fn slot_eight_stands_at(environment: &str, original: (f32, f32), reach: f32) {
    let Some(eu) = package("PCSF00007") else {
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: eu.display().to_string(),
        mode: oag_race::Mode::SingleRace,
        track: Some(format!(r"Data\art\published\{environment}\track.vex")),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .unwrap_or_else(|e| panic!("{environment} does not load: {e:#}"));
    let race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    let at = race.core.sim.world.ships[0].physics.body.position;
    let off = ((at.x - original.0).powi(2) + (at.z - original.1).powi(2)).sqrt();
    println!("{environment}: slot 8 at {at:?}, {off:.4} from the original's");
    assert!(
        off < reach,
        "{environment}: slot 8 at {at:?}, {off:.3} from the original's"
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn moa_therma_grids_the_player_where_the_original_does() {
    slot_eight_stands_at(r"DLC1\environments\Moa_Therma", (-385.651, 127.105), 0.01);
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn empire_climb_grids_the_player_where_the_original_does() {
    slot_eight_stands_at(r"environments\tower", (295.8662, 1223.1191), 0.005);
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn queens_mall_grids_the_player_where_the_original_does() {
    slot_eight_stands_at(r"environments\mall", (661.4651, 1400.277), 0.005);
}

/// The eight grid craft of Modesto Heights (Fury pack) as the original stands them before GO, read
/// out of Vita3K (`scripts/vita-2048-flare-probe.py`, craft array order, xz), against ours' ships
/// (the player first, then the far end of the grid down to the slot beside it).
const MODESTO_ORIGINAL_GRID: [(f32, f32); 8] = [
    (-310.148, -430.561),
    (-290.212, -410.738),
    (-310.244, -390.964),
    (-290.265, -371.155),
    (-310.283, -351.356),
    (-290.313, -331.529),
    (-310.343, -311.748),
    (-290.379, -291.918),
];

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn modesto_heights_grids_every_slot_where_the_original_does() {
    let Some(eu) = package("PCSF00007") else {
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: eu.display().to_string(),
        mode: oag_race::Mode::SingleRace,
        track: Some(r"Data\art\published\DLC1\environments\modesto_heights\track.vex".to_string()),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .unwrap_or_else(|e| panic!("modesto_heights does not load: {e:#}"));
    let race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    let ships = &race.core.sim.world.ships;
    for (slot, original) in MODESTO_ORIGINAL_GRID.iter().enumerate() {
        let at = ships[(slot + 1) % 8].physics.body.position;
        let off = ((at.x - original.0).powi(2) + (at.z - original.1).powi(2)).sqrt();
        println!(
            "modesto slot {}: ours {at:?}, {off:.4} xz from the original's",
            slot + 1
        );
        assert!(
            off < 0.005,
            "modesto slot {}: ours {at:?}, {off:.4} xz from the original's",
            slot + 1
        );
    }
}
