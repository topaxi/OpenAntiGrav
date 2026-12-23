//! The 2048-lineage sun lens flare (`LensFlare.cpp`, 2048 and Omega): a glow quad at the sun,
//! ten rings of three stacked quads along the line through the screen centre with a chromatic
//! split, a sun disc, and on 2048 an H ray or a six-ray fan.
//!
//! The law is `docs/ghidra/functions/ps4-omega-eu/lens-flare.md` ("The law, as far as read",
//! both executables) and `docs/ghidra/functions/vita-2048-eu-v104/lens-flare.md` (2048's
//! visibility). This module is the wgpu-free half: [`Placement::new`] turns a sun, a camera and
//! a viewport into quads. [`pipeline`] finds the occlusion on the GPU and draws them.
//!
//! **Authored** (the circuit's `.EnvSettings`): the sun direction and colour, the H ray flag and
//! widths, Omega's scale and brightness keys; the three atlases and Omega's `SunMask`. **The
//! executable's**: the ring table, the size cycle, the glow and ring constants, the occlusion.
//!
//! The occlusion is one value per frame on the GPU (a 1x1 float target, as Omega's own is), so a
//! quad carries what depends on it as a [`Kind`] and the shader applies it: on Omega it
//! multiplies every quad's RGB; on 2048 it scales `A` and gates the H ray and the fan.
//!
//! **Chosen**
//! - `Lens Flare Flicker` is held at 0 (the ring factor 0.7, no size jitter), as every circuit
//!   in the census authors it.
//! - Quads are square on the viewport drawn.
//! - Omega's cone is probed in this frame's depth inside the screen; a sample off the screen
//!   counts as covered. 2048's sun query is probed as a disc of radius `size / 2` at the
//!   centre's depth, its samples off the screen counted as covered; the original draws a sphere
//!   of radius `size` and clips it (`docs/ghidra/functions/vita-2048-eu-v104/engine-flare.md`,
//!   "The query's primitive"), as the sprites' probes here do ([`SphereProbe`]).
//! - 2048's sun disc is drawn only over the sky (its depth test at 0.9 is not mapped onto our
//!   depth range).
//! - A view whose occlusion has no history starts settled (2048's recovery ramp begins at the
//!   first reading, not at zero).

use oag_core::math::{Mat4, Vec3, Vec4};

pub mod pipeline;

#[cfg(test)]
mod tests;

pub use crate::lens_flare::Atlas;

/// Rings in the chain.
pub const RINGS: usize = 10;

/// 2048's engine-flare sprites, one visibility query each, the original's slot count.
pub const MAX_SPRITES: usize = 8;

/// Quads at most: the glow, three per ring, the sun disc, and six fan rays (or one H ray).
pub const MAX_QUADS: usize = 1 + 3 * RINGS + 1 + 6;

/// One entry of `LensFlare_RingTable` (`0x0183ec00` Omega, `0x815247e4` 2048, byte-identical).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingEntry {
    /// The atlas cell, `u0 = (c & 1) / 2`, `v0 = (c >> 1) / 2`.
    pub cell: u8,
    /// Whether fade A applies.
    pub fade_a_on: bool,
    /// Fade A's range.
    pub fade_a: [f32; 2],
    /// Fade B's range (the colour lift and the split).
    pub fade_b: [f32; 2],
    /// The chromatic split at full fade B, in atlas `v`.
    pub split: f32,
    /// The ring's colour, bytes.
    pub rgb: [u8; 3],
}

const fn entry(
    cell: u8,
    fade_a_on: bool,
    fade_a: [f32; 2],
    fade_b: [f32; 2],
    split: f32,
    rgb: [u8; 3],
) -> RingEntry {
    RingEntry {
        cell,
        fade_a_on,
        fade_a,
        fade_b,
        split,
        rgb,
    }
}

/// The ring table (`docs/ghidra/functions/ps4-omega-eu/lens-flare.md`, "The law").
pub const RING_TABLE: [RingEntry; 6] = [
    entry(0, true, [0.5, 1.2], [0.6, 0.95], 0.075, [128, 255, 255]),
    entry(1, false, [0.0, 0.0], [0.0, 0.5], 0.04, [255, 176, 255]),
    entry(2, true, [0.5, 1.5], [0.75, 1.0], 0.009, [255, 255, 176]),
    entry(3, false, [0.0, 0.0], [0.0, 0.1], 0.03, [255, 255, 255]),
    entry(3, true, [0.5, 1.5], [0.0, 0.6], 0.02, [224, 224, 255]),
    entry(1, true, [0.7, 1.1], [0.75, 1.0], 0.08, [224, 176, 255]),
];

/// `LensFlare_RingSizeCycle`.
pub const SIZE_CYCLE: [f32; 4] = [0.266, 0.5985, 0.133, 0.4655];

/// What a quad's colour, gate or length takes from the frame's occlusion value `v`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Kind {
    /// The glow: 2048 scales it by `v^2` (`A` squared), Omega multiplies by the term.
    Glow = 0,
    /// A ring quad: `v` on 2048, the term on Omega.
    Ring = 1,
    /// The sun disc: the term on Omega; over the sky alone and not by `v` on 2048.
    Sun = 2,
    /// 2048's H ray: drawn when `v > 0.15`, by `min((v - 0.15) / 0.35, 1) * v`.
    HRay = 3,
    /// One of 2048's six fan rays: drawn when `v > 0.6`, by `v`, stretched by `(v - 0.6) * 2.5`.
    Fan = 4,
    /// An engine-flare sprite: its alpha is the query's ratio times what the vertex carries.
    Sprite = 5,
}

/// What the sprite's vertex stage does with a query's ratio: `alpha = min(base * ratio, max)`,
/// nothing at a ratio of `cutoff` or less, then the size `radius_min + jitter * span + radius *
/// alpha` and its screen clamp (`docs/ghidra/functions/vita-2048-eu-v104/engine-flare.md`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteLaw {
    /// `Flare Radius Min`.
    pub radius_min: f32,
    /// `Flare Radius`.
    pub radius: f32,
    /// `Max Radius Jitter`.
    pub jitter_span: f32,
    /// `Flare Opacity Max`.
    pub opacity_max: f32,
    /// `Flare Size Clamp`, NDC.
    pub size_clamp: f32,
    /// The craft's global scale on the half-height.
    pub scale: f32,
    /// Half-width over half-height.
    pub aspect: f32,
    /// A ratio at or below this draws nothing.
    pub cutoff: f32,
    /// `Flare Occluder Radius`, the query sphere's radius in world units.
    pub occluder_radius: f32,
}

/// One craft's sprite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteCraft {
    /// The query's slot, the craft's own.
    pub slot: usize,
    /// The flare's world position.
    pub centre: Vec3,
    /// The query's centre ([`crate::exhaust::hd::sprite_query_centre`]).
    pub probe: Vec3,
    /// Everything of the alpha before the query's ratio.
    pub base: f32,
    /// This frame's radius jitter, the law's own range (2048: `-1..1`).
    pub jitter: f32,
}

/// A view's sprites.
#[derive(Debug, Clone, PartialEq)]
pub struct Sprites {
    /// The law's constants.
    pub law: SpriteLaw,
    /// The crafts that draw this frame.
    pub crafts: Vec<SpriteCraft>,
}

/// Which texture a quad samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Texture {
    /// `LensflareComponents_256x256`.
    Atlas = 0,
    /// `LensflareComponents_Rays`.
    Rays = 1,
    /// `LensflareComponent_Ray2`.
    HRay = 2,
    /// The engine flare's own (`Engine_Flare_Rich`), for [`Kind::Sprite`].
    Sprite = 3,
}

/// One quad in the target's normalised device coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quad {
    /// Corners: near-left, near-right, far-left, far-right (`uv` in the same order).
    pub corners: [[f32; 2]; 4],
    /// Added to the far corners times the fan's stretch (zero but for [`Kind::Fan`]).
    pub stretch: [f32; 2],
    /// Texture coordinates of the four corners.
    pub uv: [[f32; 2]; 4],
    /// The chromatic split in `v`: red at `uv - split`, blue at `uv + split`.
    pub split: f32,
    /// Linear RGB at an occlusion value of 1 (Omega) or a visible fraction of 1 (2048).
    pub rgb: [f32; 3],
    /// What the occlusion does to it.
    pub kind: Kind,
    /// What it samples.
    pub texture: Texture,
}

/// The H ray as a circuit authors it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HRay {
    /// `Lens Flare H Ray Min Width`.
    pub min_width: f32,
    /// `Lens Flare H Ray Max Width`.
    pub max_width: f32,
    /// `Lens Flare H Ray Height`.
    pub height: f32,
    /// `Lens Flare H Ray Max Brightness`.
    pub max_brightness: f32,
}

/// What a title draws besides the glow and rings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rays {
    /// Omega: neither.
    None,
    /// 2048 with the flag set.
    HRay(HRay),
    /// 2048 with the flag clear.
    Fan,
}

/// How the occlusion value is found.
#[derive(Debug, Clone, PartialEq)]
pub enum Occlusion {
    /// Omega's cone, with its mask.
    Cone {
        /// Half-angle, radians.
        half_angle: f32,
        /// The mask mean's normaliser.
        scale: f32,
        /// Added to the scaled mean.
        stale: f32,
        /// `SunMask`, RGBA8 sRGB, its red channel the weight.
        mask: Atlas,
    },
    /// 2048's visibility query.
    Query {
        /// Distance along the sun direction.
        distance: f32,
        /// The primitive's size.
        size: f32,
    },
}

/// One circuit's flare.
#[derive(Debug, Clone, PartialEq)]
pub struct Setup {
    /// Whether the sun's flare is drawn. `false` runs the pipeline for the engine-flare
    /// sprites alone, on a circuit that clears `Use Lens Flare`.
    pub sun: bool,
    /// A unit vector towards the sun (`Physical Sun direction`, normalised).
    pub direction: [f32; 3],
    /// `Sun color`.
    pub sun_colour: [f32; 3],
    /// `Lens Flare Scale` on Omega, 1 on 2048.
    pub scale: f32,
    /// `Lens Flare Sun Scale` on Omega, 1 on 2048.
    pub sun_scale: f32,
    /// `Lens Flare Brightness` on Omega, 1 on 2048.
    pub brightness: f32,
    /// `Lens Flare Sun Brightness` on Omega, 1 on 2048.
    pub sun_brightness: f32,
    /// The H ray or the fan.
    pub rays: Rays,
    /// How occlusion is found.
    pub occlusion: Occlusion,
    /// The three textures, in [`Texture`] order.
    pub textures: [Atlas; 3],
    /// The engine flare's own texture, for the sprites ([`Kind::Sprite`]); `None` where the
    /// title draws none.
    pub sprite_texture: Option<Atlas>,
    /// The sprite texture's sampler LOD bias, in levels, over the chain [`Self::sprite_texture`]
    /// carries (`0` samples the base alone).
    pub sprite_lod_bias: f32,
}

/// One sprite's data as the vertex buffer carries it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteVertex {
    /// The craft's slot.
    pub slot: usize,
    /// The flare's world position.
    pub centre: Vec3,
    /// Alpha before the ratio.
    pub base: f32,
    /// This frame's jitter.
    pub jitter: f32,
}

impl Setup {
    /// A setup that draws no sun, only the sprites with `texture`.
    #[must_use]
    pub fn sprites_only(texture: Atlas, lod_bias: f32) -> Self {
        let blank = || Atlas {
            width: 1,
            height: 1,
            levels: vec![vec![0; 4]],
        };
        Self {
            sun: false,
            direction: [0.0, 1.0, 0.0],
            sun_colour: [0.0; 3],
            scale: 1.0,
            sun_scale: 1.0,
            brightness: 1.0,
            sun_brightness: 1.0,
            rays: Rays::None,
            occlusion: Occlusion::Query {
                distance: 1.0,
                size: 1.0,
            },
            textures: [blank(), blank(), blank()],
            sprite_texture: Some(texture),
            sprite_lod_bias: lod_bias,
        }
    }
}

/// What the occlusion pass needs for one view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Probe {
    /// The probe's centre in the attachment, pixels (y down).
    pub centre: [f32; 2],
    /// Its half-extent in pixels: the cone's square, or the disc's radius.
    pub radius: f32,
    /// 2048: the primitive's depth; unused on Omega.
    pub depth: f32,
}

/// One engine-flare sprite's visibility query: a world-space sphere, of which the faces towards
/// the camera are tested less-equal against the scene's depth
/// (`docs/ghidra/functions/vita-2048-eu-v104/engine-flare.md`, "The query's primitive").
///
/// It is kept in view space and sampled on a fixed grid over [`Self::bounds`], so the ratio is a
/// share of the sphere's picture whatever the window, the render scale or the split.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SphereProbe {
    /// The centre in view space (x right, y up, the camera looking down -z).
    pub centre: [f32; 3],
    /// World units; 0 for a slot that draws no sprite.
    pub radius: f32,
    /// The part of the frame its silhouette spans: `x0, y0, x1, y1` in normalised device
    /// coordinates, cut to the frame, as the original's clipped fragments count in neither total.
    pub bounds: [f32; 4],
}

impl SphereProbe {
    /// The probe of a sphere at `centre` (view space) under a perspective `projection`, or the
    /// empty probe when no part of it is in the frame.
    #[must_use]
    pub fn new(centre: Vec3, radius: f32, projection: Mat4) -> Self {
        let ahead = -centre.z;
        if ahead <= -radius || radius <= 0.0 {
            return Self::default();
        }
        // The slopes of the two planes through the eye that touch the sphere, per axis; a sphere
        // around the eye's own plane has none and may span the whole frame.
        let span = |side: f32, scale: f32, shear: f32| {
            let (near, far) = if ahead > radius {
                let reach = radius
                    * (side * side + ahead * ahead - radius * radius)
                        .max(0.0)
                        .sqrt();
                let over = ahead * ahead - radius * radius;
                (
                    scale * (side * ahead - reach) / over - shear,
                    scale * (side * ahead + reach) / over - shear,
                )
            } else {
                (-1.0, 1.0)
            };
            (near.max(-1.0), far.min(1.0))
        };
        let (x0, x1) = span(centre.x, projection.x_axis.x, projection.z_axis.x);
        let (y0, y1) = span(centre.y, projection.y_axis.y, projection.z_axis.y);
        if x0 >= x1 || y0 >= y1 {
            return Self::default();
        }
        Self {
            centre: centre.to_array(),
            radius,
            bounds: [x0, y0, x1, y1],
        }
    }
}

/// Everything one view's draw needs.
#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    /// The quads, glow first.
    pub quads: Vec<Quad>,
    /// The occlusion probe.
    pub probe: Probe,
    /// The sprite probes, by craft slot.
    pub sprite_probes: [SphereProbe; MAX_SPRITES],
    /// The view's projection, which the sprite probes' rays and depths come from.
    pub projection: Mat4,
    /// The sprites; their world to screen matrix and camera axes ride with them.
    pub sprites: Vec<SpriteVertex>,
    /// The sprite law and the matrix the vertex stage draws them with.
    pub sprite_view: Option<(SpriteLaw, Mat4, Vec3, Vec3)>,
    /// The viewport in the attachment: `x, y, width, height`.
    pub viewport: [f32; 4],
    /// The sun probe's half-width over its half-height in attachment pixels: the share of the
    /// picture's columns over that of its rows. 1.0 except in a packed stereo eye, where the
    /// probe is a disc of the picture and an oval of the eye.
    pub squeeze: f32,
    /// The stereo eye this view is, `Some(true)` the right: an eye keeps its own smoothing
    /// history, though both have one viewport. `None` for a mono view.
    pub eye: Option<bool>,
}

/// `1 - acos(c)^4`, or `None` behind the camera or past the cone.
#[must_use]
pub fn intensity(cos: f32) -> Option<f32> {
    if cos <= 0.0 {
        return None;
    }
    let t = cos.clamp(-0.999, 0.999).acos().powi(4);
    (t <= 1.0).then_some(1.0 - t)
}

/// A quad with corners `centre +- half` (x, y), cell `cell` of the 2x2 atlas.
fn cell_quad(
    centre: [f32; 2],
    half: [f32; 2],
    uv: [[f32; 2]; 2],
) -> ([[f32; 2]; 4], [[f32; 2]; 4]) {
    let [cx, cy] = centre;
    let [hx, hy] = half;
    let [[u0, v0], [u1, v1]] = uv;
    // Texture v runs down the picture, NDC y up: the quad's top takes v0.
    (
        [
            [cx - hx, cy - hy],
            [cx + hx, cy - hy],
            [cx - hx, cy + hy],
            [cx + hx, cy + hy],
        ],
        [[u0, v1], [u1, v1], [u0, v0], [u1, v0]],
    )
}

fn cell_uv(cell: u8) -> [[f32; 2]; 2] {
    let u0 = f32::from(cell & 1) * 0.5;
    let v0 = f32::from(cell >> 1) * 0.5;
    [[u0, v0], [u0 + 0.5, v0 + 0.5]]
}

fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

fn ramp(x: f32, [a, b]: [f32; 2]) -> f32 {
    if b == a {
        if x >= a { 1.0 } else { 0.0 }
    } else {
        clamp01((x - a) / (b - a))
    }
}

/// The quads for a sun at raw NDC `s`, with `kp` the half-diagonal `sqrt(1 + aspect)` and
/// `aspect` the projection's `p11 / p00`, alpha base `a` (intensity times 0.85).
#[must_use]
pub fn quads(setup: &Setup, s: [f32; 2], aspect: f32, a: f32) -> Vec<Quad> {
    let kp = (1.0 + aspect).sqrt();
    let length = (s[0] * s[0] + s[1] * s[1]).sqrt();
    let to_x = 1.0 / aspect;
    let tint = setup.sun_colour;
    let mut out = Vec::with_capacity(MAX_QUADS);
    let mul = |c: [f32; 3], k: f32| [c[0] * k, c[1] * k, c[2] * k];

    // The glow: half-height `(kp - |S|) * 0.18 + 0.02`, colour `0.6 A^2 Sun color` (Omega times
    // `Sun Brightness`).
    let glow = (kp - length) * 0.18 + 0.02;
    if glow > 0.0 {
        let (corners, uv) = cell_quad(s, [glow * to_x, glow], cell_uv(0));
        out.push(Quad {
            corners,
            stretch: [0.0; 2],
            uv,
            split: 0.0,
            rgb: mul(tint, 0.6 * a * a * setup.sun_brightness),
            kind: Kind::Glow,
            texture: Texture::Atlas,
        });
    }

    // The sun disc: half-height `0.2 * Sun Scale`, atlas `u` 0.5..1, `v` 0..0.5.
    let sun = 0.2 * setup.sun_scale;
    if sun > 0.0 {
        let (corners, uv) = cell_quad(s, [sun * to_x, sun], cell_uv(1));
        out.push(Quad {
            corners,
            stretch: [0.0; 2],
            uv,
            split: 0.0,
            rgb: mul(tint, setup.sun_brightness),
            kind: Kind::Sun,
            texture: Texture::Atlas,
        });
    }

    // The rings.
    let unit = if length > 0.0 {
        [s[0] / length, s[1] / length]
    } else {
        [0.0, 1.0]
    };
    let reach = length / kp;
    let near_fade = if reach < 0.3 {
        (reach - 0.3) * 3.33 + 1.0
    } else {
        1.0
    };
    let mut f = 0.2_f32;
    let mut size = 0.2 * reach * setup.scale;
    for i in 0..RINGS {
        let e = RING_TABLE[(i + 1) % 6];
        let centre = [s[0] * (1.0 - f), s[1] * (1.0 - f)];
        let dist = (centre[0] * centre[0] + centre[1] * centre[1]).sqrt();
        if dist > 2.5 {
            break;
        }
        let half = size * SIZE_CYCLE[i % 4];
        // Fade A cuts the sprite back from its sun side; entries 1 and 3 skip it (the loop's
        // `(entry | 2) != 3`).
        let cut = if e.fade_a_on {
            ramp(dist, e.fade_a)
        } else {
            0.0
        };
        let fade_b = ramp(dist, e.fade_b);
        let lift = ((0.5 * fade_b + 1.0) * near_fade).min(1.0);
        let k = 0.7 * lift * a * setup.brightness;
        let rgb = [
            k * f32::from(e.rgb[0]) / 255.0 * tint[0],
            k * f32::from(e.rgb[1]) / 255.0 * tint[1],
            k * f32::from(e.rgb[2]) / 255.0 * tint[2],
        ];
        // One sprite of half-size `half`, turned to the sun's direction: `along` runs towards
        // the sun, `across` square to it, and the cell's `v` runs against `along`. It is a strip
        // of three quads, from `1 - cut` to `0.9 - 0.7 cut`, to `-0.9`, to `-1` along, over `v`
        // `0.25 cut`, `+ 0.15 cut + 0.025`, `0.475`, `0.5` of the cell.
        let along = [unit[0] * half * to_x, unit[1] * half];
        let across = [-unit[1] * half * to_x, unit[0] * half];
        let u0 = f32::from(e.cell & 1) * 0.5;
        let row = f32::from(e.cell >> 1) * 0.5;
        let t = [1.0 - cut, 0.9 - 0.7 * cut, -0.9, -1.0];
        let v0 = row + 0.25 * cut;
        let v = [v0, v0 + 0.15 * cut + 0.025, row + 0.475, row + 0.5];
        for seg in 0..3 {
            let at = |t: f32, side: f32| {
                [
                    centre[0] + along[0] * t + across[0] * side,
                    centre[1] + along[1] * t + across[1] * side,
                ]
            };
            out.push(Quad {
                corners: [
                    at(t[seg], 1.0),
                    at(t[seg], -1.0),
                    at(t[seg + 1], 1.0),
                    at(t[seg + 1], -1.0),
                ],
                stretch: [0.0; 2],
                uv: [
                    [u0, v[seg]],
                    [u0 + 0.5, v[seg]],
                    [u0, v[seg + 1]],
                    [u0 + 0.5, v[seg + 1]],
                ],
                split: fade_b * e.split,
                rgb,
                kind: Kind::Ring,
                texture: Texture::Atlas,
            });
        }
        f *= 1.5;
        size *= 1.45;
    }

    match setup.rays {
        Rays::None => {}
        Rays::HRay(ray) => {
            let width = ray.min_width + (kp - length) * (ray.max_width - ray.min_width);
            if width > 0.0 {
                let (corners, uv) =
                    cell_quad(s, [width * to_x, ray.height], [[0.0, 0.0], [1.0, 1.0]]);
                out.push(Quad {
                    corners,
                    stretch: [0.0; 2],
                    uv,
                    split: 0.0,
                    rgb: mul(tint, a * ray.max_brightness),
                    kind: Kind::HRay,
                    texture: Texture::HRay,
                });
            }
        }
        Rays::Fan => {
            let reach = glow * 4.5;
            for i in 0..6 {
                let angle = i as f32 * std::f32::consts::FRAC_PI_3 + 0.1;
                let (sin, cos) = angle.sin_cos();
                let perp = [-sin * 0.01 * to_x, cos * 0.01];
                let corners = [
                    [s[0] - perp[0], s[1] - perp[1]],
                    [s[0] + perp[0], s[1] + perp[1]],
                    [s[0] - perp[0], s[1] - perp[1]],
                    [s[0] + perp[0], s[1] + perp[1]],
                ];
                out.push(Quad {
                    corners,
                    stretch: [cos * reach * to_x, sin * reach],
                    uv: [[0.0, 0.0], [0.0, 0.5], [0.95, 0.0], [0.95, 0.5]],
                    split: 0.0,
                    rgb: mul(tint, 0.15 * a),
                    kind: Kind::Fan,
                    texture: Texture::Rays,
                });
            }
        }
    }
    out
}

impl Placement {
    /// The flare for `setup` seen through `view` and `projection` on `viewport` (`x, y, width,
    /// height` in the attachment), or `None` when the sun is behind the camera or past the cone.
    #[must_use]
    pub fn new(setup: &Setup, view: Mat4, projection: Mat4, viewport: [f32; 4]) -> Option<Self> {
        Self::with_sprites(setup, view, projection, viewport, None)
    }

    /// As [`Self::new`], with the engine-flare `sprites` of the view; the placement exists
    /// while either the sun or a sprite does.
    #[must_use]
    pub fn with_sprites(
        setup: &Setup,
        view: Mat4,
        projection: Mat4,
        viewport: [f32; 4],
        sprites: Option<&Sprites>,
    ) -> Option<Self> {
        let [x, y, w, h] = viewport;
        if w < 1.0 || h < 1.0 {
            return None;
        }
        let pixel = |ndc: [f32; 2]| [x + (ndc[0] * 0.5 + 0.5) * w, y + (0.5 - ndc[1] * 0.5) * h];
        let unused = Probe {
            centre: [0.0; 2],
            radius: 0.0,
            depth: 0.0,
        };
        let mut sprite_probes = [SphereProbe::default(); MAX_SPRITES];
        let mut drawn = Vec::new();
        let mut sprite_view = None;
        if let Some(sprites) = sprites.filter(|s| !s.crafts.is_empty()) {
            let view_projection = projection * view;
            for craft in sprites.crafts.iter().filter(|c| c.slot < MAX_SPRITES) {
                sprite_probes[craft.slot] = SphereProbe::new(
                    view.transform_point3(craft.probe),
                    sprites.law.occluder_radius,
                    projection,
                );
                drawn.push(SpriteVertex {
                    slot: craft.slot,
                    centre: craft.centre,
                    base: craft.base,
                    jitter: craft.jitter,
                });
            }
            let right = Vec3::new(view.x_axis.x, view.y_axis.x, view.z_axis.x);
            let up = Vec3::new(view.x_axis.y, view.y_axis.y, view.z_axis.y);
            sprite_view = Some((sprites.law, view_projection, right, up));
        }
        let sun = Self::sun(setup, view, projection, h, &pixel);
        if sun.is_none() && drawn.is_empty() {
            return None;
        }
        let (quads, probe) = sun.unwrap_or((Vec::new(), unused));
        Some(Self {
            quads,
            probe,
            sprite_probes,
            projection,
            sprites: drawn,
            sprite_view,
            viewport,
            squeeze: 1.0,
            eye: None,
        })
    }

    fn sun(
        setup: &Setup,
        view: Mat4,
        projection: Mat4,
        h: f32,
        pixel: &dyn Fn([f32; 2]) -> [f32; 2],
    ) -> Option<(Vec<Quad>, Probe)> {
        if !setup.sun {
            return None;
        }
        let d = Vec3::from(setup.direction).normalize_or_zero();
        let eye = view.transform_vector3(d);
        let intensity = intensity(-eye.z)?;
        let clip = projection * Vec4::new(eye.x, eye.y, eye.z, 0.0);
        if clip.w <= 0.0 {
            return None;
        }
        let s = [clip.x / clip.w, clip.y / clip.w];
        let aspect = projection.y_axis.y / projection.x_axis.x;
        let quads = quads(setup, s, aspect, intensity * 0.85);
        let probe = match &setup.occlusion {
            Occlusion::Cone { half_angle, .. } => Probe {
                centre: pixel(s),
                radius: half_angle.tan() * projection.y_axis.y * 0.5 * h,
                depth: 0.0,
            },
            Occlusion::Query { distance, size } => {
                let at = projection
                    * Vec4::new(eye.x * distance, eye.y * distance, eye.z * distance, 1.0);
                Probe {
                    centre: pixel([at.x / at.w, at.y / at.w]),
                    radius: 0.5 * size / distance * projection.y_axis.y * 0.5 * h,
                    depth: at.z / at.w,
                }
            }
        };
        Some((quads, probe))
    }
}
