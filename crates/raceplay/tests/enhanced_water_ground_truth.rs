//! `enhanced` water on Pulse's and Pure's circuits: the batches that bind each circuit's listed
//! sea texture are drawn with the generated wave normal map, and nothing else is touched.
//!
//! The lists are `oag_pulse::race::WATER_CIRCUITS` and `oag_pure::race::WATER_CIRCUITS`; each name
//! was confirmed on a frame (`docs/rendering/water.md`, "Enhanced"). The counts are the number
//! of opaque batches and their vertices that bind the texture, read off the disc.
//!
//! Pure also has an open sea of its own, the `sea` nodes, drawn under every law
//! (`docs/rendering/water.md`, "Pure: the `sea` node"): the original's passes under `off` and
//! `original`, enhanced water under `enhanced`. Vineta K and Blue Ridge are checked.
//!
//! **`#[ignore]`d and never run in CI**: it needs `pulse-psp-eu.chd` and `pure-psp-eu.chd`.

use oag_core::math::frustum::Frustum;
use oag_core::math::{Vec3, camera};
use oag_display::display::Water;
use oag_mesh::mesh::vex_water::in_view::WaterBounds;
use oag_mesh::mesh::{BlendedView, Model, draw_key, slots};
use oag_mesh::mesh::{vex_sea, vex_water};
use oag_mesh_render::mesh_render::encode::Program;

fn load(image: &str, class: &str, track: &str, water: Water) -> Option<oag_raceplay::Loaded> {
    let image = oag_testdata::image(image)?;
    Some(
        oag_raceplay::load(&oag_raceplay::Options {
            source: image.display().to_string(),
            class: class.to_string(),
            mode: oag_race::Mode::TimeTrial,
            track: Some(track.to_string()),
            seed: Some(1),
            water,
            no_effects: true,
            ..oag_raceplay::Options::default()
        })
        .expect("loading a circuit"),
    )
}

/// The vertices whose glow entry is an enhanced water entry, and how many carry a tangent.
fn tagged(model: &Model) -> (usize, usize) {
    let water = |entry: u32| {
        entry != 0
            && oag_mesh_render::mesh_render::encode::rows(&model.materials)
                .get(entry as usize - 1)
                .is_some_and(|e| e.program == [Program::Water.lane(), vex_water::ENHANCED_KIND])
    };
    let tagged: Vec<_> = model
        .vertices
        .iter()
        .filter(|v| water(v.slots >> slots::MATERIAL_SHIFT))
        .collect();
    (
        tagged.len(),
        tagged.iter().filter(|v| v.tangent != 0).count(),
    )
}

fn check(
    image: &str,
    class: &str,
    circuit: &str,
    track: &str,
    vertices: usize,
) -> Option<oag_raceplay::Loaded> {
    let enhanced = load(image, class, track, Water::Enhanced)?;
    let original = load(image, class, track, Water::Original)?;
    assert_eq!(
        tagged(&enhanced.track_model),
        (vertices, vertices),
        "{circuit}: every vertex of a water batch names the entry and carries a tangent"
    );
    assert!(vex_water::is_tagged(&enhanced.track_model), "{circuit}");
    assert!(
        enhanced
            .track_model
            .pad_masks
            .iter()
            .flatten()
            .any(|map| map.label.contains("generated normal map")),
        "{circuit}: the generated map is bound third"
    );
    assert!(
        enhanced
            .report
            .iter()
            .any(|line| line.contains("enhanced water on")),
        "{circuit}: the loader says so"
    );
    // The planar reflection pass: the circuit above the water mirrored into HD's target.
    let mirror = enhanced.behind_glass.mirror;
    assert!(
        mirror.is_some_and(|mirror| mirror.surface.is_some()),
        "{circuit}: enhanced water builds the planar pass at the water's own height"
    );
    assert!(!enhanced.behind_glass.groups.is_empty(), "{circuit}");
    assert!(
        enhanced
            .report
            .iter()
            .any(|line| line.contains("enhanced water reflects the circuit about")),
        "{circuit}: the loader says so"
    );
    assert!(
        original.behind_glass.mirror.is_none() && original.behind_glass.groups.is_empty(),
        "{circuit}: the circuit's own law builds no pass"
    );
    // The sky the sea reflects: a mesh sky has no map of its own, so the load casts one out of
    // the dome and leaves it on the model for the scene, full size, opaque, and more than one
    // colour (a flat black map would reflect nothing).
    let sky = enhanced.sky_model.as_ref().expect("the circuit has a sky");
    let map = oag_mesh::mesh::sky_paraboloid::from_mesh(sky).expect("a sky mesh casts a map");
    assert!(
        sky.sky_reflection.as_deref() == Some(&map),
        "{circuit}: the load hands the scene the map it would cast"
    );
    let plain = original.sky_model.as_ref().expect("the circuit has a sky");
    assert!(
        plain.sky_reflection.is_none(),
        "{circuit}: no map without enhanced water"
    );
    let (w, h) = oag_mesh::mesh::sky_paraboloid::SIZE;
    assert_eq!(map.len(), (w * h * 4) as usize, "{circuit}");
    assert!(
        map.as_chunks::<4>().0.iter().all(|t| t[3] == 255),
        "{circuit}"
    );
    let first = &map[..3];
    assert!(
        map.as_chunks::<4>()
            .0
            .iter()
            .any(|t| t[..3].iter().zip(first).any(|(a, b)| a.abs_diff(*b) > 24)),
        "{circuit}: the sky map has more than one colour"
    );
    // Under the circuit's own law nothing is laid: the entries, the map and every vertex stay as
    // the plain mesh has them.
    assert_eq!(tagged(&original.track_model), (0, 0), "{circuit}");
    assert!(!vex_water::is_tagged(&original.track_model), "{circuit}");
    assert!(
        original
            .track_model
            .pad_masks
            .iter()
            .flatten()
            .all(|map| map.label.ends_with(".blob")),
        "{circuit}: only an open sea binds a mask"
    );
    assert_eq!(
        enhanced.track_model.vertices.len(),
        original.track_model.vertices.len(),
        "{circuit}: the geometry is the same"
    );
    Some(original)
}

/// The sun glint's colour of every enhanced entry of `model`, split into the open sea's (the
/// ones with the sea fog flag) and the sheets'. The colour sits in the `program` lanes of the two
/// tap entries after the header.
fn glints(model: &Model) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let mut out = (Vec::new(), Vec::new());
    for (at, head) in oag_mesh_render::mesh_render::encode::rows(&model.materials)
        .into_iter()
        .enumerate()
    {
        if head.program != [Program::Water.lane(), vex_water::ENHANCED_KIND] {
            continue;
        }
        let [r, g] = oag_mesh_render::mesh_render::encode::row(&model.materials[at + 1]).program;
        let colour = [
            r,
            g,
            oag_mesh_render::mesh_render::encode::row(&model.materials[at + 2]).program[0],
        ];
        if head.rate == 1.0 {
            out.0.push(colour);
        } else {
            out.1.push(colour);
        }
    }
    out
}

/// The open sea keeps a quarter of the glint, so it does not wash out in pale patches near the
/// track; a sheet keeps all of it.
fn check_glint(model: &Model, sheets: usize) {
    let (sea, other) = glints(model);
    let full = [0.9f32, 0.95, 1.0];
    assert_eq!(sea, [full.map(|c| c * 0.25)], "the open sea's glint");
    assert_eq!(other, vec![full; sheets], "the sheets' glint");
}

/// The sea draws of `model`, each as the `section` that governs its node, after checking every
/// one is laid as the open sea: its entry, its glow mask value and its three pictures.
fn open_sea_sections(model: &Model, blob: &[u8], floor: f32) -> Vec<u8> {
    let lowered = oag_mesh_render::mesh_render::encode::lowered(model);
    let nodes = oag_vex::vex::nodes(blob).expect("the node tree");
    let governing = oag_vex::pvs::governing_sections(blob, &nodes).expect("the sections");
    let size = |texture: Option<&std::sync::Arc<oag_mesh::mesh::ModelTexture>>| {
        texture.map(|t| (t.width, t.height))
    };
    let sections: Vec<u8> = model
        .draws
        .iter()
        .filter_map(|draw| {
            let slot = draw.texture?;
            let surface = model.textures[slot].as_ref()?;
            if surface.label != "sea.blob" {
                return None;
            }
            assert_eq!((surface.width, surface.height), (128, 64));
            assert_eq!(size(model.pad_masks[slot].as_ref()), Some((64, 64)));
            assert_eq!(size(model.wave_maps[slot].as_ref()), Some((64, 64)));
            for &i in &model.indices[draw.range.start as usize..draw.range.end as usize] {
                let vertex = &lowered.vertices[i as usize];
                let entry = (vertex.slots >> slots::MATERIAL_SHIFT) as usize;
                let entry = oag_mesh_render::mesh_render::encode::row(&model.materials[entry - 1]);
                assert_eq!(entry.program, [Program::Water.lane(), vex_sea::SEA_KIND]);
                assert!((entry.tint[0] - floor).abs() < 1e-3, "{}", entry.tint[0]);
                assert_eq!(vertex.glow, 4.0 / 255.0);
            }
            governing[draw.node? as usize]
        })
        .collect();
    assert_eq!(sections.len(), vex_sea::draws(model));
    sections
}

/// Vineta K's `sea_Shape` (section 58, 14 batches) and `sea_1Shape` (section 59, 10) are drawn
/// and placed by their sections: the visibility row of section 6 names 58, the grid's row 59.
fn check_open_sea(loaded: &oag_raceplay::Loaded, image: &str, track: &str) {
    let path = oag_testdata::image(image).expect("loaded above");
    let mut archives = oag_pure::open(&path.display().to_string()).expect("opening Pure");
    let blob = archives.read_name(track).expect("the circuit");
    let model = &loaded.track_model;

    let sections = open_sea_sections(model, &blob, -49.574_318);
    assert_eq!(sections.iter().filter(|&&s| s == 58).count(), 14);
    assert_eq!(sections.iter().filter(|&&s| s == 59).count(), 10);
    assert_eq!(sections.len(), 24);

    let nodes = oag_vex::vex::nodes(&blob).expect("the node tree");
    let pvs = oag_vex::pvs::TrackPvs::from_nodes(&blob, &nodes).expect("the sections");
    assert!(pvs.visible_from(6) & (1 << 58) != 0);
    assert!(pvs.visible_from(0) & (1 << 59) != 0);

    // Appended after the bounds, which set the camera's far plane: the sea reaches past them.
    let reach = model.centre[0] - model.radius;
    assert!(model.vertices.iter().any(|v| v.position[0] < reach - 100.0));
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains("open sea, 24 draw(s)")),
        "the loader says so"
    );

    // Blue Ridge's lake is the same node class with one batch; its floor is its own box.
    let lake = r"Data\Environments\07_Blue_Ridge\track.vex";
    let blob = archives.read_name(lake).expect("Blue Ridge");
    let model = oag_mesh::mesh::build_with_textures(lake, &blob, None).expect("the model");
    assert_eq!(open_sea_sections(&model, &blob, 3.533_293), [2]);
}

/// Whether the model's draws' cull bits are honoured, and how many solid draws carry one on the
/// open sea and elsewhere.
fn culling(model: &Model) -> (bool, usize, usize) {
    let sea = model
        .textures
        .iter()
        .position(|t| t.as_ref().is_some_and(|t| t.label == "sea.blob"));
    let culled = model
        .draws
        .iter()
        .chain(&model.alpha_tested_draws)
        .filter(|draw| draw.culled);
    let (on_sea, elsewhere): (Vec<_>, Vec<_>) = culled.partition(|draw| draw.texture == sea);
    (model.per_batch_cull, on_sea.len(), elsewhere.len())
}

/// The glow entry of every vertex the open sea draws, as `(program, tint, rate)`.
fn sea_vertex_entries(model: &Model) -> Vec<([f32; 2], [f32; 3], f32)> {
    let sea = model
        .textures
        .iter()
        .position(|t| t.as_ref().is_some_and(|t| t.label == "sea.blob"))
        .expect("the circuit has an open sea");
    let mut vertices: Vec<u32> = model
        .draws
        .iter()
        .filter(|draw| draw.texture == Some(sea))
        .flat_map(|draw| &model.indices[draw.range.start as usize..draw.range.end as usize])
        .copied()
        .collect();
    vertices.sort_unstable();
    vertices.dedup();
    vertices
        .into_iter()
        .map(|i| {
            let entry = model.vertices[i as usize].slots >> slots::MATERIAL_SHIFT;
            let entry =
                oag_mesh_render::mesh_render::encode::row(&model.materials[entry as usize - 1]);
            (entry.program, entry.tint, entry.rate)
        })
        .collect()
}

/// `enhanced` draws the open sea as its own water; `original` keeps the four passes and `off`
/// the one held layer. Returns the open sea's vertex count.
fn check_sea_routing(
    image: &str,
    class: &str,
    track: &str,
    enhanced: &oag_raceplay::Loaded,
    original: &oag_raceplay::Loaded,
) -> usize {
    let off = load(image, class, track, Water::Off).expect("loaded above");
    let enhanced = sea_vertex_entries(&enhanced.track_model);
    assert!(
        enhanced.iter().all(|(program, _, rate)| {
            // The sea's own fog flag, which no sheet carries.
            *program == [Program::Water.lane(), vex_water::ENHANCED_KIND] && *rate == 1.0
        }),
        "{track}: enhanced draws the open sea as enhanced water, got {:?}",
        enhanced.first()
    );
    for (law, model, held) in [
        ("original", &original.track_model, 0.0),
        ("off", &off.track_model, 1.0),
    ] {
        let sea = sea_vertex_entries(model);
        assert_eq!(sea.len(), enhanced.len(), "{track}: {law}");
        assert!(
            sea.iter().all(|(program, tint, _)| {
                *program == [Program::Water.lane(), vex_sea::SEA_KIND] && tint[1] == held
            }),
            "{track}: {law} keeps the original's sea"
        );
    }
    enhanced.len()
}

const PULSE: &str = "pulse-psp-eu.chd";
const PURE: &str = "pure-psp-eu.chd";

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn moa_therma_s_sea_is_drawn_enhanced() {
    let _ = check(
        PULSE,
        "VENOM",
        "03_Track",
        r"Data\Environments\03_Track\track.vex",
        7210,
    );
}

/// The PS2 pressing embeds no texture names: the names resolve through its texture set, and the
/// sea is found by them there too (fewer batches, the PS2 build splits the mesh differently).
#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn the_ps2_pressing_draws_moa_therma_s_sea_enhanced() {
    let _ = check(
        "pulse-ps2-eu.chd",
        "VENOM",
        "03_Track",
        r"Data\Environments\03_Track\track.vex",
        4775,
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn moa_therma_reversed_draws_the_same_sea() {
    let _ = check(
        PULSE,
        "VENOM",
        "03_Track",
        r"Data\Environments\03_Track\track_reversed.vex",
        7210,
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_06_track_sea_is_drawn_enhanced() {
    let _ = check(
        PULSE,
        "VENOM",
        "06_Track",
        r"Data\Environments\06_Track\track.vex",
        1788,
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn fort_gale_s_sea_is_drawn_enhanced() {
    let _ = check(
        PULSE,
        "VENOM",
        "14_Track",
        r"Data\Environments\14_Track\track.vex",
        468,
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_16_track_river_is_drawn_enhanced() {
    let _ = check(
        PULSE,
        "VENOM",
        "16_Track",
        r"Data\Environments\16_Track\track.vex",
        75,
    );
}

/// The PS2 river's texture carries an alpha and its batch is blended, where the PSP's is opaque:
/// enhanced water takes it all the same (`docs/rendering/water.md`, "Enhanced").
#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn the_ps2_pressing_draws_the_16_track_river_enhanced() {
    let _ = check(
        "pulse-ps2-eu.chd",
        "VENOM",
        "16_Track",
        r"Data\Environments\16_Track\track.vex",
        77,
    );
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn vineta_k_s_two_seas_are_drawn_enhanced_and_its_open_sea_in_any_case() {
    let track = r"Data\Environments\01_Vineta_K\track.vex";
    // The listed sheets and the open sea.
    if let Some(original) = check(PURE, "VECTOR", "01_Vineta_K", track, 5795 + VINETA_SEA) {
        check_open_sea(&original, PURE, track);
        assert_eq!(
            culling(&original.track_model),
            (true, 24, 0),
            "the sea alone is culled from below: the circuit's own draws stay two-sided"
        );
        let enhanced = load(PURE, "VECTOR", track, Water::Enhanced).expect("loaded above");
        assert!(
            !culling(&enhanced.track_model).0,
            "enhanced keeps the sea two-sided for its own look from below"
        );
        let sea = check_sea_routing(PURE, "VECTOR", track, &enhanced, &original);
        assert_eq!(
            sea, VINETA_SEA,
            "the sheets are the other 5795, as they were"
        );
        check_glint(&enhanced.track_model, 2);
        let fogged_as_sea =
            oag_mesh_render::mesh_render::encode::rows(&enhanced.track_model.materials)
                .into_iter()
                .filter(|e| {
                    e.program == [Program::Water.lane(), vex_water::ENHANCED_KIND] && e.rate == 1.0
                });
        assert_eq!(
            fogged_as_sea.count(),
            1,
            "the sheets keep the circuit's fog"
        );
    }
}

/// Blue Ridge lists no sheet: only its lake, the open sea, is water.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn blue_ridge_s_lake_is_drawn_enhanced() {
    let track = r"Data\Environments\07_Blue_Ridge\track.vex";
    assert!(oag_pure::TITLE.water.textures_of(track).is_none());
    if let Some(original) = check(PURE, "VECTOR", "07_Blue_Ridge", track, BLUE_RIDGE_SEA) {
        let enhanced = load(PURE, "VECTOR", track, Water::Enhanced).expect("loaded above");
        let sea = check_sea_routing(PURE, "VECTOR", track, &enhanced, &original);
        assert_eq!(sea, BLUE_RIDGE_SEA);
        check_glint(&enhanced.track_model, 0);
        assert!(
            !culling(&original.track_model).0,
            "the original draws Blue Ridge's lake two-sided"
        );
    }
}

/// The open sea's vertices on the two circuits that have one.
const VINETA_SEA: usize = 6910;
const BLUE_RIDGE_SEA: usize = 185;

/// A circuit the title lists no sea for draws as it did, whatever the law.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_circuit_with_no_listed_sea_is_untouched() {
    let track = r"Data\Environments\02_Track\track.vex";
    assert!(oag_pulse::TITLE.water.textures_of(track).is_none());
    let Some(loaded) = load(PULSE, "VENOM", track, Water::Enhanced) else {
        return;
    };
    assert_eq!(tagged(&loaded.track_model), (0, 0));
    assert!(!vex_water::is_tagged(&loaded.track_model));
}

/// The draws of each of `model`'s three lists, as the file names of their textures.
fn drawn(model: &Model) -> [Vec<String>; 3] {
    [
        &model.draws,
        &model.alpha_tested_draws,
        &model.transparent_draws,
    ]
    .map(|list| {
        let mut labels: Vec<String> = list
            .iter()
            .map(|d| stem(d.texture.and_then(|t| model.textures[t].as_ref())))
            .collect();
        labels.sort();
        labels
    })
}

fn stem(texture: Option<&std::sync::Arc<oag_mesh::mesh::ModelTexture>>) -> String {
    let label = texture.map_or("", |t| t.label.as_str());
    let file = label.rsplit(['\\', '/']).next().unwrap_or(label);
    file.split('.').next().unwrap_or(file).to_ascii_lowercase()
}

/// `enhanced` builds falls on the circuit's listed textures alone: `original` and `off` build
/// none and keep every draw, and what leaves the model under `enhanced` binds a listed name.
/// `jets` says whether the circuit's falls are pipes' or walls' and seas'.
fn check_falls(image: &str, class: &str, track: &str, title: &oag_title::Title, jets: bool) {
    let names: Vec<String> = title
        .water
        .falls_of(track)
        .expect("the circuit lists its falls")
        .iter()
        .map(|n| n.to_ascii_lowercase())
        .collect();
    let Some(original) = load(image, class, track, Water::Original) else {
        return;
    };
    let off = load(image, class, track, Water::Off).expect("loaded above");
    let enhanced = load(image, class, track, Water::Enhanced).expect("loaded above");
    for (law, loaded) in [("original", &original), ("off", &off)] {
        assert!(loaded.view.scenery_fx.falls.is_none(), "{track}: {law}");
        assert_eq!(
            drawn(&loaded.track_model),
            drawn(&original.track_model),
            "{track}: {law} keeps every draw"
        );
    }
    let falls = enhanced
        .view
        .scenery_fx
        .falls
        .as_deref()
        .expect("the circuit's falls are taken");
    // A sheet the pass lays over the circuit's own draw takes its place after it in the
    // blended list, which both scenery sorts draw in, from any camera.
    let model = &enhanced.track_model;
    for eye in [[0.0, 0.0, 0.0], [330.0, 30.0, 140.0], [-500.0, 90.0, 600.0]] {
        let view = BlendedView {
            eye,
            depth_plane: [0.0, 0.0, -1.0, eye[2]],
        };
        let order = model
            .blended_sorted(view)
            .expect("the circuit's list has depth");
        for &under in &falls.lies_over {
            let draw = &model.transparent_draws[under];
            let bound = draw.texture.and_then(|slot| model.textures[slot].as_ref());
            assert!(names.contains(&stem(bound)), "{track}: {under} is a fall");
            let drawn = order.order.iter().position(|&i| i as usize == under);
            let over = order.position_of(draw_key(view, draw.layer, draw.depth_point));
            assert!(drawn.is_some_and(|drawn| drawn < over), "{track}: {under}");
        }
    }
    for sheet in &falls.sheets {
        let name = stem(Some(&sheet.texture));
        assert!(names.contains(&name), "{track}: a sheet of {name}");
    }
    for (before, after) in drawn(&original.track_model)
        .into_iter()
        .zip(drawn(&enhanced.track_model))
    {
        let mut left = after;
        for label in before {
            match left.iter().position(|l| *l == label) {
                Some(at) => {
                    left.swap_remove(at);
                }
                None => assert!(names.contains(&label), "{track}: {label} left the model"),
            }
        }
        assert!(left.is_empty(), "{track}: draws appeared: {left:?}");
    }
    let tubes = falls
        .vertices
        .iter()
        .any(|v| v.kind == oag_mesh::mesh::vex_falls::pipe::TUBE);
    assert_eq!(tubes, jets, "{track}: jets");
    assert!(falls.vertices.iter().all(|v| {
        v.position
            .iter()
            .chain(&v.normal)
            .chain(&v.frame)
            .chain(&v.span)
            .all(|x| x.is_finite())
    }));
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn fort_gale_s_falls_are_built_under_enhanced_alone() {
    let track = r"Data\Environments\14_Track\track.vex";
    check_falls(PULSE, "VENOM", track, oag_pulse::TITLE, false);
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn the_ps2_pressing_builds_fort_gale_s_falls() {
    let track = r"Data\Environments\14_Track\track.vex";
    check_falls("pulse-ps2-eu.chd", "VENOM", track, oag_pulse::TITLE, false);
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn blue_ridge_s_pipes_are_built_as_jets() {
    let track = r"Data\Environments\07_Blue_Ridge\track.vex";
    check_falls(PURE, "VECTOR", track, oag_pure::TITLE, true);
}

/// What each listed surface's authored texture-offset track makes of its waves: the world
/// velocity (`x`, `z`, units a second) per circuit and texture, `None` where the surface has no
/// steady track (`docs/rendering/water.md`, "Enhanced: the water flows"). A river runs one way
/// whichever way the circuit is raced, so the reversed file must give the same numbers.
const FLOWS: &[(&str, &str, &str, Option<[f32; 2]>)] = &[
    (PULSE, "03_Track", "NewSeaTest", Some([15.94, 0.0])),
    (PULSE, "06_Track", "sea", Some([-5.05, 5.05])),
    (PULSE, "14_Track", "NewSeaTest", None),
    (PULSE, "16_Track", "water", Some([-11.79, -23.14])),
    (
        "pulse-ps2-eu.chd",
        "03_Track",
        "NewSeaTest",
        Some([-15.21, 0.0]),
    ),
    ("pulse-ps2-eu.chd", "06_Track", "sea", Some([-5.05, 5.05])),
    ("pulse-ps2-eu.chd", "14_Track", "NewSeaTest", None),
    (
        "pulse-ps2-eu.chd",
        "16_Track",
        "water",
        Some([-11.79, -23.14]),
    ),
    (PURE, "01_Vineta_K", "AAdc_Water", None),
    (PURE, "01_Vineta_K", "AAdc_WaterDark", None),
];

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd, pulse-ps2-eu.chd and pure-psp-eu.chd"]
fn the_waves_of_every_listed_surface_flow_as_its_authored_offset_does() {
    let mut velocities = Vec::new();
    for &(image, dir, texture, expected) in FLOWS {
        let class = if image == PURE { "VECTOR" } else { "VENOM" };
        for file in ["track.vex", "track_reversed.vex"] {
            let track = format!(r"Data\Environments\{dir}\{file}");
            let Some(loaded) = oag_testdata::image(image).and_then(|path| {
                oag_raceplay::load(&oag_raceplay::Options {
                    source: path.display().to_string(),
                    class: class.to_string(),
                    mode: oag_race::Mode::TimeTrial,
                    track: Some(track.clone()),
                    seed: Some(1),
                    water: Water::Enhanced,
                    no_effects: true,
                    ..oag_raceplay::Options::default()
                })
                .ok()
            }) else {
                continue;
            };
            let m = &loaded.track_model;
            let slot = m
                .textures
                .iter()
                .position(|t| t.as_ref().is_some_and(|t| t.label.starts_with(texture)))
                .unwrap_or_else(|| panic!("{dir}/{file}: no {texture}"));
            let ranges: Vec<_> = m
                .draws
                .iter()
                .filter(|d| d.texture == Some(slot))
                .map(|d| d.range.clone())
                .collect();
            let (flow, _) = vex_water::flow_of(m, &ranges);
            // What the draw's own glow entry holds: the first tap's scroll is the sea's drift
            // less the scale times the flow.
            let entry = m.vertices[m.indices[ranges[0].start as usize] as usize].slots
                >> slots::MATERIAL_SHIFT;
            let tap = oag_mesh_render::mesh_render::encode::row(&m.materials[entry as usize]);
            let [sea, _] = oag_mesh::mesh::rcs::Tap::sea();
            let k = 1.0 / vex_water::WAVE_SIZE;
            let drift = [sea.scroll[0] - k * flow[0], sea.scroll[1] - k * flow[1]];
            assert!(
                (tap.tint[2] - drift[0]).abs() < 1.0e-6 && (tap.offset - drift[1]).abs() < 1.0e-6,
                "{image} {dir}/{file}: the laid scroll is the drift less the flow"
            );
            match expected {
                None => assert_eq!(flow, [0.0, 0.0], "{image} {dir}/{file} {texture}"),
                Some(want) => assert!(
                    (flow[0] - want[0]).abs() < 0.05 && (flow[1] - want[1]).abs() < 0.05,
                    "{image} {dir}/{file} {texture}: {flow:?} against {want:?}"
                ),
            }
            velocities.push((image, dir, texture, file, flow));
        }
    }
    for (image, dir, texture, file, flow) in &velocities {
        if *file == "track_reversed.vex" {
            let forward = velocities
                .iter()
                .find(|v| (v.0, v.1, v.2, v.3) == (*image, *dir, *texture, "track.vex"));
            assert_eq!(forward.map(|v| v.4), Some(*flow), "{dir} {texture}");
        }
    }
}

/// A mirror is planned only for a view that shows water (`docs/rendering/water.md`, "The
/// mirror is drawn only where water shows"): an eye over Fort Gale's sea looking down sees it,
/// the same eye looking straight up does not, and Talon's Junction, with no water, has neither
/// a mirror nor any water to see.
#[test]
#[ignore = "needs pulse-psp-eu.chd"]
fn the_mirror_is_drawn_only_where_the_view_shows_water() {
    let enhanced = |track| load("pulse-psp-eu.chd", "Venom", track, Water::Enhanced);
    let Some(fort_gale) = enhanced(r"Data\Environments\14_Track\track.vex") else {
        return;
    };
    let model = &fort_gale.track_model;
    let water = WaterBounds::of(model);
    let entry = |v: &oag_mesh::mesh::GpuVertex| v.slots >> slots::MATERIAL_SHIFT;
    let sheet = model
        .vertices
        .iter()
        .find(|v| entry(v) != 0 && v.tangent != 0)
        .expect("a water vertex");
    let eye = Vec3::from_array(sheet.position) + Vec3::Y * 2000.0;
    let view = |forward, up| {
        let projection = camera::perspective(core::f32::consts::FRAC_PI_2, 1.0, 1.0, 5000.0);
        projection * camera::look_at(eye, eye + forward, up)
    };
    let seen = |matrix| {
        let frustum = Frustum::from_view_projection(matrix);
        water.in_view(model, None, None, None, Some(&frustum), matrix)
    };
    assert!(fort_gale.behind_glass.mirror.is_some());
    assert!(
        seen(view(Vec3::NEG_Y, Vec3::X)),
        "over the sea, looking down"
    );
    assert!(!seen(view(Vec3::Y, Vec3::X)), "the same place, looking up");

    let talons = enhanced(r"Data\Environments\02_Track\track.vex").expect("the disc");
    assert!(talons.behind_glass.mirror.is_none(), "no water, no mirror");
    let dry = WaterBounds::of(&talons.track_model);
    let matrix = view(Vec3::NEG_Y, Vec3::X);
    let frustum = Frustum::from_view_projection(matrix);
    assert!(!dry.in_view(
        &talons.track_model,
        None,
        None,
        None,
        Some(&frustum),
        matrix
    ));
}
