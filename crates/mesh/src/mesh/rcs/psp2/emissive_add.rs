//! 2048's `diffuse_normal_specular_emmissive_alpha`: an emissive add **outside the light**.
//!
//! The family's fragment program (`f7b139cf...`, read from Vita3K's cached SPIR-V,
//! `docs/formats/2048-material-params.md`, "The emissive add of the `*_emmissive_alpha`
//! family") ends on `mix(fog, spec + Texture2Alpha.rgb^2 * Constant1 + lit * D^2, vis)`. The
//! emissive term is neither lit nor shadowed, so a dark baked panel still glows: Vineta K's
//! blue floor panels (`Constant1` = `(0, 0.769, 0.992)`).
//!
//! **The plain `diffuse_normal_specular_emmissive` is the same add with a different mask**
//! (programs `a17f5c52...` vertex-lit and `419db654...` lightmapped, same walk, conf 70):
//! `Texture2.a * Constant1`, `Texture2` being the normal map, whose alpha is the glow mask and is
//! not squared. It is the family of Vineta K's floor panels. `AddKind::AlphaMask`
//! selects it.
//!
//! **`fc10_Lambert_2UV_Emissive` is a window with a reflection map** (`docs/formats/2048-material-params.md`,
//! "The reflective window and the awning"): every lit and ambient-only program of the file ends
//! `fog(light * D^2 + D.a * R^2)`, `R` the `ReflectMap` read at `0.5 + 0.5 * reflect(-V, N).xy`
//! with the view vector and the normal in world space (`AddKind::ReflectMap`).
//!
//! **`dc_diffusetexturealphaemissive` adds its own picture's square** (Moa Therma's Feisar
//! awnings, `docs/formats/2048-material-params.md`, "The reflective window and the awning"): its lit programs end
//! `mad light, D^2, D^2` before the fog and write the texel's alpha out, so `rgb = D^2 * (light + 1)`
//! and the awning's alpha is the picture's (`AddKind::PictureAdd`). Omega's vertex-lit program does
//! the same on the sampled texel (`docs/ghidra/functions/ps4-omega-eu/lightmap-prelit.md`,
//! "The vertex-lit permutation").
//!
//! **Four Lambert files add an emissive the same way** (`docs/formats/2048-material-params.md`, "The
//! lit walls' own emissive"): `fc07_lambert_emmisive` its `EmissiveMap`'s square times `Tint` (`AddKind::VertexTinted`),
//! `fc06_lambert_emmissive_alpha` the picture's alpha times `Tint` (`AddKind::PictureAlpha`; so does
//! `fc06_effects_vscroll_emissive_alpha`, the scrolled waterfalls, with `Constant1`),
//! `fc06_lambert_emissive` the picture's own square (`AddKind::OwnPicture`), and `fc06_phong_alphaemis_alpha` that square
//! by the picture's alpha (`AddKind::PictureByAlpha`), which `cf_alpha4glow` compiles too
//! (`docs/rendering/shader-census.md`, "One program under two file names").
//! `fc06_lambert_emissive` is also read on Omega (`docs/formats/rcsmaterial.md`,
//! "Omega's `fc06_lambert_emissive`"), and `fc06_lambert_emmissive_alpha` shares Omega's pixel
//! programs with `diffuse_emissive_alpha` (the census page), so both apply there.
//!
//! The picture rides the third binding ([`crate::mesh::Model::pad_masks`]), the tint is one
//! glow-table entry of `AddKind::EmissiveAdd`, and `shade.wesl` joins the term to the pad glow
//! it already adds after the light.
//!
//! **The track's `fc16_phong_alphaspec_normal_emissive` adds its `EmissiveMap` squared, untinted**
//! (`docs/formats/gxp.md`, "`fc16_phong_alphaspec_normal_emissive` adds its emissive map"): every
//! lit program of the file ends `mad out, E, E, light * D^2` before the specular and the fog, and
//! the material declares no tint uniform, so the entry's tint is one. It is the road and wall of
//! the 2048 circuits' track surface (Altima's teal panel outlines).
//!
//! **Chenghou's `diffuse_normal_specular_emmissivenew` is the plain family with the samplers
//! renamed**: `Norm` is the `_ne` map whose alpha is the mask, `Texture1` the `_cs` colour that is
//! listed second, so the colour is named rather than the first texture listed (the first is the
//! normal map; `docs/formats/gxp.md`, "`diffuse_normal_specular_emmissivenew`"). Omega's plain
//! family has the same shape on its own programs and takes the plain member; its `_emmissive_alpha`
//! programs are unread, so that member stays Vita only.

use std::sync::Arc;

use oag_rcs::rcsmaterial::name_hash;
use oag_rcs::rcsmodel::psp2::{self, material::Material};

use super::{Report, banner_art, pair_scroll, two_taps};
use crate::mesh::material::{AddKind, GlowWeight, Material as Described, Surface};
use crate::mesh::rcs::Textures;
use crate::mesh::{ModelTexture, slots};

/// One admitted material: its glow-table slot (entry index plus one) and its mask map, which a
/// term read off the picture's own alpha ([`super::alpha_emissive`]) does not have.
pub(super) struct Add {
    pub slot: u32,
    pub texture: Option<Arc<ModelTexture>>,
    /// The `.gxt` the colour is drawn from when the material's first listed texture is the mask
    /// itself ([`Kind::colour`]).
    pub colour: Option<String>,
    /// Whether the family's program reads the picture's alpha as the surface's own
    /// ([`AddKind::ReflectMap`] gates by it, [`AddKind::PictureAdd`] writes it out), which takes
    /// the alpha lane of a Vita slot word.
    pub alpha_gated: bool,
    /// Whether the third binding takes the packed attribute's first pair and the colour its
    /// second (a screen's cell, a two-pair sign's moving picture).
    pub swapped: bool,
    /// Whether the vertex's `VertexColour1` rides the colour lane, to tint the moving picture.
    pub vertex_tint: bool,
    /// The material's own tint, carried on its vertices in place of a glow-table row: one circuit
    /// authors up to 166 of them (`AddKind::reads_vertex_tint`).
    pub authored_tint: Option<[f32; 3]>,
    /// Added to the second coordinate pair's `v`.
    pub phase: f32,
    /// Whether the program declares no light, so the vertices are drawn unlit.
    pub unlit: bool,
}

/// Per material, the add it draws. [`super::shield_lightning`] fills in the same table: both ride
/// the third binding and one glow-table entry.
#[derive(Default)]
pub(super) struct Plan {
    pub adds: Vec<Option<Add>>,
}

impl Plan {
    pub fn of(&self, material: Option<usize>) -> Option<&Add> {
        self.adds.get(material?)?.as_ref()
    }

    /// The vertex bits that select this material's glow-table entry; `0` for any other.
    pub fn role(&self, material: Option<usize>) -> u32 {
        self.of(material)
            .map_or(0, |a| a.slot << slots::MATERIAL_SHIFT)
    }

    /// The two coordinate pairs a packed attribute gives `material`, `(first, second)`: a
    /// screen's `.zw` is its picture's and its `.xy` the cell's.
    pub fn packed(&self, material: Option<usize>, [a, b, c, d]: [f32; 4]) -> ([f32; 2], [f32; 2]) {
        let add = self.of(material);
        if add.is_some_and(|a| a.swapped) {
            ([c, d], [a, b])
        } else {
            ([a, b], [c, d + add.map_or(0.0, |a| a.phase)])
        }
    }

    /// The `(colour, specular_exponent)` of a vertex whose moving picture `VertexColour1` tints;
    /// `None` for any other. The colour lane takes it, interpolating as the program's varying
    /// does, and `mesh.wesl`'s mode 39 reads the base picture as untinted. A `NOVAColor` vertex
    /// (`sun_mask` 2 and up) keeps its light there, and the tint rides the flat specular lane
    /// as `r << 16 | g << 8 | b`, which `f32` holds exactly.
    pub fn vertex_tint(
        &self,
        material: Option<usize>,
        colour1: Option<&[u8; 4]>,
        (colour, sun_mask): ([f32; 4], f32),
    ) -> Option<([f32; 4], f32)> {
        let &[r, g, b, _] = colour1?;
        self.of(material).filter(|a| a.vertex_tint)?;
        let byte = |c: u8| f32::from(c) / 255.0;
        Some(if sun_mask >= 2.0 {
            let packed = u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b);
            (colour, packed as f32)
        } else {
            (
                [byte(r), byte(g), byte(b), colour[3]],
                crate::mesh::DEFAULT_SPECULAR_EXPONENT,
            )
        })
    }

    /// The `(texcoord2, specular_exponent)` lanes of a vertex whose material's tint rides them,
    /// `rg` and `b`; the lanes given for any other. The materials that do so read neither.
    pub fn authored_tint(
        &self,
        material: Option<usize>,
        lanes: ([f32; 2], f32),
    ) -> ([f32; 2], f32) {
        self.of(material)
            .and_then(|a| a.authored_tint)
            .map_or(lanes, |[r, g, b]| ([r, g], b))
    }

    /// Whether any material rides the third binding.
    pub fn any(&self) -> bool {
        self.adds.iter().flatten().any(|a| a.texture.is_some())
    }

    /// The path this material's colour is drawn from, when its own program says it is not the
    /// first texture listed.
    pub fn colour(&self, material: Option<usize>) -> Option<&str> {
        self.of(material)?.colour.as_deref()
    }

    /// Whether this material's term is gated by the diffuse alpha, so its slot word reads lane 3.
    pub fn alpha_gated(&self, material: Option<usize>) -> bool {
        self.of(material).is_some_and(|a| a.alpha_gated)
    }

    /// The mask map this material binds third, when it has one.
    pub fn mask(&self, material: Option<usize>) -> Option<&Arc<ModelTexture>> {
        self.of(material)?.texture.as_ref()
    }
}

/// One member of the family: the sampler whose alpha is the mask, the glow-table mode that says
/// how, and the sampler that carries the colour when it is not the first texture listed.
struct Kind {
    /// The sampler whose picture rides the third binding; `None` for a term of the first
    /// binding's own.
    mask: Option<&'static str>,
    kind: AddKind,
    colour: Option<&'static str>,
    /// The uniform the tint is read from; `None` where the program multiplies by nothing (one).
    tint: Option<&'static str>,
    /// Whether Omega's programs of the same file were read and agree.
    ps4: bool,
    /// The uniform that scrolls the second pair's `v`, in cells of `v` a second; `None` where
    /// the program leaves it still.
    scroll: Option<&'static str>,
}

/// The uniform a speed pad material tints its glow by: 2048's own circuits' `speed_pads` and the
/// HD-lineage circuits' `speedup_material`.
fn speed_pad_tint(material: &str) -> Option<&'static str> {
    match super::circuit_pads::material_stem(material).as_str() {
        "speed_pads" => Some("W_Cycle"),
        "speedup_material" => Some("Colour"),
        _ => None,
    }
}

fn kind_of(material: &Material, ps4: bool) -> Option<Kind> {
    let stem = material
        .name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(&material.name);
    let stem = stem.trim_suffix(".rcsmaterial");
    // `videoscreen_*`: the cell overlay multiplies the screen before the square (fragment
    // programs, `docs/formats/2048-material-params.md`, "The video screens' cell overlay"). The
    // scrolling variant names the cell `EmissiveMap` and its vertex program moves the cell's `v`
    // by `-time * TimeScaler` ("The scrolling variant").
    // `fc02_effects_uscroll_scanlines_emissive` is the scrolling variant's program under another
    // name: the same vertex lines moving the first pair's `v` by `-time * TimeScaler`, the same
    // `fog(D^2 * E^2)` fragment, its `EmissiveMap` the scanlines ("The scrolling variant", "The
    // scanline sheet").
    let scanlines = stem.eq_ignore_ascii_case("fc02_effects_uscroll_scanlines_emissive");
    if !ps4
        && (scanlines
            || stem
                .get(..12)
                .is_some_and(|p| p.eq_ignore_ascii_case("videoscreen_")))
    {
        let still = material.sampler(name_hash("ScreenCellTexture")).is_some();
        let scrolling = !still
            && material.sampler(name_hash("EmissiveMap")).is_some()
            && material.param(name_hash("TimeScaler")).is_some();
        if still || scrolling {
            return Some(Kind {
                mask: Some(if still {
                    "ScreenCellTexture"
                } else {
                    "EmissiveMap"
                }),
                kind: AddKind::ScreenCell,
                colour: None,
                tint: None,
                ps4: false,
                scroll: scrolling.then_some("TimeScaler"),
            });
        }
    }
    // Its own two samplers on one coordinate pair, `E^2 * D.a` added after the light: the programs of
    // `jd_landinglights` with the second sampler left still
    // (`docs/rendering/shader-census.md`, "One program under two file names").
    if !ps4 && stem.eq_ignore_ascii_case("fc07_diffuse_glow_asemissive") {
        return Some(Kind {
            mask: Some("glowTexture"),
            kind: AddKind::MaskByBaseAlpha,
            colour: None,
            tint: None,
            ps4: false,
            scroll: None,
        });
    }
    let names_alpha_sampler = material.sampler(name_hash("Texture2Alpha")).is_some();
    if (ps4 || !names_alpha_sampler)
        && stem.eq_ignore_ascii_case("diffuse_normal_specular_emmissive_alpha")
    {
        // Omega's Detonator pad (`gcn_dump` of the lit-by-ambient block, 60 instructions):
        // `Constant1 * Texture2.a + constantAmbientColour * Texture1.rgb`, then fog. The mask
        // is the `_ne` alpha **unsquared**, which is the plain family's reading, not the Vita
        // program's `Texture2Alpha.rgb^2`. Only the block that takes no sun was read. A Vita file
        // that names `Texture2` and no `Texture2Alpha` (2048's Detonator pad) takes the same
        // reading, **inherited from Omega**: its own program is unread.
        Some(Kind {
            mask: Some("Texture2"),
            kind: AddKind::AlphaMask,
            colour: None,
            tint: Some("Constant1"),
            ps4: true,
            scroll: None,
        })
    } else if stem.eq_ignore_ascii_case("diffuse_normal_specular_emmissive_alpha") {
        Some(Kind {
            mask: Some("Texture2Alpha"),
            kind: AddKind::EmissiveAdd,
            colour: None,
            tint: Some("Constant1"),
            ps4: false,
            scroll: None,
        })
    } else if stem.eq_ignore_ascii_case("diffuse_normal_specular_emmissive") {
        Some(Kind {
            mask: Some("Texture2"),
            kind: AddKind::AlphaMask,
            colour: None,
            tint: Some("Constant1"),
            ps4: true,
            scroll: None,
        })
    } else if stem.eq_ignore_ascii_case("diffuse_normal_specular_emmissivenew") {
        // Chenghou's: the mask is `Norm`'s alpha and the colour is `Texture1`, listed second.
        Some(Kind {
            mask: Some("Norm"),
            kind: AddKind::AlphaMask,
            colour: Some("Texture1"),
            tint: Some("Constant1"),
            ps4: false,
            scroll: None,
        })
    } else if super::circuit_pads::material_stem(&material.name) == "weapon_pads" {
        // The pads' light bars: `W_Cycle * Texture2.a + light`, read on Omega's own pixel
        // programs and on all 243 of 2048's that declare `W_Cycle`
        // (`docs/rendering/pads.md`, "2048 and Omega").
        Some(Kind {
            mask: Some("Texture2"),
            kind: AddKind::AlphaMask,
            colour: None,
            tint: Some("W_Cycle"),
            ps4: true,
            scroll: None,
        })
    } else if let Some(tint) = speed_pad_tint(&material.name) {
        // The speed pads' glow: the same `Texture2.a * colour + light` end, the material's own
        // authored colour, never rewritten at run time (`docs/rendering/pads.md`, "2048 and
        // Omega speed pads").
        Some(Kind {
            mask: Some("Texture2"),
            kind: AddKind::AlphaMask,
            colour: None,
            tint: Some(tint),
            ps4: true,
            scroll: None,
        })
    } else if stem.eq_ignore_ascii_case("fc10_lambert_2uv_emissive")
        || stem.eq_ignore_ascii_case("windowsdiffusespecular_emissivenormal_mirror_brown_temp")
    {
        // Moa Therma's glass facades; the file ships in the base circuits' packages too.
        // Subway's window file compiles the same programs and spells the sampler `REFECT`.
        Some(Kind {
            mask: Some(if stem.eq_ignore_ascii_case("fc10_lambert_2uv_emissive") {
                "ReflectMap"
            } else {
                "REFECT_TEXTURE"
            }),
            kind: AddKind::ReflectMap,
            colour: None,
            tint: None,
            ps4: false,
            scroll: None,
        })
    } else if stem.eq_ignore_ascii_case("fc06_lambert_scalar_emissive_alpha") {
        // The canopies, hedges and ballustrades: `D^2 * (light + Constant1)` on every permutation,
        // lightmapped or not, `Constant1` one scalar (`docs/formats/2048-material-params.md`, "The
        // canopy's colour").
        Some(Kind {
            mask: None,
            kind: AddKind::PictureAdd,
            colour: None,
            tint: Some("Constant1"),
            ps4: false,
            scroll: None,
        })
    } else if stem.eq_ignore_ascii_case("fc07_lambert_emmisive") {
        Some(Kind {
            mask: Some("EmissiveMap"),
            kind: AddKind::VertexTinted,
            colour: None,
            tint: Some("Tint"),
            ps4: false,
            scroll: None,
        })
    } else if stem.eq_ignore_ascii_case("fc06_lambert_emmissive_alpha") {
        Some(Kind {
            mask: None,
            kind: AddKind::PictureAlpha,
            colour: None,
            tint: Some("Tint"),
            ps4: true,
            scroll: None,
        })
    } else if stem.eq_ignore_ascii_case("fc06_effects_vscroll_emissive_alpha") {
        // Altima's waterfalls and the foam where they land: `D^2 * light + D.a * Constant1` on every
        // race permutation, `D` the scrolled `EmissiveMap` (`docs/rendering/water.md`, "The
        // waterfalls and their foam").
        Some(Kind {
            mask: None,
            kind: AddKind::PictureAlpha,
            colour: None,
            tint: Some("Constant1"),
            ps4: false,
            scroll: None,
        })
    } else if stem.eq_ignore_ascii_case("diffuse_texture_emissivealphascalar_colourtint") {
        // The rail and gantry lamps: `D^2 * light + D.a * Constant2 * ColourTint1`, `Constant2` 1 on
        // every instance (`docs/formats/2048-material-params.md`, "The trackside lamps").
        Some(Kind {
            mask: None,
            kind: AddKind::PictureAlpha,
            colour: None,
            tint: Some("ColourTint1"),
            ps4: false,
            scroll: None,
        })
    } else if stem.eq_ignore_ascii_case("fc06_lambert_emissive") {
        // Omega's pixel programs end the same way (`docs/formats/rcsmaterial.md`, "Omega's
        // `fc06_lambert_emissive`"); Omega Tower's gantry quad is one of them.
        Some(Kind {
            mask: None,
            kind: AddKind::OwnPicture,
            colour: None,
            tint: None,
            ps4: true,
            scroll: None,
        })
    } else if stem.eq_ignore_ascii_case("fc05_simplecolouremissive") {
        // Its picture is its own constant (`flat_constant`), which the lit programs add once more.
        Some(Kind {
            mask: None,
            kind: AddKind::OwnPicture,
            colour: None,
            tint: None,
            ps4: false,
            scroll: None,
        })
    } else if stem.eq_ignore_ascii_case("fc06_phong_alphaemis_alpha")
        || stem.eq_ignore_ascii_case("cf_alpha4glow")
        || stem.eq_ignore_ascii_case("fc06_lambert_alphaemis_multiply")
        || stem.eq_ignore_ascii_case("cf_alpha4emissive")
    {
        Some(Kind {
            mask: None,
            kind: AddKind::PictureByAlpha,
            colour: None,
            tint: None,
            ps4: false,
            scroll: None,
        })
    } else if stem.eq_ignore_ascii_case("dc_diffusetexturealphaemissive") {
        // Moa Therma's Feisar awnings. Omega's vertex-lit program ends the same way.
        Some(Kind {
            mask: None,
            kind: AddKind::PictureAdd,
            colour: None,
            tint: None,
            ps4: true,
            scroll: None,
        })
    } else {
        None
    }
}

/// The key of the programs `material`'s file compiles (`oag_rcs::program_key`).
pub(super) fn program_of(material: &Material, textures: Textures<'_>) -> Option<u64> {
    textures(&material.name).and_then(|file| oag_rcs::program_key::gxp_fragments(&file))
}

/// Admits each family material that names `Texture2Alpha` and carries `Constant1` and whose
/// picture decodes, writing its glow-table entry into `emissive`. Empty on a PS4 model.
pub(super) fn plan(
    decoded: &psp2::Model,
    ps4: bool,
    emissive: &mut Vec<Described>,
    textures: Textures<'_>,
    report: &mut Report,
) -> Plan {
    let mut out = Plan::default();
    let mut cache: std::collections::HashMap<String, Option<Arc<ModelTexture>>> =
        std::collections::HashMap::new();
    for material in &decoded.materials {
        out.adds.push(None);
        // The programs `two_taps` reads declare no light but `and_waterfall`'s; `pair_scroll`'s
        // keep theirs.
        let tapped = two_taps::of(material, ps4, textures);
        let unlit = tapped
            .as_ref()
            .is_some_and(|r| !matches!(r.surface, Surface::BubbleFall { .. }));
        let banner = || {
            (!ps4)
                .then(|| banner_art::of(decoded, out.adds.len() - 1, material, textures))
                .flatten()
        };
        let paired = tapped.or_else(banner).or_else(|| {
            (!ps4 || pair_scroll::read_on_ps4(material))
                .then(|| pair_scroll::of(material))
                .flatten()
        });
        if let Some(reading) = paired {
            let index = out.adds.len() - 1;
            out.adds[index] = admit_pair(
                index, reading, emissive, &mut cache, textures, report, unlit,
            );
            continue;
        }
        let Some(Kind {
            mask: sampler,
            kind,
            colour,
            tint,
            scroll,
            ..
        }) = kind_of(material, ps4).filter(|k| !ps4 || k.ps4)
        else {
            continue;
        };
        let index = out.adds.len() - 1;
        let tint_named = tint.is_some();
        const UNIT: [f32; 3] = [1.0; 3];
        let path = match sampler {
            None => Some(None),
            Some(name) => material
                .sampler(name_hash(name))
                .filter(|p| !p.is_empty())
                .map(Some),
        };
        let (Some(path), Some(tint)) = (
            path,
            tint.map_or(Some(UNIT.to_vec()), |name| material.param(name_hash(name))),
        ) else {
            crate::mesh::rcs::census::claim(
                index,
                "emissive_add",
                crate::mesh::rcs::census::Outcome::NotDrawn,
            );
            report.emissive_add_unread += 1;
            continue;
        };
        // A picture's add tinted by a name is a scalar: the first lane, splat.
        let scalar = kind == AddKind::PictureAdd && tint_named;
        let channel = |i: usize| tint.get(if scalar { 0 } else { i }).copied().unwrap_or(0.0);
        let texture = match path {
            None => None,
            Some(path) => {
                let loaded = cache
                    .entry(path.to_string())
                    .or_insert_with(|| super::picture_memo::picture(path, textures, report))
                    .clone();
                if loaded.is_none() {
                    crate::mesh::rcs::census::claim(
                        index,
                        "emissive_add",
                        crate::mesh::rcs::census::Outcome::NotDrawn,
                    );
                    report.emissive_add_unread += 1;
                    continue;
                }
                loaded
            }
        };
        let authored = [channel(0), channel(1), channel(2)];
        let on_vertex = kind.reads_vertex_tint();
        let entry = Described::of(Surface::EmissiveAdd {
            kind,
            tint: if on_vertex { UNIT } else { authored },
            scroll: scroll
                .and_then(|name| material.param(name_hash(name)))
                .and_then(|v| v.first().copied())
                .unwrap_or(0.0),
        });
        let Some(slot) = slot_of(emissive, entry) else {
            crate::mesh::rcs::census::claim(
                index,
                "emissive_add",
                crate::mesh::rcs::census::Outcome::NotDrawn,
            );
            report.emissive_add_unread += 1;
            continue;
        };
        out.adds[index] = Some(Add {
            slot,
            texture,
            colour: colour
                .and_then(|name| material.sampler(name_hash(name)))
                .filter(|p| !p.is_empty())
                .map(str::to_string),
            alpha_gated: kind == AddKind::ReflectMap || kind == AddKind::PictureAdd,
            swapped: kind == AddKind::ScreenCell,
            vertex_tint: false,
            authored_tint: on_vertex.then_some(authored),
            phase: 0.0,
            unlit: false,
        });
        crate::mesh::rcs::census::claim(
            index,
            "emissive_add",
            crate::mesh::rcs::census::Outcome::Drawn,
        );
        report.emissive_add_materials += 1;
    }
    out
}

/// [`pair_scroll`]'s material as an add: its glow-table entry, the moving picture third and the
/// base named as the colour. `None`, counted unread, where the picture or a table slot is missing.
fn admit_pair(
    index: usize,
    reading: pair_scroll::Reading<'_>,
    emissive: &mut Vec<Described>,
    cache: &mut std::collections::HashMap<String, Option<Arc<ModelTexture>>>,
    textures: Textures<'_>,
    report: &mut Report,
    unlit: bool,
) -> Option<Add> {
    let texture = cache
        .entry(reading.moving.to_string())
        .or_insert_with(|| super::picture_memo::picture(reading.moving, textures, report))
        .clone();
    let vertex_tint = reading.weight == Some(GlowWeight::VertexColour);
    let entry = Described::of(reading.surface);
    let slot = texture
        .is_some()
        .then(|| slot_of(emissive, entry))
        .flatten();
    let outcome = if slot.is_some() {
        report.emissive_add_materials += 1;
        // The banners' second picture stands still.
        report.pair_scroll_materials +=
            usize::from(!matches!(reading.surface, Surface::GreyscaleColour { .. }));
        crate::mesh::rcs::census::Outcome::Drawn
    } else {
        report.emissive_add_unread += 1;
        crate::mesh::rcs::census::Outcome::NotDrawn
    };
    crate::mesh::rcs::census::claim(index, "emissive_add", outcome);
    Some(Add {
        slot: slot?,
        texture,
        colour: Some(reading.base.to_string()),
        alpha_gated: reading.alpha_out,
        swapped: reading.swapped,
        vertex_tint,
        authored_tint: None,
        phase: reading.phase,
        unlit,
    })
}

/// The slot (index plus one) of `entry` in `emissive`, appending it when no equal one is there;
/// `None` when the table is full.
pub(super) fn slot_of(emissive: &mut Vec<Described>, entry: Described) -> Option<u32> {
    let at = emissive.iter().position(|e| *e == entry).or_else(|| {
        (emissive.len() + 1 < crate::mesh::rcs::EMISSIVE_LIMIT).then(|| {
            emissive.push(entry);
            emissive.len() - 1
        })
    })?;
    u32::try_from(at + 1).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> Material {
        Material {
            name: name.to_string(),
            technique: None,
            textures: Vec::new(),
            lightmap: None,
            params: Vec::new(),
            samplers: Vec::new(),
            state: None,
        }
    }

    #[test]
    fn omegas_second_sampler_of_the_window_file_is_the_reflect_map() {
        // The sampler hash Omega's `fc10_lambert_2uv_emissive` records beside its window atlas.
        assert_eq!(name_hash("ReflectMap"), 0xdba5_1b4c);
        let family = kind_of(&named("data/art/published/dlc1/environments/moa_therma/materials/fc10_lambert_2uv_emissive.rcsmaterial"), false)
        .expect("admitted");
        assert_eq!(family.mask, Some("ReflectMap"));
        assert!(!family.ps4, "Omega's programs are unread");
    }

    #[test]
    fn chenghous_new_family_masks_by_norm_and_colours_by_texture1() {
        let new = kind_of(&named("data/art/published/dlc1/environments/chenghou_project/materials/diffuse_normal_specular_emmissivenew.rcsmaterial"), false)
        .expect("admitted");
        assert_eq!(new.mask, Some("Norm"));
        assert_eq!(new.colour, Some("Texture1"));
        assert!(!new.ps4, "Omega ships no `new` file");
    }

    #[test]
    fn the_lit_walls_carry_their_tint_on_the_vertex() {
        for (file, mask, tint, kind) in [
            (
                "fc07_lambert_emmisive",
                Some("EmissiveMap"),
                Some("Tint"),
                AddKind::VertexTinted,
            ),
            (
                "fc06_lambert_emmissive_alpha",
                None,
                Some("Tint"),
                AddKind::PictureAlpha,
            ),
            (
                "fc06_effects_vscroll_emissive_alpha",
                None,
                Some("Constant1"),
                AddKind::PictureAlpha,
            ),
            (
                "diffuse_texture_emissivealphascalar_colourtint",
                None,
                Some("ColourTint1"),
                AddKind::PictureAlpha,
            ),
            ("fc06_lambert_emissive", None, None, AddKind::OwnPicture),
            ("fc05_simplecolouremissive", None, None, AddKind::OwnPicture),
            (
                "fc06_phong_alphaemis_alpha",
                None,
                None,
                AddKind::PictureByAlpha,
            ),
            ("cf_alpha4glow", None, None, AddKind::PictureByAlpha),
            (
                "fc06_lambert_alphaemis_multiply",
                None,
                None,
                AddKind::PictureByAlpha,
            ),
            ("cf_alpha4emissive", None, None, AddKind::PictureByAlpha),
        ] {
            let name = named(&format!("x/materials/{file}.rcsmaterial"));
            let wall = kind_of(&name, false).expect("admitted");
            assert_eq!(
                (wall.mask, wall.tint, wall.kind),
                (mask, tint, kind),
                "{file}"
            );
            assert_eq!(kind.reads_vertex_tint(), tint.is_some(), "{file}");
            let omega = kind_of(&name, true).is_some_and(|k| k.ps4);
            let read_on_omega = matches!(
                file,
                "fc06_lambert_emissive" | "fc06_lambert_emmissive_alpha"
            );
            assert_eq!(omega, read_on_omega, "{file}");
        }
    }

    #[test]
    fn omega_takes_the_plain_member_only() {
        let plain = |n: &str| kind_of(&named(n), false).map(|k| (k.mask, k.ps4));
        let omega = |n: &str| kind_of(&named(n), true).map(|k| (k.mask, k.kind, k.ps4));
        assert_eq!(
            plain("x/materials/diffuse_normal_specular_emmissive.rcsmaterial"),
            Some((Some("Texture2"), true))
        );
        assert_eq!(
            plain("x/materials/diffuse_normal_specular_emmissive_alpha.rcsmaterial"),
            Some((Some("Texture2"), true)),
            "a Vita `_alpha` file that names no `Texture2Alpha` (the Detonator pad) is read like Omega's"
        );
        assert_eq!(
            omega("x/materials/diffuse_normal_specular_emmissive_alpha.rcsmaterial"),
            Some((Some("Texture2"), AddKind::AlphaMask, true)),
            "Omega's pad program masks by the unsquared `_ne` alpha"
        );
        assert_eq!(
            plain("x/materials/diffuse_normal_specular.rcsmaterial"),
            None
        );
    }
}
