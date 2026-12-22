//! The HD-style menu backdrop's assets: the widget off the skin, the scene it
//! names, and the camera that scene authors - what `BackgroundAnim_Load`
//! leaves the widget holding when the Fury style does not claim the screen.
//!
//! Its own file rather than a stretch of `boot.rs`, for the reason `fury.rs`
//! gives: that file is baselined by `scripts/check-file-size.py` and may shrink
//! but not grow.

use oag_core::math::{Mat4, camera};
use oag_mesh::mesh::{self, Model};
use oag_ui::scene_backdrop::{FOV_Y, Widget};
use oag_vex::vex::{self, Node};

/// Everything the scene backdrop needs, read once at boot and shared with the
/// menus by `Arc`.
#[derive(Debug)]
pub struct SceneAssets {
    /// The widget as the skin authors it.
    pub widget: Widget,
    /// The scene, decoded for the same mesh pass every menu model draws in.
    pub model: Model,
    data: Vec<u8>,
    nodes: Vec<Node>,
    camera: usize,
}

impl SceneAssets {
    /// The scene camera's combined view and projection at `seconds` into its
    /// loop, at `aspect`: the camera node's world matrix through the animated
    /// chain above it, inverted, under the widget's own clip planes and
    /// [`FOV_Y`]. Column-major, for the GPU. `eye` offsets the view and shifts the projection
    /// for a stereo eye; `None` is the mono camera.
    #[must_use]
    pub fn view_projection(
        &self,
        seconds: f32,
        aspect: f32,
        eye: Option<oag_raceplay::stereo::Eye>,
    ) -> [[f32; 4]; 4] {
        let world = vex::world_transforms_at(&self.data, &self.nodes, seconds)
            .get(self.camera)
            .copied()
            .unwrap_or(vex::IDENTITY);
        // The file's matrices are row-major with the translation in row 3
        // (`v' = v * M`); read as columns they are the transpose, which is the
        // column-vector form glam wants.
        let view = Mat4::from_cols_array(&world).inverse();
        let [near, far] = self.widget.depth;
        let projection = camera::perspective(FOV_Y, aspect, near, far);
        combined(view, projection, eye).to_cols_array_2d()
    }
}

/// `projection * view`, each moved to stereo eye `eye` when there is one.
fn combined(view: Mat4, projection: Mat4, eye: Option<oag_raceplay::stereo::Eye>) -> Mat4 {
    match eye {
        Some(eye) => eye.projection(projection) * eye.view(view),
        None => projection * view,
    }
}

/// The scene's model and a line saying how it was built.
///
/// Omega ships the scene's geometry in a PS4 `.rcsmodel` and its motion in the
/// `.vex` beside it, which is what [`mesh::rcs::psp2::build_with_vex`] joins;
/// any other source goes through the ordinary preview path.
fn build_model(
    archives: &mut oag_assets::Archives,
    src: &str,
    vex: &[u8],
) -> anyhow::Result<(Model, String)> {
    let geometry = mesh::rcs::sibling_name(src).and_then(|name| archives.read_name(&name).ok());
    if let Some(geometry) = geometry
        && let Some(built) = crate::preview::psp2_scene::build(archives, src, vex, &geometry)?
    {
        return Ok(built);
    }
    let model = crate::preview::model(archives, src)?;
    let triangles = model.indices.len() / 3;
    Ok((model, format!("{triangles} triangles")))
}

/// Reads the scene `widget` names and finds its camera, or says why not.
///
/// `None` with a report line for every reason: the scene will not read, will
/// not decode, or authors no camera while the widget asks for the model's
/// own (`UseModelCamera`, true on every row this project has read). Without
/// the camera the widget's own `x y z RotX RotY` pose would be the view, and
/// that path is unread, so nothing is drawn rather than a guess.
pub(super) fn load(
    archives: &mut oag_assets::Archives,
    widget: Widget,
    report: &mut Vec<String>,
) -> Option<SceneAssets> {
    let src = widget.src.clone();
    let data = match archives.read_name(&src) {
        Ok(data) => data,
        Err(error) => {
            report.push(format!("menu backdrop: {src}: {error:#} - nothing drawn"));
            return None;
        }
    };
    let nodes = match vex::nodes(&data) {
        Ok(nodes) => nodes,
        Err(error) => {
            report.push(format!("menu backdrop: {src} does not parse: {error}"));
            return None;
        }
    };
    if !widget.model_camera {
        report.push(format!(
            "menu backdrop: {src}: the widget does not use the model's camera, and its own pose is unread - nothing drawn"
        ));
        return None;
    }
    let Some(camera) = nodes
        .iter()
        .position(|node| node.class_id == oag_vex::camera::CLASS_CAMERA)
    else {
        report.push(format!(
            "menu backdrop: {src} authors no camera - nothing drawn"
        ));
        return None;
    };
    let (model, built) = match build_model(archives, &src, &data) {
        Ok(pair) => pair,
        Err(error) => {
            report.push(format!("menu backdrop: {src}: {error:#} - nothing drawn"));
            return None;
        }
    };
    report.push(format!(
        "menu backdrop: HD-style scene {src}, {built}, {} screen rows, loops {} s{}",
        widget.rows(),
        widget.anim_length,
        if widget.bands() {
            "; a row turns bands on, which are not drawn"
        } else {
            ""
        },
    ));
    Some(SceneAssets {
        widget,
        model,
        data,
        nodes,
        camera,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_core::math::Vec4;
    use oag_raceplay::stereo::{Strength, eyes, pair};

    /// HD's backdrop pair, from its title data, and the disparity it gives the menu's scene at
    /// 1280 wide: `2 * (65 / 900) * 0.2 * 640`, about 18.5 px at infinity, and a nearer point
    /// less by `2 * A * m00 / w` (`docs/rendering/stereo.md`, "Sights, the race camera and the
    /// backdrop, read live").
    #[test]
    fn hd_backdrop_pair_separates_the_far_field_by_18_and_a_half_pixels() {
        let law = oag_hd::TITLE
            .looks
            .stereo
            .and_then(|law| law.backdrop)
            .expect("HD authors a backdrop pair");
        let pair = pair(law, Strength::default());
        assert!((pair.a - 0.01).abs() < 1e-7, "{pair:?}");
        assert!((pair.b - 65.0 / 900.0 * 0.2).abs() < 1e-7, "{pair:?}");

        let projection = camera::perspective(FOV_Y, 16.0 / 9.0, 0.1, 1.0e7);
        let view = Mat4::IDENTITY;
        for (depth, want) in [
            (1.0e6, 18.489),
            (4.0, 18.489 - 1280.0 * 0.01 * projection.x_axis.x / 4.0),
        ] {
            let [left, right] = eyes(pair).map(|eye| {
                let clip = combined(view, projection, Some(eye)) * Vec4::new(0.0, 0.0, -depth, 1.0);
                (clip.x / clip.w + 1.0) * 640.0
            });
            assert!(
                (right - left - want).abs() < 0.05,
                "depth {depth}: {} px, want {want}",
                right - left
            );
        }
    }

    #[test]
    fn mono_is_the_plain_product() {
        let projection = camera::perspective(FOV_Y, 1.5, 0.1, 100.0);
        let view = Mat4::from_translation(oag_core::math::Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(combined(view, projection, None), projection * view);
    }
}
