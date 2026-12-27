//! What each material slot contributes: its textures, and the shader variant
//! the lit-race key resolves to.
//!
//! Split out of `mesh/rcs.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change.

mod light_inputs;
mod lightmapped;

use crate::mesh::material::{Lighting, Material, Surface};
use std::sync::Arc;

use oag_display::scene_store::SceneStore;

use oag_rcs::{rcsmaterial, rcsmodel};

use super::super::{ModelTexture, TextureSlots};
use super::{Report, Textures, glass_sheen, picture_tint};

/// Decodes one material's texture, or says which way it could not be.
///
/// **A `.gtf` that will not decode draws nothing rather than something.**
/// `Texture::to_rgba` refuses the RSX's Morton-swizzled layouts and cubemaps -
/// 53 of the disc's 7,333 files - and a refusal here leaves the slot `None`,
/// which `mesh_render::build` binds its white 1x1 for. That is the same white
/// sheet this module has been removing, so it is counted in
/// [`Report::untextured`] rather than left to be discovered in a screenshot.
///
/// **A `.gtf` that is already in DXT blocks keeps them**, with the mip chain
/// the file authors, and [`blocks`] says exactly when. Decoding those to RGBA8
/// was costing 4.5x the memory for the same picture.
pub(super) fn decode_texture(label: &str, blob: &[u8]) -> Option<ModelTexture> {
    ModelTexture::from_gtf(label, blob).map(crate::mesh::texture_offer::offer)
}

/// A material's colour picture as texels on the CPU: a mod's, else the disc's.
fn colour_picture(path: &str, textures: Textures<'_>) -> Option<ModelTexture> {
    ModelTexture::named(path)
        .or_else(|| textures(path).and_then(|blob| ModelTexture::from_gtf(path, &blob)))
}

/// One texture slot per material, in material-table order.
///
/// Positional and never compacted, because a chunk names its material by
/// ordinal - dropping the ones that fail to decode would re-skin the model.
///
/// Returns the first texture and the **second**, whatever its role. Until
/// 2026-08-20 the second was loaded and dropped unless it was the circuit's
/// lightmap, on the grounds that its role was unread; [`roles`] reads it now,
/// so the texture has to be there for the role to mean anything.
pub(super) fn skin(
    model: &rcsmodel::Model,
    picks: &[Pick],
    textures: Textures<'_>,
    store: SceneStore,
    report: &mut Report,
) -> (TextureSlots, TextureSlots) {
    let mut cache: std::collections::HashMap<String, Option<Arc<ModelTexture>>> =
        Default::default();
    let mut load = |path: &str, textures: Textures<'_>| {
        // A circuit's 442 materials name far fewer distinct textures, and
        // decoding a 2048x2048 DXT5 twice is the cost this avoids. The two
        // slots share the cache because a lightmap atlas is named by dozens of
        // materials at once.
        //
        // **What comes back is the same texture, not a copy of it.** Cloning
        // the decoded texels per slot is what made one circuit retain 1,858 MiB
        // of the 277 MiB it had actually decoded; `mesh_render::build` then
        // dedupes its uploads on this very `Arc`'s identity, so the sharing has
        // to start here for it to mean anything there.
        cache
            .entry(path.to_string())
            .or_insert_with(|| {
                super::shared_pictures::picture(
                    super::shared_pictures::Decode::Texture,
                    path,
                    || {
                        textures(path)
                            .as_deref()
                            .and_then(|blob| decode_texture(path, blob))
                    },
                )
            })
            .clone()
    };
    // A mod's pictures, apart from `load`'s: the second slot may be a lightmap and keeps the
    // disc's.
    let mut modded: std::collections::HashMap<String, Option<Arc<ModelTexture>>> =
        Default::default();
    let mut alpha_maps: std::collections::HashMap<String, Option<ModelTexture>> =
        Default::default();
    let mut alpha_pictures: std::collections::HashMap<
        (String, [u32; 4], AlphaUse),
        Option<Arc<ModelTexture>>,
    > = Default::default();
    let mut tinted_pictures: std::collections::HashMap<
        (String, [u32; 3]),
        Option<Arc<ModelTexture>>,
    > = Default::default();
    let mut skins = Vec::with_capacity(model.materials.len());
    let mut seconds = Vec::with_capacity(model.materials.len());
    for (slot, material) in model.materials.iter().enumerate() {
        let pick = picks.get(slot).copied().unwrap_or_default();
        let entry =
            |index: Option<usize>| -> Option<&str> { material.samplers.get(index?)?.1.as_deref() };
        if super::isolate::tinting() {
            skins.push(Some(Arc::new(ModelTexture::rgba8(
                format!("tint:{slot}"),
                1,
                1,
                super::isolate::tint(slot).to_vec(),
                None,
            ))));
            seconds.push(None);
            continue;
        }
        match entry(pick.albedo) {
            None if pick.albedo.is_none() => {
                // Deliberately unbound: the program samples no colour texture,
                // so the surface is its constants and light alone.
                report.picture_unsampled += 1;
                // One picture per (map, constant): a circuit names a family's
                // map in a dozen slots and the product is a full-size copy.
                let alpha = alpha_diffuse(material).and_then(|(path, colour, usage)| {
                    let key = (path.to_string(), colour.map(f32::to_bits), usage);
                    alpha_pictures
                        .entry(key)
                        .or_insert_with(|| {
                            let map = alpha_maps
                                .entry(path.to_string())
                                .or_insert_with(|| colour_picture(path, textures))
                                .as_ref()?;
                            scale_alpha(map, colour, usage, store).map(Arc::new)
                        })
                        .clone()
                });
                match alpha.or_else(|| constant_diffuse(material, false, store).map(Arc::new)) {
                    Some(colour) => {
                        report.constant_diffuse += 1;
                        skins.push(Some(colour));
                    }
                    None => skins.push(None),
                }
            }
            None => match constant_diffuse(material, true, store) {
                Some(colour) => {
                    report.constant_diffuse += 1;
                    skins.push(Some(Arc::new(colour)));
                }
                None => {
                    report.untextured += 1;
                    skins.push(None);
                }
            },
            Some(path) => {
                let replaced = modded
                    .entry(path.to_string())
                    .or_insert_with(|| {
                        ModelTexture::named(path)
                            .map(crate::mesh::texture_offer::offer)
                            .map(Arc::new)
                    })
                    .clone();
                let mut decoded = replaced.or_else(|| load(path, textures));
                if decoded.is_some()
                    && let Some(tint) = picture_tint::tint_of(material)
                {
                    let key = (path.to_string(), tint.map(f32::to_bits));
                    let baked = tinted_pictures
                        .entry(key)
                        .or_insert_with(|| {
                            let map = colour_picture(path, textures)?;
                            picture_tint::tinted(&map, tint, store).map(Arc::new)
                        })
                        .clone();
                    if baked.is_some() {
                        decoded = baked;
                        super::census::claim(slot, "picture_tint", super::census::Outcome::Drawn);
                        report.picture_tinted += 1;
                    }
                }
                if decoded.is_none() {
                    report.untextured += 1;
                }
                skins.push(decoded);
            }
        }
        // The lightmap is still counted apart from every other use of the
        // slot, because the two are answered by different evidence: the
        // lightmap by `Material::lightmap`'s four-signal path reading, and
        // everything else by the material's own microcode. See
        // `oag_rcs::rcsmodel::Material::lightmap` and [`roles`].
        let second = entry(pick.aux).map(|path| load(path, textures));
        match (material.lightmap_entry().is_some(), &second) {
            (true, Some(Some(_))) => report.lightmapped += 1,
            // Named and did not decode: counted apart, because a lightmap that
            // silently fails to load leaves the surface at full brightness,
            // which is what an unlit surface looks like anyway.
            (true, _) => report.lightmap_undecoded += 1,
            (false, Some(Some(_))) => report.second_texture_loaded += 1,
            (false, Some(None)) => report.second_texture_unread += 1,
            (false, None) => {}
        }
        seconds.push(second.flatten());
    }
    (skins, seconds)
}

/// The family of the Detonator hull's cockpit glass (`emissive_constant`, state `0x39`:
/// `SrcAlpha`/`One`; only that model on the disc ships it). Its program declares the light
/// inputs and patches an ambient and a sun, but drawn through them in Detonator's near-black stage
/// rig the dome contributes nothing, where the original's frame shows it a bright translucent
/// blue (the `pad` pair's dome box, original `(34, 70, 91)`, lit `(6, 0, 6)`, unlit `(25, 56,
/// 74)`). Drawn **unlit**, the picture at its own alpha. **Chosen from that frame, not read off
/// the program's instructions** (confidence 55): the program's authored alpha scalar
/// `0xf8f3ade0` (0.55) is not applied, which may be the remaining 20 % shortfall
/// (`docs/ghidra/functions/ps3-hdfury-eu/detonator-look.md`, "The pad's paint and the hull's glass").
const UNLIT_GLASS_FAMILY: &str = "emissive_constant";

/// `~crc32("diffuse")`: the constant colour a `diffuse_*_constant` program
/// multiplies its light sum by.
const DIFFUSE: u32 = 0x515e_298e;

/// Families whose program multiplies the light by an unnamed parameter instead,
/// read off the microcode: `constantdiffuse_specular_normal`'s lightmapped
/// block ends `MAD H0.xyz, H0, C, H1` with `C` patched from `0x7611a2d8`, and
/// `H0` the vertex colour plus the light - the same final step
/// `diffuse_spec_constant` takes with `diffuse`, and `ds_booth_glass`'s lit
/// block (#7, traced 2026-10-20) multiplies the same light sum by it - the
/// constant is black on Sebenco Climb and Tech de Ra, so the glass is its
/// reflection alone (`mesh::rcs::window_glass`), weighted by the normal map's
/// alpha, which rides this constant's picture ([`AlphaUse::Gate`]). The pipe family reads it times a
/// map's alpha instead ([`ALPHA_DIFFUSE`]); `metallic` and `dc_metallic` end
/// `MAD H0.xyz, light, C, specular` with their own `C`, `mesh_colour_constant` is
/// `ds_booth_glass`'s program with its own `C` (`mesh::rcs::window_glass`), and `dc_constantglow`/`cf_constantcolourglow` are fog over a constant
/// and nothing else. Other families that carry `0x7611a2d8` use it in other
/// places (the pads) and are left out until read.
const DIFFUSE_PARAMETER: &[(&str, u32)] = &[
    ("constantdiffuse_specular_normal", 0x7611_a2d8),
    ("ds_booth_glass", 0x7611_a2d8),
    ("metallic", 0x512f_8e65),
    ("dc_metallic", 0x512f_8e65),
    ("mesh_colour_constant", 0x02ab_9f07),
    ("dc_glowlightband", 0x7611_a2d8),
    // No light at all: fog over the constant (blocks `@0x00-0x0d`).
    ("dc_constantglow", 0x4d60_d566),
    ("cf_constantcolourglow", 0x7611_a2d8),
];

/// The constant diffuse colour of a material whose program samples no colour
/// texture, as the one-texel picture the shader multiplies the light by.
///
/// **Encoded with [`raw_to_texel`].** The constant is a raw shader value the
/// program multiplies the light by; this renderer's albedo binding decodes
/// sRGB, so the bytes bound have to be the encoding of the value or it reads
/// `x^2.2` too dark (the Sebenco tunnel pipes: 24 against the original's 50,
/// 2 against 21, before the encode; 46 and 15 after). `None` where the
/// family's diffuse parameter is not one of those read above, which leaves the
/// surface white times its light and says so in the report's `picture_unsampled`.
///
/// `listed_only` drops the `diffuse` fallback: a slot that names a picture its
/// program does not sample (the engine-bound lightmap entry of a family whose
/// variant has no lightmap) takes its constant only if its family is traced.
fn constant_diffuse(
    material: &rcsmodel::Material,
    listed_only: bool,
    store: SceneStore,
) -> Option<ModelTexture> {
    let family = super::emissive::family(material);
    let hash = diffuse_hash(family, listed_only)?;
    let value = material.parameters.iter().find(|p| p.hash == hash)?.value;
    Some(constant_picture(
        hash,
        [value[0], value[1], value[2]],
        store,
    ))
}

/// The parameter [`DIFFUSE_PARAMETER`] names for `family`, else [`DIFFUSE`]
/// unless `listed_only`. Shared with the 2048-lineage builder
/// (`psp2`), which reads the same parameter off Omega's material record.
pub(super) fn diffuse_hash(family: &str, listed_only: bool) -> Option<u32> {
    let listed = DIFFUSE_PARAMETER
        .iter()
        .find_map(|&(name, hash)| (name == family).then_some(hash));
    if listed_only {
        listed
    } else {
        Some(listed.unwrap_or(DIFFUSE))
    }
}

/// `value`, a raw shader constant, as the one-texel picture the light is
/// multiplied by: encoded with [`raw_to_texel`] for `store`.
pub(super) fn constant_picture(hash: u32, value: [f32; 3], store: SceneStore) -> ModelTexture {
    let byte = |c| raw_to_texel(c, store);
    crate::mesh::texture_offer::offer(ModelTexture::rgba8(
        format!("constant diffuse {hash:08x}"),
        1,
        1,
        vec![byte(value[0]), byte(value[1]), byte(value[2]), 255],
        None,
    ))
}

/// The texel byte whose sRGB decode is the raw shader value `c`: what a
/// program-computed diffuse (a constant, or a constant times a map's alpha)
/// has to be bound as, because the albedo binding decodes sRGB and the RSX
/// multiplies raw 8-bit values.
fn raw_to_texel(c: f32, store: SceneStore) -> u8 {
    (store.texel_encode(c) * 255.0).round() as u8
}

/// `Texture1`'s sampler name hash, the one unit 0 of the lightmapped blocks.
const TEXTURE1: u32 = 0x3bdc_0403;

/// Families whose lightmapped program unpacks `Texture1`'s RGB as a tangent
/// normal and takes its **alpha** as the grey the diffuse constant scales:
/// `m_diffuse_normal_constantspecular`'s block ends `MUL H2.xyz, R1.w, C` with
/// `R1` the unit-0 texel and `C` patched from `0x7611a2d8`, then multiplies the
/// light sum by `H2`. The `_nc` pipe textures this is authored for carry the
/// colour in alpha; bound as RGB they were a normal map (or, refused as one,
/// white).
///
/// `ds_booth_glass` reads the same `Texture1` alpha for another job: its lit
/// block (#7, `@0x5f80` on Tech de Ra, `@0x5ca0` on Sebenco Climb) multiplies
/// the sky reflection by it (`MUL H0.xyz, R1.wwww, H0` and `MUL H1.xyz,
/// R0.wwww, H5`, the register the unit-0 fetch wrote and nothing else wrote
/// over), and lights the constant alone. So its picture is the constant with
/// the map's alpha as coverage, which `mesh::rcs::window_glass` weights the
/// reflection by.
///
/// `mesh_colour_constant` (Metropia's wire-mesh floor) names its map `Normal`
/// (`0xd9d6922d`), not `Texture1`: its lit block writes the unit-0 texel's alpha
/// as the output alpha (`MOV H0.w, R0`, `@0x3e`) and gates the reflection by it,
/// so the wires are the map's alpha over the constant (`docs/formats/rcsmaterial.md`,
/// "Metropia: the lattice floor").
const ALPHA_DIFFUSE: &[(&str, u32, u32, AlphaUse)] = &[
    (
        "m_diffuse_normal_constantspecular",
        0x7611_a2d8,
        TEXTURE1,
        AlphaUse::Product,
    ),
    ("ds_booth_glass", 0x7611_a2d8, TEXTURE1, AlphaUse::Gate),
    (
        "mesh_colour_constant",
        0x02ab_9f07,
        NORMAL_SAMPLER,
        AlphaUse::Gate,
    ),
];

/// The sampler name hash a `mesh_colour_constant` material's alpha map is bound under
/// (`Normal`, `docs/formats/2048-material-params.md`).
const NORMAL_SAMPLER: u32 = 0xd9d6_922d;

/// What a family's program does with `Texture1`'s alpha beside its constant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum AlphaUse {
    /// The light multiplies `alpha * constant`: the picture is the product, opaque.
    Product,
    /// The light multiplies the constant and something else reads the alpha: the
    /// picture is the constant, its alpha the map's.
    Gate,
}

/// The path of the alpha map, the constant beside it and what the program does
/// with the pair, for a material of one of the [`ALPHA_DIFFUSE`] families that
/// names both.
fn alpha_diffuse(material: &rcsmodel::Material) -> Option<(&str, [f32; 4], AlphaUse)> {
    let family = super::emissive::family(material);
    let (hash, sampler, usage) =
        ALPHA_DIFFUSE
            .iter()
            .find_map(|&(name, hash, sampler, usage)| {
                (name == family).then_some((hash, sampler, usage))
            })?;
    let value = material.parameters.iter().find(|p| p.hash == hash)?.value;
    let path = material
        .samplers
        .iter()
        .find(|(h, _)| *h == sampler)?
        .1
        .as_deref()?;
    Some((path, value, usage))
}

/// `map`'s alpha times `colour`, as the grey-to-colour picture the program
/// computes per texel (unorm bytes, opaque); or, for [`AlphaUse::Gate`],
/// `colour` with the map's alpha kept as the texel's own.
fn scale_alpha(
    map: &ModelTexture,
    colour: [f32; 4],
    usage: AlphaUse,
    store: SceneStore,
) -> Option<ModelTexture> {
    let out = map.mapped(format!("alpha diffuse {}", map.label), |texel| {
        let alpha = f32::from(texel[3]) / 255.0;
        let [r, g, b] = [colour[0], colour[1], colour[2]];
        match usage {
            AlphaUse::Product => {
                let [r, g, b] = [r, g, b].map(|c| raw_to_texel(alpha * c, store));
                [r, g, b, 255]
            }
            AlphaUse::Gate => {
                let [r, g, b] = [r, g, b].map(|c| raw_to_texel(c, store));
                [r, g, b, texel[3]]
            }
        }
    })?;
    Some(crate::mesh::texture_offer::offer(out))
}

/// Whether a sampler hash can bind a surface's picture: not a lookup
/// ([`NOT_A_PICTURE`]) and not a normal map this material's family is measured
/// to bind there (`emissive::CIRCUIT_SURFACE_MAP_SAMPLERS`).
fn is_picture(material: &rcsmodel::Material, hash: u32) -> bool {
    !NOT_A_PICTURE.contains(&hash) && !super::emissive::is_circuit_surface_map(material, hash)
}

/// Sampler name hashes whose texture is **not a picture** - a lookup a shader
/// addresses with something other than the surface's own coordinate.
///
/// # Why a list of hashes and not a guess about file names
///
/// Each is identified by what it binds across every HD circuit
/// (`crates/render/examples/hd_sampler_bind.rs`, `OAG_RAMPS=1`), and the
/// counts are the evidence:
///
/// | Hash | Uses | What it binds | Confidence |
/// | --- | ---: | --- | ---: |
/// | `0x35281c78` | 37 | `blue_metal_facing_ramp.gtf`, and nothing else | 88 |
/// | `0x994bbcf1` | 27 | `blue_metal_facing_ramp.gtf`, `tunnel_fx_facingramp.gtf` | 88 |
/// | `0x94b2b285` | 1 | `dc_iridescent_gradient.gtf` | 85 |
/// | `0x2d5fc6a6` | 24 | `iridescence.gtf` and nothing else: one per `_n1` hull's `nitro_body_new` and one per `nitro_perspex_new` (12 hulls). The program samples it at a scalar (`-dot(V, N)`, `TEX H1.xyz, -R3.wwww unit3` after `DP3 R3.w, -R2, R3`), the coordinate `0x94b2b285` is traced at; no circuit binds it (16 forward circuits) | 85 |
/// | `0x3a7e591d` | 12 | `holographic_02_rich_glow.gtf` and nothing else, on `nitro_perspex_new` only. Read one channel wide at `TC5` (`TEX R4.y, f[TC5] unit2`) and folded into the ramp's coordinate, never a colour; no circuit binds it | 80 |
/// | `0x739a786e` | 20 | `ds_floor_n_rh`, `ds_pit_box_n`, `ds_wall_n` | 88 |
/// | `0x20c3e476` | 64 | `blue_metal_spec`, `tunnel_fx_spec`, `tunnel_fx_lights_spec` | 85 |
/// | `0x48f37f5a` (`NormalMap`) | 5 distinct (family, path) | `ds_solarwall_n`, `tracknormal`, `aadc_build_g_window_n`, `jd_chenghou_windowtrans_01_n` - only ever a `*_n*.gtf` (`hd_sampler_hash_binds.rs`, all 28 circuits and the ships) | 85 |
/// | `0xf476bff0` (`Specular`) | 2 (Sebenco's solar walls) | `ds_solarwall_s`, `ds_solarsurface_s`: the map the sun lobe is multiplied by | 90 |
/// | `0xfe9bd1f3`, `0xeddf202a` | 2 each | `and_ice_norm`, `256norm4` and `cf_ice2_norm`, `and_snow_norm` - only the ice materials' normal maps | 85 |
/// | `0xb1f2a176` (`EmissiveTexture`) | 71 distinct path(s) | `*_emissive.gtf`, `*_e.gtf`, `advert_*.gtf`, `*glow*.gtf`, `dc_grad*.gtf` - never a plain diffuse | 90 |
///
/// Every use of the first three is a texture 32 texels or less in one
/// dimension - a ramp - and `0x94b2b285` is the one whose *coordinate* is
/// traced outright: `etched_glass_tech`'s block #7 samples it at
/// `dot(V, N)` (`DP3 R2.w, -R1, R2` then `TEX H2.xyz, -R2.wwww unit2`), the
/// view-facing scalar. The last two never bind anything but a `*_n*.gtf` and
/// a `*spec*.gtf` respectively. `EmissiveTexture` is named rather than
/// binding-inferred - it is one of the 38 preimages
/// `docs/formats/rcsmaterial.md`'s "The sampler names, by preimage" table
/// carries, grouped there under "Light" beside `lightmap` and
/// `shadowMapTex` - and the binding census agrees with the name: swept
/// disc-wide (`crates/render/examples/hd_emissive_texture_bind_census.rs`),
/// every one of its 71 distinct bound paths reads as a glow, an advert or a
/// gradient by name, never a plain diffuse.
///
/// # What this list is for, and what it is not
///
/// **It only stops a fallback, never drives one.** Where a material's colour
/// lane does not resolve, [`picks`] used to bind entry 0 whatever it was -
/// and on `etched_glass_tech` entry 0 is the iridescence ramp, so the glass
/// floor painted a hue ramp at the road's own UV and read as rainbow bands
/// welded to the surface. A ramp is not a picture; binding the entry that is
/// one is closer to the file than binding the first entry blindly.
///
/// **`EmissiveTexture` hit the same fallback from the opposite direction.**
/// Amphiseum's `track_wall.rcsmaterial` (and, disc-wide, 25 lightmapped
/// slots, all named `track_wall.rcsmaterial`, all on this one circuit's own
/// forward and reversed `.rcsmodel` -
/// `crates/render/examples/hd_emissive_first_census.rs`) name
/// `EmissiveTexture` at entry 0 and the real diffuse - `Texture1`, per the
/// same preimage table - at entry 1. [`picks`]'s lightmap branch does not
/// read the microcode at all,
/// so it took "first entry with a path" literally and bound the near-black
/// glow decal as the wall's entire picture, leaving a trackside panel
/// rendering solid black under a fully-resolved, correctly-lit variant - see
/// `docs/formats/rcsmaterial.md`, "A trackside wall panel drew solid black
/// because its picture was its glow decal". Excluding the hash here does not
/// change anything for a material where `EmissiveTexture` is the *only*
/// populated entry: `position` finds nothing past it, and `unwrap_or`
/// answers entry 0 exactly as before.
///
/// **Nothing here samples these textures in their own role yet.** The facing
/// ramp wants `dot(V, N)`, the normal map wants a tangent frame, the specular
/// map wants the exponent chain, `EmissiveTexture` wants the additive glow
/// term `mesh::rcs::emissive` already reads separately - none of which this
/// list wires, and `CLAUDE.md`'s rule is that a role with no recovered
/// shading stays unwired rather than guessed.
const NOT_A_PICTURE: &[u32] = &[
    rcsmaterial::LIGHTMAP_SAMPLER,
    0x3528_1c78,
    0x994b_bcf1,
    0x94b2_b285,
    NITRO_LOOKUPS[0],
    NITRO_LOOKUPS[1],
    0x739a_786e,
    0x20c3_e476,
    0x48f3_7f5a,
    0xf476_bff0,
    0xfe9b_d1f3,
    0xeddf_202a,
    0xb1f2_a176,
];

/// The two sampler hashes of the Fury Nitro hull's lit materials that are
/// lookups, not pictures: `0x2d5fc6a6` (`iridescence`, a facing ramp) and
/// `0x3a7e591d` (`holographic_02_rich_glow`, a one-channel mask), both rows of
/// [`NOT_A_PICTURE`]'s table. Wipeout HD binds the table by hash alone; the
/// Vita and PS4 binder (`psp2`) applies these two only under
/// [`NITRO_FAMILIES`], because 2048 and Omega bind the same hashes on a weapon
/// and on wreck shards, where no role is measured
/// (`docs/rendering/hd-ship-materials.md`, "The nitro hull's picture was a
/// ramp and a mask").
pub(super) const NITRO_LOOKUPS: [u32; 2] = [0x2d5f_c6a6, 0x3a7e_591d];

/// The material families the Nitro hull is painted with, whose
/// [`NITRO_LOOKUPS`] are not the picture.
pub(super) const NITRO_FAMILIES: [&str; 3] = ["nitro_body", "nitro_body_new", "nitro_perspex_new"];

/// Which of a material's sampler entries this renderer binds, out of however
/// many it has.
///
/// **The renderer used to bind entries 0 and 1 and call them "the texture" and
/// "the second texture".** A material has as many entries as it likes - 1,291
/// across Talon's Junction's 442 materials, up to seven on one - so those two
/// names were a position, not a role. This is the role: the entry whose
/// declared sampler the program's colour lane reaches, and the entry its alpha
/// lane reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Pick {
    /// The entry bound as the surface's picture, or `None` when the resolved
    /// program samples no colour texture at all: its colour is vertex colour,
    /// constants and light, and every texture it names is a lookup (a normal
    /// map, a lightmap). Bound as white, not as the first entry.
    pub albedo: Option<usize>,
    /// The entry bound beside it - the coverage source, or the lightmap.
    pub aux: Option<usize>,
}

impl Default for Pick {
    /// Entries 0 and 1, which is what this renderer always bound and what a
    /// material with no resolved variant still gets.
    fn default() -> Self {
        Self {
            albedo: Some(0),
            aux: Some(1),
        }
    }
}

/// Which entry each material's two bindings come from.
///
/// **Conservative by construction, and the measurement says how much that
/// costs.** Of Talon's Junction's 302 drawn materials, the colour lane never
/// resolves past entry 0 and the alpha lane resolves past entry 1 on **nine**;
/// everything else either lands on an entry this renderer already bound or
/// does not resolve at all (`crates/render/examples/hd_role_census.rs`). So
/// this is plumbing rather than a new picture: it removes "first and second
/// slot" as a concept from the renderer, and the roles that would change a
/// frame - the specular map, the emissives, the facing ramp, all named and
/// supplied in the same table - need their shading read out of the microcode
/// before anything can bind them usefully.
///
/// **A lightmapped material keeps entry 1 regardless.** The lightmap is the
/// one role of that binding this project has identified, `mesh.wesl` reads it
/// as the prelit term and the sun mask, and `Material::lightmap`'s four-signal
/// path reading is what finds it - so an alpha trace never displaces it.
pub(super) fn picks(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    textures: Textures<'_>,
) -> Vec<Pick> {
    use rcsmaterial::fragment::{Program, Texel};

    let mut cache: std::collections::HashMap<String, Option<Vec<u8>>> = Default::default();
    model
        .materials
        .iter()
        .enumerate()
        .map(|(slot, material)| {
            let default = Pick::default();
            // **The lightmap wins the second binding, wherever it sits.** It
            // is the one role of that binding this project has identified,
            // `mesh.wesl` reads it as the prelit term and the sun mask, and
            // the file names it outright - see `Material::lightmap_entry`.
            // Binding it only when it happened to be entry 1 left a third of
            // Talon's Junction's baked lighting unread and its track walls
            // rendering near black.
            if material.lightmap_entry().is_some() {
                let at = material
                    .samplers
                    .iter()
                    .position(|(hash, path)| {
                        *hash == rcsmaterial::LIGHTMAP_SAMPLER && path.is_some()
                    })
                    .unwrap_or(1);
                // **The glass family's lightmapped variant keeps the ramp as its
                // picture**, not the entry `lightmapped::albedo` would pick (the
                // ramp is a lookup, not a picture); its grid rides third, see
                // `glass_sheen::lightmapped_grids`.
                let sheen = variants.get(slot).copied().flatten().and_then(|variant| {
                    let blob = cache
                        .entry(material.name.clone())
                        .or_insert_with(|| textures(&format!("/{}", material.name)))
                        .clone()?;
                    let declared = rcsmaterial::Declared::parse(&blob, variant.fragment.offset)?;
                    let program = Program::parse(&blob, variant.fragment.offset)?;
                    glass_sheen::classify(material, &declared, &program)
                });
                if let Some(sheen) = sheen {
                    return Pick {
                        albedo: Some(sheen.ramp_entry),
                        aux: Some(at),
                    };
                }
                let albedo = match lightmapped::albedo(
                    material,
                    variants.get(slot).copied().flatten(),
                    |name| {
                        cache
                            .entry(name.to_string())
                            .or_insert_with(|| textures(&format!("/{name}")))
                            .clone()
                    },
                ) {
                    lightmapped::Albedo::Entry(entry) => Some(entry),
                    lightmapped::Albedo::Unsampled => None,
                    lightmapped::Albedo::Unresolved => default.albedo,
                };
                return Pick {
                    albedo,
                    aux: Some(at),
                };
            }
            let Some(variant) = variants.get(slot).copied().flatten() else {
                return default;
            };
            let Some(blob) = cache
                .entry(material.name.clone())
                .or_insert_with(|| textures(&format!("/{}", material.name)))
                .clone()
            else {
                return default;
            };
            let (Some(declared), Some(program)) = (
                rcsmaterial::Declared::parse(&blob, variant.fragment.offset),
                Program::parse(&blob, variant.fragment.offset),
            ) else {
                return default;
            };
            // **The glass family's facing-ramp combine wins both bindings,
            // ahead of the generic picture/coverage reading below.** Its
            // colour lane is `Texel::Mixed` - more than one unit reaches it -
            // so the generic reading below falls to `NOT_A_PICTURE`'s
            // albedo fallback and its alpha lane resolves to the same entry,
            // which collapses `aux` onto `albedo` and leaves the material's
            // own ramp (`Material::texture`) bound nowhere. See
            // `glass_sheen`'s own doc for the full read and the routing
            // question it settles.
            if let Some(sheen) = glass_sheen::classify(material, &declared, &program) {
                return Pick {
                    albedo: Some(sheen.ramp_entry),
                    aux: Some(sheen.grid_entry),
                };
            }
            // **A sky-reflecting family's picture is the sampler its row names**, ahead of the
            // generic reading: its colour lane is `Mixed` (the sky map reaches it), so that
            // reading falls to entry 0, which is a texture the family never samples
            // (`glass_texture_customr`) or its glow mask (`glass_2nduv_reflect_glow`). See
            // `window_glass::picture`.
            if let Some(entry) = super::window_glass::picture(material, &declared) {
                // Beside it, the map the family's specular is multiplied by, where it has one.
                let aux = super::window_glass::specular_map(material, &declared).unwrap_or(entry);
                return Pick {
                    albedo: Some(entry),
                    aux: Some(aux),
                };
            }
            // An entry only counts when it supplies a `.gtf`: an entry the
            // material declares and leaves empty is the engine's to bind, and
            // pointing a lane at it would sample `mesh_render::build`'s
            // placeholder.
            let index_of = |unit: u32| -> Option<usize> {
                material.samplers.iter().position(|(hash, path)| {
                    path.is_some()
                        && declared
                            .samplers
                            .iter()
                            .any(|&(h, u)| h == *hash && u == unit)
                })
            };
            // The first entry that supplies a `.gtf` and is not a lookup - see
            // [`NOT_A_PICTURE`]. Entry 0 where no entry qualifies, which is
            // what this bound before any of it was read.
            // A mask read one lane wide is not the picture: `and_rocktosand`
            // lists `j_rockblend5` (a blend mask) ahead of its sand and rock.
            let plain = material
                .samplers
                .iter()
                .position(|(hash, path)| path.is_some() && is_picture(material, *hash));
            // Opaque only: blended families carry their own rules.
            let picture = (material.blend() == rcsmodel::Blend::Opaque)
                .then(|| lightmapped::declared_picture(material, &declared, &program, false))
                .flatten()
                .or(plain)
                .or(default.albedo);
            let texels = program.output_texels();
            let colour = texels[0].merge(texels[1]).merge(texels[2]);
            let albedo = colour
                .unit()
                .and_then(|u| index_of(u32::from(u)))
                .or(picture);
            // A texture the program only unpacks as a normal is no picture:
            // see `lightmapped::albedo`.
            let reads_as_normal = |entry: usize| {
                let hash = material.samplers[entry].0;
                declared
                    .samplers
                    .iter()
                    .find_map(|&(h, unit)| (h == hash).then_some(unit))
                    .is_some_and(|unit| program.samples_as_normal(u8::try_from(unit).unwrap_or(0)))
            };
            let albedo = albedo.filter(|&entry| !reads_as_normal(entry));
            let aux = match texels[3] {
                Texel::Unit { unit, .. } => index_of(u32::from(unit)),
                _ => None,
            }
            .filter(|&i| Some(i) != albedo)
            // The nitro hull lists its diffuse where the ordinal fallback
            // looks, so without this the second binding is the picture itself
            // and `emissive` would add it back onto its own paint. The entry
            // the program's unit 1 declares is its normal map, which
            // `emissive` refuses as a glow.
            .or(index_of(1).filter(|&i| material.samplers[i].0 == super::emissive::NITRO_NORMAL))
            .or(default.aux);
            Pick { albedo, aux }
        })
        .collect()
}

/// What each material slot's own microcode says its two texture units are for,
/// packed as [`crate::mesh::slots`], in material-table order.
///
/// **The reading this project spent a year without.** A `.rcsmaterial` is a
/// table of shader variants; [`variants`] already resolves which one an
/// ordinary lit race draws through, and that variant's fragment program states
/// outright which unit it samples for the picture and which unit and channel it
/// writes to the output alpha.
/// `oag_rcs::rcsmaterial::fragment::Program::output_texels` traces it, and
/// this turns the answer into the four bits `mesh.wesl` decodes.
///
/// **Only a positive reading is acted on.** A lane the taint could not follow
/// answers [`rcsmaterial::fragment::Texel::Untraced`] - a constant, an
/// interpolator, or an opcode this decoder does not model - and `Untraced` is
/// not the same claim as "opaque". Those slots keep
/// [`crate::mesh::slots::DEFAULT`], which is exactly what this renderer did
/// before any of this existed, so the reading can only add correct surfaces
/// and never take a working one away. The same rule covers a unit above 1: a
/// `.rcsmodel` material names two textures and some programs sample four, so
/// an alpha traced to unit 2 is recorded by the census and not acted on here.
/// Which material slots write `1 - v` into the varying their fragment
/// program samples with, read out of each resolved **vertex** block.
///
/// **Read per material, because the disc does not agree with itself.** One of
/// Talon's Junction's 283 resolved variants flips - `track_wall` - and its 22
/// chunks are exactly the surfaces that addressed a blank third of their own
/// atlas and drew as flat black bands. Flipping every coordinate instead would
/// trade those for every surface that is already right; see
/// `oag_rcs::rcsmaterial::vertex`.
///
/// The attribute asked about is the one the chunk's own declaration calls the
/// diffuse coordinate, so a layout that names it something other than `Uv1`
/// still answers.
pub(super) fn flips(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    textures: Textures<'_>,
) -> Vec<bool> {
    let mut decl_of: std::collections::HashMap<u32, Option<&rcsmodel::VertexDecl>> =
        Default::default();
    // **Every surface, not just each chunk's first.** `Mesh::surfaces` is the
    // chunk plus its `extra_surfaces` - a second material painted over the
    // same geometry, the shape Talon's Junction's magstrip floor uses
    // (`mag_effect_loop_opaque` under `mageffectloop`'s blended glow). A
    // material that is only ever an *extra* surface never appears as any
    // chunk's own `.material`, so counting `model.meshes` alone reads it as
    // zero chunks and [`variants`] below skips resolving it entirely - see
    // that function's own "declared and never drawn" branch, which this
    // walk is what keeps honest.
    for mesh in model.meshes.iter().flat_map(rcsmodel::Mesh::surfaces) {
        decl_of.entry(mesh.material).or_insert(mesh.decl.as_ref());
    }
    let mut cache: std::collections::HashMap<String, Option<Vec<u8>>> = Default::default();
    let mut out = Vec::with_capacity(model.materials.len());
    for (slot, material) in model.materials.iter().enumerate() {
        let ordinal = u32::try_from(slot).unwrap_or(u32::MAX);
        let hash = decl_of
            .get(&ordinal)
            .copied()
            .flatten()
            .and_then(rcsmodel::VertexDecl::diffuse_texcoord)
            .map(|a| a.name_hash);
        let flipped = variants
            .get(slot)
            .copied()
            .flatten()
            .zip(hash)
            .and_then(|(variant, hash)| {
                let blob = cache
                    .entry(material.name.clone())
                    .or_insert_with(|| textures(&format!("/{}", material.name)))
                    .clone()?;
                let program = rcsmaterial::vertex::Program::of(&blob, variant.vertex)?;
                Some(program.flips(hash))
            })
            .unwrap_or(false);
        out.push(flipped);
    }
    out
}

pub(super) fn roles(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    picks: &[Pick],
    seconds: &[Option<Arc<ModelTexture>>],
    textures: Textures<'_>,
    report: &mut Report,
) -> Roles {
    use crate::mesh::slots;
    use rcsmaterial::fragment::{Program, Texel};

    let mut cache: std::collections::HashMap<String, Option<Vec<u8>>> = Default::default();
    let mut out = Vec::with_capacity(model.materials.len());
    let mut specular_exponent = Vec::with_capacity(model.materials.len());
    let mut looks = Vec::with_capacity(model.materials.len());
    for (slot, material) in model.materials.iter().enumerate() {
        let mut packed = slots::DEFAULT;
        if material.lightmap_entry().is_some() {
            packed |= slots::SECOND_IS_LIGHTMAP;
        }
        let unlit_glass = super::emissive::family(material) == UNLIT_GLASS_FAMILY;
        let variant = variants.get(slot).copied().flatten();
        let blob = variant.and_then(|_| {
            cache
                .entry(material.name.clone())
                .or_insert_with(|| textures(&format!("/{}", material.name)))
                .clone()
        });
        let program = variant
            .zip(blob.as_deref())
            .and_then(|(variant, blob)| Program::parse(blob, variant.fragment.offset));
        let factor = light_inputs::colour_factor(variant, blob.as_deref(), program.as_ref());
        specular_exponent.push(light_inputs::specular_exponent(
            program.as_ref(),
            material,
            report,
        ));
        let declared = variant.zip(blob.as_deref()).and_then(|(variant, blob)| {
            rcsmaterial::Declared::parse(blob, variant.fragment.offset)
        });
        // **The constant ambient is a declared input, not a global.** A
        // program that is not fed `constantAmbientColour` must not receive it;
        // see `slots::NO_AMBIENT` for what applying it to everything cost.
        // And the sun is one too. The pair is the three-way lighting key, and
        // a program fed neither is emissive - see `slots::NO_SUN`.
        let mut surface = Material::of(Surface::Lit).lit_by(Lighting {
            ambient: !unlit_glass
                && declared
                    .as_ref()
                    .is_none_or(rcsmaterial::Declared::takes_constant_ambient),
            sun: !unlit_glass
                && declared
                    .as_ref()
                    .is_none_or(rcsmaterial::Declared::takes_directional_light),
            colour_factor: factor || super::vertex_scroll::takes_vertex_colour_unlit(material),
        });
        // **The glass family's facing-ramp combine, off the same fact
        // `picks` already routed by.** See `glass_sheen`'s own doc for the
        // shape this catches. `units` below still runs unconditionally: with
        // `picks` already pointing `albedo`/`aux` at the ramp and the grid,
        // its ordinary unit lookup answers correctly on its own, which is
        // how the alpha-from-second and channel bits below fall out for
        // this material without a second special case.
        if let Some((d, p)) = declared.as_ref().zip(program.as_ref())
            && glass_sheen::classify(material, d, p).is_some()
        {
            surface.surface = Surface::FacingRampSheen;
        }
        // **The two rim-shaded weapon glows**, off a fingerprint of the
        // resolved program itself - see `rim_glow`.
        if let Some((d, p)) = declared.as_ref().zip(program.as_ref()) {
            let alpha = material
                .parameters
                .iter()
                .find(|p| p.hash == super::rim_glow::RIM_EDGE_ALPHA)
                .map(|p| p.value[0]);
            if let Some(look) = super::rim_glow::classify(d, p, alpha) {
                super::census::claim(slot, "rim_glow", super::census::Outcome::Drawn);
                surface.surface = Surface::Weapon(look);
            }
        }
        let (first_unit, second_unit) = units(
            declared.as_ref(),
            material,
            picks.get(slot).copied().unwrap_or_default(),
        );
        // **Only where there is a second texture to point at.** A program's
        // unit 1 and a `.rcsmodel` material's second slot are not the same
        // thing: 40 of the disc's materials sample two units while naming one
        // texture, and pointing the albedo at a unit nothing is bound to
        // samples `mesh_render::build`'s black placeholder - which is a
        // black surface, the loudest possible way to be wrong. Caught by the
        // picture on the first run of this reading.
        // **Which part of the albedo the light multiplies**, off the same
        // program: a `reversed_*` or `cf_chevron_pulse` program lights the
        // texture's alpha and keeps its RGB for the specular tint - see
        // `slots::LIT_ALPHA`. Only where `picks` bound a picture as the
        // albedo: `m_diffuse_normal_constantspecular` lights `constant *
        // normal.a` off a normal map at unit 0, and the renderer binds that
        // family's constant as its picture (`constant_diffuse`), whose alpha
        // is one - the normal map's alpha is a separate, unwired factor.
        let picture_bound = picks.get(slot).is_some_and(|p| p.albedo.is_some());
        if let Some(program) = program.as_ref()
            && picture_bound
            && u8::try_from(first_unit)
                .ok()
                .and_then(|unit| program.lit_albedo(unit))
                == Some(rcsmaterial::fragment::LitAlbedo::Alpha)
        {
            packed |= slots::LIT_ALPHA;
        }
        let bound = seconds.get(slot).is_some_and(Option::is_some);
        // The (unit, channel) the shader's coverage alpha samples: the first
        // texture's alpha unless the reading below re-points it.
        let mut routed = (u8::try_from(first_unit).unwrap_or(u8::MAX), 3u8);
        if let (Some(program), true) = (program.as_ref(), bound) {
            let texels = program.output_texels();
            let colour = texels[0].merge(texels[1]).merge(texels[2]);
            // **Never the lightmap.** When the second slot is the circuit's
            // baked atlas, its alpha is the sun-occlusion mask - `mesh.wesl`
            // reads it as exactly that, `mask = baked.a * in.sun_mask` - and
            // its RGB is a light term, not a picture. Pointing coverage or
            // albedo at it paints a shadow map as a stencil. Measured on the
            // frame: without this guard nine of Talon's Junction's
            // lightmapped slots took `ALPHA_FROM_SECOND`, and the circuit's
            // perforated trackside barrier beside the blimp lost its holes
            // and washed out at tick 295.
            let lightmapped = packed & slots::SECOND_IS_LIGHTMAP != 0;
            let is_second = |unit: u32| !lightmapped && unit == second_unit;
            if colour.unit().map(u32::from).is_some_and(is_second) {
                packed |= slots::ALBEDO_FROM_SECOND;
            }
            if let Texel::Unit {
                unit,
                channel: Some(channel),
            } = texels[3]
                && (u32::from(unit) == first_unit || is_second(u32::from(unit)))
            {
                packed &= !slots::alpha_channel(3);
                packed |= slots::alpha_channel(u32::from(channel));
                if is_second(u32::from(unit)) {
                    packed |= slots::ALPHA_FROM_SECOND;
                }
                routed = (unit, channel);
            }
        }
        surface = surface.glowing(super::glow::glow_of(
            program.as_ref(),
            material,
            routed,
            // A second binding that is the circuit's lightmap (or is not bound)
            // is no picture to read a mask from.
            (
                first_unit,
                if bound && packed & slots::SECOND_IS_LIGHTMAP == 0 {
                    second_unit
                } else {
                    u32::MAX
                },
            ),
            report,
        ));
        looks.push(surface);
        out.push(packed);
    }
    Roles {
        looks,
        packed: out,
        specular_exponent,
    }
}

/// What [`roles`] resolves per material slot, in material-table order:
/// [`roles`]'s own bit-packed word, and the specular exponent read off the
/// same resolved fragment program - kept together because both come out of
/// one pass over one parsed [`rcsmaterial::fragment::Program`] per material,
/// and a second pass to re-decode it for the exponent alone would parse
/// every material's microcode twice for no reason.
pub(super) struct Roles {
    /// The texture-routing bits of each material's slot word.
    pub(super) packed: Vec<u32>,
    /// Each material's look: its light inputs, the glow its program writes (see
    /// [`super::glow`]) and the role a later pass reads off its program.
    pub(super) looks: Vec<Material>,
    pub(super) specular_exponent: Vec<f32>,
}

/// Which texture unit each of a material's two `.gtf` slots reaches, read from
/// the **sampler name hash** the slot carries beside its path
/// (`rcsmodel::Material::texture_sampler`) against the resolved variant's own
/// sampler declaration.
///
/// # Why this is not the slot's ordinal
///
/// **Confidence 80**, and the number that earns it: of the disc's 13,933
/// populated texture slots, 8,021 carry a hash the material's own lit-race
/// variant declares as a sampler - and **only 776 of those land on the slot's
/// own ordinal**. The first slot reaches unit 1 on 4,751 of them. Reading the
/// hash is therefore closer to the file than counting slots is, on nine slots
/// out of ten. `docs/formats/rcsmaterial.md`, "A texture slot names its
/// sampler, and the slot's ordinal is not its unit", carries the sweep and the
/// three preimages (`Texture1`, `diffuse`, `lightmap`) that identify the field.
///
/// # Why the caller accepts this *and* the ordinal
///
/// **The hash adds identifications; it never removes them**, and that is a
/// measurement rather than caution. Two things break if it replaces the
/// ordinal outright. Talon's Junction's cloud plate is the first: its second
/// slot's hash is `lightmap`, its resolved variant declares no `lightmap` at
/// all, and its microcode plainly samples `cloud mask.gtf` at unit 1 - the
/// reading `docs/formats/rcsmaterial.md` traced end to end and this renderer
/// already draws correctly. The second showed up in a frame: replacing the
/// ordinal moved 27 of Talon's Junction's 442 slots off
/// `ALPHA_FROM_SECOND`, and the circuit's perforated trackside barrier - the
/// one beside the blimp at tick 295 - lost its holes and washed out. That
/// reading is retired: the pairing it rested on was off by one entry, and with
/// the entries paired correctly the hash answers on its own.
///
/// Where the variant declares no such sampler at all, this answers the
/// ordinal, which is what the caller would have used anyway.
fn units(
    declared: Option<&rcsmaterial::Declared>,
    material: &rcsmodel::Material,
    pick: Pick,
) -> (u32, u32) {
    // **The entries this renderer actually bound**, which [`picks`] chose and
    // which are not necessarily 0 and 1 - asking the hashes of entries 0 and 1
    // here would answer for textures no draw samples.
    let unit_of = |index: Option<usize>| {
        let (declared, (hash, path)) = (declared?, material.samplers.get(index?)?);
        path.as_ref()?;
        declared
            .samplers
            .iter()
            .find(|(h, _)| h == hash)
            .map(|&(_, unit)| unit)
    };
    let first = unit_of(pick.albedo);
    let second = unit_of(pick.aux);
    // A material whose two slots resolve to the same unit is a reading that
    // cannot be right, and taking it would paint the first texture through the
    // second's role. The ordinal answers for the second slot there.
    match (first.unwrap_or(0), second) {
        (f, Some(s)) if s != f => (f, s),
        (f, _) => (f, u32::from(f != 1)),
    }
}

/// Which shader variant each material slot resolves to, in material-table
/// order.
///
/// **The first use of the variant key this project can read.** A material is a
/// table of up to 68 shader variants and the original picks one by a two-part
/// key - see `oag_rcs::rcsmaterial`. Half of it a chunk decides, from its
/// own vertex declaration; half a render pass decides, and for an ordinary lit
/// race that half is [`rcsmaterial::LIT_RACE_PASS`].
///
/// Resolving it **per material slot** rather than per draw is sound because a
/// slot never has to be two things at once: measured over all 123 `.rcsmodel`
/// on the disc and the 3,566 slots they use, zero serve chunks whose
/// chunk-determined keys differ (`a_material_slot_never_needs_two_different_variants`).
/// The first chunk naming a slot therefore answers for all of them.
///
/// Nothing shades differently for this yet. It is carried so the shader step is
/// a shader step, and counted so the loader report says how much of a circuit
/// the reading actually reaches.
///
/// **Also returned, per slot: whether the material ships a `StaticQuake` row** -
/// the vertex program the Quake's displacement is the only difference of. A draw
/// can only be issued under that class if its material carries the row, so the
/// surfaces the wave can reach are the materials that do, an authored set (381
/// of the disc's 1,632 materials, 281 of Talon's Junction's 2,211 draws). See
/// `GpuVertex::quake`.
pub(super) fn variants(
    model: &rcsmodel::Model,
    textures: Textures<'_>,
    report: &mut Report,
) -> (Vec<Option<rcsmaterial::Variant>>, Vec<bool>) {
    // One representative chunk per slot, which the invariant above licenses,
    // and how many chunks each slot serves - because the slot is not the
    // meaningful unit. Talon's Junction declares 442 materials and only 302 are
    // named by any chunk, so counting over all of them dilutes the answer with
    // slots nothing draws.
    let mut decl_of: std::collections::HashMap<u32, Option<&rcsmodel::VertexDecl>> =
        Default::default();
    let mut chunks_of: std::collections::HashMap<u32, usize> = Default::default();
    // **Every surface of every chunk, not each chunk's first alone.** See
    // `flips`'s identical walk for why: a material painted only as a second
    // (or later) surface over another chunk's geometry - `Mesh::surfaces`,
    // the shape Talon's Junction's magstrip floor uses - never appears as any
    // chunk's own `.material`, so it would otherwise read as zero chunks
    // below and fall into "declared and never drawn" without this ever
    // resolving a variant for it, even though `super::build`'s own emit loop
    // draws it through exactly this same `Mesh::surfaces` walk.
    for mesh in model.meshes.iter().flat_map(rcsmodel::Mesh::surfaces) {
        decl_of.entry(mesh.material).or_insert(mesh.decl.as_ref());
        *chunks_of.entry(mesh.material).or_default() += 1;
    }

    let mut cache: std::collections::HashMap<String, Option<rcsmaterial::RcsMaterial>> =
        Default::default();
    let mut out = Vec::with_capacity(model.materials.len());
    let mut quake = Vec::with_capacity(model.materials.len());
    for (slot, material) in model.materials.iter().enumerate() {
        let ordinal = u32::try_from(slot).unwrap_or(u32::MAX);
        let chunks = chunks_of.get(&ordinal).copied().unwrap_or(0);
        if chunks == 0 {
            // Declared and never drawn: not a gap in this reading, so it is not
            // counted as one.
            out.push(None);
            quake.push(false);
            continue;
        }
        // The material's own name is its path in the archive.
        let parsed = cache
            .entry(material.name.clone())
            .or_insert_with(|| {
                textures(&format!("/{}", material.name))
                    .as_deref()
                    .and_then(|blob| rcsmaterial::RcsMaterial::parse(blob).ok())
            })
            .clone();
        let Some(parsed) = parsed else {
            report.materials_unread += 1;
            out.push(None);
            quake.push(false);
            continue;
        };
        quake.push(
            parsed
                .variants
                .iter()
                .any(|v| v.class == Some(rcsmaterial::Class::StaticQuake)),
        );
        let decl = decl_of.get(&ordinal).copied().flatten();
        // Numerically, not by union: bits 1-2 are a four-way field and
        // `Features::with` would leave both `Ambient` and `IleLightmap` set,
        // naming a permutation nothing ships. See `Features::chunk_word`.
        let word = rcsmaterial::Features::chunk_word(rcsmaterial::LIT_RACE_PASS, decl);
        let key = rcsmaterial::Features::from_pass_word(word);
        // `Static` first, since it is what every world chunk uses and what
        // most materials ship a row for. Falling through the rest of
        // `Class::ALL` - `StaticQuake` (`Static`'s own programs with the
        // Quake weapon's displacement in front, which `GpuVertex::quake`
        // and `quake.wesl` carry instead), `RigidBody` (a moving body's own class, ships and
        // weapons) and `StaticUncompressed` - covers a material whose table
        // ships only one of those, such as
        // `data/materials/frontendscene/basic_vertexemissive.rcsmaterial`
        // (`RigidBody` only) or a ship hull material for which `Static`'s
        // key happens to miss.
        //
        // **This is a fallback across classes, not a search over the key**:
        // `(class, features)` is still looked up exactly, one class at a
        // time, and never relaxed. It is sound because the **fragment**
        // program - the only half this renderer reads - is class-independent
        // wherever both exist: `crates/render/examples/
        // hd_class_fragment_share_check.rs` checked every `.rcsmaterial` on
        // the disc for a same-feature-hash pair across classes and found
        // **zero** of 36,257 with a different fragment block, only the
        // vertex program (which encodes the vertex-class-specific position
        // transform this project's own generic decoder does not run) ever
        // differs. So whichever class's row happens to exist answers the
        // same shading.
        //
        // **Measured before wiring**: this fallback moves the disc's `Static`
        // misses by exactly one material
        // (`frontendscene_hd_atg.vex`'s `basic_vertexemissive.rcsmaterial`,
        // `RigidBody`-only) - not the ship hull's 78, which
        // `crates/rcs/src/rcsmodel/vertex_decl.rs`'s `vertex_colour()` fix
        // resolves instead (see `hd_ship_class_census.rs`'s own doc comment
        // for the disc-wide count that settled which bug this actually was).
        let variant = rcsmaterial::Class::ALL
            .into_iter()
            .find_map(|class| parsed.variant(class, key));
        match variant {
            Some(v) => {
                report.variants_resolved += 1;
                report.variant_chunks += chunks;
                out.push(Some(*v));
            }
            None => {
                report.variants_unshipped += 1;
                report.variant_chunks_missed += chunks;
                out.push(None);
            }
        }
    }
    (out, quake)
}

#[cfg(test)]
mod tests {
    use super::*;
    // Only the tests still name these: the block/RGBA choice they assert moved
    // to `ModelTexture::from_gtf`, which this module now delegates to.
    use super::super::super::{BlockFormat, Texels};

    /// A program-computed constant is baked with the title's own curve, so the
    /// shader's decode reads it back. Half grey: HD's sRGB gives 188, the `2.2`
    /// power 186 and 2048's square root 180. Fails with the fixed power on HD.
    #[test]
    fn a_raw_value_is_encoded_with_the_titles_curve() {
        assert_eq!(raw_to_texel(0.5, SceneStore::Encoded), 188);
        assert_eq!(raw_to_texel(0.5, SceneStore::Computed), 186);
        assert_eq!(raw_to_texel(0.5, SceneStore::Squared), 180);
    }

    /// Byte, decode, raw value, encode: the byte comes back within one level on
    /// every title.
    #[test]
    fn a_raw_value_round_trips_through_the_shaders_decode() {
        for store in [
            SceneStore::Encoded,
            SceneStore::Computed,
            SceneStore::Squared,
        ] {
            for byte in (0..=255u32).step_by(5) {
                let raw = store.texel_decode(byte as f32 / 255.0);
                let back = i32::from(raw_to_texel(raw, store));
                assert!(
                    (back - byte as i32).abs() <= 1,
                    "{store:?}: {byte} -> {back}"
                );
            }
        }
    }

    fn declared(samplers: &[(u32, u32)]) -> rcsmaterial::Declared {
        rcsmaterial::Declared {
            parameters: Vec::new(),
            samplers: samplers.to_vec(),
            parameter_patches: Vec::new(),
        }
    }

    fn material(first: u32, second: Option<u32>) -> rcsmodel::Material {
        let samplers = std::iter::once((first, Some("a.gtf".to_string())))
            .chain(second.map(|h| (h, Some("b.gtf".to_string()))))
            .collect();
        rcsmodel::Material {
            name: "m.rcsmaterial".to_string(),
            state: 1,
            src_factor: 0,
            dst_factor: 0,
            alpha_func: 0,
            alpha_ref: 0.0,
            texture: "a.gtf".to_string(),
            second_texture: second.map(|_| "b.gtf".to_string()),
            texture_sampler: first,
            second_texture_sampler: second,
            samplers,
            parameters: Vec::new(),
            curve: None,
        }
    }

    /// A minimal `.gtf`: one `DXT1` texture, `width` x `height`, with a chain
    /// of `mip_levels` if the caller asks for one.
    ///
    /// Twelve-byte header, one 36-byte descriptor, then the blocks. Every field
    /// the parser checks is filled from the arguments, so a wrong one fails
    /// `Gtf::parse` here rather than being silently ignored.
    fn dxt1(width: u16, height: u16, mip_levels: u8) -> Vec<u8> {
        let mut blob = vec![0u8; 48];
        blob[0..4].copy_from_slice(&0x0105_0000u32.to_be_bytes());
        blob[8..12].copy_from_slice(&1u32.to_be_bytes());
        let length: usize = (0..mip_levels)
            .map(|level| {
                let w = (u32::from(width) >> level).max(1).div_ceil(4) as usize;
                let h = (u32::from(height) >> level).max(1).div_ceil(4) as usize;
                w * h * 8
            })
            .sum();
        blob[16..20].copy_from_slice(&48u32.to_be_bytes());
        blob[20..24].copy_from_slice(&(length as u32).to_be_bytes());
        blob[24] = 0x06;
        blob[25] = mip_levels;
        blob[26] = 2;
        blob[32..34].copy_from_slice(&width.to_be_bytes());
        blob[34..36].copy_from_slice(&height.to_be_bytes());
        blob[36..38].copy_from_slice(&1u16.to_be_bytes());
        blob.resize(48 + length, 0);
        blob
    }

    /// A texture with a chain keeps the disc's blocks and the disc's levels.
    ///
    /// The 4.5x that makes an HD race fit in half a gigabyte, and the levels
    /// are the ones the original minified with rather than a box filter of the
    /// base - see `docs/formats/gtf.md`.
    #[test]
    fn a_chained_dxt1_keeps_its_blocks_and_its_own_mip_levels() {
        let decoded = decode_texture("a.gtf", &dxt1(8, 8, 4)).expect("decodes");
        let Texels::Blocks { format, levels } = &decoded.texels else {
            panic!("a chained DXT1 should keep its blocks");
        };
        assert_eq!(*format, BlockFormat::Bc1);
        assert_eq!(
            levels.iter().map(Vec::len).collect::<Vec<_>>(),
            [32, 8, 8, 8],
            "8x8, 4x4, 2x2 and 1x1, each a whole number of 8-byte blocks"
        );
    }

    /// With no chain in the file there is nothing to bind, so it decodes and
    /// the renderer box-filters its own - 649 of the disc's 7,131.
    #[test]
    fn a_single_level_dxt1_decodes_instead() {
        let decoded = decode_texture("a.gtf", &dxt1(8, 8, 1)).expect("decodes");
        assert!(
            matches!(decoded.texels, Texels::Rgba8(ref rgba) if rgba.len() == 8 * 8 * 4),
            "a single-level file takes the RGBA path"
        );
    }

    /// **One decoded texture, however many slots name it.**
    ///
    /// The slots are positional and a circuit's lightmap atlas is named by 275
    /// of Talon's Junction's 442 at once, so a copy per slot retained 1,858 MiB
    /// where 277 MiB had been decoded - and `mesh_render::build` keys its
    /// uploads on this very identity, so losing the sharing here costs it there
    /// too. Nothing about the pictures would look wrong, which is why it needs
    /// a test.
    #[test]
    fn every_slot_naming_one_texture_shares_it_rather_than_copying() {
        let blob = dxt1(8, 8, 4);
        let model = rcsmodel::Model {
            meshes: Vec::new(),
            materials: (0..8).map(|_| material(0, None)).collect(),
        };
        let picks = vec![Pick::default(); model.materials.len()];
        let mut loads = 0;
        let mut load = |path: &str| {
            loads += 1;
            (path == "a.gtf").then(|| blob.clone())
        };
        let mut report = Report::default();
        let (skins, _) = skin(
            &model,
            &picks,
            &mut load,
            SceneStore::default(),
            &mut report,
        );

        assert_eq!(loads, 1, "one read of the archive, not one per slot");
        let first = skins[0].as_ref().expect("slot 0 is textured");
        assert_eq!(skins.len(), 8);
        for (slot, texture) in skins.iter().enumerate() {
            let texture = texture.as_ref().expect("every slot names a.gtf");
            assert!(
                Arc::ptr_eq(first, texture),
                "slot {slot} holds a copy rather than the shared texture"
            );
        }
        assert_eq!(Arc::strong_count(first), 8, "eight slots, one allocation");
    }

    /// The declared binding wins over the ordinal, which is the whole point:
    /// Talon's Junction's `track_surface` puts its first texture at unit 1 and
    /// its second at unit 2.
    #[test]
    fn a_slots_sampler_hash_names_its_unit_and_the_ordinal_does_not() {
        let d = declared(&[(0x11cb_4f74, 0), (0x739a_786e, 1), (0x37b5_db58, 2)]);
        assert_eq!(
            units(
                Some(&d),
                &material(0x739a_786e, Some(0x37b5_db58)),
                Pick::default()
            ),
            (1, 2)
        );
    }

    /// No declaration to read - no variant resolved, or a block this reader
    /// cannot frame - answers exactly what the caller would have assumed.
    #[test]
    fn with_nothing_declared_the_ordinal_answers() {
        assert_eq!(
            units(
                None,
                &material(0x3bdc_0403, Some(0x37b5_db58)),
                Pick::default()
            ),
            (0, 1)
        );
    }

    /// The cloud plate's shape: the first slot's hash is declared, the second
    /// slot's is not, and the second falls back to the ordinal rather than
    /// going unknown - which is what keeps that surface drawing.
    #[test]
    fn an_undeclared_second_slot_keeps_the_ordinal() {
        let d = declared(&[(0x515e_298e, 0), (0xfd66_9142, 1)]);
        assert_eq!(
            units(
                Some(&d),
                &material(0x515e_298e, Some(0x37b5_db58)),
                Pick::default()
            ),
            (0, 1)
        );
    }

    /// Both slots resolving to one unit cannot be right, and taking it would
    /// paint the first texture through the second's role.
    #[test]
    fn two_slots_on_one_unit_is_refused() {
        let d = declared(&[(0xaaaa_aaaa, 1)]);
        assert_eq!(
            units(
                Some(&d),
                &material(0xaaaa_aaaa, Some(0xaaaa_aaaa)),
                Pick::default()
            ),
            (1, 0)
        );
    }
}
