//! What a track file's pads look like on a host title: the author's plates stay where the
//! host's pad art cannot be read, and a classed weapon pad without a picture of its own is
//! yellow or green (`docs/formats/track-file.md`, "Pads per race mode").
//!
//! **`#[ignore]`d and never run in CI.** Needs game content.

use oag_race::Mode;
use oag_raceplay as race;
use oag_trackfile::art::{Art, ArtMaterial, ArtMesh, Blend, PadPlate, ShadowRole};
use oag_trackfile::fixture::oval;
use oag_vex::pads::{PadClass, PadSet, PadVolume};

/// The colour the add-on bakes into an untextured plate, linear.
const BAKED: [f32; 4] = [1.0, 0.45, 0.05, 1.0];

/// A quad over `volume`, as the add-on lays its plates.
fn plate(volume: &PadVolume, kind: PadPlate, index: u32) -> ArtMesh {
    let centre = [
        volume.to_world[12],
        volume.to_world[13],
        volume.to_world[14],
    ];
    let positions = [[-4.0, -4.0], [4.0, -4.0], [4.0, 4.0], [-4.0, 4.0]]
        .map(|[x, z]| [centre[0] + x, centre[1] + 0.3, centre[2] + z])
        .to_vec();
    ArtMesh {
        name: format!("plate {index}"),
        positions,
        normals: vec![[0.0, 1.0, 0.0]; 4],
        texcoords: vec![[0.0; 2]; 4],
        colours: vec![BAKED; 4],
        indices: vec![0, 2, 1, 0, 3, 2],
        material: ArtMaterial {
            texture: None,
            blend: Blend::Opaque,
            culled: false,
            lit: false,
            alpha_ref: None,
            glow: None,
            shine: None,
            water: None,
        },
        shadow: ShadowRole::Receive,
        layer: 0,
        scroll: None,
        transform: None,
        pad: Some(kind),
        pad_index: Some(index),
        section: None,
        shader: None,
    }
}

/// The oval with a plate on its speed pad and one on each of its weapon pads, the weapon pads
/// of `classes` in order.
fn plated(classes: &[PadClass]) -> oag_trackfile::Track {
    let mut track = oval();
    let template = track.weapon_pads[0];
    track.weapon_pads = classes
        .iter()
        .enumerate()
        .map(|(i, &class)| {
            let mut volume = PadVolume {
                set: PadSet {
                    class,
                    elimination: false,
                },
                ..template
            };
            volume.to_world[13] += 30.0 * i as f32;
            volume
        })
        .collect();
    let mut meshes = vec![plate(&track.speedup_pads[0], PadPlate::Speedup, 0)];
    for (i, volume) in track.weapon_pads.iter().enumerate() {
        meshes.push(plate(volume, PadPlate::Weapon, i as u32));
    }
    track.art = Some(Art {
        meshes,
        ..Art::default()
    });
    track
}

fn load(source: &std::path::Path, track: &oag_trackfile::Track) -> race::Loaded {
    let dir = oag_testdata::scratch::dir("pad-plates");
    let manifest = dir.child("t.track.toml");
    oag_trackfile::write(track, &manifest).expect("writable");
    race::load(&race::Options {
        source: source.display().to_string(),
        foreign_track: Some(manifest.to_path_buf()),
        class: "VENOM".to_string(),
        mode: Mode::SingleRace,
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race")
}

/// A host that cannot read its donor's pad art keeps the author's plates.
fn check_plates_kept(source: &std::path::Path) {
    let loaded = load(source, &plated(&[PadClass::Other]));
    let report = loaded.report.join("\n");
    for (name, model) in [
        ("speed", &loaded.pad_model),
        ("weapon", &loaded.weapon_pad_model),
    ] {
        let model = model
            .as_ref()
            .unwrap_or_else(|| panic!("no {name} plate is drawn:\n{report}"));
        assert_eq!(
            model.indices.len(),
            6,
            "{name}: the author's quad\n{report}"
        );
    }
}

macro_rules! kept {
    ($name:ident, $finder:ident, $path:literal) => {
        #[test]
        #[ignore = "needs game content"]
        fn $name() {
            let Some(path) = oag_testdata::$finder($path) else {
                return;
            };
            check_plates_kept(&path);
        }
    };
}

kept!(hd_keeps_the_authors_plates, image, "hdfury-ps3-eu-dec.iso");
kept!(
    vita_2048_keeps_the_authors_plates,
    exact,
    "data/extracted/vita/PCSF00007"
);
kept!(omega_keeps_the_authors_plates, exact, "data/extracted/ps4");
