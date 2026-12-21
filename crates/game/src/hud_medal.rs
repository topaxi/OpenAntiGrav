//! The HUD's `<ImageModel>`s: Detonator's medal models (`DetonatorGoldMedal`,
//! `DetonatorSilverMedal` and `DetonatorBronzeMedal`, `Data\FE\Trophies\hd_*.vex`) and Zone
//! Battle's bar effects (`oag_hud::zone_battle::MODELS`).
//!
//! Each is a model drawn in a rectangle of the HUD (`ImageX/Y/Width/Height`), switched on by
//! the mode's HUD controller: a medal as the score passes the campaign cell's targets
//! (`docs/ghidra/functions/ps3-hdfury-eu/detonator-hud.md`), the glow while the bar is full. They are drawn through the
//! front-end's model preview ([`crate::preview::Preview`]) rather than flattened into the HUD's
//! sprite sheet: a trophy is a lit 3-D model that turns on its own `Anim Transform` (a spin
//! about Y), which a baked quad cannot show.
//!
//! **Chosen, not measured:** the medals' framing. The widget authors `ModelZ -87`, `RotX 0` and
//! `RotY -0.5`; a medal is framed by the preview's orbit camera in the widget's rectangle, with
//! `RotX` and `RotY` as its pitch and yaw. The spin is the file's own. Every other model sits at
//! its own `ModelX/Y/Z`, turned by `RotX`/`RotY`, before the widget's own camera: at the origin,
//! one radian of vertical field of view over the widget's rectangle
//! (`docs/ghidra/functions/ps3-hdfury-eu/zone-battle-hud-effects.md`, "The widget").

use oag_core::math::{Mat4, Vec3, camera};
use oag_hud::zone_battle::effects::ModelShown;
use oag_hud::{DETONATOR_MEDAL_WIDGETS, ImageModel};
use oag_mesh::mesh::Model;
use oag_mesh::orbit::Orbit;
use oag_mesh_render::mesh_render::Anisotropy;

use crate::preview::{Pose, Preview};

/// A race's HUD models, built for the GPU.
pub struct Medals {
    shown: Vec<(ImageModel, Preview)>,
}

impl std::fmt::Debug for Medals {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Medals")
            .field("models", &self.shown.len())
            .finish()
    }
}

impl Medals {
    /// The previews for `models`, each with the widget that places it. A model that will not
    /// build is left out: that widget then draws nothing.
    #[must_use]
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        models: Vec<(ImageModel, Model)>,
    ) -> Self {
        let shown = models
            .into_iter()
            .filter_map(|(widget, model)| {
                match Preview::new(device, queue, format, Anisotropy::default(), model) {
                    Ok(preview) => Some((widget, preview)),
                    Err(error) => {
                        log::warn!("{}: {error:#} - {} draws nothing", widget.src, widget.name);
                        None
                    }
                }
            })
            .collect();
        Self { shown }
    }

    /// Whether any model is built.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }

    /// Every model whose widget `shown` names (`oag_raceplay::Race::hud_models_shown`), each in
    /// its widget's rectangle, over what `view` holds. `place` maps a rectangle of the HUD's grid
    /// to where the HUD itself puts it (the safe area). Nothing for a widget whose model was not
    /// built.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        shown: &[ModelShown],
        space: oag_display::space::Space,
        place: &dyn Fn([f32; 4]) -> [f32; 4],
        viewport: (f32, f32, f32, f32),
        target_size: (u32, u32),
    ) {
        for (widget, preview) in &mut self.shown {
            let Some(model) = shown.iter().find(|model| model.name == widget.name) else {
                continue;
            };
            if let Some(look) = model.look {
                let live = oag_mesh::mesh::rcs::hud_glow::Live {
                    colour: look.colour,
                    flow: look.flow,
                    brightness: look.brightness,
                    opacity: look.opacity,
                };
                preview.write_hud_glow(queue, &live, model.seconds);
            }
            let rect = place(widget.rect);
            let medal = DETONATOR_MEDAL_WIDGETS
                .iter()
                .any(|(_, name)| *name == widget.name);
            let pose = if medal {
                Pose::Orbit(Orbit {
                    yaw: widget.rotation[1],
                    pitch: widget.rotation[0],
                    ..Orbit::default()
                })
            } else {
                let (view_projection, model_matrix) = posed(widget, rect);
                Pose::Matrices(view_projection, model_matrix)
            };
            preview.draw(
                device,
                queue,
                encoder,
                view,
                viewport,
                target_size,
                space,
                rect,
                pose,
                model.seconds,
            );
        }
    }
}

/// The fixed camera a widget's model is seen through, and its pose: at the origin, one radian
/// of vertical field of view over `rect`, the model at `ModelX/Y/Z` turned by `RotX`/`RotY`.
fn posed(widget: &ImageModel, rect: [f32; 4]) -> (Mat4, Mat4) {
    let aspect = if rect[3] > 0.0 {
        rect[2] / rect[3]
    } else {
        1.0
    };
    let flip = if widget.flip { -1.0 } else { 1.0 };
    let projection =
        Mat4::from_scale(Vec3::new(flip, 1.0, 1.0)) * camera::perspective(1.0, aspect, 0.01, 100.0);
    let [x, y, z] = widget.model;
    let model = Mat4::from_translation(Vec3::new(x, y, z))
        * Mat4::from_rotation_x(widget.rotation[0])
        * Mat4::from_rotation_y(widget.rotation[1]);
    (projection, model)
}
