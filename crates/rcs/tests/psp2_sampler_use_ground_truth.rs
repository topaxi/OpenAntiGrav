//! Which of 2048's material families read a sampler for lighting alone, over
//! every `.rcsmaterial` in `data.psarc`.
//!
//! **`#[ignore]`d and never run in CI.** It needs the Vita package; run it
//! with `just test-data`. See `oag_rcs::gxp::sampler_use` for the rule and
//! `docs/formats/gxp.md`, "Which sampler carries the colour".
//!
//! Three claims are pinned over the one walk:
//!
//! - [`COLOURLESS`], the families whose ambient-only permutation declares no
//!   material sampler at all while a lit one does: their colour is a constant
//!   uniform and the texture is a lighting lookup. Drop the reader and the
//!   set is empty; widen it (a zone permutation counted as ambient-only) and a
//!   family joins that no one has read.
//! - [`LIGHTING_ONLY_NAMES`], every sampler name the rule calls lighting-only
//!   over the whole package. **The rule never looks at a name**, and the names
//!   it finds are the author's own words for a lookup (`NormalMap`,
//!   `Specular_Texture`, ...): the independent check that it separates what it
//!   claims to. The exceptions are `DiffuseTexture`, `DiffuseTexture1` (the seawater
//!   shaders, whose file is `dc_waternormalmap`: the programs outvote the
//!   name), the numbered `Texture1/2/4` and the refraction capture.
//!
//! - [`OUTPUT_ALPHA`], the files whose programs output their first picture's alpha, which is what
//!   a blended surface covers by (`output_alpha`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use oag_rcs::gxp::alpha_kill::kills_on_diffuse_alpha;
use oag_rcs::gxp::output_alpha::{output_alpha_sampler, output_alpha_sampler_dependent};
use oag_rcs::gxp::sampler_use::sampler_use;
use oag_rcs::gxp::{DcSea, dc_sea};

/// Families, file stem lower-cased, with the colour uniform the ambient-only
/// permutation names.
const COLOURLESS: [(&str, Option<&str>); 8] = [
    ("constantdiffuse_specular_normal", Some("Constant1")),
    ("constantdiffuse_specular_normalnew", Some("Constant1")),
    ("dc_seawater", Some("ColourConstant")),
    ("dc_seawater_cheap", Some("ColourConstant")),
    ("ds_booth_glass", Some("Constant1")),
    ("fc15_effects_vscroll_water", Some("ColourConstant")),
    ("fc17_effects_vscroll_water", Some("Watercolour")),
    ("reflectplane_dc_seawater", Some("ColourConstant")),
];

/// Every sampler name the rule calls lighting-only over the package.
const LIGHTING_ONLY_NAMES: [&str; 18] = [
    "DiffuseTexture",
    "DiffuseTexture1",
    "Norm",
    "Normal",
    "NormalAlphaMap",
    "NormalAndSpecular",
    "NormalMap",
    "NormalMapTexture",
    "NormalTexture",
    "Normal_Map",
    "Spec",
    "SpecularTexture",
    "Specular_Texture",
    "Texture1",
    "Texture2",
    "Texture4",
    "norm",
    "screenSpaceRefractionTex",
];

/// Families, file stem lower-cased, with how many of their files (of how many) hold a fragment
/// program that tests the first picture's alpha and kills on it (`alpha_kill`): the Vita's alpha
/// test. `fc06_lambert_alpha` is split by file: the circuits' own copies kill, the shared one blends.
const ALPHA_KILL: [(&str, (usize, usize)); 7] = [
    ("detonator_mine_normal_alpha", (2, 2)),
    ("fc06_lamber_alphaemis_alpha_cutout", (1, 1)),
    ("fc06_lambert_alpha", (6, 14)),
    ("fc06_lambert_alphatest", (2, 2)),
    ("fc06_lambert_scalar_emissive_alpha", (10, 10)),
    ("fence_alpha", (1, 1)),
    ("lambert_alpha(test)", (1, 1)),
];

/// Families, file stem lower-cased, with how many of their files (of how many) output the first
/// sampler's texel alpha from every colour permutation (`output_alpha`).
const OUTPUT_ALPHA: [(&str, (usize, usize)); 43] = [
    ("cf_alpha4glow", (2, 2)),
    ("cf_fx350_noalpha", (1, 1)),
    ("cf_startbeam_glow", (3, 3)),
    ("cf_tree", (3, 3)),
    ("cf_uvanim_emssive_alpha", (1, 1)),
    ("cf_uvanim_emssive_glowtint_alpha", (1, 1)),
    ("dc_diffusetexturealphaemissive", (1, 1)),
    ("dc_hologramsigns", (1, 1)),
    ("dc_hologramstars", (1, 1)),
    ("detonator_mine_normal_alpha", (2, 2)),
    ("diffuse_plus_alpha", (1, 1)),
    ("diffuse_with_specular_oppos_alpha", (1, 1)),
    ("emissive", (2, 2)),
    ("fc01_effects_vscroll_emissive_alpha", (3, 3)),
    ("fc01_effects_vscroll_emissive_alpha_glow", (8, 8)),
    ("fc01_emissive_alpha_emistint", (1, 1)),
    ("fc01_emissive_simple_alpha", (3, 3)),
    ("fc02_effects_uscroll_vscroll_colour_emissive_alpha", (1, 1)),
    ("fc02_effects_vscroll_colour_emissive_alpha", (1, 1)),
    ("fc06_effects_vscroll_emissive_alpha", (5, 5)),
    ("fc06_lamber_alphaemis_alpha_cutout", (1, 1)),
    ("fc06_lambert_alpha", (14, 14)),
    ("fc06_lambert_alphablend", (3, 3)),
    ("fc06_lambert_alphablend_colouremissive", (1, 1)),
    ("fc06_lambert_alphatest", (2, 2)),
    ("fc06_lambert_emissive_scaler", (1, 1)),
    ("fc06_lambert_scalar_emissive_alpha", (10, 10)),
    ("fc06_phong_alphaemis_alpha", (1, 1)),
    ("fc12_phong_alpha_emistint_spectint_specpow", (4, 4)),
    ("fence_alpha", (1, 1)),
    ("glass_reflect_opacity", (2, 2)),
    ("glass_reflect_opacity_glow", (1, 1)),
    ("jd_alphalambert", (5, 5)),
    ("jd_lambertalpha", (1, 1)),
    ("lambert_alpha", (4, 4)),
    ("lambert_alpha(test)", (1, 1)),
    ("lambertemissive", (2, 2)),
    ("mr_uvanim_em_alpha", (2, 2)),
    ("signcl_emissive_glow", (1, 1)),
    ("simpletextureandtexturealpha", (1, 1)),
    ("simpletextureandtexturealphauvoffsetscale", (1, 1)),
    ("vertexcolourandtexturealpha", (1, 1)),
    ("wo2048_muzzleflash", (1, 1)),
];

/// Families with both permutations, the denominator of the claim.
const COMPARABLE_FAMILIES: usize = 204;

/// Families, with how many of their files (of how many) `smp` a sampler and output that result's
/// alpha from every colour permutation (`output_alpha_sampler_dependent`). Only the flipbook is
/// wired to read it (`docs/formats/2048-material-params.md`, "The flags cover by their own
/// alpha").
const OUTPUT_ALPHA_DEPENDENT: [(&str, (usize, usize)); 6] = [
    ("cf_glow_tube", (1, 1)),
    ("fc07_lambert_alpha_uvanim_5x5colume", (6, 6)),
    ("fc08_effects_crowd", (6, 6)),
    ("hd_bombfire_bloomring", (2, 2)),
    ("hd_leachbeam_bloomring", (2, 2)),
    ("hd_missile_explosion_lightrays_glow", (2, 2)),
];

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_samplers_read_for_lighting_alone_are_the_lookups() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita/PCSF00007/base/PSP2/data.psarc");
    if !path.exists() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {} is missing",
            path.display()
        );
        return;
    }
    let mut archive =
        oag_assets::psarc::Archive::open(path.to_str().expect("utf-8")).expect("opens");
    let mut entries: Vec<String> = archive
        .paths()
        .iter()
        .filter(|p| p.to_ascii_lowercase().ends_with(".rcsmaterial"))
        .cloned()
        .collect();
    entries.sort();
    let mut comparable: BTreeSet<String> = BTreeSet::new();
    let mut colourless: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut names: BTreeSet<String> = BTreeSet::new();
    let mut alpha_kill: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut output_alpha: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut dependent_alpha: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut seas: Vec<(String, DcSea)> = Vec::new();
    for entry in entries {
        let blob = archive.read_path(&entry).expect("reads");
        if let Some(law) = dc_sea(&blob) {
            let mut parts = entry.rsplit('/');
            let file = parts.next().unwrap_or_default().to_ascii_lowercase();
            let circuit = parts.nth(1).unwrap_or_default().to_ascii_lowercase();
            seas.push((format!("{circuit}/{file}"), law));
        }
        let stem = entry
            .rsplit('/')
            .next()
            .unwrap_or(&entry)
            .trim_end_matches(".rcsmaterial")
            .to_ascii_lowercase();
        let kills = alpha_kill.entry(stem.clone()).or_default();
        kills.0 += usize::from(kills_on_diffuse_alpha(&blob));
        kills.1 += 1;
        let outputs = output_alpha.entry(stem.clone()).or_default();
        outputs.0 += usize::from(output_alpha_sampler(&blob).is_some());
        outputs.1 += 1;
        let dependent = dependent_alpha.entry(stem.clone()).or_default();
        dependent.0 += usize::from(output_alpha_sampler_dependent(&blob).is_some());
        dependent.1 += 1;
        let Some(uses) = sampler_use(&blob) else {
            continue;
        };
        comparable.insert(stem.clone());
        names.extend(uses.lighting_only.iter().cloned());
        if uses.ambient_samplers.is_empty() && !uses.lighting_only.is_empty() {
            colourless.insert(stem, uses.colour_uniform);
        }
    }
    the_downloadable_seas_read_their_taps_off_their_programs(&seas);
    println!("{} comparable families", comparable.len());
    println!("lighting-only names: {names:?}");
    println!("colourless: {colourless:?}");
    alpha_kill.retain(|_, (kills, _)| *kills > 0);
    let want_kill: BTreeMap<String, (usize, usize)> = ALPHA_KILL
        .iter()
        .map(|(stem, counts)| ((*stem).to_string(), *counts))
        .collect();
    assert_eq!(alpha_kill, want_kill);
    output_alpha.retain(|_, (outputs, _)| *outputs > 0);
    let want_output: BTreeMap<String, (usize, usize)> = OUTPUT_ALPHA
        .iter()
        .map(|(stem, counts)| ((*stem).to_string(), *counts))
        .collect();
    println!("output alpha: {output_alpha:?}");
    assert_eq!(output_alpha, want_output);
    dependent_alpha.retain(|_, (outputs, _)| *outputs > 0);
    let want_dependent: BTreeMap<String, (usize, usize)> = OUTPUT_ALPHA_DEPENDENT
        .iter()
        .map(|(stem, counts)| ((*stem).to_string(), *counts))
        .collect();
    assert_eq!(dependent_alpha, want_dependent);
    assert_eq!(comparable.len(), COMPARABLE_FAMILIES);
    let want: BTreeMap<String, Option<String>> = COLOURLESS
        .iter()
        .map(|(stem, colour)| ((*stem).to_string(), colour.map(str::to_string)))
        .collect();
    assert_eq!(colourless, want);
    assert_eq!(
        names.iter().map(String::as_str).collect::<Vec<_>>(),
        LIGHTING_ONLY_NAMES
    );
}

/// The `dc_seawater` family, and nothing else of the package, with the literals each circuit's
/// programs carry (`docs/rendering/water.md`, "2048's Vineta K").
fn the_downloadable_seas_read_their_taps_off_their_programs(seas: &[(String, DcSea)]) {
    let open = |scale, highlight, planar| DcSea::Open {
        taps: Some((0.05, scale)),
        highlight,
        planar,
    };
    let want = [
        (
            "chenghou_project/reflectplane_dc_seawater.rcsmaterial",
            open(1.0, true, true),
        ),
        (
            "moa_therma/dc_seawater_cheap.rcsmaterial",
            DcSea::Open {
                taps: None,
                highlight: false,
                planar: false,
            },
        ),
        (
            "moa_therma/reflectplane_dc_seawater.rcsmaterial",
            open(1.15, true, true),
        ),
        ("vineta_k/dc_seawater.rcsmaterial", open(1.15, true, false)),
        (
            "vineta_k/reflectplane_dc_seawateredging.rcsmaterial",
            DcSea::Shore { rate: 0.2 },
        ),
    ];
    let seen: Vec<_> = seas
        .iter()
        .map(|(name, law)| (name.as_str(), *law))
        .collect();
    assert_eq!(seen, want);
}

fn root(rel: &str) -> Option<std::path::PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    if path.exists() {
        return Some(path);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but {} is missing",
        path.display()
    );
    None
}

/// What a family's instances look like across a set of archives: how many
/// match [`INHERITED_FROM_2048`]'s row, and how many do not.
fn tally(
    archives: &mut [oag_assets::psarc::Archive],
    is_model: impl Fn(&str) -> bool,
) -> BTreeMap<&'static str, (usize, usize)> {
    use oag_rcs::rcsmodel::psp2::{self, lighting_only};
    let mut out: BTreeMap<&'static str, (usize, usize)> = BTreeMap::new();
    for archive in archives {
        let paths: Vec<String> = archive
            .paths()
            .iter()
            .filter(|p| is_model(p))
            .cloned()
            .collect();
        for path in paths {
            let blob = archive.read_path(&path).expect("reads");
            let model = psp2::parse(&blob).expect("parses");
            for m in &model.materials {
                let family = lighting_only::family(m);
                let Some(row) = lighting_only::INHERITED_FROM_2048
                    .iter()
                    .find(|r| r.family == family)
                else {
                    continue;
                };
                let slot = out.entry(row.family).or_default();
                if lighting_only::inherited(m).is_some() {
                    slot.0 += 1;
                } else {
                    slot.1 += 1;
                }
            }
        }
    }
    out
}

/// The inherited table is 2048's own answer, and Omega matches it where it
/// says so. Drop `lighting_only::inherited` from the build and Omega's
/// `omega_*_binds_no_more_lookups_than_known` ratchets fail; change a row and
/// this fails.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007 and data/extracted/ps4/omega-eu"]
fn omega_inherits_2048s_answer_only_where_its_record_is_2048s() {
    use oag_rcs::rcsmaterial::name_hash;
    use oag_rcs::rcsmodel::psp2::lighting_only;
    let (Some(vita), Some(omega)) = (
        root("data/extracted/vita/PCSF00007/base/PSP2/data.psarc"),
        root("data/extracted/ps4/omega-eu/uroot"),
    ) else {
        return;
    };
    let mut vita_archive =
        oag_assets::psarc::Archive::open(vita.to_str().expect("utf-8")).expect("opens");
    for row in &lighting_only::INHERITED_FROM_2048 {
        let entry = vita_archive
            .paths()
            .iter()
            .find(|p| {
                p.to_ascii_lowercase()
                    .ends_with(&format!("/{}.rcsmaterial", row.family))
            })
            .cloned()
            .unwrap_or_else(|| panic!("{} is in 2048's package", row.family));
        let uses = sampler_use(&vita_archive.read_path(&entry).expect("reads")).expect("both");
        let mut hashes: Vec<u32> = uses.lighting_only.iter().map(|n| name_hash(n)).collect();
        hashes.sort_unstable();
        assert_eq!(hashes, row.lighting_only, "{}", row.family);
        assert_eq!(
            uses.colour_uniform.as_deref().map(name_hash),
            Some(row.colour),
            "{}",
            row.family
        );
    }
    let on_vita = tally(std::slice::from_mut(&mut vita_archive), |p| {
        p.contains("/environments/")
            && (p.ends_with("/track.rcsmodel") || p.ends_with("/track_reversed.rcsmodel"))
    });
    println!("2048 instances (match, differ): {on_vita:?}");
    let mut omega_archives: Vec<_> = (0..5)
        .map(|i| {
            oag_assets::psarc::Archive::open_file(&omega.join(format!("data0{i}.psarc")))
                .expect("opens")
        })
        .collect();
    let on_omega = tally(&mut omega_archives, |p| {
        p.contains("/environments") && p.ends_with(".final.rcsmodel") && !p.contains(".final.pvs")
    });
    println!("Omega instances (match, differ): {on_omega:?}");
    for row in &lighting_only::INHERITED_FROM_2048 {
        assert_eq!(on_vita[row.family].1, 0, "2048's {} all match", row.family);
        assert!(on_omega[row.family].0 > 0, "Omega's {}", row.family);
    }
    assert_eq!(
        on_omega.values().map(|v| v.1).sum::<usize>(),
        0,
        "no Omega instance of a table family differs from it"
    );
}
