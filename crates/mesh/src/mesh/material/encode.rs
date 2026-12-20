//! The shader-row encoding of a [`Material`]: the one place that writes a glow-table row's
//! float program codes and rate-lane codes, and reads them back.
//!
//! `mesh.wesl` and `shade.wesl` find a surface's program by the row's `program` lanes and its
//! `rate` lane (`mesh::PROGRAM_*` and the `*_RATE` codes). Loaders describe a surface as a
//! [`Material`] and call [`row`]; they ask a laid row what it is through [`is_program`] and its
//! siblings. Nothing else in this crate builds an [`Emissive`] of HD's or Pulse's, which
//! `scripts/check-material-encoding.py` holds.

use super::{Glow, GlowSource, Material, Reflection, Surface, WeaponLook, ZoneRole};
use crate::mesh::slots;
use crate::mesh::{
    ALPHA_EMISSIVE_SPECULAR_MAP, Emissive, HULL_OVERLAY_RATE, PROGRAM_BILLBOARD, PROGRAM_BOMB_TINT,
    PROGRAM_BULLET_GAUGE, PROGRAM_BW_GLASS, PROGRAM_CANNON_BOLT, PROGRAM_CAP_SCROLL,
    PROGRAM_CHEVRON, PROGRAM_CROWD_BUSTLE, PROGRAM_ELECTRICITY, PROGRAM_ELECTRICITY_AUDIO,
    PROGRAM_HULL_CHARGE_1, PROGRAM_HULL_CHARGE_2, PROGRAM_LAYER_OPACITY, PROGRAM_LIGHTMAPPED_ADD,
    PROGRAM_LIGHTMAPPED_KEYED, PROGRAM_LIGHTMAPPED_SCROLL, PROGRAM_MINE_RIM,
    PROGRAM_PICTURE_ALPHA_EMISSIVE, PROGRAM_PLASMA_RIBBON, PROGRAM_SHIELD_LIGHTNING,
    PROGRAM_SHINE_MASK, PROGRAM_SNOW, PROGRAM_STATIC_HOLOGRAM, PROGRAM_TWIN_BLEND,
    PROGRAM_UV_OVERLAY, PROGRAM_WATER, REFLECTION_RATE, WINDOW_REFLECTION_RATE, ZONE_EXEMPT_RATE,
};

/// The rate-lane code that tells the shader a magstrip-role material is a damage-lights one.
/// Between water's `2` and [`ZONE_EXEMPT_RATE`], so no other test reads it.
const DAMAGE_LIGHTS_RATE: f32 = 3.0;

/// The rate that marks a glow-table entry as `water_test_2`'s rather than the ice pool's: no glow
/// entry scrolls at 2.0 ([`Emissive::rate`] is 0 or 1).
const WATER_FLAG_RATE: f32 = 2.0;

/// A program a laid row can be asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Program {
    Billboard,
    TwinBlend,
    Electricity,
    CannonBolt,
    CapScroll,
    MineRim,
    BwGlass,
    Snow,
}

impl Program {
    const fn code(self) -> f32 {
        match self {
            Self::Billboard => PROGRAM_BILLBOARD,
            Self::TwinBlend => PROGRAM_TWIN_BLEND,
            Self::Electricity => PROGRAM_ELECTRICITY,
            Self::CannonBolt => PROGRAM_CANNON_BOLT,
            Self::CapScroll => PROGRAM_CAP_SCROLL,
            Self::MineRim => PROGRAM_MINE_RIM,
            Self::BwGlass => PROGRAM_BW_GLASS,
            Self::Snow => PROGRAM_SNOW,
        }
    }
}

/// Whether `row` runs `program`.
#[must_use]
pub fn is_program(row: &Emissive, program: Program) -> bool {
    row.program[0] == program.code()
}

/// Whether `row` is a plain additive glow layer at the scene's clock or still: no program and
/// no rate-lane code.
#[must_use]
pub fn is_glow_layer(row: &Emissive) -> bool {
    row.program[0] == 0.0 && row.rate <= 1.0
}

/// Whether `row` carries no program lane at all.
#[must_use]
pub fn has_no_program(row: &Emissive) -> bool {
    row.program == [0.0; 2]
}

/// Whether `row` is a scenery window that takes a glow row after it.
#[must_use]
pub fn is_window_with_glow(row: &Emissive) -> bool {
    row.rate == WINDOW_REFLECTION_RATE && row.offset > 0.5
}

/// Whether `row` is a header of the water family `kind`.
#[must_use]
pub fn is_water_of_kind(row: &Emissive, kind: f32) -> bool {
    row.program == [PROGRAM_WATER, kind]
}

/// The role bits a [`Material`] sets in a vertex's slot word, beside the index of its row.
#[must_use]
pub fn roles(material: &Material) -> u32 {
    match material.surface {
        Surface::LightCone { .. } => slots::LIGHT_CONE,
        Surface::PadNe { .. } => slots::PAD_NE,
        Surface::Refraction { .. } => slots::REFRACTION,
        Surface::MagWave { looped, .. } => {
            slots::MAG_WAVE | if looped { slots::MAG_LOOP } else { 0 }
        }
        Surface::DamageLights { .. } => slots::MAG_WAVE,
        Surface::WaterFlag | Surface::Ice => slots::ICE,
        Surface::HoloBillboard => slots::HOLO_BILLBOARD,
        Surface::FacingRampSheen => slots::FACING_RAMP_SHEEN,
        Surface::Weapon(look) => match look {
            WeaponLook::RimGlow => slots::RIM_GLOW,
            WeaponLook::RimEdge => slots::RIM_EDGE,
            WeaponLook::PlasmaRing => slots::CLOCK_SCROLL_RING,
            WeaponLook::PlasmaHalo => slots::CLOCK_SCROLL_HALO,
            WeaponLook::PlasmaSphere => slots::PLASMA_SPHERE,
            WeaponLook::BombFire => slots::BOMB_FIRE,
            WeaponLook::BombHalo => slots::BOMB_HALO,
            WeaponLook::BombShock => slots::BOMB_SHOCK,
            WeaponLook::MissileCore => slots::MISSILE_CORE,
            WeaponLook::MissileRays => slots::MISSILE_RAYS,
            WeaponLook::MissileShock => slots::MISSILE_SHOCK,
        },
        _ => 0,
    }
}

/// The slot-word bits a [`Material`]'s lighting sets: one for each light input its program is
/// not fed.
#[must_use]
pub fn lighting_roles(material: &Material) -> u32 {
    let lighting = material.lighting;
    (if lighting.ambient {
        0
    } else {
        slots::NO_AMBIENT
    }) | (if lighting.sun { 0 } else { slots::NO_SUN })
}

/// Whether the chunk's `VertexColour1` is a factor on the light of `material`
/// (`GpuVertex::sun_mask`'s negative mode).
#[must_use]
pub const fn vertex_colour_is_factor(material: &Material) -> bool {
    material.lighting.colour_factor
}

/// The value `GpuVertex::glow` carries for `material`: `>= 0` a constant the program writes,
/// `< 0` a texel's channel times a constant, `scale + 8 * (4 * source + channel)` negated, which
/// `glow.wesl` decodes.
#[must_use]
pub fn glow_value(material: &Material) -> f32 {
    match material.glow {
        Glow::Constant(value) => value,
        Glow::Texel {
            source,
            channel,
            scale,
        } => {
            let source = match source {
                GlowSource::Coverage => 0.0,
                GlowSource::Second => 1.0,
                GlowSource::First => 2.0,
                GlowSource::PadMask => 3.0,
            };
            -(scale + 8.0 * (4.0 * source + f32::from(channel & 3)))
        }
    }
}

/// The row a [`Material`] lowers to.
#[must_use]
pub fn row(material: &Material) -> Emissive {
    let mut row = surface_row(&material.surface);
    if let Some(rate) = rate(material) {
        row.rate = rate;
    }
    if let Reflection::HullProbe {
        reflectivity,
        fresnel_base,
    } = material.reflection
    {
        row.tint = [reflectivity, fresnel_base, 0.0];
    }
    if let Reflection::Window {
        weight,
        mode,
        glow,
        specular_bound,
    } = material.reflection
    {
        row.tint = [weight, mode[0], mode[1]];
        row.offset = f32::from(u8::from(glow));
        row.program = [0.0, f32::from(u8::from(specular_bound))];
    }
    row
}

/// The rate lane a code or a clock overrides; `None` keeps the one the surface's own lowering
/// set.
fn rate(material: &Material) -> Option<f32> {
    match (&material.reflection, &material.surface, material.zone) {
        (Reflection::HullProbe { .. }, ..) => Some(REFLECTION_RATE),
        (Reflection::Window { .. }, ..) => Some(WINDOW_REFLECTION_RATE),
        (_, Surface::WaterFlag, _) => Some(WATER_FLAG_RATE),
        (_, Surface::DamageLights { .. }, _) => Some(DAMAGE_LIGHTS_RATE),
        (_, Surface::HullOverlay { .. }, _) => Some(HULL_OVERLAY_RATE),
        (_, _, ZoneRole::Exempt) => Some(ZONE_EXEMPT_RATE),
        _ => (material.speed != 0.0).then_some(material.speed),
    }
}

const fn plain(tint: [f32; 3], offset: f32, scale: f32) -> Emissive {
    Emissive {
        tint,
        offset,
        scale,
        rate: 0.0,
        program: [0.0; 2],
    }
}

const fn program(tint: [f32; 3], offset: f32, scale: f32, lanes: [f32; 2]) -> Emissive {
    Emissive {
        tint,
        offset,
        scale,
        rate: 0.0,
        program: lanes,
    }
}

fn surface_row(surface: &Surface) -> Emissive {
    match *surface {
        Surface::Lit => plain([0.0; 3], 0.0, 1.0),
        Surface::AddPicture {
            tint,
            offset,
            scale,
        } => plain(tint, offset, scale),
        Surface::MagWave {
            colour,
            floor,
            scale,
            ..
        } => plain(colour, floor, scale),
        Surface::GlassSheen { constant } => plain([0.0; 3], constant, 1.0),
        Surface::LightCone {
            intensity,
            scale,
            gated,
        } => Emissive {
            rate: f32::from(u8::from(gated)),
            ..plain(intensity, 0.0, scale)
        },
        Surface::PadNe { colour } => plain(colour, 0.0, 1.0),
        Surface::Refraction {
            weight,
            picture,
            diffuse_colour,
            picture_scale,
        } => Emissive {
            rate: f32::from(u8::from(picture)),
            ..plain(
                weight,
                if picture {
                    1.0
                } else {
                    diffuse_colour.unwrap_or(1.0)
                },
                if picture { picture_scale } else { 2.0 },
            )
        },
        Surface::Constants {
            tint,
            offset,
            scale,
        } => plain(tint, offset, scale),
        Surface::WaterFlag => plain([0.0; 3], 0.0, 0.0),
        Surface::HullOverlay { colour } => plain([colour, 0.0, 0.0], 0.0, 1.0),
        Surface::DamageLights {
            colour,
            scroll_rate,
            state_scale,
        } => plain(colour, scroll_rate, state_scale),
        Surface::Billboard {
            k,
            v_scale,
            u_scale,
        } => program([k; 3], 0.0, v_scale, [PROGRAM_BILLBOARD, u_scale]),
        Surface::BwGlass => program([1.0; 3], 0.0, 1.0, [PROGRAM_BW_GLASS, 0.0]),
        Surface::Chevron { colour, row, scale } => {
            program(colour, row, scale, [PROGRAM_CHEVRON, 0.0])
        }
        Surface::Snow {
            pale,
            snow_exponent,
            scale,
            rock_exponent,
        } => program(pale, snow_exponent, scale, [PROGRAM_SNOW, rock_exponent]),
        Surface::TwinBlend { rate } => {
            program([rate, 0.0, 0.0], 0.0, 0.0, [PROGRAM_TWIN_BLEND, 0.0])
        }
        Surface::StaticHologram {
            advert_rate,
            static_rate,
            alpha,
        } => program(
            [advert_rate, static_rate, alpha],
            0.0,
            0.0,
            [PROGRAM_STATIC_HOLOGRAM, 0.0],
        ),
        Surface::PictureAlphaEmissive { tint, specular_map } => program(
            tint,
            0.0,
            1.0,
            [
                PROGRAM_PICTURE_ALPHA_EMISSIVE,
                if specular_map {
                    ALPHA_EMISSIVE_SPECULAR_MAP
                } else {
                    0.0
                },
            ],
        ),
        Surface::UvOverlayColour { teal, distortion } => {
            program(teal, distortion, 0.0, [PROGRAM_UV_OVERLAY, 0.0])
        }
        Surface::UvOverlayLayers {
            cloud_scroll,
            cloud_scale,
            logo_scroll,
            logo_scale,
        } => program(
            [cloud_scroll, cloud_scale, logo_scroll],
            logo_scale,
            0.0,
            [PROGRAM_UV_OVERLAY, 0.0],
        ),
        Surface::Water {
            tint,
            reflection,
            power,
            kind,
        } => program(tint, reflection, power, [PROGRAM_WATER, kind]),
        Surface::WaterTap {
            scale,
            scroll,
            weight,
            specular,
        } => program([scale[0], scale[1], scroll[0]], scroll[1], weight, specular),
        Surface::MineRim { colour, brightness } => {
            program(colour, brightness, 1.0, [PROGRAM_MINE_RIM, 0.0])
        }
        Surface::BombTint { colour, brightness } => {
            program(colour, brightness, 1.0, [PROGRAM_BOMB_TINT, 0.0])
        }
        Surface::Electricity {
            colour,
            volume,
            tempo,
            power,
        } => program(colour, volume, tempo, [PROGRAM_ELECTRICITY, power]),
        Surface::ElectricityAudio { tint, pitch_offset } => {
            program(tint, pitch_offset, 0.0, [PROGRAM_ELECTRICITY_AUDIO, 0.0])
        }
        Surface::BulletGauge { colour, fill } => {
            program(colour, fill, 1.0, [PROGRAM_BULLET_GAUGE, 0.0])
        }
        Surface::HullCharge { second } => program(
            [0.0; 3],
            0.0,
            1.0,
            [
                if second {
                    PROGRAM_HULL_CHARGE_2
                } else {
                    PROGRAM_HULL_CHARGE_1
                },
                0.0,
            ],
        ),
        Surface::CannonBolt { tint, fresnel } => {
            program(tint, fresnel, 0.0, [PROGRAM_CANNON_BOLT, 0.0])
        }
        Surface::LightmappedAdd { tint, fourth } => program(
            tint,
            0.0,
            1.0,
            [PROGRAM_LIGHTMAPPED_ADD, if fourth { 1.0 } else { 0.0 }],
        ),
        Surface::LightmappedScroll {
            tint,
            offset,
            scale,
            speed,
            uv_scale,
        } => Emissive {
            rate: speed,
            ..program(tint, offset, scale, [PROGRAM_LIGHTMAPPED_SCROLL, uv_scale])
        },
        Surface::LightmappedKeyed {
            tint,
            offset,
            scale,
            row,
        } => program(tint, offset, scale, [PROGRAM_LIGHTMAPPED_KEYED, row]),
        Surface::PlasmaRibbon {
            tint,
            noise_scale,
            rate,
            threshold,
        } => program(tint, noise_scale, rate, [PROGRAM_PLASMA_RIBBON, threshold]),
        Surface::LayerOpacity { curve } => {
            program([0.0; 3], 0.0, 1.0, [PROGRAM_LAYER_OPACITY, curve])
        }
        Surface::CrowdBustle {
            uv_scale,
            rate,
            strength,
        } => program([0.0; 3], uv_scale, rate, [PROGRAM_CROWD_BUSTLE, strength]),
        Surface::CapScroll { rate } => program([1.0; 3], 0.0, rate, [PROGRAM_CAP_SCROLL, 0.0]),
        Surface::ShineMask => program([1.0; 3], 0.0, 1.0, [PROGRAM_SHINE_MASK, 0.0]),
        Surface::HoloRates { rates, single_pair } => {
            plain(rates, if single_pair { 1.0 } else { 0.0 }, 1.0)
        }
        Surface::HoloLayer {
            tint,
            scan_scale,
            layer_v,
            alpha_boost,
            desaturate,
        } => program(tint, scan_scale, layer_v, [alpha_boost, desaturate]),
        Surface::Weapon(_) | Surface::HoloBillboard | Surface::Ice | Surface::FacingRampSheen => {
            plain([0.0; 3], 0.0, 0.0)
        }
        Surface::ShieldLightning { rate } => {
            program([0.0, rate, 0.0], 0.0, 1.0, [PROGRAM_SHIELD_LIGHTNING, 0.0])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{PROGRAM_CAP_SCROLL, PROGRAM_WATER};

    #[test]
    fn a_surface_lowers_to_the_row_its_loader_wrote() {
        let cap = row(&Material::of(Surface::CapScroll { rate: 0.25 }));
        assert_eq!(
            cap,
            Emissive {
                tint: [1.0; 3],
                offset: 0.0,
                scale: 0.25,
                rate: 0.0,
                program: [PROGRAM_CAP_SCROLL, 0.0],
            }
        );
        assert!(is_program(&cap, Program::CapScroll));
        assert!(!is_program(&cap, Program::MineRim));
    }

    #[test]
    fn a_rate_lane_code_wins_over_the_clock_and_a_surface_rate_survives_it() {
        let probe = row(&Material::of(Surface::Lit)
            .at(1.0)
            .reflecting(Reflection::HullProbe {
                reflectivity: 0.5,
                fresnel_base: 0.1,
            }));
        assert_eq!((probe.rate, probe.tint), (REFLECTION_RATE, [0.5, 0.1, 0.0]));
        let glass = row(&Material::of(Surface::Lit).reflecting(Reflection::Window {
            weight: 0.3,
            mode: [1.0, 0.0],
            glow: true,
            specular_bound: false,
        }));
        assert_eq!((glass.rate, glass.offset), (WINDOW_REFLECTION_RATE, 1.0));
        assert!(is_window_with_glow(&glass));
        let exempt = Material {
            zone: ZoneRole::Exempt,
            ..Material::of(Surface::AddPicture {
                tint: [1.0; 3],
                offset: 0.0,
                scale: 1.0,
            })
        };
        assert_eq!(row(&exempt).rate, ZONE_EXEMPT_RATE);
        let gated = row(&Material::of(Surface::LightCone {
            intensity: [1.0; 3],
            scale: 2.0,
            gated: true,
        }));
        assert_eq!(
            gated.rate, 1.0,
            "the surface's own rate stays without a clock"
        );
        assert_eq!(row(&Material::of(Surface::WaterFlag)).rate, WATER_FLAG_RATE);
    }

    #[test]
    fn a_water_header_names_its_family() {
        let header = row(&Material::of(Surface::Water {
            tint: [0.1, 0.2, 0.3],
            reflection: 0.4,
            power: 5.0,
            kind: 6.0,
        }));
        assert_eq!(header.program, [PROGRAM_WATER, 6.0]);
        assert!(is_water_of_kind(&header, 6.0));
        assert!(!is_water_of_kind(&header, 5.0));
    }

    #[test]
    fn glow_and_lighting_lower_to_the_words_the_shader_decodes() {
        use crate::mesh::material::{Glow, GlowSource, Lighting};
        let glow = |glow| glow_value(&Material::of(Surface::Lit).glowing(glow));
        assert_eq!(glow(Glow::NONE), 0.0);
        assert_eq!(glow(Glow::Constant(0.25)), 0.25);
        assert_eq!(
            glow(Glow::Texel {
                source: GlowSource::Second,
                channel: 3,
                scale: 2.0
            }),
            -(2.0 + 8.0 * (4.0 + 3.0))
        );
        assert_eq!(
            glow(Glow::Texel {
                source: GlowSource::PadMask,
                channel: 1,
                scale: 1.0
            }),
            -(1.0 + 8.0 * (12.0 + 1.0))
        );
        let lit = |ambient, sun| {
            lighting_roles(&Material::of(Surface::Lit).lit_by(Lighting {
                ambient,
                sun,
                colour_factor: false,
            }))
        };
        assert_eq!(lit(true, true), 0);
        assert_eq!(lit(false, true), slots::NO_AMBIENT);
        assert_eq!(lit(true, false), slots::NO_SUN);
        assert_eq!(lit(false, false), slots::EMISSIVE);
    }

    #[test]
    fn the_weapon_looks_set_the_role_bits_the_shader_decodes() {
        let bits = |look| roles(&Material::of(Surface::Weapon(look)));
        assert_eq!(
            bits(WeaponLook::BombFire),
            slots::RIM_GLOW | slots::RIM_EDGE
        );
        assert_eq!(
            bits(WeaponLook::MissileCore),
            slots::RIM_GLOW | slots::CLOCK_SCROLL_RING
        );
        assert_eq!(roles(&Material::of(Surface::Ice)), slots::ICE);
        assert_eq!(roles(&Material::of(Surface::Lit)), 0);
    }
}
