//! Wipeout HD's vertex-side texture scroll, from the material record to a pixel.
//!
//! **`#[ignore]`d and never run in CI.** It needs a decrypted PS3 disc image.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-mesh --run-ignored all \
//!     -E 'test(/^hd_vertex_scroll_ground_truth::/)'
//! ```
//!
//! The law is on `docs/formats/rcsmaterial.md`, "HD's vertex programs scroll
//! the texture coordinate". The reach below is pinned per circuit so a change
//! that switched on a family nobody read, or dropped the wiring, moves a number.

use crate::archive_cache;
use crate::psp2_two_taps_frames::{changed, surface_alone};
use oag_mesh_render::mesh_render::encode::Program;

use std::path::{Path, PathBuf};

use oag_mesh::mesh::material::{AddKind, Glow, GlowSource, GlowWeight, Surface};
use oag_mesh::mesh::{self, AnimTrack, slots};

const PS3_IMAGE: &str = "hdfury-ps3-eu-dec.iso";

fn image() -> Option<PathBuf> {
    oag_testdata::image(PS3_IMAGE)
}

fn build(image: &Path, archive: &str, circuit: &str) -> Option<(mesh::Model, mesh::rcs::Report)> {
    let path = format!("/data/environments/{circuit}/track.vex");
    for a in [archive, "DATA02.PSARC"] {
        let spec = format!("{}:PS3_GAME/USRDIR/{a}", image.display());
        let Some(data) = archive_cache::read(&spec, &path) else {
            continue;
        };
        let geometry = mesh::rcs::sibling_geometry(&spec, &path, &data)?;
        let (model, report) = mesh::rcs::build_scene(
            &path,
            &data,
            &geometry,
            &mut |name| archive_cache::read(&spec, name),
            oag_display::scene_store::SceneStore::default(),
        )
        .expect("the scene builds");
        return Some((model, report));
    }
    None
}

/// One test per circuit, so the matrix is the test axis rather than a loop in
/// one test: `(name, archive, circuit directory, materials scrolled by an
/// authored rate, the start beam's slots)`.
macro_rules! reach {
    ($($name:ident: $archive:literal, $circuit:literal, $expected:literal, $beams:expr;)*) => {$(
        #[test]
        #[ignore = "needs a decrypted PS3 disc image in data/images"]
        fn $name() {
            let Some(image) = image() else { return };
            reaches(&image, $archive, $circuit, $expected, &$beams);
        }
    )*};
}

reach! {
    tech_de_ra_scrolls_five: "DATA00.PSARC", "tech_de_ra", 5, [440];
    amphiseum_scrolls_fifteen: "DATA00.PSARC", "amphiseum", 15, [612];
    modesto_heights_scrolls_seven: "DATA00.PSARC", "modesto_heights", 7, [820];
    talons_junction_scrolls_two: "DATA00.PSARC", "talons_junction", 2, [416];
    vineta_k_scrolls_seven: "DATA00.PSARC", "01_vineta_k", 7, [779];
    track_02_scrolls_one: "DATA00.PSARC", "02_track", 1, [512];
    track_03_scrolls_ten: "DATA00.PSARC", "03_track", 10, [619];
    chenghou_scrolls_two: "DATA00.PSARC", "04_chenghou_project", 2, [604];
    ubermall_scrolls_eleven: "DATA00.PSARC", "05_ubermall", 11, [651];
    sebenco_scrolls_one: "DATA00.PSARC", "10_sebenco_climb", 1, [431];
    sol_2_scrolls_one: "DATA00.PSARC", "12_sol_2", 1, [438];
    anulpha_pass_scrolls_seventeen: "DATA00.PSARC", "15_anulpha_pass", 17, [551, 559, 561];
    zone_1_scrolls_only_the_beam: "DATA00.PSARC", "zone_1", 0, [15];
    zone_2_scrolls_only_the_beam: "DATA00.PSARC", "zone_2", 0, [26];
    zone_3_scrolls_only_the_beam: "DATA00.PSARC", "zone_3", 0, [30];
    zone_4_scrolls_only_the_beam: "DATA00.PSARC", "zone_4", 0, [19];
}

fn reaches(image: &Path, archive: &str, circuit: &str, expected: usize, beams: &[usize]) {
    let (model, report) =
        build(image, archive, circuit).unwrap_or_else(|| panic!("{circuit} builds"));
    assert_eq!(
        report.vertex_scrolls, expected,
        "{circuit}: materials scrolled"
    );
    plasma_ribbons(&model, &report, circuit);
    laser_rail_caps(&model, &report, circuit);
    crowds(&model, &report, circuit);
    start_beams(&model, &report, circuit, beams);
    // The beam's own track is `start_beams`'s claim; the authored-rate ones are counted here.
    let beam_vertices: std::collections::HashSet<usize> = beams
        .iter()
        .flat_map(|&slot| slot_vertices(&model, slot))
        .collect();
    let scrolls: Vec<[f32; 2]> = model
        .anim_tracks
        .iter()
        .filter_map(|t| match t {
            AnimTrack::Scroll(r) => Some(*r),
            _ => None,
        })
        .collect();
    let driven = model
        .vertices
        .iter()
        .enumerate()
        .filter(|(i, v)| !beam_vertices.contains(i) && scrolled(&model, v.anim).is_some())
        .count();
    assert_eq!(driven > 0, expected > 0, "{circuit}: vertices driven");
    match circuit {
        // `basic_uv_scroll`'s authored `USpeed`.
        "tech_de_ra" => assert!(scrolls.contains(&[0.45, 0.0]), "{scrolls:?}"),
        // `hologram`'s authored `Speed`.
        "amphiseum" => assert!(scrolls.contains(&[0.5, 0.0]), "{scrolls:?}"),
        // `dc_hologramsigns` scrolls `u` by its rate and `dc_hologramstars` takes it from `v`
        // (`docs/rendering/shader-census.md`, "One program under two file names").
        "03_track" => assert!(
            scrolls.iter().any(|r| r[0] == 0.1547 && r[1] == 0.0)
                && scrolls.iter().any(|r| r[0] == 0.0 && r[1] < 0.0),
            "{scrolls:?}"
        ),
        _ => {}
    }
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_vertex_scroll_moves_pixels_and_the_clock_decides_where() {
    let Some(image) = image() else { return };
    let shot = |model: &mesh::Model, seconds: f32| {
        oag_mesh_render::mesh_render::capture_pixels_from(
            model,
            320,
            240,
            0.0,
            0.3,
            oag_mesh_render::mesh_render::Anisotropy::default(),
            seconds,
        )
        .expect("the offscreen capture runs")
    };
    let differing = |a: &[u8], b: &[u8]| {
        a.as_chunks::<4>()
            .0
            .iter()
            .zip(b.as_chunks::<4>().0)
            .filter(|(x, y)| x != y)
            .count()
    };
    let mut attributed = 0usize;
    for circuit in ["tech_de_ra", "amphiseum", "15_anulpha_pass"] {
        let (model, _) = build(&image, "DATA00.PSARC", circuit).expect("builds");
        let mut still = model.clone();
        for v in &mut still.vertices {
            if matches!(
                model.anim_tracks.get((v.anim as usize).wrapping_sub(1)),
                Some(AnimTrack::Scroll(_))
            ) {
                v.anim = 0;
            }
        }
        let on = shot(&model, 0.6);
        let off = shot(&still, 0.6);
        let contributed = differing(&on, &off);
        println!("{circuit}: the scroll paints {contributed} pixels at 0.6 s");
        attributed += contributed;
        // At clock 0 an offset of zero is the identity: nothing differs.
        assert_eq!(
            differing(&shot(&model, 0.0), &shot(&still, 0.0)),
            0,
            "{circuit}: the scroll shows at clock 0"
        );
    }
    assert!(attributed > 0, "the scroll changed no pixel on any circuit");
}

/// The crowd (`nr_crowd_bustle`): every slot binds the program, its noise third, and an entry
/// of the material's own noise scale and strength with the vertex block's literal rate
/// (`docs/formats/rcsmaterial.md`, "The crowd").
fn crowds(model: &mesh::Model, report: &mesh::rcs::Report, circuit: &str) {
    // Slots per circuit and the `(k, s)` pairs they author, rate 0.05 on all of them.
    let (slots, pairs): (usize, &[[f32; 2]]) = match circuit {
        "tech_de_ra" => (3, &[]),
        "amphiseum" => (3, &[[0.1, 0.007], [0.07, 0.01]]),
        "modesto_heights" => (6, &[]),
        "talons_junction" => (2, &[]),
        "01_vineta_k" => (3, &[]),
        "02_track" => (2, &[]),
        "03_track" => (5, &[]),
        "04_chenghou_project" => (3, &[]),
        "10_sebenco_climb" => (2, &[]),
        "15_anulpha_pass" => (4, &[[0.04, 0.02], [0.1, 0.005]]),
        _ => (0, &[]),
    };
    assert_eq!(
        (report.crowd_bustle_bound, report.crowd_bustle_unread),
        (slots, 0),
        "{circuit}: crowd slots"
    );
    let entries: Vec<_> = oag_mesh_render::mesh_render::encode::rows(&model.materials)
        .into_iter()
        .enumerate()
        .filter(|(_, e)| e.program[0] == Program::CrowdBustle.lane())
        .collect();
    assert_eq!(entries.is_empty(), slots == 0, "{circuit}: crowd entries");
    for (_, e) in &entries {
        assert_eq!((e.scale, e.rate), (0.05, 0.0), "{circuit}: the clock rate");
    }
    let mut read: Vec<[f32; 2]> = entries
        .iter()
        .map(|(_, e)| [e.offset, e.program[1]])
        .collect();
    read.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
    if !pairs.is_empty() {
        let mut want = pairs.to_vec();
        want.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
        assert_eq!(read, want, "{circuit}: noise scale and strength");
    }
    // Every drawn slot on a crowd entry has its noise bound third, 64 texels square.
    let mut bound = std::collections::BTreeSet::new();
    for draw in model
        .draws
        .iter()
        .chain(&model.alpha_tested_draws)
        .chain(&model.transparent_draws)
    {
        let on_crowd = model.indices[draw.range.start as usize..draw.range.end as usize]
            .iter()
            .any(|&i| {
                let row = slots::material_index(model.vertices[i as usize].slots);
                entries.iter().any(|(n, _)| row as usize == n + 1)
            });
        if on_crowd {
            let slot = draw.texture.expect("a crowd draw is textured");
            let noise = model.pad_masks[slot].as_ref().expect("the noise is bound");
            assert_eq!((noise.width, noise.height), (64, 64), "{circuit}: {slot}");
            bound.insert(slot);
        }
    }
    assert_eq!(bound.len(), slots, "{circuit}: crowd slots drawn");
}

/// The rate of the scroll track `anim` names, if it names one.
fn scrolled(model: &mesh::Model, anim: u32) -> Option<[f32; 2]> {
    match model.anim_tracks.get((anim as usize).wrapping_sub(1))? {
        AnimTrack::Scroll(rate) => Some(*rate),
        _ => None,
    }
}

/// The vertices of every draw on material slot `slot`.
fn slot_vertices(model: &mesh::Model, slot: usize) -> Vec<usize> {
    model
        .draws
        .iter()
        .chain(&model.transparent_draws)
        .filter(|d| d.texture == Some(slot))
        .flat_map(|d| &model.indices[d.range.start as usize..d.range.end as usize])
        .map(|&i| i as usize)
        .collect()
}

/// `cf_startbeam_glow`: its vertex block adds `time` to `v`, so every slot of it scrolls one
/// texture unit a second in `v` (`docs/formats/rcsmaterial.md`, "The start beam").
fn start_beams(model: &mesh::Model, report: &mesh::rcs::Report, circuit: &str, beams: &[usize]) {
    assert_eq!(
        (report.start_beams, report.start_beams_unread),
        (beams.len(), 0),
        "{circuit}: start beams"
    );
    for &slot in beams {
        let vertices = slot_vertices(model, slot);
        assert!(!vertices.is_empty(), "{circuit}: slot {slot} draws");
        for i in vertices {
            assert_eq!(
                scrolled(model, model.vertices[i].anim),
                Some([0.0, 1.0]),
                "{circuit}: slot {slot} vertex {i}"
            );
        }
        assert!(
            !model.material_flip_v.get(slot).copied().unwrap_or(false),
            "{circuit}: slot {slot}'s `v` is not flipped, so the sign is the block's own"
        );
    }
}

/// The Anulpha tower's ribbons: slots 552 and 583 run `cf_plasma_glow2`, whose literals ride one
/// glow-table entry (`docs/formats/rcsmaterial.md`, "The Anulpha tower's ribbons"). No other
/// circuit draws the shader.
fn plasma_ribbons(model: &mesh::Model, report: &mesh::rcs::Report, circuit: &str) {
    let expected = if circuit == "15_anulpha_pass" { 2 } else { 0 };
    assert_eq!(
        (report.plasma_ribbon_bound, report.plasma_ribbon_unread),
        (expected, 0),
        "{circuit}: plasma ribbons"
    );
    let entries: Vec<_> = oag_mesh_render::mesh_render::encode::rows(&model.materials)
        .into_iter()
        .enumerate()
        .filter(|(_, e)| e.program[0] == Program::PlasmaRibbon.lane())
        .collect();
    assert_eq!(
        entries.len(),
        usize::from(expected > 0),
        "{circuit}: entries"
    );
    let Some(&(index, entry)) = entries.first() else {
        return;
    };
    assert_eq!(
        (entry.offset, entry.scale, entry.program[1], entry.rate),
        (0.3, -1.0, 0.75, 0.0),
        "noise scale, scroll rate, view gate"
    );
    assert_eq!(entry.tint, [0.059_631_348, 0.184_326_17, 0.409_912_1]);
    for slot in [552, 583] {
        let named = model.draws.iter().chain(&model.transparent_draws).any(|d| {
            d.texture == Some(slot)
                && model.indices[d.range.start as usize..d.range.end as usize]
                    .iter()
                    .any(|&i| {
                        slots::material_index(model.vertices[i as usize].slots) as usize
                            == index + 1
                    })
        });
        assert!(named, "slot {slot} draws on the ribbon entry");
        // The ribbons scroll in their own fragment program: a track would move them twice.
        for i in slot_vertices(model, slot) {
            assert_eq!(scrolled(model, model.vertices[i].anim), None, "slot {slot}");
        }
    }
}

/// The laser-rail caps: `cf_laserrail_cap`'s glow scrolls `v` of the second UV set by `time`
/// (`docs/formats/rcsmaterial.md`, "The laser-rail caps"). Sebenco Climb and Sol 2 draw the
/// shader, and Chenghou's `jd_landinglights` compiles the same programs.
fn laser_rail_caps(model: &mesh::Model, report: &mesh::rcs::Report, circuit: &str) {
    let slots: &[u32] = match circuit {
        "04_chenghou_project" => &[473, 493],
        "10_sebenco_climb" => &[84, 323],
        "12_sol_2" => &[23, 31, 65, 132, 178, 200, 202, 246, 283, 300, 306, 343],
        _ => &[],
    };
    assert_eq!(
        (report.cap_scroll_bound, report.cap_scroll_unread),
        (slots.len(), 0),
        "{circuit}: laser-rail caps"
    );
    let entries: Vec<_> = oag_mesh_render::mesh_render::encode::rows(&model.materials)
        .into_iter()
        .enumerate()
        // The signs' entries share the mode, weighed by `VertexColour1` instead.
        .filter(|(i, e)| {
            e.program[0] == Program::CapScroll.lane()
                && matches!(
                    model.materials[*i].surface,
                    Surface::CapScroll {
                        weight: GlowWeight::DiffuseAlpha,
                        ..
                    }
                )
        })
        .collect();
    assert_eq!(
        entries.len(),
        usize::from(!slots.is_empty()),
        "{circuit}: entries"
    );
    let Some(&(index, entry)) = entries.first() else {
        return;
    };
    assert_eq!((entry.scale, entry.rate), (1.0, 0.0), "the vertex rate");
    for &slot in slots {
        let draws = model
            .draws
            .iter()
            .chain(&model.transparent_draws)
            .chain(&model.alpha_tested_draws)
            .filter(|d| d.texture == Some(slot as usize));
        let vertices: Vec<_> = draws
            .flat_map(|d| &model.indices[d.range.start as usize..d.range.end as usize])
            .map(|&i| model.vertices[i as usize])
            .collect();
        assert!(!vertices.is_empty(), "slot {slot} draws");
        assert!(
            vertices
                .iter()
                .all(|v| { slots::material_index(v.slots) as usize == index + 1 }),
            "slot {slot} draws on the cap entry"
        );
        // The glow reads the second UV set, not the first.
        assert!(
            vertices
                .iter()
                .any(|v| v.texcoord2 != [0.0; 2] && v.texcoord2 != v.texcoord),
            "slot {slot} carries its second set"
        );
        assert!(
            model
                .pad_masks
                .get(slot as usize)
                .is_some_and(Option::is_some),
            "slot {slot} has the glow on the third binding"
        );
    }
}

/// `cf_chenghou_sign`: its vertex block adds `time * 0.2` to `v`
/// (`docs/formats/rcsmaterial.md`, "The signs").
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn chenghous_one_pair_sign_scrolls_a_fifth_a_second_in_v() {
    let Some(image) = image() else { return };
    let Some((model, report)) = build(&image, "DATA02.PSARC", "04_chenghou_project") else {
        return;
    };
    assert_eq!(report.pair_signs_unread, 0, "{}", report.describe());
    let vertices = slot_vertices(&model, 488);
    assert!(!vertices.is_empty());
    for i in vertices {
        assert_eq!(
            scrolled(&model, model.vertices[i].anim),
            Some([0.0, 0.2]),
            "vertex {i}"
        );
        // Cyan `VertexColour1`, marked as a factor on the picture.
        let vertex = model.vertices[i];
        assert!(
            vertex.sun_mask < -0.5 && vertex.colour[0] == 0.0,
            "vertex {i}"
        );
    }
}

/// The two-pair signs: the second picture moves on the first pair at `+0.2` a second in `v`,
/// weighed by `VertexColour1`, and the lit picture is sampled at the second pair.
macro_rules! two_pair_signs {
    ($($name:ident: $archive:literal, $circuit:literal, $slot:literal;)*) => {$(
        #[test]
        #[ignore = "needs a decrypted PS3 disc image in data/images"]
        fn $name() {
            let Some(image) = image() else { return };
            two_pair_sign(&image, $archive, $circuit, $slot);
        }
    )*};
}

two_pair_signs! {
    chenghous_two_pair_sign_scrolls: "DATA02.PSARC", "04_chenghou_project", 30;
    sebencos_two_pair_sign_scrolls: "DATA02.PSARC", "10_sebenco_climb", 342;
    modestos_two_pair_sign_scrolls: "DATA00.PSARC", "modesto_heights", 224;
}

fn two_pair_sign(image: &Path, archive: &str, circuit: &str, slot: usize) {
    let (model, report) = build(image, archive, circuit).expect("the circuit builds");
    assert_eq!(report.pair_signs_unread, 0, "{}", report.describe());
    let vertices = slot_vertices(&model, slot);
    assert!(!vertices.is_empty(), "{circuit}: slot {slot} is not drawn");
    let index = slots::material_index(model.vertices[vertices[0]].slots) as usize;
    let surface = model.materials[index.checked_sub(1).expect("a row")].surface;
    assert_eq!(
        surface,
        Surface::CapScroll {
            rate: [0.0, 0.2],
            weight: GlowWeight::VertexColour,
            tint: [1.0; 3],
        },
        "{circuit}: slot {slot}"
    );
    let label = |t: &mesh::TextureSlots| {
        t[slot]
            .as_ref()
            .map_or_else(String::new, |t| t.label.to_ascii_lowercase())
    };
    assert_ne!(label(&model.textures), label(&model.pad_masks), "{circuit}");
    // Modesto's sign program copies its moving picture's alpha into the glow mask; Chenghou's
    // and Sebenco's write a literal 0.
    let glow = if circuit == "modesto_heights" {
        Glow::Texel {
            source: GlowSource::PadMask,
            channel: 3,
            scale: 1.0,
        }
    } else {
        Glow::Constant(0.0)
    };
    let looks: Vec<_> = model
        .draws
        .iter()
        .filter(|d| {
            d.look
                .vertices
                .contains(&u32::try_from(vertices[0]).expect("an index"))
        })
        .filter_map(|d| usize::from(d.look.index).checked_sub(1))
        .map(|i| model.looks[i].glow)
        .collect();
    assert!(
        !looks.is_empty() && looks.iter().all(|&g| g == glow),
        "{circuit}: slot {slot}: {looks:?}"
    );
    // The pairs have traded places: the lit grid runs along the authored `Uv2` sheet, and the
    // moving picture is read at the letters' `Uv1`, one column of the sheet.
    let spread = |of: &dyn Fn(usize) -> [f32; 2]| {
        let values = vertices.iter().map(|&i| of(i)[1]);
        values.clone().fold(f32::MIN, f32::max) - values.fold(f32::MAX, f32::min)
    };
    let lit = |i: usize| model.vertices[i].texcoord;
    let moving = |i: usize| model.vertices[i].texcoord2;
    assert!(
        spread(&lit) > 0.5 && spread(&moving) < 0.05,
        "{circuit}: slot {slot}: lit {} moving {}",
        spread(&lit),
        spread(&moving)
    );
}

/// `animhexlights`: the diffuse times a tint under the light, plus the diffuse times a glow read
/// at the second coordinate set, scrolled along `u` at the record's `Speed`
/// (`docs/formats/rcsmaterial.md`, "The hex lights").
#[test]
#[ignore = "needs a decrypted PS3 image"]
fn amphiseums_light_strips_bind_their_gradient_and_speed() {
    let Some(image) = image() else { return };
    let Some((model, report)) = build(&image, "DATA00.PSARC", "amphiseum") else {
        return;
    };
    assert_eq!(
        (report.gradient_lights_bound, report.gradient_lights_unread),
        (2, 0),
        "{}",
        report.describe()
    );
    for slot in [596, 603] {
        let vertices = slot_vertices(&model, slot);
        assert!(!vertices.is_empty(), "slot {slot}");
        let index = slots::material_index(model.vertices[vertices[0]].slots) as usize;
        let index = index.checked_sub(1).expect("a row");
        assert_eq!(
            model.materials[index].surface,
            Surface::EmissiveAdd {
                kind: AddKind::GradientCell,
                tint: [1.0; 3],
                scroll: 1.5,
            },
            "slot {slot}"
        );
        assert!(model.pad_masks[slot].is_some(), "slot {slot}");
        // The gradient is read through the second set, which is not the picture's.
        assert!(
            vertices.iter().any(|&i| {
                let v = &model.vertices[i];
                v.texcoord != v.texcoord2
            }),
            "slot {slot}"
        );
    }
}

#[test]
#[ignore = "needs a decrypted PS3 image"]
fn vinetas_waterfall_binds_its_two_fall_rates() {
    let Some(image) = image() else { return };
    let Some((model, report)) = build(&image, "DATA00.PSARC", "01_vineta_k") else {
        return;
    };
    assert_eq!(
        (report.water_veils_bound, report.water_veils_unread),
        (1, 0),
        "{}",
        report.describe()
    );
    let vertices = slot_vertices(&model, 783);
    assert!(!vertices.is_empty());
    let index = slots::material_index(model.vertices[vertices[0]].slots) as usize;
    let index = index.checked_sub(1).expect("a row");
    assert_eq!(
        model.materials[index].surface,
        Surface::TwoScroll {
            first: [0.0, 1.0],
            second: [0.0, 0.451_66],
            sum: false,
        }
    );
    assert!(model.pad_masks[783].is_some());
}

/// `and_waterfall`: one picture on three taps, at its authored rates
/// (`docs/formats/rcsmaterial.md`, "The two lit waterfalls"). The frames at two clocks differ.
#[test]
#[ignore = "needs a decrypted PS3 image"]
fn vinetas_bubble_fall_binds_its_three_taps_and_moves() {
    let Some(image) = image() else { return };
    let Some((model, report)) = build(&image, "DATA00.PSARC", "01_vineta_k") else {
        return;
    };
    assert_eq!(
        (report.falls_bound, report.falls_unread),
        (1, 0),
        "{}",
        report.describe()
    );
    let vertices = slot_vertices(&model, 792);
    assert!(!vertices.is_empty());
    let index = slots::material_index(model.vertices[vertices[0]].slots) as usize;
    let index = index.checked_sub(1).expect("a row");
    assert_eq!(
        model.materials[index].surface,
        Surface::BubbleFall {
            rate: [1.0, 1.0],
            second_rate: 0.7496,
            scale: 1.0,
            gain: 2.7892,
        }
    );
    let alone = surface_alone(model, "and_bubbles");
    if let Some(changed) = changed(&alone, 0.25) {
        assert!(changed > 16, "{changed} pixels changed");
    }
}

/// `mr_waterfall`: the colour scrolls on an anim track, the highlight and alpha in the entry,
/// each at its own coordinate set.
#[test]
#[ignore = "needs a decrypted PS3 image"]
fn ubermalls_waterfalls_bind_their_three_scrolls_and_move() {
    let Some(image) = image() else { return };
    let Some((model, report)) = build(&image, "DATA00.PSARC", "05_ubermall") else {
        return;
    };
    assert_eq!(
        (report.falls_bound, report.falls_unread),
        (3, 0),
        "{}",
        report.describe()
    );
    for (slot, colour, highlight, alpha) in [
        (607, [0.008, 0.03416], [0.01808, 0.05614], [0.0, 0.0]),
        (621, [0.008_16, 0.058], [0.018, 0.09], [0.0, 0.0]),
        (637, [0.0, 0.068_26], [0.0, 0.108], [0.026, 0.0]),
    ] {
        let vertices = slot_vertices(&model, slot);
        assert!(!vertices.is_empty(), "slot {slot}");
        let v = model.vertices[vertices[0]];
        let index = slots::material_index(v.slots) as usize;
        let index = index.checked_sub(1).expect("a row");
        assert_eq!(
            model.materials[index].surface,
            Surface::Waterfall {
                emissive: highlight,
                alpha,
            },
            "slot {slot}"
        );
        assert_eq!(scrolled(&model, v.anim), Some(colour), "slot {slot}");
        assert!(model.pad_masks[slot].is_some() && model.wave_maps[slot].is_some());
        // The alpha and the highlight are read through their own coordinate sets (the file's
        // values may equal `Uv1`'s on a chunk, so only their being read is checked).
        for &i in &vertices {
            let v = &model.vertices[i];
            let read = |p: [f32; 2]| v.texcoord == [0.0; 2] || p != [0.0; 2];
            assert!(
                read(v.lightmap_texcoord) && read(v.texcoord2),
                "slot {slot}"
            );
        }
    }
    // The highlight and alpha crawl (at most 0.11 of a texture a second), and the frame drawer
    // uploads no anim track, so give them five seconds.
    let alone = surface_alone(model, "martin_waterfall_alphablend");
    if let Some(changed) = changed(&alone, 5.0) {
        assert!(changed > 16, "{changed} pixels changed");
    }
}

#[test]
#[ignore = "needs a decrypted PS3 image"]
fn amphiseums_second_hologram_scrolls_both_its_pictures() {
    let Some(image) = image() else { return };
    let Some((model, report)) = build(&image, "DATA00.PSARC", "amphiseum") else {
        return;
    };
    assert_eq!(
        (
            report.static_holograms2_bound,
            report.static_holograms2_unread
        ),
        (1, 0),
        "{}",
        report.describe()
    );
    let vertices = slot_vertices(&model, 340);
    assert!(!vertices.is_empty());
    let index = slots::material_index(model.vertices[vertices[0]].slots) as usize;
    let index = index.checked_sub(1).expect("a row");
    assert_eq!(
        model.materials[index].surface,
        Surface::TwoScroll {
            first: [0.5, 0.0],
            second: [0.0, 4.54],
            sum: true,
        }
    );
    assert!(model.pad_masks[340].is_some());
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn amphiseums_hex_lights_bind_their_tints_and_speed() {
    let Some(image) = image() else { return };
    let Some((model, report)) = build(&image, "DATA00.PSARC", "amphiseum") else {
        return;
    };
    assert_eq!(
        (report.hex_lights_bound, report.hex_lights_unread),
        (4, 0),
        "{}",
        report.describe()
    );
    for (slot, speed, tint) in [
        (229, 1.5, [0.341_112, 0.694_824_7, 0.699]),
        (325, 0.5, [0.060_242_087, 0.210_755_24, 0.424_24]),
        (326, 1.5, [0.070_432_01, 0.496, 0.486_779_3]),
        (329, 0.5, [0.060_242_087, 0.210_755_24, 0.424_24]),
    ] {
        let vertices = slot_vertices(&model, slot);
        assert!(!vertices.is_empty(), "slot {slot}");
        let index = slots::material_index(model.vertices[vertices[0]].slots) as usize;
        let index = index.checked_sub(1).expect("a row");
        assert_eq!(
            model.materials[index].surface,
            Surface::HexLights { tint, speed },
            "slot {slot}"
        );
        assert_eq!(
            model.materials[index + 1].surface,
            Surface::HexGlow { tint: [1.0; 3] },
            "slot {slot}"
        );
        assert!(model.pad_masks[slot].is_some(), "slot {slot}");
        // The glow is read through the second set, which is not the diffuse's.
        assert!(
            vertices.iter().any(|&i| {
                let v = &model.vertices[i];
                v.texcoord != v.texcoord2
            }),
            "slot {slot}"
        );
    }
}
