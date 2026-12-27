//! A Wipeout HD race carries its circuit's authored spot lights: the light set with the
//! circuit's own scale, and the road's vertices naming the lights their chunk lists
//! (`docs/rendering/hd-spot-lights.md`).
//!
//! **`#[ignore]`d and never run in CI.** It needs the disc in `data/images/`.

use oag_mesh::mesh::unpack_quake;

#[test]
#[ignore = "needs a disc image in data/images/"]
fn an_hd_race_loads_its_circuits_spot_lights() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    for (track, lights, scale, listed) in [
        (r"Data\Environments\02_Track\track.vex", 3, 2.0, 23296),
        (
            r"Data\Environments\04_Chenghou_Project\track_reversed.vex",
            10,
            0.8,
            4544,
        ),
    ] {
        let loaded = oag_raceplay::load(&oag_raceplay::Options {
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            track: Some(track.to_string()),
            no_effects: true,
            ..oag_raceplay::Options::default()
        })
        .unwrap_or_else(|e| panic!("loading {track}: {e:#}"));
        let set = loaded
            .track_model
            .spot_lights
            .as_deref()
            .unwrap_or_else(|| panic!("{track}: no spot lights"));
        assert_eq!(set.lights.len(), lights, "{track}");
        assert_eq!(set.colour_scale, [scale; 3], "{track}");
        assert!(
            set.cookie.iter().any(|&t| t > 0),
            "{track}: the cookie is black"
        );
        let listing = loaded
            .track_model
            .vertices
            .iter()
            .filter(|v| unpack_quake(v.quake).1.is_some())
            .count();
        assert_eq!(listing, listed, "{track}: vertices naming a light");
    }
}

/// Moa Therma ships a light and switches it off (`Lighting.Enable dynamic lights`).
#[test]
#[ignore = "needs a disc image in data/images/"]
fn moa_therma_draws_no_spot_light() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        track: Some(r"Data\Environments\03_Track\track_reversed.vex".to_string()),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("Moa Therma loads");
    assert!(loaded.track_model.spot_lights.is_none());
}
