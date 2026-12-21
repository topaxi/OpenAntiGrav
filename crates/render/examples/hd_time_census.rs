//! Which of HD's drawn material slots run a program that reads the engine's `time`, and
//! which of those our scene gives no animation path.
//!
//! ```sh
//! cargo run -p oag-render --example hd_time_census -- data/images/hdfury-ps3-eu-dec.iso
//! ```
//!
//! One TSV row per slot and circuit: whether the resolved vertex and fragment block
//! declare `time`, and the animation path our built model carries for the slot. `track`
//! is a texture-transform track, `rate` an emissive entry the clock moves, `program` an
//! emissive program mode (its own shader path, which may or may not use the clock), `role` a
//! slot role bit whose shader path reads a clock. A row with the first three zero and `role`
//! `-` is a candidate for a surface drawn still, to be checked, not a proof.
//! `vertex_shape` says whether the vertex block's clock read is the multiply-add
//! `oag_rcs::rcsmaterial::vertex::Program::clock_rate` understands.

use std::collections::BTreeMap;

use oag_mesh::mesh::{self, slots};
use oag_rcs::rcsmaterial::{Declared, vertex};

/// `~crc32("time")`.
const TIME: u32 = 0x906b_67ba;
/// `~crc32("uv1")`, the first texture coordinate attribute.
const PRIMARY_UV: u32 = 0x4272_14fc;

/// Slot role bits whose shader path reads a clock.
const CLOCKED_ROLES: [(u32, &str); 5] = [
    (
        slots::CLOCK_SCROLL_RING | slots::CLOCK_SCROLL_HALO,
        "clock_scroll",
    ),
    (slots::MAG_WAVE, "mag_wave"),
    (slots::MAG_LOOP, "mag_loop"),
    (slots::LIGHT_CONE, "light_cone"),
    (slots::HOLO_BILLBOARD, "holo_billboard"),
];

const ARCHIVES: [&str; 5] = ["DATA02", "DATA00", "DATA03", "DATA05", "DATA06"];
const ENVIRONMENTS: [&str; 16] = [
    "amphiseum",
    "modesto_heights",
    "talons_junction",
    "tech_de_ra",
    "zone_1",
    "zone_2",
    "zone_3",
    "zone_4",
    "01_vineta_k",
    "02_track",
    "03_track",
    "04_chenghou_project",
    "05_ubermall",
    "10_sebenco_climb",
    "12_sol_2",
    "15_anulpha_pass",
];

fn main() -> anyhow::Result<()> {
    let image = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "data/images/hdfury-ps3-eu-dec.iso".into());
    println!(
        "circuit\tslot\tmaterial\ttris\tvertex_time\tfragment_time\tvertex_shape\ttrack\trate\tprogram\trole\tvertex_block\tfragment_block\tmaterial_path"
    );
    let mut materials: BTreeMap<String, Option<Vec<u8>>> = BTreeMap::new();
    for environment in ENVIRONMENTS {
        let entry = format!("/data/environments/{environment}/track.vex");
        let Some((spec, data)) = ARCHIVES.iter().find_map(|a| {
            let spec = format!("{image}:PS3_GAME/USRDIR/{a}.PSARC");
            mesh::read_blob(&spec, &entry).ok().map(|d| (spec, d))
        }) else {
            eprintln!("{environment}: not found");
            continue;
        };
        let Some(geometry) = mesh::rcs::sibling_geometry(&spec, &entry, &data) else {
            eprintln!("{environment}: no sibling .rcsmodel");
            continue;
        };
        let source = oag_rcs::rcsmodel::Model::parse(&geometry)?;
        let Some((model, _)) = mesh::rcs::scene_from(
            &spec,
            &entry,
            &data,
            oag_display::scene_store::SceneStore::default(),
            Default::default(),
        )?
        else {
            continue;
        };
        let mut triangles: BTreeMap<usize, usize> = BTreeMap::new();
        for draw in model
            .draws
            .iter()
            .chain(&model.alpha_tested_draws)
            .chain(&model.transparent_draws)
        {
            if let Some(slot) = draw.texture {
                *triangles.entry(slot).or_default() +=
                    (draw.range.end - draw.range.start) as usize / 3;
            }
        }
        for (slot, tris) in triangles {
            let (Some(material), Some(Some(variant))) = (
                source.materials.get(slot),
                model.material_variants.get(slot),
            ) else {
                continue;
            };
            let read = materials.entry(material.name.clone()).or_insert_with(|| {
                ARCHIVES.iter().find_map(|a| {
                    let spec = format!("{image}:PS3_GAME/USRDIR/{a}.PSARC");
                    mesh::read_blob(&spec, &material.name).ok()
                })
            });
            let Some(blob) = read else { continue };
            let declares = |offset: usize| {
                Declared::parse(blob, offset).filter(|d| d.parameters.contains(&TIME))
            };
            let vertex_time = declares(variant.vertex.offset);
            let fragment_time = declares(variant.fragment.offset);
            if vertex_time.is_none() && fragment_time.is_none() {
                continue;
            }
            let shape = vertex_time
                .as_ref()
                .and_then(|d| {
                    let (_, register, _) =
                        *d.parameter_patches.iter().find(|(h, ..)| *h == TIME)?;
                    let program = vertex::Program::parse(blob, variant.vertex.offset)?;
                    program.clock_rate(u32::from(register).checked_sub(256)?, PRIMARY_UV)
                })
                .map_or("other", |_| "mad");
            let packed = model
                .material_slots
                .get(slot)
                .copied()
                .unwrap_or(slots::DEFAULT);
            let index = slots::material_index(packed);
            let emissive = index.checked_sub(1).and_then(|i| {
                model
                    .materials
                    .get(i as usize)
                    .map(oag_mesh_render::mesh_render::encode::row)
            });
            println!(
                "{environment}\t{slot}\t{}\t{tris}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:#x}\t{:#x}\t{}",
                material
                    .name
                    .rsplit('/')
                    .next()
                    .unwrap_or(&material.name)
                    .trim_end_matches(".rcsmaterial"),
                u8::from(vertex_time.is_some()),
                u8::from(fragment_time.is_some()),
                if vertex_time.is_some() { shape } else { "-" },
                model.material_anim.get(slot).copied().unwrap_or(0),
                emissive.map_or(0.0, |e| e.rate),
                emissive.map_or(0.0, |e| e.program[0]),
                CLOCKED_ROLES
                    .iter()
                    .find(|&&(bits, _)| packed & bits != 0)
                    .map_or("-", |&(_, name)| name),
                variant.vertex.offset,
                variant.fragment.offset,
                material.name,
            );
        }
    }
    Ok(())
}
