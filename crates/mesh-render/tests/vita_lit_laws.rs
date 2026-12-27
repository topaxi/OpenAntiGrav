//! What the 2048 circuits' lit material files author against what their draws built to
//! (`docs/formats/2048-material-params.md`, "The files that compile the program-40 law" and "The
//! lit walls' own emissive"). Read by `omega_transparency_ground_truth`'s walk of every circuit.
//!
//! The names below are the ones the fragment programs declare, written here apart from the
//! loader's own table, so a file dropped or renamed there fails.

use oag_mesh::mesh::{GpuVertex, Model, TextureSlots, slots};
use oag_mesh_render::mesh_render::encode::{self, Program};
use oag_rcs::rcsmaterial::name_hash;
use oag_rcs::rcsmodel::psp2::{self, material::Material};

/// `(file, colour, normal, fourth picture, second lane, exponent, specular tint)`.
type Phong = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    f32,
    &'static str,
    &'static str,
);
/// The second lane of the one program that covers by its normal map's alpha.
const COVERS: f32 = 6.0;
/// What the second lane adds for a program without the `s.w` terms.
const NO_SHADOW_LOBE: f32 = 8.0;
#[rustfmt::skip]
const PHONG: [Phong; 11] = [
    ("fc16_phong_alpha_normal_specpow", "DiffuseMap", "NormalMap", "", 0.0, "SpecPower", ""),
    ("fc16_phong_alphaspec_normal_emissive", "DiffuseMap", "NormalMap", "EmissiveMap", 1.0, "SpecPower", ""),
    ("fc18_phong_alpha_tintspec_normal_specpow", "DiffuseMap", "NormalMap", "", 0.0, "SpecPower", "SpecTint"),
    ("fc16_phong_alpha_tintspec_normal_alpha_alpha_specpow", "DiffuseMap", "NormalMap", "", COVERS, "SpecPower", "SpecTint"),
    ("fc16_effects_cg_reflection", "DiffuseTexture", "", "REFECT_TEXTURE", 7.0 + NO_SHADOW_LOBE, "", ""),
    ("diffuse_normal_specular", "Texture1", "Texture2", "", 0.0, "Constant1", ""),
    ("track_surface", "DiffuseTexture", "NormalTexture", "EmissiveTexture", 1.0, "SpecularPower", "SpecularColour"),
    ("track_surface_no_emissive", "DiffuseTexture", "NormalTexture", "", 0.0, "SpecularPower", "SpecularColour"),
    ("track_wall", "DiffuseTexture", "NormalTexture", "", 0.0, "SpecularPower", "SpecularColour"),
    ("track_coloured_specular", "Diffuse", "Normal", "Specular", 2.0, "", ""),
    ("track_coloured_specular_alpha4glow", "Texture1", "NormalMap", "Specular", 3.0, "", ""),
];
/// The exponent of a program that declares no uniform for it: its literal word 2.
const LITERAL: f32 = 32.0;

/// `(file, colour, third picture, tint, program, second lane)`.
const ADDS: [(&str, &str, &str, &str, Program, f32); 5] = [
    (
        "fc07_lambert_emmisive",
        "DiffuseMap",
        "EmissiveMap",
        "Tint",
        Program::EmissiveAdd,
        1.0,
    ),
    (
        "fc06_lambert_emmissive_alpha",
        "DiffuseMap",
        "",
        "Tint",
        Program::PictureAdd,
        2.0,
    ),
    (
        "fc06_effects_vscroll_emissive_alpha",
        "EmissiveMap",
        "",
        "Constant1",
        Program::PictureAdd,
        2.0,
    ),
    (
        "fc06_lambert_emissive",
        "DiffuseMap",
        "",
        "",
        Program::PictureAdd,
        3.0,
    ),
    (
        "fc06_phong_alphaemis_alpha",
        "DiffuseAlphaMap",
        "",
        "",
        Program::PictureAdd,
        1.0,
    ),
];

/// One draw's row and pictures: the colour, third and fourth bindings' labels, then the row's
/// program, second lane and tint and its exponent as bits.
type Reading = (String, String, String, [u32; 6]);

fn bits(program: f32, lane: f32, tint: [f32; 3], power: f32) -> [u32; 6] {
    [program, lane, tint[0], tint[1], tint[2], power].map(f32::to_bits)
}

/// The file's stem and what a material of one of the families should draw as.
fn authored(material: &Material) -> Option<(&'static str, Reading)> {
    let stem = material.name.rsplit(['/', '\\']).next()?;
    let stem = stem.to_ascii_lowercase().replace(".rcsmaterial", "");
    let picture = |name: &str| {
        material
            .sampler(name_hash(name))
            .map_or_else(String::new, str::to_ascii_lowercase)
    };
    let tint = |name: &str| match material.param(name_hash(name)).as_deref() {
        Some([r, g, b, ..]) => [*r, *g, *b],
        _ => [1.0; 3],
    };
    if let Some(&(file, colour, normal, fourth, lane, power, specular)) =
        PHONG.iter().find(|f| f.0 == stem)
    {
        // Amphiseum's `track_wall` is another program under the name, with other samplers.
        material.sampler(name_hash(if normal.is_empty() { colour } else { normal }))?;
        let fourth = picture(fourth);
        let lane = if fourth.is_empty() && lane != COVERS {
            0.0
        } else {
            lane
        };
        let exponent = material
            .param(name_hash(power))
            .and_then(|v| v.first().copied())
            .unwrap_or(LITERAL);
        let row = bits(
            Program::VitaPhongSpecPow.lane(),
            lane,
            tint(specular),
            exponent,
        );
        return Some((file, (picture(colour), picture(normal), fourth, row)));
    }
    let &(file, colour, third, tinted, program, lane) = ADDS.iter().find(|f| f.0 == stem)?;
    let row = bits(program.lane(), lane, tint(tinted), 0.0);
    Some((file, (picture(colour), picture(third), String::new(), row)))
}

/// One model's families: the readings its files author, and the readings of its draws.
pub struct LitLaws {
    authored: Vec<(&'static str, Reading)>,
    drawn: Vec<Reading>,
}

impl LitLaws {
    pub fn of(blob: &[u8], model: &Model) -> Self {
        let file = psp2::parse(blob).expect("the model parses");
        let mut used: Vec<usize> = file.submeshes.iter().filter_map(|s| s.material).collect();
        used.sort_unstable();
        used.dedup();
        let mut wanted: Vec<_> = used
            .into_iter()
            .filter_map(|at| authored(&file.materials[at]))
            .collect();
        let rows = encode::rows(&model.materials);
        let label = |slots: &TextureSlots, at: usize| {
            slots
                .get(at)
                .and_then(Option::as_ref)
                .map_or_else(String::new, |t| t.label.to_ascii_lowercase())
        };
        let mut drawn = Vec::new();
        for draw in model
            .draws
            .iter()
            .chain(&model.transparent_draws)
            .chain(&model.alpha_tested_draws)
        {
            let Some(at) = draw.texture else { continue };
            let first: &GpuVertex =
                &model.vertices[model.indices[draw.range.start as usize] as usize];
            let index = slots::material_index(first.slots) as usize;
            let Some(row) = index.checked_sub(1).and_then(|i| rows.get(i)) else {
                continue;
            };
            // These two programs' tint rides the vertex.
            let on_vertex = [
                (Program::EmissiveAdd.lane(), 1.0),
                (Program::PictureAdd.lane(), 2.0),
            ]
            .contains(&(row.program[0], row.program[1]));
            let tint = if on_vertex {
                let [r, g] = first.texcoord2;
                [r, g, first.specular_exponent]
            } else {
                row.tint
            };
            let power = if row.program[0] == Program::VitaPhongSpecPow.lane() {
                first.specular_exponent
            } else {
                row.offset
            };
            drawn.push((
                label(&model.textures, at),
                label(&model.pad_masks, at),
                label(&model.wave_maps, at),
                bits(row.program[0], row.program[1], tint, power),
            ));
        }
        wanted.sort();
        wanted.dedup();
        drawn.sort();
        drawn.dedup();
        Self {
            authored: wanted,
            drawn,
        }
    }
}

/// Every material of the families that a submesh names is drawn by some draw with its own
/// program's row and pictures, and every file of `families` is seen on some circuit.
pub fn every_family_draws_what_it_authors(walks: &[(String, LitLaws)], families: &[&str]) {
    let mut seen = std::collections::BTreeMap::<&str, usize>::new();
    let mut missing = Vec::new();
    for (path, laws) in walks {
        for (file, reading) in &laws.authored {
            *seen.entry(file).or_default() += 1;
            if !laws.drawn.contains(reading) {
                missing.push(format!("{path}: {file} {reading:?}"));
            }
        }
    }
    println!("lit families: {seen:?}");
    assert!(
        missing.is_empty(),
        "{} missing\n{}",
        missing.len(),
        missing.join("\n")
    );
    let unseen: Vec<_> = families.iter().filter(|f| !seen.contains_key(*f)).collect();
    assert!(unseen.is_empty(), "no circuit draws {unseen:?}");
}
