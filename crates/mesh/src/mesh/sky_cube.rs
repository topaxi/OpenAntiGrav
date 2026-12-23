//! Building a drawable camera-centred sky cube [`Model`]: from a Wipeout HD
//! `sky.gtf` cubemap ([`build`]), or from a track file's own faces and gradient ([`own`]).
//!
//! Wipeout HD authors no `Skycube` node - class `0x3c6` is in every circuit's
//! class table and zero nodes carry it. Its sky is `sky.gtf` beside the track:
//! a six-face `.gtf` cubemap (see `docs/formats/gtf.md`), which the executable
//! itself ties to the sky - `"sky.gtf"`, `"skycube"` and
//! `"Lighting.Debug.Draw sky"` all appear in `EBOOT.elf`, per
//! `docs/formats/envsettings.md`. So the *picture* is the disc's; what this
//! module supplies is the standard geometry a cubemap defines for itself: one
//! quad per face on a camera-centred cube, each face sampled exactly where the
//! RSX's own cubemap addressing would sample it.
//!
//! The model comes out shaped for the existing sky draw - `race::Scene` already
//! draws a sky model camera-centred with `oag_mesh_render::mesh_render::Depth::Sky`,
//! which is how Pulse's authored `Skycube` mesh has always been drawn. Nothing
//! downstream tells the two apart.

use anyhow::{Context, Result, bail};
use oag_display::scene_store::SceneStore;
use oag_texture::gtf;
use oag_vex::vex;

use super::{Bounds, DrawCall, GpuVertex, Model, ModelTexture};

/// Half-extent of the cube, in world units.
///
/// **Appearance-invariant, and that is measurable from the geometry**: the cube
/// is camera-centred, so scaling it moves every face along its own view ray and
/// the projected picture is identical at any size. The one live constraint is
/// `mesh_render::Depth::Sky`'s: the faces must clear the near plane (1.0) or
/// they clip away entirely. 32 sits inside the 18.4-61.7 radius range Pulse's
/// authored skies ship at, for no reason beyond being comfortably clear of it.
const HALF_EXTENT: f32 = 32.0;

/// The `Lighting.Sky colour` byte that leaves the sky texture unchanged: the
/// tint is `byte / SKY_COLOUR_FULL`, so 255 is neutral and 128 is one half.
///
/// **Measured on the original, not fitted** (2026-10-08, `hd-sky-law`, RPCS3
/// draw capture, `docs/ghidra/functions/ps3-hdfury-eu/renderer.md`, "The sky
/// law, read off live draws"). The sky's six face draws carry the authored
/// word as a plain vertex colour - read live as `(255, 255, 255, 0)` on
/// Sebenco Climb and Sol 2, `(128, 128, 128, 0)` on Talon's Junction and
/// `(140, 140, 140, 0)` on The Amphiseum - and the fragment program is
/// `MUL H0, tex, COL0` with no scale. The face textures are fetched with the
/// R, G and B gamma bits set (sRGB decode) and the target encodes on write, so
/// the displayed sky is `texel * (byte / 255) ^ (1 / 2.2)` in display terms:
/// `1.00` at 255 (Sebenco, Sol 2: 0.996 to 1.001 of the texel over 62,000 and
/// 64,000 sky pixels), `0.736` against `0.730` predicted at 128 and `0.765`
/// against `0.761` at 140. This engine's sky textures upload raw and its
/// sky multiplies the encoded texel, so [`build`] hands the shader the
/// displayed factor `(byte / 255) ^ (1 / 2.2)`, not `byte / 255` itself
/// (corrected 2026-10-22, `hd-tone-vineta`: the earlier note here said the
/// multiply was in linear light, and it never was).
///
/// What this retires: the earlier `byte / 128` fit, which read 255 as a
/// doubling. That doubling was real in the matched frames and is not the sky's:
/// those frames were taken in the first second of a race, when the original's
/// exposure has not yet adapted and the whole picture, floor and walls
/// included, is brighter. Seconds later the same circuit's sky is the texel.
pub const SKY_COLOUR_FULL: f32 = 255.0;

/// One face of the cube: its outward axis and the two texture axes.
///
/// This is the OpenGL cubemap face table - which face a direction selects and
/// where on it `(s, t)` land - inverted to *place* geometry instead of look it
/// up. The RSX inherits GL's addressing, and `docs/formats/gtf.md` pins the
/// face order (`+X, -X, +Y, -Y, +Z, -Z`) and content (face 2 is the zenith,
/// face 3 the nadir) against Talon's Junction's own sky. For corner
/// `(sc, tc) ∈ {-1, +1}²` the world position is
/// `major * H + s_axis * sc * H + t_axis * tc * H` and the texture coordinate
/// is `((sc + 1) / 2, (tc + 1) / 2)` - `t` grows towards the image's last row,
/// which is the GPU's `v` sense too, so no flip appears anywhere.
const FACES: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
    ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, -1.0, 0.0]),
    ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]),
    ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
    ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
    ([0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
];

/// The cells along each edge of a gradient face: chosen, not measured, as
/// enough that the gradient shows no crease at 1440x816 (an even count, so a
/// side face has a row on the horizon).
const GRADIENT_STEPS: u32 = 8;

/// Builds a camera-centred cube from a `.gtf` cubemap.
///
/// `tint` is the circuit's `Lighting.Sky colour` in linear light, `byte /
/// 255` (HD's own sky draw passes it as the cube's vertex colour,
/// `FUN_005ecc28`). The corners carry it as [`tint_in_texel_domain`]
/// converts it, because this engine multiplies the encoded texel; `[1.0; 3]`
/// is no tint, which is what Zone's file swap and every caller without an
/// authored colour pass.
///
/// `rotation_degrees` is the circuit's `Lighting.Sky rotation`, applied about
/// the world's vertical. **Degrees is read off the corpus rather than assumed**:
/// the shipped values include 180 and -40, which no radian reading survives.
/// That a yaw is the axis is forced by the data too - it is the only rotation
/// that keeps a cubemap's horizon level and its zenith overhead - but the
/// *sign* has nothing on the disc to check it against and is this project's
/// choice (mathematically positive about `+Y`); the caller's report should say
/// the rotation was applied on those terms.
///
/// **2026-08-31: an attempt to settle the sign against a reference capture,
/// and why it did not.** The experiment is sound and worth repeating with a
/// better frame rather than re-derived from scratch:
///
/// - `data/reference/hd-capture/racebox/00.png` is Vineta K from the authored
///   `Start Position` node, and this engine's *full-grid* path still starts
///   there, so a `--mode single_race` render is a genuinely matched pair -
///   same arch, same `harimau` sign, same crowd line, no camera fitting
///   needed. That is the cheap way to compare against these captures, and it
///   is worth knowing before anyone builds pose-matching tooling for it.
/// - The test **is** sensitive: negating `rotation_degrees` and re-rendering
///   visibly moves the sky, so a wrong sign would not hide.
/// - It still did not settle it. Vineta K's sky is largely a gradient with a
///   warm glow rather than a localisable feature, and **the original's
///   exposure blows its sky far brighter than ours**, which shifts apparent
///   hue everywhere the comparison depends on. The reading leaned toward the
///   negated sign and was nowhere near strong enough to act on, so nothing
///   was changed.
///
/// What would settle it: a reference frame on a circuit whose sky carries a
/// *localisable* feature - a sun disc or a distinct cloud mass - with open sky
/// in view, rather than one seen through an arch. The tone difference above is
/// the separate exposure/bloom gap, not this.
///
/// **2026-08-31: every in-race frame in `data/reference/hd-capture/` has now
/// been looked at, and none of them is that frame.** Recorded so the next
/// contributor does not re-open the same seven pictures: `anulpha/00..02` are
/// inside Anulpha Pass's enclosed tube with no sky at all; `talons/00..01`,
/// `talons-heap/00..01` and `talons-rm/00` show Talons Junction's sky, but as
/// a blown-out white haze behind trackside structure - the same "no feature to
/// localise, and brighter than ours" failure Vineta K's produced, on a second
/// circuit. So this is **not** a matter of picking a better frame from what is
/// on disk; it needs a new capture, and the ask is specific: a **racing
/// circuit** (a Zone frame cannot serve - HD's Zone sky is a 64x64 cubemap,
/// see `docs/ghidra/functions/ps3-hdfury-eu/zone-sky.md`), open sky filling a
/// good part of the frame, and one feature whose position can be measured.
///
/// **2026-10-07: the "original's exposure blows its sky far brighter than ours"
/// seen above was in part the circuit's `Sky colour` tint** ([`SKY_COLOUR_FULL`]),
/// applied now; Vineta K's 134 is only 1.05x, so its own gap is not that.
///
/// **Do not "fix" the sign to make a screenshot match** without that: under an
/// exposure mismatch a hue can be moved either way by eye.
///
/// # The glow mask
///
/// `store` is what the race's scene target stores: the tint is encoded with the
/// curve its shader decodes with.
///
/// `mask` is what the sky writes into the scene target's alpha: **Metropia's
/// `Sky colour` is `255 255 255 122` and the original's sky pixels read alpha
/// 122** (live, RPCS3, the half-resolution scene target), so the fourth byte
/// reaches the mask unchanged, `byte / 255`. `0` for a circuit that authors none
/// and for the Zone sky, whose branch masks alpha off (`docs/rendering/hd-glow-mask.md`).
///
/// # Errors
///
/// A `.gtf` that does not parse, is not a cubemap, or whose faces do not
/// decode. The caller reports and draws no sky, per the usual rule: an honest
/// absence rather than an invention.
pub fn build(
    label: &str,
    blob: &[u8],
    rotation_degrees: f32,
    tint: [f32; 3],
    mask: f32,
    store: SceneStore,
) -> Result<Model> {
    let parsed = gtf::Gtf::parse(blob).with_context(|| format!("{label}: parsing"))?;
    let Some(texture) = parsed.only() else {
        bail!(
            "{label}: {} textures where a sky has one",
            parsed.textures.len()
        );
    };
    if !texture.cubemap {
        bail!("{label}: not a cubemap");
    }
    let (width, height) = texture.level_size(0);

    let mut textures: super::TextureSlots = Vec::with_capacity(6);
    for face in 0..FACES.len() {
        let rgba = texture
            .face_to_rgba(blob, face)
            .with_context(|| format!("{label}: decoding face {face}"))?;
        let name = format!("{label}[{face}]");
        let mut picture =
            ModelTexture::rgba8(name.clone(), width, height, rgba.into_flattened(), None);
        if texture.mip_levels > 1
            && let Some(chain) = super::model_texture::authored(
                &name,
                (width, height),
                usize::from(texture.mip_levels),
                |i| texture.face_level_to_rgba(blob, face, i as u8).ok(),
            )
        {
            picture.texels = chain;
        }
        textures.push(Some(std::sync::Arc::new(picture)));
    }
    Ok(cube(
        label,
        textures,
        tint_in_texel_domain(tint, store),
        None,
        elevation_sine,
        rotation_degrees,
        mask,
    ))
}

/// A track file's own sky (ADR-0076 decision 14) on the same camera-centred
/// cube: face `i` draws `faces[i]` where it is `Some`, and otherwise the
/// vertical gradient, `zenith` overhead fading to `horizon` at eye level and
/// `horizon` below it. Colours are the display-domain vertex colours the sky's
/// shading path multiplies (the caller converts a file's linear colour). No
/// rotation and no glow mask: the file authors neither.
///
/// # Panics
///
/// A face with no texture and no `gradient`, which a validated track file
/// cannot carry.
#[must_use]
pub fn own(
    label: &str,
    faces: [Option<std::sync::Arc<ModelTexture>>; 6],
    gradient: Option<([f32; 3], [f32; 3])>,
) -> Model {
    assert!(
        gradient.is_some() || faces.iter().all(Option::is_some),
        "{label}: a face with no texture needs the gradient"
    );
    cube(
        label,
        faces.into(),
        [1.0; 3],
        gradient,
        elevation_sine,
        0.0,
        0.0,
    )
}

/// A track file's gradient weight: the sine of the direction's angle above eye
/// level, the horizon's colour from eye level down.
fn elevation_sine(unit: [f32; 3]) -> f32 {
    let length = (unit[0] * unit[0] + unit[1] * unit[1] + unit[2] * unit[2]).sqrt();
    (unit[1] / length).max(0.0)
}

/// The label [`zone_dome`] gives its model, which is how a scene tells the
/// dome from a cubemap sky.
pub const ZONE_DOME_LABEL: &str = "HD Zone sky dome (Sky_DrawGradientDome)";

/// The height of the dome's gradient band over its radius: the band runs from
/// the base ring at eye level up to `0.75 * radius`, where a flat cap carries
/// the zenith colour alone. The literal at `Sky_DrawGradientDome`'s TOC slot
/// `0x008bf4b8` (`docs/ghidra/functions/ps3-hdfury-eu/zone-sky.md`, "The
/// gradient dome").
pub const ZONE_DOME_BAND: f32 = 0.75;

/// Wipeout HD's Zone sky: `Sky_DrawGradientDome` (`0x005ebd58`) as seen from
/// its centre, on the same camera-centred cube.
///
/// The original sweeps one 18-segment ring of radius `r` and builds, per
/// segment, a vertical quad from the ring (the stage's `Sky horizon colour`)
/// up to height `0.75 r` (its `Sky zenith colour`), a cap triangle in the
/// zenith colour above it, and the same shapes downward in the horizon colour
/// alone. Seen from the centre, a direction at elevation `e` meets the band at
/// height `r * tan(e)`, so its zenith weight is `tan(e) / 0.75`, saturated at
/// the cap, and zero at and below eye level ([`zone_dome_weight`]). The
/// eighteen-gon is drawn as a circle: its walls sit between `cos(10°)` and `1`
/// of the radius, which moves a weight by at most 1.5 %.
///
/// The colours are not baked: each vertex keeps its weight and
/// [`shade_zone_dome`] writes the stage's colours into it per frame, as the
/// original hands the draw two packed colours every frame. The model is built
/// white.
#[must_use]
pub fn zone_dome() -> Model {
    cube(
        ZONE_DOME_LABEL,
        Vec::new(),
        [1.0; 3],
        Some(([1.0; 3], [1.0; 3])),
        zone_dome_weight,
        0.0,
        0.0,
    )
}

/// The zenith colour's share in direction `unit` on [`zone_dome`]: `tan(e) /`
/// [`ZONE_DOME_BAND`] above eye level, saturated at one, and zero below.
#[must_use]
pub fn zone_dome_weight(unit: [f32; 3]) -> f32 {
    let across = (unit[0] * unit[0] + unit[2] * unit[2]).sqrt();
    if unit[1] <= 0.0 {
        return 0.0;
    }
    if across == 0.0 {
        return 1.0;
    }
    (unit[1] / (ZONE_DOME_BAND * across)).min(1.0)
}

/// [`zone_dome`]'s vertices with this frame's `horizon` and `zenith` written in.
///
/// What the original's draw receives, in its order: each colour as the byte
/// `fctiwz(255 * c)` packs (truncated toward zero, `0x003ae11c`), interpolated
/// by the GPU between the vertices as linear light, and encoded by the target
/// on write. Here the per-vertex blend is done on the bytes and the result
/// encoded with the scene's own curve, because the sky's shading path
/// multiplies the encoded value (see `tint_in_texel_domain`).
pub fn shade_zone_dome(
    vertices: &[GpuVertex],
    horizon: [f32; 3],
    zenith: [f32; 3],
    store: SceneStore,
    out: &mut Vec<GpuVertex>,
) {
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).trunc() / 255.0;
    let (horizon, zenith) = (horizon.map(byte), zenith.map(byte));
    out.clear();
    out.extend(vertices.iter().map(|v| {
        let k = v.texcoord2[0];
        let linear: [f32; 3] = std::array::from_fn(|c| horizon[c] + (zenith[c] - horizon[c]) * k);
        let mut v = *v;
        let [r, g, b] = tint_in_texel_domain(linear, store);
        v.colour = [r, g, b, 1.0];
        v
    }));
}

/// The cube itself: one quad per face where `textures` has the face's picture,
/// drawn with vertex colour `colour`; otherwise two quads split at the horizon
/// carrying `gradient` (`zenith`, `horizon`) by height, untextured.
fn cube(
    label: &str,
    textures: super::TextureSlots,
    colour: [f32; 3],
    gradient: Option<([f32; 3], [f32; 3])>,
    weight: fn([f32; 3]) -> f32,
    rotation_degrees: f32,
    mask: f32,
) -> Model {
    let (sin, cos) = rotation_degrees.to_radians().sin_cos();
    let turn = |p: [f32; 3]| [p[0] * cos + p[2] * sin, p[1], p[2] * cos - p[0] * sin];
    // The gradient by direction, `weight` of the zenith colour against the
    // horizon's. By direction, not by height on the cube, or the cube's corners
    // show as creases in the picture.
    let shade = |unit: [f32; 3]| -> [f32; 3] {
        let (zenith, horizon) = gradient.unwrap_or(([1.0; 3], [1.0; 3]));
        let k = weight(unit);
        std::array::from_fn(|c| horizon[c] * (1.0 - k) + zenith[c] * k)
    };

    let mut vertices = Vec::with_capacity(36);
    let mut indices = Vec::with_capacity(72);
    let mut draws = Vec::with_capacity(6);
    let mut looks = Vec::new();
    let look = crate::mesh::material::Material::of(crate::mesh::material::Surface::Lit)
        .glowing(crate::mesh::material::Glow::Constant(mask));
    for (face, (major, s_axis, t_axis)) in FACES.iter().enumerate() {
        let textured = textures.get(face).is_some_and(Option::is_some);
        // A textured face is one quad; a gradient face a grid fine enough that
        // the per-vertex colour reads as a smooth sky, with a row on the
        // horizon (`tc = 0` on a side face, whose `t` runs down the sky).
        let steps = if textured { 1 } else { GRADIENT_STEPS };
        let at = |i: u32| -1.0 + 2.0 * i as f32 / steps as f32;
        let base = vertices.len() as u32;
        for row in 0..=steps {
            let tc = at(row);
            for col in 0..=steps {
                let sc = at(col);
                let unit = [
                    major[0] + s_axis[0] * sc + t_axis[0] * tc,
                    major[1] + s_axis[1] * sc + t_axis[1] * tc,
                    major[2] + s_axis[2] * sc + t_axis[2] * tc,
                ];
                let position = turn(unit.map(|c| c * HALF_EXTENT));
                let rgb = if textured { colour } else { shade(unit) };
                vertices.push(GpuVertex {
                    quake: 0.0,
                    position,
                    // Inward, and unread: `lit` 0.0 keeps the light rig off the
                    // sky, the same way Pulse's own sky meshes are authored
                    // `_nolight`. A sky is a picture of light, not a surface.
                    normal: [-major[0], -major[1], -major[2]],
                    colour: [rgb[0], rgb[1], rgb[2], 1.0],
                    texcoord: [(sc + 1.0) / 2.0, (tc + 1.0) / 2.0],
                    lit: 0.0,
                    anim: 0,
                    lightmap_texcoord: [0.0, 0.0],
                    xform: 0,
                    sun_mask: 1.0,
                    slots: crate::mesh::slots::DEFAULT,
                    specular_exponent: crate::mesh::DEFAULT_SPECULAR_EXPONENT,
                    glow: 0.0,
                    // A gradient vertex keeps its zenith weight, which is what
                    // [`shade_zone_dome`] recolours from.
                    texcoord2: [if textured { 0.0 } else { weight(unit) }, 0.0],
                    tangent: 0,
                    depth_bias: 0.0,
                });
            }
        }
        let start = indices.len() as u32;
        for row in 0..steps {
            for col in 0..steps {
                let a = base + row * (steps + 1) + col;
                let b = a + steps + 1;
                // Fan order per cell: (s0, t0), (s1, t0), (s1, t1), (s0, t1).
                for i in [a, a + 1, b + 1, a, b + 1, b] {
                    indices.push(i);
                }
            }
        }
        draws.push(DrawCall {
            look: crate::mesh::Look::of(&mut looks, look, base..vertices.len() as u32),
            writes_depth: false,
            range: start..indices.len() as u32,
            texture: textured.then_some(face),
            bounds: Bounds {
                centre: [0.0, 0.0, 0.0],
                radius: HALF_EXTENT * 3.0f32.sqrt(),
            },
            moving: false,
            // Two-sided: the camera is always inside this cube, and skipping
            // the cull spends nothing on twelve triangles.
            culled: false,
            blend: None,
            blend_state: None,
            depth_point: None,
            layer: vex::LAYER_DEFAULT,
            node: None,
            chunk: None,
            // Synthetic geometry: no batch to read one from.
            alpha_test_ref: None,
        });
    }

    let mut textures = textures;
    textures.resize(FACES.len(), None);
    let lightmaps = vec![None; textures.len()];
    let mut model = Model::from_draws(
        label,
        vertices,
        indices,
        draws,
        [0.0; 3],
        HALF_EXTENT * 3.0f32.sqrt(),
        6,
    );
    model.textures = textures;
    model.lightmaps = lightmaps;
    model.looks = looks;
    model.glow_from_program = true;
    model
}

/// The sky's linear-light `tint` as the vertex colour its shading path reads.
///
/// **The colour multiplies the encoded texel, so it is the displayed factor,
/// the tint encoded with the scene's curve** (HD: sRGB; a `2.2` power measured
/// the same to 0.6 %, which is why it stood in first). The sky's textures
/// upload raw (`Rgba8Unorm`) and `lit` 0.0 sends it down `shade.wesl`'s
/// stand-in path, `texel * colour` in the gamma domain, decoded to light only
/// afterwards. Handed `byte / 255` itself, that path displayed
/// `texel * byte / 255`: Vineta K's 134 at 0.525 of the texel where the live
/// draw shows 0.746, and its sky 63 grey under the original's. Measured on
/// this tree with the glow off, tinted over untinted sky: 0.5255 on R, 0.525
/// on G, against `134 / 255 = 0.5255`.
fn tint_in_texel_domain(tint: [f32; 3], store: SceneStore) -> [f32; 3] {
    tint.map(|t| store.texel_encode(t.max(0.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every face's outward axis must be the cross product of its own `s` and
    /// `t` axes read the GL way round - which is what "the table is the GL
    /// table" means arithmetically, so a transposed row fails here rather than
    /// as a mirrored skyline in a screenshot.
    #[test]
    fn face_axes_are_the_gl_cubemap_basis() {
        for (face, (major, s, t)) in FACES.iter().enumerate() {
            let cross = [
                s[1] * t[2] - s[2] * t[1],
                s[2] * t[0] - s[0] * t[2],
                s[0] * t[1] - s[1] * t[0],
            ];
            // GL's cube faces are left-handed: on every one of the six,
            // s cross t points along the face's own *inward* axis, so the
            // outward axis is t cross s. Uniform across the table, which is
            // the property a transposed or sign-flipped row breaks.
            let inward = [-major[0], -major[1], -major[2]];
            assert_eq!(cross, inward, "face {face}");
        }
    }

    /// The zenith face (+Y, face 2 - the deep-blue one on Talon's Junction per
    /// `docs/formats/gtf.md`) must sit overhead, and the nadir underfoot.
    #[test]
    fn zenith_is_overhead() {
        assert_eq!(FACES[2].0, [0.0, 1.0, 0.0]);
        assert_eq!(FACES[3].0, [0.0, -1.0, 0.0]);
    }

    /// On every side face, the image's first row (`t = 0`) must be the top
    /// edge of the quad - a sky whose horizon renders upside down passes every
    /// other check in this module.
    #[test]
    fn side_face_image_tops_point_up() {
        for &face in &[0usize, 1, 4, 5] {
            let (_, _, t_axis) = FACES[face];
            assert_eq!(t_axis, [0.0, -1.0, 0.0], "face {face}");
        }
    }

    /// HD's Zone dome, seen from its centre: nothing of the zenith at or below
    /// eye level, `tan(e) / 0.75` on the band, the zenith alone on the cap.
    /// Dropping the band height or the horizon floor fails here.
    #[test]
    fn the_zone_dome_weight_is_the_band_law() {
        assert_eq!(zone_dome_weight([1.0, 0.0, 0.0]), 0.0);
        assert_eq!(zone_dome_weight([0.0, -0.3, 1.0]), 0.0);
        assert!((zone_dome_weight([0.0, 0.375, 1.0]) - 0.5).abs() < 1e-6);
        assert_eq!(zone_dome_weight([1.0, 1.0, 0.0]), 1.0);
        assert_eq!(zone_dome_weight([0.0, 1.0, 0.0]), 1.0);
    }

    /// The dome's colours are the bytes `fctiwz` packs (truncated, not
    /// rounded), blended by each vertex's weight and encoded by the scene's
    /// curve; the model carries its weight, not a baked colour.
    #[test]
    fn the_zone_dome_recolours_from_truncated_bytes() {
        let dome = zone_dome();
        assert_eq!(dome.label, ZONE_DOME_LABEL);
        assert!(dome.textures.iter().all(Option::is_none));
        let store = SceneStore::Encoded;
        let mut out = Vec::new();
        // 127.5 / 255 truncates to 127, where rounding would give 128.
        let horizon = [127.5 / 255.0, 0.0, 1.0];
        let zenith = [0.0, 1.0, 0.0];
        shade_zone_dome(&dome.vertices, horizon, zenith, store, &mut out);
        assert_eq!(out.len(), dome.vertices.len());
        let mut checked = 0;
        for (v, shaded) in dome.vertices.iter().zip(&out) {
            let k = v.texcoord2[0];
            let want = [127.0 / 255.0 * (1.0 - k), k, 1.0 - k];
            for c in 0..3 {
                assert!((shaded.colour[c] - store.texel_encode(want[c])).abs() < 1e-6);
            }
            checked += usize::from(k > 0.0 && k < 1.0);
        }
        assert!(checked > 0, "some vertices sit on the band");
    }

    /// A track's own sky: a gradient face is drawn untextured in two bands,
    /// the zenith colour overhead and the horizon's at eye level and below; a
    /// face with a picture draws it white. Dropping the gradient or the split
    /// fails here.
    #[test]
    fn an_own_sky_draws_its_pictures_and_its_gradient_by_elevation() {
        let picture =
            std::sync::Arc::new(ModelTexture::rgba8("p".into(), 1, 1, vec![255; 4], None));
        let (zenith, horizon) = ([0.1, 0.2, 0.9], [0.8, 0.7, 0.6]);
        let mut faces: [Option<std::sync::Arc<ModelTexture>>; 6] = Default::default();
        faces[0] = Some(picture);
        let sky = own("sky", faces, Some((zenith, horizon)));
        assert_eq!(sky.draws.len(), 6);
        assert_eq!(sky.draws[0].texture, Some(0));
        assert!(
            sky.draws
                .iter()
                .enumerate()
                .all(|(i, d)| (i == 0) == d.texture.is_some())
        );
        let colour = |p: [f32; 3]| {
            sky.vertices
                .iter()
                .find(|v| v.position == p && v.colour != [1.0; 4])
                .map(|v| [v.colour[0], v.colour[1], v.colour[2]])
        };
        let h = HALF_EXTENT;
        // Straight up is the zenith colour; eye level and below the horizon's;
        // in between by elevation, so the zenith face's corner is neither.
        assert_eq!(colour([0.0, h, 0.0]), Some(zenith));
        assert_eq!(colour([0.0, 0.0, h]), Some(horizon));
        assert_eq!(colour([0.0, -h, 0.0]), Some(horizon));
        let corner = colour([-h, h, h]).unwrap();
        assert!(corner != zenith && corner != horizon, "{corner:?}");
        // The +X face carries the picture, white.
        assert!(
            sky.vertices[sky.indices[sky.draws[0].range.start as usize] as usize].colour
                == [1.0; 4]
        );
    }

    /// The live draw's displayed factors (renderer.md, "The sky law, read off
    /// live draws"): 0.736 at 128 (Talon's Junction) and 0.765 at 140 (The
    /// Amphiseum), 1.00 at 255. The vertex colour multiplies the encoded
    /// texel, so it must be that factor, not `byte / 255`; dropping the
    /// conversion puts 128 at 0.502 and fails here, and so does the `2.2` power
    /// (0.731 at 128, 0.761 at 140) now that HD's decode is the sRGB curve.
    #[test]
    fn the_vertex_colour_is_the_displayed_factor_the_live_draw_shows() {
        for (byte, displayed) in [(128.0f32, 0.736f32), (140.0, 0.765), (255.0, 1.0)] {
            let colour = tint_in_texel_domain([byte / SKY_COLOUR_FULL; 3], SceneStore::Encoded);
            for c in colour {
                assert!(
                    (c - displayed).abs() < 0.002,
                    "byte {byte}: {c} against {displayed}"
                );
            }
        }
    }
}
