//! Omega's glowing weapon bodies read as their own programs, and no other material does.
//!
//! **`#[ignore]`d**: needs `data/extracted/ps4`.
//! `docs/rendering/hd-unlit-programs.md`, "The weapon glows on Omega".

use std::collections::BTreeMap;

use oag_assets::psarc::Archive;
use oag_rcs::gcn::{RampClock, WeaponGlow, weapon_glow};

const ARCHIVES: [&str; 3] = [
    "ps4/omega-eu/uroot/data00.psarc",
    "ps4/omega-eu-patch/uroot/data05.psarc",
    "ps4/omega-eu-patch/uroot/data08.psarc",
];

const NAMED: [(&str, WeaponGlow); 12] = [
    ("hd_bomb_halo", WeaponGlow::BombHalo),
    ("hd_bombfire_bloomring", WeaponGlow::Ramp(RampClock::Model)),
    ("hd_bombfire_glow", WeaponGlow::BombFire),
    ("hd_bombfire_shockwaves_glow", WeaponGlow::BombShock),
    ("hd_leachbeam_ball_glow", WeaponGlow::Ball),
    ("hd_leachbeam_bloomring", WeaponGlow::Ramp(RampClock::Scene)),
    ("hd_plasmahalo_glow", WeaponGlow::PlasmaHalo),
    ("hd_plasmaring_glow", WeaponGlow::PlasmaRing),
    ("hd_missile_explosion_core_glow", WeaponGlow::MissileCore),
    (
        "hd_missile_explosion_shockwaves_glow",
        WeaponGlow::MissileShock,
    ),
    ("leechbeam_halo", WeaponGlow::Ramp(RampClock::Scene)),
    ("plasmasphere_subtractive_glow", WeaponGlow::PlasmaHead),
];

/// The Missile explosion's rays, which the patch took the colour out of in this folder: the
/// unpatched file alone holds the program the `Data/Weapons2048` one keeps.
const UNPATCHED_RAYS: (&str, WeaponGlow) = (
    "hd_missile_explosion_lightrays_glow",
    WeaponGlow::MissileRays,
);

/// Walks every material of the weapons directories, so a program that is *like* a glow (the
/// Mine's, the lit plasma sphere's) is checked as refused.
#[test]
#[ignore = "needs data/extracted/ps4"]
fn each_omega_weapon_glow_material_reads_as_its_own_program_and_no_other_does() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted");
    for rel in ARCHIVES {
        let path = root.join(rel);
        if !path.exists() {
            assert!(
                std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
                "OAG_REQUIRE_GAME_DATA is set but {} is missing",
                path.display()
            );
            println!("skipping: {} not present", path.display());
            return;
        }
        let mut archive = Archive::open_file(&path).expect("archive");
        let names: Vec<String> = archive
            .paths()
            .iter()
            .filter(|p| p.to_ascii_lowercase().ends_with(".rcsmaterial"))
            .filter(|p| p.to_ascii_lowercase().contains("data/weapons/"))
            .cloned()
            .collect();
        let mut read = BTreeMap::new();
        for name in &names {
            if let Some(glow) = weapon_glow(&archive.read_path(name).expect("entry")) {
                let stem = name.rsplit('/').next().unwrap_or(name).to_ascii_lowercase();
                // The PS4 Pro's compiles, which no model names.
                let stem = stem.trim_end_matches(".rcsmaterial");
                let stem = stem
                    .trim_end_matches("_1")
                    .trim_end_matches("_2")
                    .to_string();
                read.insert(stem, glow);
            }
        }
        let rays = (!rel.contains("patch")).then_some(UNPATCHED_RAYS);
        let want: BTreeMap<String, WeaponGlow> = NAMED
            .into_iter()
            .chain(rays)
            .map(|(name, glow)| (name.to_string(), glow))
            .collect();
        assert_eq!(read, want, "{rel}, {} materials", names.len());
    }
}

/// The Missile explosion's three materials as `Data/Weapons2048` ships them, the folder its
/// constructor names: the rays keep the colour the other folder's lost to the patch.
#[test]
#[ignore = "needs data/extracted/ps4"]
fn the_missile_explosion_of_the_2048_folder_reads_as_its_own_programs() {
    let rel = "ps4/omega-eu-patch/uroot/data08.psarc";
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted");
    let Ok(mut archive) = Archive::open_file(&root.join(rel)) else {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {rel} is missing"
        );
        println!("skipping: {rel} not present");
        return;
    };
    let mut read = |folder: &str, part: &str| {
        let wanted =
            format!("data/{folder}/Materials/HD_Missile_Explosion_{part}_GLOW.rcsmaterial");
        let name = archive
            .paths()
            .iter()
            .find(|p| p.eq_ignore_ascii_case(&wanted))
            .cloned()
            .unwrap_or_else(|| panic!("{wanted} ships"));
        weapon_glow(&archive.read_path(&name).expect("entry"))
    };
    for (part, glow) in [
        ("Core", WeaponGlow::MissileCore),
        ("Lightrays", WeaponGlow::MissileRays),
        ("Shockwaves", WeaponGlow::MissileShock),
    ] {
        assert_eq!(read("Weapons2048", part), Some(glow), "{part}");
    }
    assert_eq!(read("Weapons", "Lightrays"), None, "the colourless rays");
}
