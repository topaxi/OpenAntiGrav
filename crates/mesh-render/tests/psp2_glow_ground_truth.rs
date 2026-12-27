//! Wipeout 2048's scrolling surfaces, read off each material's own uniforms.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. Run it with `just test-data`.
//!
//! `arena` ships three materials with HD's glow layer
//! (`Emissive_UV_Offset`/`Scale`, `TimeScaler`, `GlowTint`: the `fc09`/`fc10`
//! `VScroll_LambertAlpha_Emissive` pair) and two with a plain
//! `speed_multipliaer` scroll. The test holds what the build does with them:
//! the layer draws carry `ADD_SECOND` with their emissive texture bound beside
//! their diffuse and a table entry whose rate is the authored `TimeScaler`; the
//! scroll draws carry a track that moves `v` by the authored speed per second.
//! Remove `glow::plan`'s call and every assertion here fails.

use oag_mesh_render::mesh_render::encode::{self, Program};
use std::path::{Path, PathBuf};

use crate::lowered::psp2::{self, Animation};
use oag_mesh::mesh::material::Surface;
use oag_mesh::mesh::{Model, slots};
use oag_mesh::tex_anims::TexAnims;

fn package() -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita/PCSF00007/base/PSP2/data.psarc");
    if path.exists() {
        return Some(path);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but {} is missing",
        path.display()
    );
    println!("skipping: {} not present", path.display());
    None
}

fn build(circuit: &str) -> Option<(Model, psp2::Report)> {
    build_at(circuit, &format!("environments/{circuit}"))
}

fn build_at(circuit: &str, directory: &str) -> Option<(Model, psp2::Report)> {
    let package = package()?;
    let mut archive =
        oag_assets::psarc::Archive::open(package.to_str().expect("utf-8")).expect("opens");
    let base = format!("data/art/published/{directory}/track");
    let model = archive
        .read_path(&format!("{base}.rcsmodel"))
        .expect("model");
    let skeleton = archive.read_path(&format!("{base}.rcsskeleton")).ok();
    let clip = archive.read_path(&format!("{base}.rcsanimclip")).ok();
    let animation = skeleton
        .as_deref()
        .and_then(|s| Animation::parse(s, clip.as_deref()).ok());
    Some(
        psp2::build(circuit, &model, animation.as_ref(), &mut |p| {
            archive.read_path(p).ok()
        })
        .expect("builds"),
    )
}

/// The first vertex each non-empty draw's indices reach.
fn first_vertices(
    model: &Model,
) -> impl Iterator<Item = (&oag_mesh::mesh::DrawCall, oag_mesh::mesh::GpuVertex)> {
    model.draws.iter().filter(|d| !d.range.is_empty()).map(|d| {
        (
            d,
            model.vertices[model.indices[d.range.start as usize] as usize],
        )
    })
}

/// A weapon pad's bar mask: the material's own entry, or a class's copy of it.
fn is_pad_bar(row: &oag_mesh_render::mesh_render::encode::Emissive) -> bool {
    encode::is_program(row, Program::EmissiveAlphaMask) || encode::pad_bar_class(row).is_some()
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn arenas_glow_layers_carry_their_authored_rates_and_a_bound_emissive_texture() {
    let Some((model, report)) = build("arena") else {
        return;
    };
    assert_eq!(report.glow_layers, 3, "{}", report.describe());
    let layered: Vec<_> = first_vertices(&model)
        .filter(|(_, v)| v.slots & slots::ADD_SECOND != 0)
        .collect();
    assert!(layered.len() > 40, "only {} layered draws", layered.len());
    for (draw, vertex) in &layered {
        let texture = draw.texture.expect("a layered draw is textured");
        assert!(
            model.lightmaps.get(texture).is_some_and(Option::is_some),
            "layered draw has no emissive texture bound"
        );
        let slot = slots::material_index(vertex.slots) as usize;
        assert!(
            (1..=oag_mesh_render::mesh_render::encode::rows(&model.materials).len())
                .contains(&slot)
        );
    }
    // `TimeScaler` as authored on the three: 0.05, 1.0 and 3.0. The entries that are not glow
    // layers (the vertex blend, the emissive add, the weapon pads' bars, and the window and
    // awning programs of `psp2::emissive_add`, which Arena's `fc10_Lambert_2UV_Emissive`
    // windows take, and the track-surface decals' mode of `psp2::decal_lerp`) carry no rate.
    let mut rates: Vec<f32> = oag_mesh_render::mesh_render::encode::rows(&model.materials)
        .iter()
        .filter(|e| {
            ![
                Program::VertexBlend.lane(),
                Program::EmissiveAdd.lane(),
                Program::ReflectMap.lane(),
                Program::PictureAdd.lane(),
                Program::Tarmac.lane(),
                Program::VitaTintedEmissive.lane(),
                Program::ScreenCell.lane(),
                Program::VitaPhongSpecPow.lane(),
            ]
            .contains(&e.program[0])
                && !is_pad_bar(e)
        })
        .map(|e| e.rate)
        .collect();
    rates.sort_by(f32::total_cmp);
    rates.dedup();
    assert_eq!(
        rates,
        vec![0.05, 1.0, 3.0],
        "{:?}",
        oag_mesh_render::mesh_render::encode::rows(&model.materials)
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn arenas_plain_scrolls_move_v_by_the_authored_speed() {
    let Some((model, report)) = build("arena") else {
        return;
    };
    // The two `speed_multipliaer` materials and the start-grid laser's vertex clock.
    assert_eq!(report.scrolling_materials, 3, "{}", report.describe());
    let scrolling: Vec<_> = first_vertices(&model)
        .filter(|(_, v)| v.anim != 0)
        .collect();
    assert!(!scrolling.is_empty());
    let at_zero = TexAnims::sample(&model, 0.0);
    let later = TexAnims::sample(&model, 0.25);
    let mut offsets = std::collections::BTreeSet::new();
    for (_, vertex) in scrolling {
        let slot = vertex.anim as usize;
        assert_eq!(at_zero.transform[slot], [1.0, 1.0, 0.0, 0.0]);
        let moved = later.transform[slot];
        assert_eq!(&moved[..3], &[1.0, 1.0, 0.0]);
        offsets.insert((moved[3] * 1000.0).round() as i32);
    }
    // `speed_multipliaer` is 0.3 on both of arena's scrolling materials; the blended laser is
    // not among these draws.
    assert_eq!(offsets.into_iter().collect::<Vec<_>>(), [75]);
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn altima_scrolls_its_plain_materials_and_draws_the_rest_still() {
    let Some((model, report)) = build("altima") else {
        return;
    };
    assert_eq!(report.glow_layers, 0, "{}", report.describe());
    // Twelve `speed_multipliaer` materials and five vertex clocks (`glow::vertex_clock`).
    assert_eq!(report.scrolling_materials, 17, "{}", report.describe());
    // The vertex-red blend's entry, the track surface's unit-tint emissive add and the weapon
    // pads' bars (`psp2::emissive_add`), the canopies' scalar picture add, the etched glass floor's
    // tinted unlit picture, the screens' cell overlay and the crowd's noise shift are the entries
    // Altima carries, with the lightmapped Phong law's rows (`psp2::nova_phong`): none is a glow
    // layer.
    assert!(
        oag_mesh_render::mesh_render::encode::rows(&model.materials)
            .iter()
            .all(|e| e.program[0] == Program::VertexBlend.lane()
                || e.program[0] == Program::EmissiveAdd.lane() && e.tint == [1.0; 3]
                || e.program[0] == Program::PictureAdd.lane()
                    && e.tint[0] == e.tint[1]
                    && e.tint[1] == e.tint[2]
                || e.program[0] == Program::VitaTintedEmissive.lane()
                || e.program[0] == Program::ScreenCell.lane()
                || e.program[0] == Program::VitaPhongSpecPow.lane()
                // The crowd's noise shift (`psp2::fragment_clock`).
                || e.program[0] == Program::CrowdBustle.lane()
                || is_pad_bar(e)),
        "{:?}",
        oag_mesh_render::mesh_render::encode::rows(&model.materials)
    );
}

/// Behind the craft of Tech De Ra's 67 % place.
const LAP_67: [f32; 3] = [744.0, 41.0, 55.0];
/// The glass floor over the clouds there.
const GLASS: &str = "fc01_emissive_alpha_emistint";

/// The blended draws of `model` far to near from `eye`, as the submesh objects they belong to.
fn objects_from(model: &oag_mesh::mesh::Model, eye: [f32; 3]) -> Vec<usize> {
    let view = oag_mesh::mesh::BlendedView {
        depth_plane: [0.0; 4],
        eye,
    };
    let order = model.blended_order(view).expect("a Vita list is ordered");
    let chunk = |at: u32| model.transparent_draws[at as usize].chunk;
    order
        .into_iter()
        .filter_map(chunk)
        .map(|c| c as usize)
        .collect()
}

/// 2048 draws its blended list far to near by the distance from the eye to each mesh object's
/// sphere (`docs/ghidra/functions/vita-2048-eu-v104/draw-order.md`). Two circuits are checked
/// against what the original shows:
///
/// - Queens Mall, the captured grid frame: the eleven draws found in the file, in the captured
///   order, whether they write depth or not and with the start laser last.
/// - Tech De Ra at the 67 % place: the two cloud sheets, which write no depth, before the glass
///   floor over them, which does.
///
/// Leave the list in file order, or put the depth writers first, and one of the two fails.
fn check_blended_order(
    entry: &str,
    parsed: &oag_rcs::rcsmodel::psp2::Model,
    model: &oag_mesh::mesh::Model,
) {
    let object = |submesh: usize| parsed.submeshes[submesh].mesh.expect("a mesh object");
    let entry = entry.to_ascii_lowercase();
    if entry.ends_with("environments/mall/track.rcsmodel") {
        // Two pairs are the same size with the same picture, so the capture does not say which
        // of the two came first: their objects count as one.
        let twin = |o: usize| match o {
            o if o == object(1388) => object(1389),
            o if o == object(1402) => object(1401),
            o => o,
        };
        let captured = [
            1597, 1392, 1389, 1388, 1160, 1161, 1159, 1162, 1401, 1402, 5336,
        ]
        .map(|submesh| twin(object(submesh)));
        let mut drawn = objects_from(model, [670.0, 262.0, 1290.0]);
        for o in &mut drawn {
            *o = twin(*o);
        }
        drawn.retain(|o| captured.contains(o));
        assert_eq!(drawn, captured, "{entry}");
    }
    if entry.ends_with("tech_de_ra/track.rcsmodel") {
        let of = |name: &str| -> Vec<usize> {
            (0..parsed.submeshes.len())
                .filter(|&k| {
                    let material = parsed.submeshes[k].material;
                    material.is_some_and(|m| parsed.materials[m].name.contains(name))
                })
                .map(object)
                .collect()
        };
        let drawn = objects_from(model, LAP_67);
        let places = |objects: Vec<usize>| -> Vec<usize> {
            (0..drawn.len())
                .filter(|&at| objects.contains(&drawn[at]))
                .collect()
        };
        let clouds = places(of("tech_de_ra_cloud_effect"));
        let glass = places(of(GLASS));
        assert!(!clouds.is_empty() && !glass.is_empty(), "{entry}");
        assert!(
            clouds.iter().max() < glass.iter().max(),
            "{entry}: {clouds:?} {glass:?}"
        );
    }
}

/// Every Vita circuit model that ships the start-grid laser draws it as the original's captured
/// draw does (`docs/formats/2048-material-params.md`, "The start beam is unlit"): `SRC_ALPHA`,
/// `ONE_MINUS_SRC_ALPHA` on colour and alpha, the picture's alpha as coverage, back faces culled,
/// the depth write its state word asks for. Drop the pair from `psp2::transparency` and it fails.
/// The same walk checks the order the blended list is put in ([`check_blended_order`]) and Tech
/// De Ra's own materials (`vita_tech_de_ra`).
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_start_grid_laser_blends_and_sorts_as_captured_on_every_vita_circuit() {
    let Some(base) = package() else {
        return;
    };
    let root = base.ancestors().nth(3).expect("the title directory");
    // The patch overrides the base package, so it is searched first.
    let mut archives: Vec<_> = [
        "patch-v104/PSP2/data2.psarc",
        "patch-v104/PSP2/data1.psarc",
        "base/PSP2/data.psarc",
        "dlc1/PSP2/dlc1.psarc",
        "dlc2/PSP2/dlc2.psarc",
    ]
    .iter()
    .filter_map(|name| {
        let path = root.join(name);
        oag_assets::psarc::Archive::open(path.to_str().expect("utf-8")).ok()
    })
    .collect();
    let mut models = std::collections::BTreeSet::new();
    for archive in &archives {
        models.extend(
            archive
                .paths()
                .iter()
                .filter(|p| p.to_ascii_lowercase().ends_with(".rcsmodel"))
                .filter(|p| p.to_ascii_lowercase().contains("environments/"))
                .cloned(),
        );
    }
    let captured = oag_mesh::mesh::rcs::blend_state(
        oag_rcs::rcsmodel::Factor::SrcAlpha,
        oag_rcs::rcsmodel::Factor::OneMinusSrcAlpha,
    );
    // The material without `_glow` paints other surfaces too: only its laser picture counts.
    let is_laser = |m: &oag_rcs::rcsmodel::psp2::material::Material| {
        let name = m.name.to_ascii_lowercase();
        name.ends_with("/fc01_effects_vscroll_emissive_alpha_glow.rcsmaterial")
            || (name.ends_with("/fc01_effects_vscroll_emissive_alpha.rcsmaterial")
                && (m.textures.iter())
                    .any(|t| t.to_ascii_lowercase().ends_with("/start_grid_laser_da.gxt")))
    };
    let (mut checked, mut tinted) = (0, 0);
    for entry in &models {
        let Some(blob) = archives.iter_mut().find_map(|a| a.read_path(entry).ok()) else {
            continue;
        };
        let Ok(parsed) = oag_rcs::rcsmodel::psp2::parse(&blob) else {
            continue;
        };
        if !parsed.materials.iter().any(is_laser) {
            continue;
        }
        let (mut model, report) = psp2::build(entry, &blob, None, &mut |p| {
            archives.iter_mut().find_map(|a| a.read_path(p).ok())
        })
        .expect("builds");
        model.honour_cull();
        model.honour_depth_write();
        let is_beam = |d: &oag_mesh::mesh::DrawCall| {
            d.texture
                .and_then(|t| model.textures.get(t))
                .and_then(Option::as_ref)
                .is_some_and(|t| {
                    let label = t.label.to_ascii_lowercase();
                    label.contains("start_grid_laser_da") || label.contains("cf_startline")
                })
        };
        let lasers: Vec<usize> = (0..model.transparent_draws.len())
            .filter(|&at| is_beam(&model.transparent_draws[at]))
            .collect();
        assert!(!lasers.is_empty(), "{entry}: {}", report.describe());
        for &at in &lasers {
            let draw = &model.transparent_draws[at];
            let state = model.state_of(draw.texture);
            assert_eq!(draw.blend_state, Some(captured), "{entry}");
            assert!(draw.culled, "{entry}: the capture culls back faces");
            assert_eq!(draw.writes_depth, state & 4 != 0, "{entry}");
            let vertex = model.vertices[model.indices[draw.range.start as usize] as usize];
            assert_eq!(
                vertex.slots & slots::DEFAULT,
                slots::DEFAULT,
                "{entry}: alpha lane"
            );
        }
        check_blended_order(entry, &parsed, &model);
        tinted += crate::vita_tech_de_ra::check(entry, &parsed, &model);
        checked += 1;
    }
    assert_eq!(checked, 21, "circuit models that ship the laser");
    assert_eq!(tinted, 30, "tinted materials");
}

/// The start-grid laser's fragment programs sample one picture and `fogColour` and nothing of
/// the light rig: the colour is the picture squared under fog, so no ambient and no sun term
/// reaches it (`docs/formats/2048-material-params.md`, "The start beam is unlit"). Mall's laser
/// has a lightmap bound and was drawn through the lit path, saturating its core; drop the name
/// from `is_vita_unlit_emissive` and its vertices lose `EMISSIVE`.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn malls_start_laser_is_unlit() {
    let Some((model, report)) = build("mall") else {
        return;
    };
    let laser: Vec<_> = model
        .transparent_draws
        .iter()
        .filter(|d| {
            d.texture
                .and_then(|t| model.textures.get(t))
                .and_then(Option::as_ref)
                .is_some_and(|t| t.label.to_ascii_lowercase().contains("start_grid_laser_da"))
        })
        .collect();
    assert_eq!(laser.len(), 1, "{}", report.describe());
    let vertex = model.vertices[model.indices[laser[0].range.start as usize] as usize];
    assert_eq!(
        vertex.slots & slots::EMISSIVE,
        slots::EMISSIVE,
        "the beam is drawn lit"
    );
}

/// Anulpha Pass is an HD circuit ported into 2048's DLC1: its
/// `mt_uvanim_diffuse_emissive` and `cf_uvanim_emssive*` records carry HD's own
/// values (`docs/formats/2048-material-params.md`, "Inherited from HD"). Its
/// glow layers author neither `TimeScaler` nor `time` and play HD's engine
/// clock, and 18 materials scroll off HD's vertex law by the rate hashes they
/// author, each confirmed by a readable vertex program (`inherited_unread` is
/// 0). Remove `inherited_rate`'s call and the count assertion fails. The glow
/// rate rule itself is pinned by `vineta_ks_authored_time_is_not_its_rate`,
/// because Anulpha's layers would read `1.0` under the old rule too.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn anulpha_pass_inherits_hds_clock_and_vertex_scroll() {
    let Some((model, report)) = build_at("anulpha", "DLC1/environments/Anulpha_Pass") else {
        return;
    };
    assert_eq!(report.glow_layers, 35, "{}", report.describe());
    assert!(
        oag_mesh_render::mesh_render::encode::rows(&model.materials)
            .iter()
            .filter(|e| e.program[0] == 0.0)
            .all(|e| e.rate == 1.0),
        "{:?}",
        oag_mesh_render::mesh_render::encode::rows(&model.materials)
    );
    assert_eq!(report.inherited_scrolls, 18, "{}", report.describe());
    assert!(
        report.describe().contains("inherited from HD"),
        "{}",
        report.describe()
    );
    let moving = first_vertices(&model).filter(|(_, v)| v.anim != 0).count();
    assert!(moving > 0, "no draw carries a scroll track");
    let at_one = TexAnims::sample(&model, 1.0);
    let slid = first_vertices(&model)
        .filter(|(_, v)| v.anim != 0)
        .any(|(_, v)| {
            let t = at_one.transform[v.anim as usize];
            t[2] != 0.0 || t[3] != 0.0
        });
    assert!(
        slid,
        "no scroll track moved the coordinate after one second"
    );
}

/// Omega ships the same HD circuits in `Data/environments/<n>_<name>`; its
/// materials read through the same plan, so Anulpha Pass inherits the same
/// two things there: the engine clock on its glow layers and HD's vertex law on
/// the families HD names (`docs/formats/omega-status.md`). Omega's programs are
/// GCN and unread, so the name and the authored rate hashes alone admit a
/// scroll there. Counts are the census of
/// `crates/render/examples/psp2_scroll_reach.rs`.
#[test]
#[ignore = "needs data/extracted/ps4/omega-eu"]
fn omegas_anulpha_pass_inherits_hds_clock_and_vertex_scroll() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted/ps4");
    let entry = "Data/environments/15_anulpha_pass/track.final.rcsmodel";
    let mut found = None;
    for (dir, names) in [
        (
            "omega-eu",
            ["data00", "data01", "data02", "data03", "data04"],
        ),
        (
            "omega-eu-patch",
            ["data05", "data07", "data08", "data09", "data09"],
        ),
    ] {
        for name in names {
            let path = root.join(dir).join("uroot").join(format!("{name}.psarc"));
            if let Ok(mut archive) = oag_assets::psarc::Archive::open_file(&path)
                && archive.read_path(entry).is_ok()
            {
                found = Some(archive);
            }
        }
    }
    let Some(mut archive) = found else {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but Omega's Anulpha Pass is missing"
        );
        println!("skipping: Omega not present");
        return;
    };
    let blob = archive.read_path(entry).expect("model");
    let (model, report) = psp2::build("omega anulpha", &blob, None, &mut |p| {
        archive.read_path(p).ok()
    })
    .expect("builds");
    assert_eq!(report.glow_layers, 36, "{}", report.describe());
    assert!(
        oag_mesh_render::mesh_render::encode::rows(&model.materials)
            .iter()
            .filter(|e| e.program[0] == 0.0)
            .all(|e| e.rate == 1.0),
        "{:?}",
        oag_mesh_render::mesh_render::encode::rows(&model.materials)
    );
    assert_eq!(report.inherited_scrolls, 11, "{}", report.describe());
    // Omega's programs are GCN: every admission is by name and hashes alone.
    assert_eq!(report.inherited_unread, 11, "{}", report.describe());
}

/// 2048's Vineta K authors `time` on its `mt_uvanim_diffuse_emissive2` and
/// `and_anim_spec` records (`0.0`, `1.0`, `1.0144`, `1.1448`) and no
/// `TimeScaler`; HD's identical records author no `time`. The rule that read the
/// authored `time` as the rate gave `{0.0, 1.0, 1.0144, 1.1448}`; HD's engine
/// clock gives `{1.0}`.
///
/// A reflective window's two rows carry no clock (a reflection code and a static glow colour)
/// and are left out.
fn distinct_rates(model: &Model) -> Vec<f32> {
    let window = |m: &oag_mesh::mesh::material::Material| {
        matches!(
            m.reflection,
            oag_mesh::mesh::material::Reflection::Window { .. }
        )
    };
    let rows = oag_mesh_render::mesh_render::encode::rows(&model.materials);
    let mut rates: Vec<f32> = rows
        .iter()
        .enumerate()
        .filter(|(i, _)| {
            !window(&model.materials[*i]) && !(*i > 0 && window(&model.materials[*i - 1]))
        })
        .map(|(_, e)| e)
        .filter(|e| e.program[0] == 0.0)
        .map(|e| e.rate)
        .collect();
    rates.sort_by(f32::total_cmp);
    rates.dedup();
    rates
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn vineta_ks_authored_time_is_not_its_rate() {
    let Some((model, report)) = build_at("vineta", "DLC1/environments/Vineta_K") else {
        return;
    };
    assert!(report.glow_layers >= 10, "{}", report.describe());
    assert_eq!(
        distinct_rates(&model),
        vec![1.0],
        "{:?}",
        oag_mesh_render::mesh_render::encode::rows(&model.materials)
    );
}

/// The same equivalence on Omega's Altima `trackZone` model (the one that carries the laser
/// material there): one blended draw on the `start_grid_laser_da` picture, `SRC_COLOUR`/`ONE`.
#[test]
#[ignore = "needs data/extracted/ps4/omega-eu"]
fn omegas_altima_start_laser_is_additive_by_equivalence_with_hds_start_beam() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted/ps4");
    let entry = "Data/environments2048/altima/trackZone.rcsmodel";
    let mut archives = Vec::new();
    for dir in ["omega-eu", "omega-eu-patch"] {
        for i in 0..10 {
            let path = root.join(dir).join("uroot").join(format!("data0{i}.psarc"));
            if let Ok(archive) = oag_assets::psarc::Archive::open_file(&path) {
                archives.push(archive);
            }
        }
    }
    let Some(at) = archives.iter().position(|a| a.contains(entry)) else {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but Omega's Altima is missing"
        );
        return;
    };
    let blob = archives[at].read_path(entry).expect("the model");
    let (model, report) = psp2::build("omega altima", &blob, None, &mut |p| {
        archives.iter_mut().find_map(|a| a.read_path(p).ok())
    })
    .expect("builds");
    let laser: Vec<_> = model
        .transparent_draws
        .iter()
        .filter(|d| {
            d.texture
                .and_then(|t| model.textures.get(t))
                .and_then(Option::as_ref)
                .is_some_and(|t| t.label.to_ascii_lowercase().contains("start_grid_laser_da"))
        })
        .collect();
    assert_eq!(laser.len(), 1, "{}", report.describe());
    let additive = oag_mesh::mesh::rcs::blend_state(
        oag_rcs::rcsmodel::Factor::SrcColour,
        oag_rcs::rcsmodel::Factor::One,
    );
    assert_eq!(laser[0].blend_state, Some(additive));
}

/// Every glass vertex (`slots::REFRACTION`) takes the first picture's alpha as its own
/// (`slots::alpha_channel(3)`), the `D.a` its grab is weighted by.
fn assert_glass_reads_the_pictures_alpha(what: &str, model: &Model) {
    let glass: Vec<u32> = model
        .vertices
        .iter()
        .map(|v| v.slots)
        .filter(|s| s & slots::REFRACTION != 0)
        .collect();
    assert!(
        !glass.is_empty(),
        "{what}: the tunnel glass reads the refraction target"
    );
    let alpha = slots::alpha_channel(3);
    let wrong = glass.iter().filter(|&&s| s & alpha != alpha).count();
    assert_eq!(
        wrong,
        0,
        "{what}: {wrong} of {} glass vertices read another lane as alpha",
        glass.len()
    );
}

/// Every vertex of the glass whose program bends its sample point (`Surface::Refraction` with
/// `bent`) carries a tangent, and its draw binds the normal map third.
fn assert_glass_bends_by_its_normal_map(what: &str, model: &Model) {
    let bent: Vec<usize> = model
        .materials
        .iter()
        .enumerate()
        .filter(|(_, look)| matches!(look.surface, Surface::Refraction { bent: true, .. }))
        .map(|(k, _)| k + 1)
        .collect();
    let is_bent = |v: u32| {
        let slot = model.vertices[v as usize].slots;
        slot & slots::REFRACTION != 0
            && bent.contains(&((slot >> slots::MATERIAL_SHIFT) as usize & 0x7f))
    };
    let mut drawn = 0;
    for draw in model.draws.iter().filter(|d| !d.range.is_empty()) {
        let indices = &model.indices[draw.range.start as usize..draw.range.end as usize];
        if !is_bent(indices[0]) {
            continue;
        }
        drawn += 1;
        let map = draw.texture.and_then(|t| model.pad_masks.get(t));
        assert!(
            map.is_some_and(Option::is_some),
            "{what}: a glass draw binds no normal map"
        );
        for &i in indices {
            assert_ne!(
                model.vertices[i as usize].tangent, 0,
                "{what}: a glass vertex carries no tangent"
            );
        }
    }
    assert!(drawn > 0, "{what}: no glass draw bends its sample point");
}

/// 2048's `mt_tunnelrefraction` weights its grab by the diffuse picture's alpha
/// (`psp2::refraction`), so Vineta K's glass carries that alpha as its own: without
/// `slots::DEFAULT` the shader reads the hex picture's dark red lane and the panes draw black.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn vineta_ks_glass_weights_its_grab_by_the_pictures_alpha() {
    let Some((model, _)) = build_at("vineta", "DLC1/environments/Vineta_K") else {
        return;
    };
    assert_glass_reads_the_pictures_alpha("2048 vineta", &model);
    assert_glass_bends_by_its_normal_map("2048 vineta", &model);
}

/// Omega's Vineta K: its builder gives every material the alpha lane, so its glass reads `D.a`
/// as 2048's does (`docs/ghidra/functions/vita-2048-eu-v104/refraction-pass.md`, "`D.a` was the
/// red lane until 2026-12-21").
#[test]
#[ignore = "needs data/extracted/ps4/omega-eu"]
fn omegas_vineta_k_glass_weights_its_grab_by_the_pictures_alpha() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted/ps4");
    let entry = "Data/environments/01_vineta_k/track.final.rcsmodel";
    let mut archives = Vec::new();
    for dir in ["omega-eu", "omega-eu-patch"] {
        for i in 0..10 {
            let path = root.join(dir).join("uroot").join(format!("data0{i}.psarc"));
            if let Ok(archive) = oag_assets::psarc::Archive::open_file(&path) {
                archives.push(archive);
            }
        }
    }
    let Some(at) = archives.iter().position(|a| a.contains(entry)) else {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but Omega's Vineta K is missing"
        );
        return;
    };
    let blob = archives[at].read_path(entry).expect("the model");
    let (model, _) = psp2::build("omega vineta", &blob, None, &mut |p| {
        archives.iter_mut().find_map(|a| a.read_path(p).ok())
    })
    .expect("builds");
    assert_glass_reads_the_pictures_alpha("omega vineta", &model);
    assert_glass_bends_by_its_normal_map("omega vineta", &model);
}
