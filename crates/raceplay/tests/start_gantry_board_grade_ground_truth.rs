//! The start board's quad stays off the Zone grade in a Detonator race.
//!
//! **`#[ignore]`d and never run in CI.** It needs `data/extracted/`:
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^start_gantry_board_grade_ground_truth::/)'
//! ```
//!
//! The card is drawn into the track's `billboard8` quad. Detonator runs on the Zone grade,
//! which replaces a graded surface's albedo with a stage colour, so a graded quad shows
//! black whatever the card holds (`docs/rendering/start-gantry.md`, "The board's quad under
//! the Zone grade").

use oag_mesh::mesh::material::ZoneRole;
use oag_mesh::mesh::slots;
use oag_raceplay as race;

const TALONS: &str = r"Data\environments\talons_junction\track.vex";

/// Loads a Detonator race and checks that every vertex of the slot 8 quad is kept off the
/// grade, by the chunk's authored flag or by the exemption entry.
fn check(source: &str, track: &str) {
    let Some(path) = oag_testdata::exact(source) else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: path.display().to_string(),
        mode: oag_race::Mode::Detonator,
        track: Some(track.to_string()),
        ..race::Options::default()
    })
    .unwrap_or_else(|e| panic!("loading a Detonator race from {source}: {e:#}"));
    let model = &loaded.track_model;
    let mut quad = 0usize;
    let mut graded = 0usize;
    for draw in [
        &model.draws,
        &model.alpha_tested_draws,
        &model.transparent_draws,
    ]
    .into_iter()
    .flatten()
    {
        let label = draw
            .texture
            .and_then(|t| model.textures.get(t))
            .and_then(Option::as_ref)
            .map(|t| t.label.as_str());
        if label.and_then(oag_render::gantry::slot_number) != Some(8) {
            continue;
        }
        for i in draw.range.clone() {
            let word = model.vertices[model.indices[i as usize] as usize].slots;
            let exempt = slots::material_index(word)
                .checked_sub(1)
                .and_then(|m| model.materials.get(m as usize))
                .is_some_and(|m| m.zone == ZoneRole::Exempt);
            quad += 1;
            graded += usize::from(!exempt && word & slots::ZONE_PLAIN == 0);
        }
    }
    assert!(quad > 0, "{source} {track}: no billboard8 quad");
    assert_eq!(
        graded, 0,
        "{source} {track}: {graded} of {quad} quad indices take the Zone grade"
    );
}

#[test]
#[ignore = "needs data/extracted/ps4"]
fn omegas_talons_junction_board_is_not_graded_in_detonator() {
    check("data/extracted/ps4", TALONS);
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_2048_dlc_vineta_k_board_is_not_graded_in_detonator() {
    check(
        "data/extracted/vita/PCSF00007",
        r"Data\art\published\DLC1\environments\Vineta_K\track.vex",
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_2048_altima_board_is_not_graded_in_detonator() {
    check(
        "data/extracted/vita/PCSF00007",
        r"Data\art\published\environments\altima\track.vex",
    );
}

#[test]
#[ignore = "needs data/extracted/ps3/hdfury-eu"]
fn hds_talons_junction_board_is_not_graded_in_detonator() {
    check("data/extracted/ps3/hdfury-eu", TALONS);
}
