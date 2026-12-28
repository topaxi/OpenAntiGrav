//! A track file's borrowed pictures on both discs of Pulse.
//!
//! **`#[ignore]`d and never run in CI.** It needs `pulse-psp-eu.chd` and `pulse-ps2-eu.chd`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay host_lookup_ground_truth:: --run-ignored all
//! ```
//!
//! What only the discs can say: the PS2's build root and its folders without spaces, a picture
//! the PS2 keeps in another circuit, and one it does not have
//! (`docs/formats/track-file.md`, "Another platform's disc").

use oag_raceplay as race;
use oag_trackfile::art::{Art, ArtMaterial, ArtMesh, Blend, HostName, ShadowRole, TextureSource};

const PSP: &str = "pulse-psp-eu.chd";
const PS2: &str = "pulse-ps2-eu.chd";
const FIRST: &str = "Data\\Environments\\01_Track\\track.vex";
const SECOND: &str = "Data\\Environments\\02_Track\\track.vex";
/// In `02_Track` on the PSP, in `01_Track` and not in `02_Track` on the PS2.
const MOVED: &str = "Data\\Environments\\GenericTrackTextures\\_magsurface3_1verb.tga";
/// In `02_Track` on both; the PS2's folder has no spaces.
const SPACED: &str = "Data\\Environments\\Dark Track Textures\\Dsurface6_7.tga";
/// In `01_Track` on the PSP only.
const PSP_ONLY: &str = "Data\\Environments\\01_Track\\Textures\\ICOM_Billboard_A.tga";
/// In `01_Track` on the PS2 only.
const PS2_ONLY: &str = "Data\\Environments\\NewStaticAds\\icom_1.tga";

fn host(entry: &str, name: &str, also: &[(&str, &str)]) -> TextureSource {
    TextureSource::Host {
        entry: entry.into(),
        name: name.into(),
        also: also
            .iter()
            .map(|(entry, name)| HostName {
                entry: (*entry).into(),
                name: (*name).into(),
            })
            .collect(),
    }
}

/// Art that draws every one of `textures`: a row nothing draws is not looked up.
fn art(textures: Vec<TextureSource>) -> Art {
    let meshes = (0..textures.len())
        .map(|texture| ArtMesh {
            name: format!("m{texture}"),
            positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
            normals: vec![[0.0, 1.0, 0.0]; 3],
            colours: vec![[1.0; 4]; 3],
            texcoords: vec![[0.0; 2]; 3],
            indices: vec![0, 1, 2],
            material: ArtMaterial {
                texture: Some(texture),
                blend: Blend::Opaque,
                culled: false,
                lit: false,
                alpha_ref: None,
                glow: None,
                shine: None,
                water: None,
            },
            shadow: ShadowRole::Both,
            layer: 0,
            scroll: None,
            transform: None,
            pad: None,
            pad_index: None,
            section: None,
            shader: None,
        })
        .collect();
    Art {
        textures,
        meshes,
        ..Art::default()
    }
}

/// Which of `textures` have a picture on `image`, and the report.
fn found(image: &str, textures: Vec<TextureSource>) -> Option<(Vec<bool>, String)> {
    let path = oag_testdata::image(image)?;
    let mut archives = oag_pulse::open(&path.display().to_string())
        .expect("mounting the disc")
        .memoising_reads();
    let mut report = Vec::new();
    let slots = race::foreign::art::resolve_textures(
        &art(textures),
        std::path::Path::new(""),
        &mut archives,
        &mut report,
    );
    Some((
        slots.iter().map(Option::is_some).collect(),
        report.join("\n"),
    ))
}

fn rows() -> Vec<TextureSource> {
    vec![
        host(FIRST, PSP_ONLY, &[(FIRST, PS2_ONLY)]),
        host(SECOND, MOVED, &[]),
        host(SECOND, SPACED, &[]),
        host(FIRST, PSP_ONLY, &[]),
    ]
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_disc_a_track_was_made_on_has_every_picture_where_the_file_says() {
    let Some((found, report)) = found(PSP, rows()) else {
        return;
    };
    assert_eq!(found, [true; 4], "{report}");
    assert!(!report.contains("not where the file says"), "{report}");
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn the_other_disc_gives_a_moved_picture_and_an_also_picture_and_nothing_for_the_rest() {
    let Some((found, report)) = found(PS2, rows()) else {
        return;
    };
    assert_eq!(found, [true, true, true, false], "{report}");
    assert!(
        report.contains("2 texture(s) found by their asset path"),
        "{report}"
    );
    assert!(report.contains("art texture 3"), "{report}");
}

/// A bare file name is not looked for in other circuits, where it may be another picture.
#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn a_bare_file_name_stays_in_the_circuit_it_names() {
    let rows = vec![
        host(SECOND, "_magsurface3_1verb.tga", &[]),
        host(FIRST, "_magsurface3_1verb.tga", &[]),
    ];
    let Some((found, report)) = found(PS2, rows) else {
        return;
    };
    assert_eq!(found, [false, true], "{report}");
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and pulse-ps2-eu.chd"]
fn the_suggestions_rank_the_other_discs_pictures_for_each_missing_one() {
    let (Some(psp), Some(ps2)) = (oag_testdata::image(PSP), oag_testdata::image(PS2)) else {
        return;
    };
    let open = |path: std::path::PathBuf| {
        oag_pulse::open(&path.display().to_string())
            .expect("mounting the disc")
            .memoising_reads()
    };
    let out = oag_testdata::scratch::dir("host-suggest");
    let done = race::foreign::art::suggest::suggest(
        &art(rows()),
        &mut open(psp),
        &mut open(ps2),
        &[FIRST.into(), SECOND.into()],
        &out,
    )
    .expect("suggestions");
    assert_eq!(done.missing, [PSP_ONLY], "{:?}", done.notes);
    assert_eq!(done.candidates[0].len(), 8);
    assert!(
        done.candidates[0][0].ends_with("ICOM_1.tga"),
        "{:?}",
        done.candidates
    );
    let text = std::fs::read_to_string(out.join("suggestions.toml")).expect("the lines");
    assert!(text.contains("art texture 3"), "{text}");
    assert!(out.join("suggestions.png").is_file());
}
