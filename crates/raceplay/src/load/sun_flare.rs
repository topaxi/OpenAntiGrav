//! The 2048-lineage sun lens flare at load: the circuit's `.EnvSettings` keys and the title's
//! own textures, read into [`oag_fx::sun_flare::Setup`].
//!
//! The title's `sun_flare` is the law, `Lighting.Use Lens Flare` the trigger. A circuit that
//! clears the flag, a file that will not read, or a texture that will not decode draws no flare
//! and says so in the loader report
//! (`docs/ghidra/functions/ps4-omega-eu/lens-flare.md`).

use super::environment::{envsettings_name, read_circuit_envsettings};
use oag_fx::sun_flare::{Atlas, HRay, Occlusion, Rays, Setup};
use oag_tables::envsettings::EnvSettings;
use oag_title::sun_flare::{Occlusion as TitleOcclusion, SunFlare};

const USE: &str = "Lighting.Use Lens Flare";
const USE_H_RAY: &str = "Lighting.Use Lens Flare H Ray";
const PHYSICAL_SUN: &str = "Lighting.Physical Sun direction";

fn atlas(archives: &mut oag_assets::Archives, name: &str) -> Result<Atlas, String> {
    let texture = crate::assets::decode_texture(archives, name)?;
    Ok(Atlas {
        width: texture.width,
        height: texture.height,
        levels: vec![texture.rgba],
    })
}

/// The flare of `track` under `flare`, or `None` (with the reason in `report`).
pub(super) fn read(
    archives: &mut oag_assets::Archives,
    track: &str,
    flare: &SunFlare,
    report: &mut Vec<String>,
) -> Option<Setup> {
    let name = envsettings_name(track)?;
    let Some(env) = read_circuit_envsettings(archives, &name)
        .and_then(|(_, blob)| EnvSettings::parse(&String::from_utf8(blob).ok()?).ok())
    else {
        report.push(format!("sun flare: {name} will not read, none drawn"));
        return None;
    };
    if env.flag(USE) != Some(true) {
        report.push(format!(
            "sun flare: {name} clears `Use Lens Flare`, none drawn"
        ));
        return None;
    }
    // `Physical Sun direction`, or `Sun direction` when its length squared is under 0.0001.
    let length2 = |d: [f32; 3]| d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let Some(direction) = env
        .vec3(PHYSICAL_SUN)
        .filter(|d| length2(*d) >= 0.0001)
        .or_else(|| env.vec3(oag_tables::envsettings::SUN_DIRECTION))
        .filter(|d| length2(*d) > 0.0)
        .map(|d| {
            let l = length2(d).sqrt();
            [d[0] / l, d[1] / l, d[2] / l]
        })
    else {
        report.push(format!(
            "sun flare: {name} authors no sun direction, none drawn"
        ));
        return None;
    };
    let Some(sun_colour) = env.vec3(oag_tables::envsettings::SUN_COLOUR) else {
        report.push(format!(
            "sun flare: {name} authors no `Sun color`, none drawn"
        ));
        return None;
    };
    let key = |k: &str, or: f32| {
        if flare.authored_scale {
            env.scalar(&format!("Lighting.Lens Flare {k}"))
                .unwrap_or(or)
        } else {
            or
        }
    };
    let rays = if !flare.reads_h_ray {
        Rays::None
    } else if env.flag(USE_H_RAY) == Some(true) {
        let ray = |k: &str| env.scalar(&format!("Lighting.Lens Flare H Ray {k}"));
        // 2048's registrar defaults (`lens-flare.md`, "Settings offsets").
        Rays::HRay(HRay {
            min_width: ray("Min Width").unwrap_or(0.5),
            max_width: ray("Max Width").unwrap_or(1.6),
            height: ray("Height").unwrap_or(0.14),
            max_brightness: ray("Max Brightness").unwrap_or(0.275),
        })
    } else {
        Rays::Fan
    };
    let textures = [flare.atlas, flare.rays, flare.h_ray].map(|name| atlas(archives, name));
    let textures = match textures {
        [Ok(a), Ok(b), Ok(c)] => [a, b, c],
        [a, b, c] => {
            for e in [a.err(), b.err(), c.err()].into_iter().flatten() {
                report.push(format!("sun flare: {e}, none drawn"));
            }
            return None;
        }
    };
    let (occlusion, how) = match flare.occlusion {
        TitleOcclusion::Cone {
            mask,
            half_angle,
            scale,
            stale,
        } => match atlas(archives, mask) {
            Ok(mask) => (
                Occlusion::Cone {
                    half_angle,
                    scale,
                    stale,
                    mask,
                },
                format!(
                    "occlusion {stale} + {scale} x the mask-weighted open fraction of a \
                     {:.2} degree cone, probed in this frame's depth",
                    half_angle.to_degrees()
                ),
            ),
            Err(e) => {
                report.push(format!("sun flare: {e}, none drawn"));
                return None;
            }
        },
        TitleOcclusion::Query { distance, size } => (
            Occlusion::Query { distance, size },
            format!(
                "occlusion the visible fraction of a {size}-unit disc {distance} units out, \
                 probed in this frame's depth and smoothed per frame"
            ),
        ),
    };
    let setup = Setup {
        sun: true,
        direction,
        sun_colour,
        scale: key("Scale", 1.0),
        sun_scale: key("Sun Scale", 1.0),
        brightness: key("Brightness", 1.0),
        sun_brightness: key("Sun Brightness", 1.0),
        rays,
        occlusion,
        textures,
        sprite_texture: None,
        sprite_lod_bias: 0.0,
    };
    report.push(format!(
        "sun flare: {name}: direction ({:.3}, {:.3}, {:.3}), Sun color ({:.3}, {:.3}, {:.3}), \
         scale {}, sun scale {}, brightness {}, sun brightness {}, {}; {how}",
        direction[0],
        direction[1],
        direction[2],
        sun_colour[0],
        sun_colour[1],
        sun_colour[2],
        setup.scale,
        setup.sun_scale,
        setup.brightness,
        setup.sun_brightness,
        match setup.rays {
            Rays::None => "no rays",
            Rays::HRay(_) => "the H ray",
            Rays::Fan => "the six-ray fan",
        },
    ));
    Some(setup)
}

/// Gives the sun flare's setup the sprites' texture, building a sprite-only one where the
/// circuit draws no sun. A flare texture that did not decode leaves the sprites undrawn, and
/// the report says so.
pub(super) fn attach_sprites(
    setup: &mut Option<Box<Setup>>,
    texture: Option<&oag_fx::exhaust::FlareTexture>,
    report: &mut Vec<String>,
) {
    let Some(texture) = texture else {
        report.push("engine flare sprite: no texture decoded, none drawn".into());
        return;
    };
    // A title whose loader biases its textures samples the file's own chain under that bias.
    let _ = std::fs::write("/home/topaxi/projects/OpenAntiGrav/data/scratch/2048-flare-brightness/dbg.txt", format!("lod_bias {} mips {} {}x{}", texture.lod_bias, texture.mips.len(), texture.width, texture.height));
    let mut levels = vec![texture.rgba.clone()];
    if texture.lod_bias != 0.0 {
        levels.extend(texture.mips.iter().cloned());
    }
    let atlas = Atlas {
        width: texture.width,
        height: texture.height,
        levels,
    };
    match setup {
        Some(setup) => {
            setup.sprite_texture = Some(atlas);
            setup.sprite_lod_bias = texture.lod_bias;
        }
        None => *setup = Some(Box::new(Setup::sprites_only(atlas, texture.lod_bias))),
    }
}
