//! The extra pass: the pieces that author an environment map drawn again with it, added, the GE
//! generating its coordinates from two lights (`docs/ghidra/functions/psp-pulse-usa/mesh-draw.md`,
//! "The hull's extra pass"; `docs/formats/pure-campaign.md`, "The cup's camera and size"). The
//! view has to be the identity, so the lights' axes are the world's.

use glam::{Mat4, Vec3};
use oag_console_pack as pack;
use oag_mesh::mesh::shine_pass::{ENV_BASIS_0, ENV_BASIS_1};
use psp::sys;

use super::{Circuit, Piece};
use crate::gu;

impl Circuit {
    /// A cup's pass over what [`Circuit::draw_moving_at`] drew, its lights the camera's X and Y
    /// axes.
    #[inline(never)]
    pub fn draw_shine_at(&self, screen: &mut gu::Gpu, place: Mat4) {
        let pieces = self.pieces.iter();
        let model = |piece: &Piece| place * self.placed(piece);
        self.extra_pass(screen, [Vec3::X, Vec3::Y], pieces, model, None);
    }

    /// A hull's pass over what [`Circuit::draw_at`] drew with the same `swing` and `far`;
    /// `colour` is `HullPointLights::shine_colour`'s, over the fixed light pair. The picture is
    /// the desktop's `oag_render::shine`.
    #[inline(never)]
    pub fn draw_hull_shine_at(
        &self,
        screen: &mut gu::Gpu,
        place: Mat4,
        swing: &[Mat4; 2],
        far: bool,
        colour: [f32; 3],
    ) {
        let pieces =
            (self.pieces.iter()).filter(|p| p.tier.is_none_or(|t| t == far) && !p.weighted);
        let model = |piece: &Piece| match piece.flap {
            Some(side) => place * swing[usize::from(side)] * piece.model,
            None => place * piece.model,
        };
        let [r, g, b] = colour.map(|c| (c * 255.0 + 0.5) as u32);
        let colour = 0xff00_0000 | b << 16 | g << 8 | r;
        self.extra_pass(
            screen,
            [ENV_BASIS_0, ENV_BASIS_1],
            pieces,
            model,
            Some(colour),
        );
    }

    /// Whether a hull piece's pass is weighted by its texture, which [`Self::draw_hull_shine_at`]
    /// leaves out.
    pub fn shine_is_weighted(&self) -> bool {
        self.pieces.iter().any(|p| p.shine.is_some() && p.weighted)
    }

    /// Each of `pieces` that has a second texture, added under environment mapping by `axes`,
    /// in `colour` or else the piece's own. No depth is written, and an equal depth passes.
    fn extra_pass<'a>(
        &'a self,
        screen: &mut gu::Gpu,
        axes: [Vec3; 2],
        pieces: impl Iterator<Item = &'a Piece>,
        model: impl Fn(&Piece) -> Mat4,
        colour: Option<u32>,
    ) {
        let additive = pack::Material {
            surface: pack::Surface::Other,
            blend: pack::Blend::Additive,
            alpha_ref: 0.0,
            glow: 0.0,
        };
        let mut bound = None;
        let mut restore = None;
        for piece in pieces {
            let Some(texture) = piece.shine else { continue };
            if restore.is_none() {
                restore = Some(piece.bare);
                // SAFETY: state calls inside a frame.
                unsafe {
                    for (at, axis) in axes.into_iter().enumerate() {
                        sys::sceGuLight(
                            at as i32,
                            sys::LightType::Directional,
                            sys::LightComponent::DIFFUSE,
                            &sys::ScePspFVector3 {
                                x: axis.x,
                                y: axis.y,
                                z: axis.z,
                            },
                        );
                    }
                    sys::sceGuTexMapMode(sys::TextureMapMode::EnvironmentMap, 0, 1);
                }
            }
            screen.material(&additive, piece.culled, false);
            self.bind(screen, Some(texture), &mut bound);
            // SAFETY: state calls and a draw inside a frame; the vertices are inside the file's
            // copy, which was written back.
            unsafe {
                // The additive material weighs by the source's alpha; this one adds.
                sys::sceGuBlendFunc(
                    sys::BlendOp::Add,
                    sys::BlendFactor::Fix,
                    sys::BlendFactor::Fix,
                    0xff_ffff,
                    0xff_ffff,
                );
                sys::sceGuTexScale(1.0, 1.0);
                sys::sceGuTexOffset(0.0, 0.0);
                sys::sceGuSetMatrix(sys::MatrixMode::Model, &gu::matrix(model(piece)));
                let bare = colour.or(Some(piece.bare));
                self.array(piece, bare, self.file.at(piece.at));
            }
        }
        if let Some(bare) = restore {
            // SAFETY: state calls inside a frame.
            unsafe {
                sys::sceGuTexMapMode(sys::TextureMapMode::TextureCoords, 0, 0);
                sys::sceGuColor(bare);
            }
        }
    }
}
