//! `psp2::build_circuit`'s `HidePads` leaves a circuit's own pad submeshes out, and only those:
//! `All` drops exactly the triangles on a pad material or a `speedup_pad`/`weapon_pad` shape,
//! `Weapon` exactly the weapon pads' share, `Unarmed` the weapon pad sets a mask leaves off, and
//! `None` draws the whole file. The pads, and only
//! they, are marked to keep their own program in a Zone race
//! (`docs/ghidra/functions/ps3-hdfury-eu/zone-plain-chunks.md`, "2048 and Omega").
//!
//! **`#[ignore]`d and never run in CI.** It needs game content; run with `just test-data`.
//!
//! Every speed pad triangle on `speed_pads` or `speedup_material` draws the material's own
//! colour times the second picture's alpha (`docs/rendering/pads.md`, "2048 and Omega speed
//! pads"): drop either branch of `emissive_add::kind_of` and the count reads zero.
//!
//! A Quake lifts exactly the static shapes named `wohdtrack`
//! (`docs/ghidra/functions/ps3-hdfury-eu/quake.md`, "Which chunks lift").
//!
//! Detonator draws its own `Detonator_Pad` in place of both
//! (`docs/ghidra/functions/ps3-hdfury-eu/detonator-hull.md`, "Pads"); a weapons-off race drops
//! the weapon pads alone (`docs/gameplay/pickups.md`). Remove the skip in
//! `psp2::build_scanned` and every difference here reads zero.

use oag_mesh_render::mesh_render::encode::{self, Program};
use std::path::Path;

use oag_mesh::mesh::rcs::psp2::{self, circuit_pads::HidePads};
use oag_mesh::mesh::{Model, slots};
use oag_mesh::mesh::{UNLIT_BOUND, unpack_quake};

const OMEGA: [&str; 9] = [
    "ps4/omega-eu/uroot/data00.psarc",
    "ps4/omega-eu/uroot/data01.psarc",
    "ps4/omega-eu/uroot/data02.psarc",
    "ps4/omega-eu/uroot/data03.psarc",
    "ps4/omega-eu/uroot/data04.psarc",
    "ps4/omega-eu-patch/uroot/data05.psarc",
    "ps4/omega-eu-patch/uroot/data07.psarc",
    "ps4/omega-eu-patch/uroot/data08.psarc",
    "ps4/omega-eu-patch/uroot/data09.psarc",
];

/// `(file's triangles, pad triangles, weapon pad triangles)` per circuit, counted once by summing
/// the file's submeshes by their raw material and shape names, and written down here so the test
/// does not rely on the predicates it checks.
/// Talons Junction on Omega: 4527 `weapon_pads` triangles and 5382 on `speedup_pad_*` shapes
/// that wear the start-line material.
const TALONS: (usize, usize, usize) = (1_067_844, 9909, 4527);
/// Arena (2048's circuit on Omega): `speed_pads` 4095 and `weapon_pads` 22022.
const ARENA: (usize, usize, usize) = (3_331_753, 26_117, 22_022);
/// Altima on the Vita.
const ALTIMA: (usize, usize, usize) = (419_023, 18_389, 14_762);
/// Omega's `zone_2`: its 5382 pad triangles are speed pads drawn on `weapon_pads.rcsmaterial`,
/// and it has no weapon pad.
const ZONE_2: (usize, usize, usize) = (0, 5382, 0);

/// Omega Amphiseum's `speedup_material` triangles (`psp2_pad_census`, 16 submeshes).
const AMPHISEUM_SPEEDUP: usize = 4785;
/// DLC1 Vineta K's `speedup_material` triangles (`psp2_material_dump`, 14 submeshes).
const VINETA_SPEEDUP: usize = 2856;

/// `(triangles a Quake lifts, `tracksurface:` triangles it leaves)`, counted off the file by name.
const ALTIMA_QUAKE: (usize, usize) = (63_432, 15_897);
const BRIDGE_QUAKE: (usize, usize) = (66_557, 16_341);
const VINETA_QUAKE: (usize, usize) = (21_560, 0);
const AMPHISEUM_QUAKE: (usize, usize) = (123_340, 14_396);

/// The triangles drawing their light bars from each class's glow entry, in (offensive,
/// defensive, other) order.
fn bar_triangles(model: &Model) -> [usize; 3] {
    let class_of = |index: u32| {
        let entry = slots::material_index(model.vertices[index as usize].slots) as usize;
        encode::pad_bar_class(&encode::row(model.materials.get(entry.checked_sub(1)?)?))
            .map(|class| class as usize)
    };
    let mut out = [0; 3];
    for triangle in model.indices.as_chunks::<3>().0 {
        if let Some(class) = class_of(triangle[0]) {
            out[class] += 1;
        }
    }
    out
}

/// Every weapon pad triangle draws its bars from one class's entry and no other triangle does,
/// with the classes this circuit's node names give.
fn check_bars(name: &str, model: &Model, weapon: usize, classes: [bool; 3]) {
    let bars = bar_triangles(model);
    assert_eq!(
        bars.iter().sum::<usize>(),
        weapon,
        "{name}: the weapon pads' triangles, and only they, take a class entry: {bars:?}"
    );
    assert_eq!(
        bars.map(|n| n > 0),
        classes,
        "{name}: (offensive, defensive, other) present, {bars:?}"
    );
}

/// The authored glow colours of the two speed pad materials: `speed_pads`' `W_Cycle` and
/// `speedup_material`'s `Colour`.
const SPEED_PADS_COLOUR: [f32; 3] = [0.0668, 0.9902, 1.0897];
const SPEEDUP_COLOUR: [f32; 3] = [0.0, 0.7686, 0.9921];

/// Exactly `speed` triangles add `colour` times the second picture's alpha after the light.
fn check_speed_glow(name: &str, model: &Model, colour: [f32; 3], speed: usize) {
    let glowing = model
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|t| {
            let entry = slots::material_index(model.vertices[t[0] as usize].slots) as usize;
            entry
                .checked_sub(1)
                .and_then(|e| {
                    model
                        .materials
                        .get(e)
                        .map(oag_mesh_render::mesh_render::encode::row)
                })
                .is_some_and(|e| {
                    e.program[0] == Program::EmissiveAlphaMask.lane()
                        && (0..3).all(|c| (e.tint[c] - colour[c]).abs() < 1e-3)
                })
        })
        .count();
    assert_eq!(
        glowing, speed,
        "{name}: the speed pads' triangles glow in their authored colour"
    );
}

/// A circuit's static vertices each name the box of their own submesh
/// (`mesh_render::light_select`, the road's per-draw engine-light selection), and the box holds
/// every vertex naming it.
fn check_light_bounds(name: &str, model: &Model) {
    let mut named = 0usize;
    for v in &model.vertices {
        let (_, bound) = unpack_quake(v.quake);
        let Some(bound) = bound.filter(|&b| b != UNLIT_BOUND) else {
            continue;
        };
        let b = model.light_bounds[bound];
        named += 1;
        for a in 0..3 {
            assert!(
                v.position[a] >= b.lo[a] - 1e-3 && v.position[a] <= b.hi[a] + 1e-3,
                "{name}: a vertex lies outside the box it names"
            );
        }
    }
    assert!(
        named > model.vertices.len() / 2 && model.light_bounds.len() > 100,
        "{name}: {named} of {} vertices name one of {} boxes",
        model.vertices.len(),
        model.light_bounds.len()
    );
}

/// The circuit's node-bound and skinned triangles, and no other, take no vertex light.
fn check_unlit(name: &str, model: &Model, expected: usize) {
    let unlit = model
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|t| unpack_quake(model.vertices[t[0] as usize].quake).1 == Some(UNLIT_BOUND))
        .count();
    println!("{name}: {unlit} triangles take no vertex light");
    assert_eq!(unlit, expected, "{name}: node-bound and skinned triangles");
}

/// A Quake lifts every triangle of the file's static `wohdtrack` objects and no other: not the
/// `tracksurface:` pieces beside the road, which `left` counts by triangle.
fn check_quake(name: &str, blob: &[u8], model: &Model, (lifted, left): (usize, usize)) {
    let file = oag_rcs::rcsmodel::psp2::parse(blob).expect("parses");
    let triangles_where = |wanted: &dyn Fn(&str, u16) -> bool| -> usize {
        let of: std::collections::HashMap<_, _> = file.scene.mesh_by_record().into_iter().collect();
        file.submeshes
            .iter()
            .filter(|s| {
                of.get(&s.record).is_some_and(|&m| {
                    let object = &file.scene.meshes[m];
                    wanted(&object.name.to_ascii_lowercase(), object.flags >> 8)
                })
            })
            .map(|s| s.indices.len() / 3)
            .sum()
    };
    let road = triangles_where(&|n, class| n.contains("wohdtrack") && class != 2 && class != 3);
    let beside =
        triangles_where(&|n, _| n.starts_with("tracksurface:") && !n.contains("wohdtrack"));
    let marked = model
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|t| {
            t.iter()
                .all(|&i| unpack_quake(model.vertices[i as usize].quake).0)
        })
        .count();
    assert_eq!(
        (marked, road, beside),
        (lifted, lifted, left),
        "{name}: (lifted, the file's flagged road, `tracksurface:` pieces left still) triangles"
    );
}

/// Builds `blob` all three ways: each hidden build loses exactly its pads and keeps every other
/// submesh of the file (the start line, the walls). Returns the plain build.
fn check(
    name: &str,
    blob: &[u8],
    (all, pads, weapon): (usize, usize, usize),
    classes: [bool; 3],
    speed_colour: Option<[f32; 3]>,
    read: &mut dyn FnMut(&str) -> Option<Vec<u8>>,
) -> Model {
    let build = |hide, read: &mut dyn FnMut(&str) -> Option<Vec<u8>>| {
        psp2::build_race_circuit(
            name,
            blob,
            None,
            read,
            oag_display::display::Water::Off,
            hide,
        )
        .expect("builds")
    };
    let (whole, kept) = build(HidePads::None, read);
    let (_, hidden) = build(HidePads::All, read);
    let (_, unarmed) = build(HidePads::Weapon, read);
    assert_eq!(
        kept.triangles - hidden.triangles,
        pads,
        "{name}: exactly the pad triangles go"
    );
    check_bars(name, &whole, weapon, classes);
    if let Some(colour) = speed_colour {
        check_speed_glow(name, &whole, colour, pads - weapon);
    }
    check_light_bounds(name, &whole);
    // A pad's vertices say so, and no other vertex does: a Zone race draws them on their own
    // program instead of the Zone surface (`slots::ZONE_PLAIN`).
    let plain = whole
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|t| {
            t.iter()
                .all(|&i| whole.vertices[i as usize].slots & slots::ZONE_PLAIN != 0)
        })
        .count();
    assert_eq!(
        plain, pads,
        "{name}: the pads, and only they, are Zone-plain"
    );
    assert_eq!(
        kept.triangles - unarmed.triangles,
        weapon,
        "{name}: weapons off drops exactly the weapon pads"
    );
    let (_, speed_off) = build(HidePads::SpeedAndUnarmed(0b1111), read);
    assert_eq!(
        kept.triangles - speed_off.triangles,
        pads - weapon,
        "{name}: speed pads off drops exactly the speed pads"
    );
    // A race's weapon pad mask hides the sets it leaves off: the race sets (`0b0011`) and the
    // elimination sets (`0b1100`) split a 2048 circuit's weapon pads between them, and a pad of
    // neither class is never hidden (`docs/gameplay/pickups.md`, "2048's pad sets").
    let (_, race_sets) = build(HidePads::Unarmed(0b0011), read);
    let (_, elim_sets) = build(HidePads::Unarmed(0b1100), read);
    let race_gone = kept.triangles - race_sets.triangles;
    let elim_gone = kept.triangles - elim_sets.triangles;
    if classes[2] {
        assert_eq!(
            (race_gone, elim_gone),
            (0, 0),
            "{name}: no mask hides a pad of neither class"
        );
    } else {
        assert_eq!(
            race_gone + elim_gone,
            weapon,
            "{name}: the two masks hide complementary halves of the weapon pads"
        );
        assert!(
            weapon == 0 || (race_gone > 0 && elim_gone > 0),
            "{name}: both halves hold pads ({race_gone} elimination, {elim_gone} race)"
        );
    }
    // The builder also draws what the file does not hold (Omega's crowd rigs), so a plain build
    // has at least the file's triangles and the hidden one at least the file's non-pad ones.
    if all > 0 {
        assert!(
            kept.triangles >= all,
            "{name}: a plain build draws the whole file"
        );
        assert!(
            hidden.triangles >= all - pads,
            "{name}: the rest of the circuit stays"
        );
    }
    whole
}

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu"]
fn omegas_circuits_drop_exactly_their_pad_triangles() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted");
    if !root.join("ps4").exists() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {} has no ps4/",
            root.display()
        );
        return;
    }
    let mut archives: Vec<_> = OMEGA
        .iter()
        .filter_map(|a| oag_assets::psarc::Archive::open_file(&root.join(a)).ok())
        .collect();
    // An HD circuit (`weapon_pads` and `speedup_pad` shapes) and a 2048 circuit (`speed_pads`
    // and `weapon_pads`). HD's names give no class, so every pad is the red `Other`; 2048's
    // name each `offensive` or `defensive`.
    for (path, expected, classes, speed_colour) in [
        (
            "Data/environments/talons_junction/track.final.rcsmodel",
            TALONS,
            [false, false, true],
            None,
        ),
        (
            "Data/environments2048/arena/track.final.rcsmodel",
            ARENA,
            [true, true, false],
            Some(SPEED_PADS_COLOUR),
        ),
        (
            "Data/environments/zone_2/track.rcsmodel",
            ZONE_2,
            [false; 3],
            None,
        ),
    ] {
        let at = (0..archives.len())
            .find(|&i| archives[i].contains(path))
            .unwrap_or_else(|| panic!("{path} is in no archive"));
        let blob = archives[at].read_path(path).expect("the model");
        let mut read = |p: &str| archives.iter_mut().find_map(|a| a.read_path(p).ok());
        let _ = check(path, &blob, expected, classes, speed_colour, &mut read);
    }
    // An HD-lineage circuit on `speedup_material`.
    let path = "Data/environments/amphiseum/track.final.rcsmodel";
    let at = (0..archives.len())
        .find(|&i| archives[i].contains(path))
        .unwrap_or_else(|| panic!("{path} is in no archive"));
    let blob = archives[at].read_path(path).expect("the model");
    let mut read = |p: &str| archives.iter_mut().find_map(|a| a.read_path(p).ok());
    let (amphiseum, _) = psp2::build_race_circuit(
        path,
        &blob,
        None,
        &mut read,
        oag_display::display::Water::Off,
        HidePads::None,
    )
    .expect("builds");
    check_speed_glow(path, &amphiseum, SPEEDUP_COLOUR, AMPHISEUM_SPEEDUP);
    check_quake(path, &blob, &amphiseum, AMPHISEUM_QUAKE);
    check_unlit(path, &amphiseum, 113_928);
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_2048_circuit_drops_exactly_its_pad_triangles() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/extracted/vita/PCSF00007/base/PSP2/data.psarc");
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
    let blob = archive
        .read_path("data/art/published/environments/altima/track.rcsmodel")
        .expect("model");
    let mut read = |p: &str| archive.read_path(p).ok();
    let altima = check(
        "altima",
        &blob,
        ALTIMA,
        [true, true, false],
        Some(SPEED_PADS_COLOUR),
        &mut read,
    );
    check_quake("altima", &blob, &altima, ALTIMA_QUAKE);
    check_unlit("altima", &altima, 28_927);
    // The HD-lineage DLC copy of Vineta K wears `speedup_material`.
    let blob = archive
        .read_path("data/art/published/DLC1/environments/Vineta_K/track.rcsmodel")
        .expect("model");
    let mut read = |p: &str| archive.read_path(p).ok();
    let (vineta, _) = psp2::build_race_circuit(
        "vineta_k",
        &blob,
        None,
        &mut read,
        oag_display::display::Water::Off,
        HidePads::None,
    )
    .expect("builds");
    check_speed_glow("vineta_k", &vineta, SPEEDUP_COLOUR, VINETA_SPEEDUP);
    check_quake("vineta_k", &blob, &vineta, VINETA_QUAKE);
    check_unlit("vineta_k", &vineta, 22_884);
    // A circuit of 2048's own that names 187 objects in the road's namespace and not as road.
    let blob = archive
        .read_path("data/art/published/environments/bridge/track.rcsmodel")
        .expect("model");
    let mut read = |p: &str| archive.read_path(p).ok();
    let (bridge, _) = psp2::build_race_circuit(
        "bridge",
        &blob,
        None,
        &mut read,
        oag_display::display::Water::Off,
        HidePads::None,
    )
    .expect("builds");
    check_quake("bridge", &blob, &bridge, BRIDGE_QUAKE);
    // The other builders draw model instances, which the gate does not cover.
    let mut read = |p: &str| archive.read_path(p).ok();
    let (instance, _) = psp2::build("bridge", &blob, None, &mut read).expect("builds");
    check_unlit("bridge as an instance", &instance, 0);
    check_unlit("bridge", &bridge, 44_337);
}
