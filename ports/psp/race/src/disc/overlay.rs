//! The absorb and LeachBeam hull overlays: the hull's own batches drawn again with a texture
//! projected from their positions by the GE, added over what is there. Who wears it, how
//! strongly and where its texture has slid to are `oag_raceplay::craft_glow`'s; the
//! projection is `oag_fx::hull_overlay`'s.

use glam::{Mat4, Vec3};
use oag_fx::hull_overlay::{node_overlaid, projection, projection_scale};
use oag_raceplay::Race;
use oag_raceplay::craft_glow::{HullGlow, Overlay};
use oag_vex::vex::{self, classes::Classes};
use psp::sys;

use super::Circuit;
use crate::{flame, gu, lighting};

/// `oag_fx::hull_overlay::node_overlaid` of a mesh node, out of line as the loader is long.
#[inline(never)]
pub(super) fn covers(data: &[u8], nodes: &[vex::Node], classes: Classes, index: usize) -> bool {
    let node = &nodes[index];
    Some(node.class_id) == classes.mesh
        && node_overlaid(nodes, classes, index, &data[node.payload()])
}

/// `oag_fx::hull_overlay::projection_scale`, out of line as the loader is long.
#[inline(never)]
pub(super) fn scale(data: &[u8]) -> Option<f32> {
    projection_scale(data)
}

impl Circuit {
    /// The overlays the craft of `slot` wears now, `glows` in the order of [`Overlay::ALL`], over
    /// its hull. Out of line: the race's drawing is as long as a branch reaches.
    #[inline(never)]
    pub fn draw_overlays_at(
        &self,
        screen: &mut gu::Gpu,
        place: Mat4,
        (race, slot): (&Race, usize),
        (glows, flame): ([Option<HullGlow>; Overlay::ALL.len()], &flame::Flame),
    ) {
        for (which, glow) in Overlay::ALL.into_iter().zip(glows) {
            if let Some(glow) = glow
                && let Some(picture) = flame.overlay(which)
            {
                let levels = match race.craft_dressing(slot, false).flaps {
                    true => race.flap_levels(slot),
                    false => [0.0; 2],
                };
                let swing = self.swing(levels, race.flap_amount());
                self.draw_overlay_at(screen, place, &swing, glow, picture);
            }
        }
    }

    /// The overlay of `glow` over the pieces it covers, of a craft that `place` puts in the
    /// world and whose flaps `swing` swings. `picture` holds the texels prepared by
    /// `oag_fx::hull_overlay::glow_texels`. No depth is written, and nothing if the hull
    /// cannot be projected onto.
    fn draw_overlay_at(
        &self,
        screen: &mut gu::Gpu,
        place: Mat4,
        swing: &[Mat4; 2],
        glow: HullGlow,
        picture: &flame::Picture,
    ) {
        let Some(scale) = self.overlay_scale else {
            return;
        };
        let to_input = Mat4::from_scale(Vec3::splat(1.0 / scale));
        let tint = flame::colour(glow.tint);
        // SAFETY: state calls inside a frame; the picture outlives the list.
        unsafe {
            lighting::lit(false);
            picture.bind();
            // The texel alone, times the tint as a fixed source factor: the vertices' own
            // colours are not the overlay's.
            sys::sceGuTexFunc(sys::TextureEffect::Replace, sys::TextureColorComponent::Rgb);
            sys::sceGuTexMapMode(sys::TextureMapMode::TextureMatrix, 0, 0);
            sys::sceGuTexProjMapMode(sys::TextureProjectionMapMode::Position);
            sys::sceGuEnable(sys::GuState::Blend);
            sys::sceGuBlendFunc(
                sys::BlendOp::Add,
                sys::BlendFactor::Fix,
                sys::BlendFactor::Fix,
                tint,
                0xff_ffff,
            );
            sys::sceGuDisable(sys::GuState::AlphaTest);
            sys::sceGuDepthMask(1);
        }
        for piece in self.pieces.iter().filter(|piece| piece.overlaid) {
            let flapped = piece.flap.map(|side| swing[usize::from(side)]);
            let model = flapped.map_or(place, |swung| place * swung) * piece.model;
            // SAFETY: state calls inside a frame.
            unsafe {
                if piece.culled {
                    sys::sceGuEnable(sys::GuState::CullFace);
                } else {
                    sys::sceGuDisable(sys::GuState::CullFace);
                }
                sys::sceGuSetMatrix(sys::MatrixMode::Model, &gu::matrix(model));
                sys::sceGuSetMatrix(
                    sys::MatrixMode::Texture,
                    &gu::matrix(projection(to_input * piece.model, glow.scroll)),
                );
            }
            self.vertices(piece);
        }
        // SAFETY: state calls inside a frame.
        unsafe {
            sys::sceGuTexMapMode(sys::TextureMapMode::TextureCoords, 0, 0);
            sys::sceGuTexFunc(
                sys::TextureEffect::Modulate,
                sys::TextureColorComponent::Rgba,
            );
            sys::sceGuDepthMask(0);
        }
    }
}
