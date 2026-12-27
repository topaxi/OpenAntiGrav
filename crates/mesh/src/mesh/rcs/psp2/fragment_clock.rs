//! 2048's materials whose fragment program moves a picture with the engine `time`.
//!
//! Read off the fragment programs (`docs/formats/2048-material-params.md`, "The magstrip wave"
//! and "The scrolling glow"). Each admitted material takes a glow-table entry, and up to a third
//! and a fourth binding beside its picture.
//!
//! **The magstrips** (`mageffect*`): HD's magstrip inputs under the same names, the wave read at
//! `uv * UVScale + time`, both pictures squared first.
//!
//! - `mageffect08`, `mageffect08_floor`: HD's dodge, `e / (1 - mix(e, w, a) * Colour)`.
//! - `mageffect_modded`: `e + mix(e, w * (1, 1, 0), a)`; no `Colour`.
//!
//! **Omega** (PS4) compiles `mageffect08` and `mageffect_modded` as one dodge with their own
//! `Colour`, neither picture squared, and a divisor floor read off the material's own programs
//! ([`gcn::magstrip_floor`]). Its normal map holds the third binding, so the emissive and wave
//! ride the fifth and sixth. `scroller_glow_v3`/`_v4` and the crowds compile to the laws below with
//! no squaring of their own, the sampler decoding; a crowd with a normal map reads its noise
//! fifth. Every other family keeps its still picture on a
//! PS4 model: its program is not wired here.
//!
//! **The scrolling glow** (`scroller_glow_v3`, `_v4`): the colour picture `B` is read at
//! `(Streak * (0.1 u + time * U_offest_per_second), v + time * V_offest_per_second)`, the drawn
//! picture is `Multiply`, and the output is `c * (light + 2)` with `c = Multiply^2 * B^2` (`_v4`)
//! or `Multiply^2 * H.a * screen(H^2, B^2)`, `H` the `Hexagon` picture at `uv * (UTile, VTile)`
//! (`_v3`).
//!
//! **The scanline billboards** (`scanlinebillboard`, `_alphaboost`, `_desaturate`): HD's
//! `scanlinebillboard` program term for term (`mesh::rcs::holo_billboard`), the taps squared by
//! the title's decode. They take HD's role, table pair and coordinate pairs; the advert is the
//! draw's picture, `smokeTexture` the second binding and `cellTileTexture` the third.
//!
//! **Tech De Ra's clouds and heat haze** (`tech_de_ra_cloud_effect`,
//! `emissive_alpha_heathaze_test`): HD's two laws term for term (`mesh::rcs::layered_ground`), the
//! taps squared by the title's decode (`docs/formats/2048-material-params.md`, "Tech De Ra's own
//! programs"). The clouds cover by their mask's red at `Uv1_Uv2`'s second pair; the haze is unlit
//! and cut out by the shifted picture's own alpha.
//!
//! **The crowd** (`fc08_Effects_Crowd`): HD's `nr_crowd_bustle` shift. The sprite (and so the
//! cutout) is read at `uv + n * noiseScale`, `n` the noise's green squared at
//! `uv * lodScale + 0.05 * time`; `0.05` is the programs' literal. The light and fog are the
//! ordinary lit path's.

use std::sync::Arc;

use oag_rcs::gcn;
use oag_rcs::rcsmaterial::name_hash;
use oag_rcs::rcsmodel::psp2::{self, material::Material};

use super::{Report, normal_map};
use crate::mesh::material::{Material as Described, Surface, WaveCombine};
use crate::mesh::rcs::Textures;
use crate::mesh::rcs::mag_wave::{COLOUR, EMISSIVE_SAMPLER, SCALE, WAVE_SAMPLER};
use crate::mesh::{ModelTexture, slots};

/// `mageffect_modded`'s wave tint, a literal of its programs (`sa`, `(1.0, 0.0)` read as
/// `.xxyz`).
const MODDED_TINT: [f32; 3] = [1.0, 1.0, 0.0];

/// One admitted material: its vertex bits and what it binds beside (or instead of) its picture.
struct Admitted {
    role: u32,
    /// The surface whose role bits the draw's look carries.
    surface: Surface,
    picture: Option<String>,
    second: Option<Arc<ModelTexture>>,
    /// `(k, w)`: the vertex's two coordinate pairs are `(u, w v)` and `k (u, v)`.
    pairs: Option<[f32; 2]>,
    third: Arc<ModelTexture>,
    fourth: Option<Arc<ModelTexture>>,
    /// `third` and `fourth` bind fifth and sixth instead.
    high: bool,
}

/// Per material, what it binds.
#[derive(Default)]
pub(super) struct Plan {
    admitted: Vec<Option<Admitted>>,
}

impl Plan {
    fn of(&self, material: Option<usize>) -> Option<&Admitted> {
        self.admitted.get(material?)?.as_ref()
    }

    pub fn any(&self) -> bool {
        self.admitted.iter().any(Option::is_some)
    }

    /// The vertex bits: the glow-table entry; `0` for any other material.
    pub fn role(&self, material: Option<usize>) -> u32 {
        self.of(material).map_or(0, |a| a.role)
    }

    /// The surface the draw's look takes, for an admitted material.
    pub fn surface(&self, material: Option<usize>) -> Option<Surface> {
        self.of(material).map(|a| a.surface)
    }

    /// The picture the draw binds in place of the material's own choice.
    pub fn picture(&self, material: Option<usize>) -> Option<&str> {
        self.of(material)?.picture.as_deref()
    }

    /// The picture bound second, in the lightmap's place.
    pub fn second(&self, material: Option<usize>) -> Option<&Arc<ModelTexture>> {
        self.of(material)?.second.as_ref()
    }

    pub fn any_second(&self) -> bool {
        self.admitted.iter().flatten().any(|a| a.second.is_some())
    }

    /// Whether `material`'s programs read no light: the heat haze.
    pub fn unlit(&self, material: Option<usize>) -> bool {
        self.surface(material)
            .is_some_and(|s| matches!(s, Surface::HeatHaze { .. }))
    }

    /// A cloud vertex's `(texcoord, texcoord2)`, off the packed `Uv1_Uv2`: the pictures' pair and
    /// the mask's. `None` for any other material.
    pub fn cloud_coordinates(
        &self,
        material: Option<usize>,
        packed: Option<&[f32; 4]>,
    ) -> Option<([f32; 2], [f32; 2])> {
        let &[a, b, c, d] = packed?;
        self.surface(material)
            .is_some_and(|s| matches!(s, Surface::CloudOverlay { .. }))
            .then_some(([a, b], [c, d]))
    }

    /// Whether `material` is a waterfall, whose three coordinate pairs are the file's own.
    fn is_waterfall(&self, material: Option<usize>) -> bool {
        self.surface(material)
            .is_some_and(|s| matches!(s, Surface::Waterfall { .. }))
    }

    /// A waterfall vertex's `(texcoord, lightmap, texcoord2)`: `Uv1`, `Uv4` and `Uv3`, off the
    /// packed `Uv1_Uv3` and the `Uv4` attribute. `None` for any other material.
    pub fn waterfall_coordinates(
        &self,
        material: Option<usize>,
        packed: Option<&[f32; 4]>,
        uv4: Option<&[f32; 2]>,
    ) -> Option<([f32; 2], [f32; 2], [f32; 2])> {
        let (&[a, b, c, d], &uv4) = (packed?, uv4?);
        self.is_waterfall(material).then_some(([a, b], uv4, [c, d]))
    }

    /// The vertex's two coordinate pairs, from its picture's, where the program lays them.
    pub fn pairs(&self, material: Option<usize>, [u, v]: [f32; 2]) -> Option<([f32; 2], [f32; 2])> {
        let [k, w] = self.of(material)?.pairs?;
        Some(([u, w * v], [k * u, k * v]))
    }

    pub fn third(&self, material: Option<usize>) -> Option<&Arc<ModelTexture>> {
        self.of(material).filter(|a| !a.high).map(|a| &a.third)
    }

    pub fn fourth(&self, material: Option<usize>) -> Option<&Arc<ModelTexture>> {
        self.of(material).filter(|a| !a.high)?.fourth.as_ref()
    }

    pub fn any_high(&self) -> bool {
        self.admitted.iter().flatten().any(|a| a.high)
    }

    pub fn fifth(&self, material: Option<usize>) -> Option<&Arc<ModelTexture>> {
        self.of(material).filter(|a| a.high).map(|a| &a.third)
    }

    pub fn sixth(&self, material: Option<usize>) -> Option<&Arc<ModelTexture>> {
        self.of(material).filter(|a| a.high)?.fourth.as_ref()
    }
}

/// What an admitted material reads before its pictures are decoded.
struct Reads<'m> {
    /// The table entries, consecutive; the vertex names the first.
    surfaces: Vec<Surface>,
    /// The surface whose role bits the vertex carries.
    role: Surface,
    picture: Option<&'m str>,
    second: Option<&'m str>,
    pairs: Option<[f32; 2]>,
    third: &'m str,
    fourth: Option<&'m str>,
    speed: f32,
    high: bool,
}

fn sampler<'m>(material: &'m Material, name: &str) -> Option<&'m str> {
    material.sampler(name_hash(name)).filter(|p| !p.is_empty())
}

fn scalar(material: &Material, name: &str) -> Option<f32> {
    material.param(name_hash(name))?.first().copied()
}

fn magstrip<'m>(material: &'m Material, stem: &str) -> Option<Option<Reads<'m>>> {
    let (combine, colour) = match stem {
        "mageffect08" | "mageffect08_floor" => (WaveCombine::Squared, None),
        "mageffect_modded" => (WaveCombine::SquaredAdd, Some(MODDED_TINT)),
        _ => return None,
    };
    let reads = || {
        let colour = match colour {
            Some(c) => c,
            None => {
                let c = material.param(COLOUR)?;
                [*c.first()?, *c.get(1)?, *c.get(2)?]
            }
        };
        let path = |hash| material.sampler(hash).filter(|p| !p.is_empty());
        let surface = Surface::MagWave {
            colour,
            floor: 0.0,
            scale: *material.param(SCALE)?.first()?,
            looped: false,
            combine,
        };
        Some(Reads {
            surfaces: vec![surface],
            role: surface,
            picture: None,
            second: None,
            pairs: None,
            third: path(EMISSIVE_SAMPLER)?,
            fourth: Some(path(WAVE_SAMPLER)?),
            speed: 1.0,
            high: false,
        })
    };
    Some(reads())
}

/// Omega's magstrips, their divisor floor read off `file`, the material's own `.rcsmaterial`.
/// The mask, wave and tint are authored under HD's names; `mageffect_modded` compiles to the
/// same dodge as `mageffect08`.
fn gcn_magstrip<'m>(
    material: &'m Material,
    stem: &str,
    textures: Textures<'_>,
) -> Option<Option<Reads<'m>>> {
    if !matches!(stem, "mageffect08" | "mageffect_modded") {
        return None;
    }
    let mut reads = || {
        let floor = gcn::magstrip_floor(&textures(&material.name)?)?;
        let c = material.param(COLOUR)?;
        let path = |hash| material.sampler(hash).filter(|p| !p.is_empty());
        let surface = Surface::MagWave {
            colour: [*c.first()?, *c.get(1)?, *c.get(2)?],
            floor,
            scale: *material.param(SCALE)?.first()?,
            looped: false,
            combine: WaveCombine::Gcn,
        };
        Some(Reads {
            surfaces: vec![surface],
            role: surface,
            picture: None,
            second: None,
            pairs: None,
            third: path(EMISSIVE_SAMPLER)?,
            fourth: Some(path(WAVE_SAMPLER)?),
            speed: 1.0,
            high: true,
        })
    };
    Some(reads())
}

fn scroller<'m>(material: &'m Material, stem: &str) -> Option<Option<Reads<'m>>> {
    let hexagon = match stem {
        "scroller_glow_v3" => true,
        "scroller_glow_v4" => false,
        _ => return None,
    };
    let reads = || {
        let tile = if hexagon {
            [
                scalar(material, "UTileValue")?,
                scalar(material, "VTileValue")?,
            ]
        } else {
            [1.0, 1.0]
        };
        let surface = Surface::ScrollerGlow {
            rate: [
                scalar(material, "U_offest_per_second")?,
                scalar(material, "V_offest_per_second")?,
            ],
            streak: scalar(material, "Streak")?,
            tile,
            hexagon,
        };
        Some(Reads {
            surfaces: vec![surface],
            role: surface,
            picture: Some(sampler(material, "Multiply")?),
            second: None,
            pairs: None,
            third: sampler(material, "BaseColour")?,
            fourth: if hexagon {
                Some(sampler(material, "Hexagon")?)
            } else {
                None
            },
            speed: 0.0,
            high: false,
        })
    };
    Some(reads())
}

fn billboard<'m>(material: &'m Material, stem: &str) -> Option<Option<Reads<'m>>> {
    if !matches!(
        stem,
        "scanlinebillboard" | "scanlinebillboard_alphaboost" | "scanlinebillboard_desaturate"
    ) {
        return None;
    }
    let reads = || {
        let tint = material.param(name_hash("EmissiveMult"))?;
        let optional = |name, absent| match material.param(name_hash(name)) {
            Some(v) => v.first().copied(),
            None => Some(absent),
        };
        let k = scalar(material, "SmokeScale")?;
        let w = scalar(material, "ScanlineScale")?;
        Some(Reads {
            surfaces: vec![
                Surface::HoloRates {
                    rates: [
                        scalar(material, "SmokeRate")?,
                        -scalar(material, "ScanlineRate")?,
                        1.0,
                    ],
                    single_pair: true,
                },
                Surface::HoloLayer {
                    tint: [*tint.first()?, *tint.get(1)?, *tint.get(2)?],
                    scan_scale: k,
                    layer_v: w,
                    alpha_boost: optional("Alphaboost", 0.0)?,
                    desaturate: optional("Desaturate", 1.0)?,
                },
            ],
            role: Surface::HoloBillboard,
            picture: Some(sampler(material, "BillboardDiffuseImage")?),
            third: sampler(material, "cellTileTexture")?,
            fourth: None,
            second: Some(sampler(material, "smokeTexture")?),
            pairs: Some([k, w]),
            speed: 0.0,
            high: false,
        })
    };
    Some(reads())
}

/// The crowd's clock rate, a literal of its programs.
const CROWD_RATE: f32 = 0.05;

fn crowd<'m>(material: &'m Material, stem: &str) -> Option<Option<Reads<'m>>> {
    if stem != "fc08_effects_crowd" {
        return None;
    }
    let reads = || {
        let surface = Surface::CrowdBustle {
            uv_scale: scalar(material, "lodScale")?,
            rate: CROWD_RATE,
            strength: scalar(material, "noiseScale")?,
            noise_fifth: false,
        };
        Some(Reads {
            surfaces: vec![surface],
            role: surface,
            picture: None,
            second: None,
            pairs: None,
            third: sampler(material, "throngNoiseMap")?,
            fourth: None,
            speed: 0.0,
            high: false,
        })
    };
    Some(reads())
}

/// Omega's crowds: `fc08_Effects_Crowd` (2048's circuits) and `NR_crowd_bustle`/`_normal` (HD's),
/// one law under two sets of sampler names. `noise_fifth` is set where the material already binds
/// a normal map third.
fn gcn_crowd<'m>(
    material: &'m Material,
    stem: &str,
    noise_fifth: bool,
) -> Option<Option<Reads<'m>>> {
    let noise = match stem {
        "fc08_effects_crowd" => "throngNoiseMap",
        "nr_crowd_bustle" | "nr_crowd_bustle_normal" => "throngNoiseTexture",
        _ => return None,
    };
    let reads = || {
        let surface = Surface::CrowdBustle {
            uv_scale: scalar(material, "lodScale")?,
            rate: CROWD_RATE,
            strength: scalar(material, "noiseScale")?,
            noise_fifth,
        };
        Some(Reads {
            surfaces: vec![surface],
            role: surface,
            picture: None,
            second: None,
            pairs: None,
            third: sampler(material, noise)?,
            fourth: None,
            speed: 0.0,
            high: noise_fifth,
        })
    };
    Some(reads())
}

/// The hash of `mr_waterfall`'s `Emissive` sampler.
const WATERFALL_EMISSIVE: u32 = 0xfa79_b1cd;

/// `mr_waterfall`: the `Diffuse` scrolls on the draw's own coordinate (`glow`'s vertex clock), the
/// `Emissive` and `Alpha_decal` here, each at its own authored pair of rates.
fn waterfall<'m>(material: &'m Material, stem: &str) -> Option<Option<Reads<'m>>> {
    if stem != "mr_waterfall" {
        return None;
    }
    let reads = || {
        let pair = |u: &str, v: &str| Some([scalar(material, u)?, scalar(material, v)?]);
        let surface = Surface::Waterfall {
            emissive: pair(
                "Emissive_U_offest_per_second1",
                "Emissive_V_offest_per_second1",
            )?,
            alpha: pair("Alpha_U_offest_per_second2", "Alpha_V_offest_per_second2")?,
        };
        Some(Reads {
            surfaces: vec![surface],
            role: surface,
            picture: Some(sampler(material, "Diffuse")?),
            second: None,
            pairs: None,
            third: material
                .sampler(WATERFALL_EMISSIVE)
                .filter(|p| !p.is_empty())?,
            fourth: Some(sampler(material, "Alpha_decal")?),
            speed: 0.0,
            high: false,
        })
    };
    Some(reads())
}

fn colour(material: &Material, name: &str) -> Option<[f32; 3]> {
    let v = material.param(name_hash(name))?;
    Some([*v.first()?, *v.get(1)?, *v.get(2)?])
}

/// `tech_de_ra_cloud_effect`: `Texture2` is overlaid by `Texture1`, each at its own rate along
/// `u` and one rate along `v`, and the tint overlays the result; `Texture3` is the coverage. The
/// names say otherwise (`Constant1` moves `Texture2` along `u`), the programs' reads are these.
fn clouds<'m>(material: &'m Material, stem: &str) -> Option<Option<Reads<'m>>> {
    if stem != "tech_de_ra_cloud_effect" {
        return None;
    }
    let reads = || {
        let surface = Surface::CloudOverlay {
            tint: colour(material, "Constant2")?,
            first: scalar(material, "Constant1")?,
            second: scalar(material, "U_offest_per_second")?,
            rise: scalar(material, "V_offest_per_second")?,
        };
        Some(Reads {
            surfaces: vec![surface],
            role: surface,
            picture: Some(sampler(material, "Texture2")?),
            second: Some(sampler(material, "Texture3")?),
            pairs: None,
            third: sampler(material, "Texture1")?,
            fourth: None,
            speed: 0.0,
            high: false,
        })
    };
    Some(reads())
}

/// `emissive_alpha_heathaze_test`: `Colour_Alpha` shifted along the diagonal by the scrolled
/// `Noise`'s red, times `EmissiveMult`.
fn haze<'m>(material: &'m Material, stem: &str) -> Option<Option<Reads<'m>>> {
    if stem != "emissive_alpha_heathaze_test" {
        return None;
    }
    let reads = || {
        let surface = Surface::HeatHaze {
            gain: colour(material, "EmissiveMult")?,
            wobble: scalar(material, "DistortionAmplitude")?,
            tile: scalar(material, "Frequency")?,
            rate: scalar(material, "DistortionSpeed")?,
        };
        Some(Reads {
            surfaces: vec![surface],
            role: surface,
            picture: Some(sampler(material, "Colour_Alpha")?),
            second: None,
            pairs: None,
            third: sampler(material, "Noise")?,
            fourth: None,
            speed: 0.0,
            high: false,
        })
    };
    Some(reads())
}

/// The bits a role carries beside its table entry. The waterfall's and the haze's alpha is the
/// drawn picture's, the clouds' the second binding's.
fn alpha_bits(role: Surface) -> u32 {
    match role {
        Surface::Waterfall { .. } | Surface::HeatHaze { .. } => slots::DEFAULT,
        Surface::CloudOverlay { .. } => slots::ALPHA_FROM_SECOND,
        _ => 0,
    }
}

/// `None` for a material no rule names; `Some(None)` for a named one that does not author what
/// its program reads. `textures` reads the material file a PS4 rule asks its programs of.
fn reads<'m>(
    material: &'m Material,
    ps4: bool,
    normal_bound: bool,
    textures: Textures<'_>,
) -> Option<Option<Reads<'m>>> {
    let stem = super::refraction::file_stem(material).to_ascii_lowercase();
    if ps4 {
        return gcn_magstrip(material, &stem, textures)
            .or_else(|| scroller(material, &stem))
            .or_else(|| gcn_crowd(material, &stem, normal_bound));
    }
    magstrip(material, &stem)
        .or_else(|| scroller(material, &stem))
        .or_else(|| billboard(material, &stem))
        .or_else(|| crowd(material, &stem))
        .or_else(|| waterfall(material, &stem))
        .or_else(|| clouds(material, &stem))
        .or_else(|| haze(material, &stem))
}

/// Admits each material whose pictures decode. A file whose programs are GCN (`ps4`) keeps its
/// still picture except where the law was read off the GCN program too (the magstrips, the
/// scrolling glow and the crowds).
pub(super) fn plan(
    decoded: &psp2::Model,
    (ps4, normals): (bool, &normal_map::Plan),
    emissive: &mut Vec<Described>,
    textures: Textures<'_>,
    report: &mut Report,
) -> Plan {
    let mut out = Plan::default();
    let mut cache: std::collections::HashMap<String, Option<Arc<ModelTexture>>> =
        std::collections::HashMap::new();
    for (at, material) in decoded.materials.iter().enumerate() {
        out.admitted.push(None);
        let Some(named) = reads(
            material,
            ps4,
            normals.of(Some(at)).is_some(),
            &mut *textures,
        ) else {
            continue;
        };
        let mut picture = |path: &str| {
            cache
                .entry(path.to_string())
                .or_insert_with(|| super::picture_memo::picture(path, textures, report))
                .clone()
        };
        let admitted = named.and_then(|r| {
            let third = picture(r.third)?;
            let fourth = match r.fourth {
                Some(path) => Some(picture(path)?),
                None => None,
            };
            let second = match r.second {
                Some(path) => Some(picture(path)?),
                None => None,
            };
            let entries: Vec<Described> = r
                .surfaces
                .into_iter()
                .map(|s| Described::of(s).at(r.speed))
                .collect();
            let n = entries.len();
            let index = emissive
                .windows(n)
                .position(|seen| seen == entries)
                .or_else(|| {
                    (emissive.len() + n < crate::mesh::rcs::EMISSIVE_LIMIT).then(|| {
                        emissive.extend(entries);
                        emissive.len() - n
                    })
                })?;
            Some(Admitted {
                role: (u32::try_from(index + 1).ok()? << slots::MATERIAL_SHIFT)
                    | alpha_bits(r.role),
                surface: r.role,
                picture: r.picture.map(str::to_string),
                second,
                pairs: r.pairs,
                third,
                fourth,
                high: r.high,
            })
        });
        let outcome = if admitted.is_some() {
            report.fragment_clock_bound += 1;
            crate::mesh::rcs::census::Outcome::Drawn
        } else {
            report.fragment_clock_unread += 1;
            crate::mesh::rcs::census::Outcome::NotDrawn
        };
        crate::mesh::rcs::census::claim(at, "fragment_clock", outcome);
        out.admitted[at] = admitted;
    }
    out
}
