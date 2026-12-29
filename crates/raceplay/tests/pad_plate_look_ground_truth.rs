//! What a track file's pads look like on a host title: the author's plates stay where the
//! host's pad art cannot be read, and a classed weapon pad without a picture of its own is
//! yellow or green (`docs/formats/track-file.md`, "Pads per race mode").
//!
//! **`#[ignore]`d and never run in CI.** Needs game content.

use oag_race::Mode;
use oag_raceplay as race;
use oag_trackfile::art::{Art, ArtMaterial, ArtMesh, Blend, PadPlate, ShadowRole, TextureSource};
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
    let png = oag_texture::png::encode_rgba(1, 1, &[255, 0, 0, 255]);
    std::fs::write(manifest.with_file_name("plate.png"), png).expect("writable");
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

/// HD's weapon pad is raised blocks lit on one side. Its copies show that side to the craft
/// coming on, which drives along each volume's z: the donor authors the pad the other way.
fn check_hd_lights_face_the_craft(weapon: &oag_mesh::mesh::Model, volumes: &[PadVolume]) {
    let each = weapon.draws.len() / volumes.len();
    for (place, volume) in volumes.iter().enumerate() {
        let mut along = 0.0;
        for draw in &weapon.draws[place * each..(place + 1) * each] {
            let slot = draw.texture.expect("a picture");
            let mask = weapon.pad_masks[slot].as_ref().expect("a mask");
            let texels = mask.to_rgba().expect("readable texels");
            let indices = &weapon.indices[draw.range.start as usize..draw.range.end as usize];
            for triangle in indices.as_chunks::<3>().0 {
                let corners = [0, 1, 2].map(|k| &weapon.vertices[triangle[k] as usize]);
                let [u, v] = [0, 1].map(|axis| {
                    (corners.iter().map(|c| c.texcoord[axis]).sum::<f32>() / 3.0).rem_euclid(1.0)
                });
                let x = (u * mask.width as f32) as usize;
                let y = (v * mask.height as f32) as usize;
                if texels[(y * mask.width as usize + x) * 4 + 3] <= 100 {
                    continue;
                }
                for corner in corners {
                    along += (0..3)
                        .map(|k| corner.normal[k] * volume.to_world[8 + k])
                        .sum::<f32>();
                }
            }
        }
        assert!(along < 0.0, "pad {place}'s lit faces look away: {along}");
    }
}

/// One weapon plate with the author's own picture: it stays, and the pads without one still
/// take the host's, each in its own place in the glow's order.
fn check_partly_plated(source: &std::path::Path) {
    let classes = [PadClass::Offensive, PadClass::Defensive, PadClass::Other];
    let mut track = plated(&classes);
    let art = track.art.as_mut().expect("plates");
    art.textures = vec![TextureSource::Image("plate.png".into())];
    art.meshes[1].material.texture = Some(0);
    let loaded = load(source, &track);
    let report = loaded.report.join("\n");
    let weapon = loaded.weapon_pad_model.as_ref().expect("weapon pads");
    let at = |i: usize| {
        let volume = &track.weapon_pads[i];
        weapon
            .vertices
            .iter()
            .filter(|v| volume.contains(v.position))
            .count()
    };
    assert!(
        at(0) == 4,
        "the authored plate alone on pad 0: {}\n{report}",
        at(0)
    );
    assert!(at(1) > 4 && at(2) > 4, "{} {}\n{report}", at(1), at(2));
    if !weapon.node_vertex_ranges.is_empty() {
        assert_eq!(weapon.node_vertex_ranges.len(), classes.len(), "{report}");
        assert!(weapon.node_vertex_ranges[0].is_empty());
    }
    // What the draw path asserts: a draw's look covers the vertices its indices name.
    for draw in weapon
        .draws
        .iter()
        .chain(&weapon.alpha_tested_draws)
        .chain(&weapon.transparent_draws)
        .filter(|d| d.look.index != 0)
    {
        let range = draw.range.start as usize..draw.range.end as usize;
        assert!(
            usize::from(draw.look.index) <= weapon.looks.len()
                && weapon.indices[range]
                    .iter()
                    .all(|i| draw.look.vertices.contains(i)),
            "a stale look {:?} over {:?}",
            draw.look,
            draw.range
        );
    }
}

/// A host that cannot read its donor's pad art keeps the author's plates.
fn check_plates_kept(source: &std::path::Path, title: &'static oag_title::Title) {
    let track = plated(&[PadClass::Other]);
    let art = track.art.as_ref().expect("plates");
    let armed = race::PadsArmed::default();
    let mut report = Vec::new();
    let mut extras = race::foreign::art::extras(art, &Vec::new(), &armed, &mut report);
    let mut archives =
        oag_assets::Archives::open(&source.display().to_string(), title).expect("a source");
    race::foreign::art::host_pads(
        &mut extras,
        Some(art),
        race::foreign::art::PadVolumes {
            speedup: &track.speedup_pads,
            weapon: &track.weapon_pads,
            armed: &armed,
        },
        "no/such/circuit/track.vex",
        &mut archives,
        &mut report,
    );
    for (name, model) in [("speed", &extras.pads), ("weapon", &extras.weapon_pads)] {
        let model = model
            .as_ref()
            .unwrap_or_else(|| panic!("no {name} plate is drawn: {report:?}"));
        assert_eq!(
            model.indices.len(),
            6,
            "{name}: the author's quad {report:?}"
        );
    }
}

/// Where the host reads its pads out of a `.rcsmodel`, a track file's pads are a copy of one of
/// the host's own on each volume, with the disc's picture and, for a classed one, the class.
fn check_borrowed_pads(source: &std::path::Path) {
    let classes = [PadClass::Offensive, PadClass::Defensive, PadClass::Other];
    for art in [true, false] {
        let mut track = plated(&classes);
        if !art {
            track.art = None;
        }
        let loaded = load(source, &track);
        let report = loaded.report.join("\n");
        let speed = loaded.pad_model.as_ref().expect("a speed pad");
        let weapon = loaded
            .weapon_pad_model
            .as_ref()
            .unwrap_or_else(|| panic!("no weapon pads:\n{report}"));
        for (name, model) in [("speed", speed), ("weapon", weapon)] {
            assert!(
                model.textures.iter().any(Option::is_some),
                "{name}: the disc's picture\n{report}"
            );
        }
        if weapon.node_vertex_ranges.len() == classes.len() {
            check_hd_lights_face_the_craft(weapon, &track.weapon_pads);
        }
        // The same pad on each of the three volumes.
        assert_eq!(weapon.indices.len() % classes.len(), 0, "{report}");
        let each = weapon.vertices.len() / classes.len();
        for (i, copy) in weapon.vertices.chunks_exact(each).enumerate() {
            let height = copy.iter().map(|v| v.position[1]).sum::<f32>() / each as f32;
            let want = weapon.vertices[..each]
                .iter()
                .map(|v| v.position[1])
                .sum::<f32>()
                / each as f32
                + 30.0 * i as f32;
            assert!(
                (height - want).abs() < 0.5,
                "copy {i} at {height}, not {want}"
            );
            let entry = oag_mesh::mesh::slots::material_index(copy[0].slots) as usize;
            let class = entry
                .checked_sub(1)
                .and_then(|at| weapon.materials.get(at))
                .and_then(|m| m.pad_bars);
            let named = class.unwrap_or(PadClass::Other);
            assert_eq!(named, classes[i], "copy {i}'s bars\n{report}");
        }
    }
}

macro_rules! kept {
    ($name:ident, $finder:ident, $path:literal, $title:expr) => {
        #[test]
        #[ignore = "needs game content"]
        fn $name() {
            let Some(path) = oag_testdata::$finder($path) else {
                return;
            };
            check_borrowed_pads(&path);
            check_partly_plated(&path);
            check_plates_kept(&path, $title);
        }
    };
}

kept!(
    hd_marked_pads_are_the_hosts_own,
    image,
    "hdfury-ps3-eu-dec.iso",
    oag_hd::TITLE
);
kept!(
    vita_2048_marked_pads_are_the_hosts_own,
    exact,
    "data/extracted/vita/PCSF00007",
    oag_2048::TITLE
);
kept!(
    omega_marked_pads_are_the_hosts_own,
    exact,
    "data/extracted/ps4",
    oag_omega::TITLE
);
