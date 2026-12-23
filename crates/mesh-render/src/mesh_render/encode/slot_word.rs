//! The slot-word bits and the per-vertex glow value a [`Material`] sets: which light inputs its
//! program is fed, the role bits that pick a shader branch, and what it writes for the bloom.
//! [`super::lower`] writes them into a model's vertices and slot words.

use oag_mesh::mesh::material::{Glow, GlowSource, Lighting, Material, Surface, WeaponLook};
use oag_mesh::mesh::slots;

/// The role bits a [`Material`] sets in a vertex's slot word, beside the index of its row.
#[must_use]
pub fn roles(material: &Material) -> u32 {
    match material.surface {
        Surface::LightCone { .. } => slots::LIGHT_CONE,
        Surface::PadNe { .. } => slots::PAD_NE,
        Surface::Refraction { .. } | Surface::IceGlass { .. } => slots::REFRACTION,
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
            WeaponLook::MineHalo => slots::MINE_HALO,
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
    lighting_bits(material.lighting)
}

/// The slot-word bits of `lighting`, for a surface whose planner has no whole [`Material`].
#[must_use]
pub fn lighting_bits(lighting: Lighting) -> u32 {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glow_and_lighting_lower_to_the_words_the_shader_decodes() {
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
        for look in [
            WeaponLook::RimGlow,
            WeaponLook::RimEdge,
            WeaponLook::PlasmaRing,
            WeaponLook::PlasmaHalo,
            WeaponLook::PlasmaSphere,
            WeaponLook::BombFire,
            WeaponLook::BombHalo,
            WeaponLook::BombShock,
            WeaponLook::MissileCore,
            WeaponLook::MissileRays,
            WeaponLook::MissileShock,
        ] {
            let bit = bits(look);
            assert_eq!(
                bit & slots::ROLE_MASK,
                bit,
                "{look:?}: a role bit, below the index"
            );
            assert_eq!(bit & (slots::DEFAULT | slots::EMISSIVE), 0, "{look:?}");
        }
        assert_eq!(roles(&Material::of(Surface::Lit)), 0);
    }
}
