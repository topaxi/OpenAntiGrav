//! The style's animated menu backdrop: one slot, because the two widgets are
//! never up together - `BackgroundAnim_Load` enables the scene widget only
//! when `FrontEnd_IsFuryStyle` is false, and the Fury style enables
//! `BackgroundAnimFury` instead.
//!
//! Everything a caller does with the slot is here - install it on a renderer,
//! start its per-stage state, tick it, ask it for a picture - so the four
//! places that used to spell the Fury case out (the live menu, the headless
//! capture, the session and the stage) name the slot and not its contents.

use std::sync::Arc;

use oag_core::math::Mat4;
use oag_tables::fexml;
use oag_ui::menu::Picture;
use oag_ui::scene_backdrop::Widget;

use super::fury::{self, FuryAssets};
use super::lent::Lent;
use super::scene::{self, SceneAssets};
use crate::render::Renderer;

/// The backdrop a source's style draws.
#[derive(Debug)]
pub enum MenuBackdrop {
    /// The Fury style's point clouds.
    Fury(Arc<FuryAssets>),
    /// The same, off another title's disc, once a worker has read it.
    Lent(Lent),
    /// The HD style's filtered 3D scene.
    Scene(Box<SceneAssets>),
}

/// Reads whichever backdrop this source's style draws, or says why none.
///
/// `profile` says whether the title draws the scene widget, which is in every HD-lineage skin
/// ([`oag_title::BootProfile::menu_scene`]), and whether its Fury style is one it ships and
/// never shows, whose clouds another title's disc lends ([`Lent`]).
pub(super) fn load(
    archives: &mut oag_assets::Archives,
    (fury_style, profile): (bool, &oag_title::BootProfile),
    skin_xml: Option<&str>,
    report: &mut Vec<String>,
) -> Option<Arc<MenuBackdrop>> {
    if fury_style {
        let tints = fury::read_tints(skin_xml, report)?;
        if crate::front_end_style::is_unused(profile) {
            let candidates = oag_source::source::candidates();
            return Some(Arc::new(MenuBackdrop::Lent(Lent::start(candidates, tints))));
        }
        return fury::read(archives, tints, report)
            .map(|assets| Arc::new(MenuBackdrop::Fury(assets)));
    }
    if !profile.menu_scene {
        return None;
    }
    let Some(widget) = skin_xml.and_then(|xml| Widget::read(&fexml::parse(xml))) else {
        report.push("menu backdrop: the skin authors no BackgroundAnim widget".to_string());
        return None;
    };
    scene::load(archives, widget, report)
        .map(|assets| Arc::new(MenuBackdrop::Scene(Box::new(assets))))
}

impl MenuBackdrop {
    /// The Fury style's assets, where this is that style and they are read.
    fn fury(&self) -> Option<&Arc<FuryAssets>> {
        match self {
            Self::Fury(assets) => Some(assets),
            Self::Lent(lent) => lent.landed(),
            Self::Scene(_) => None,
        }
    }

    /// [`Self::fury`] for a still, which waits for a lent one.
    fn fury_for_still(&self) -> Option<&Arc<FuryAssets>> {
        match self {
            Self::Lent(lent) => lent.wait(),
            Self::Fury(_) | Self::Scene(_) => self.fury(),
        }
    }

    /// Whether this is a lent backdrop that is read: a stage opened before it landed has
    /// still to install it.
    #[must_use]
    pub fn lent_landed(&self) -> bool {
        matches!(self, Self::Lent(lent) if lent.landed().is_some())
    }

    /// Puts the backdrop's GPU side on `renderer`, once per menu stage, the
    /// way the sprite sheet is. A lent one that is not read yet puts nothing.
    pub fn install(&self, renderer: &mut Renderer, device: &wgpu::Device, queue: &wgpu::Queue) {
        if let Self::Scene(assets) = self {
            renderer.set_scene_backdrop(device, queue, assets.model.clone());
        } else if let Some(assets) = self.fury() {
            renderer.set_fury_backdrop(
                device,
                queue,
                &assets.clouds,
                (assets.bloom, assets.model_bloom),
            );
        }
    }

    /// Whether a page's models go into this backdrop's scene: the Fury style's, with the block a
    /// screen with models loads ([`crate::render::Renderer::fury_scene_frame`]).
    #[must_use]
    pub fn takes_models(&self) -> bool {
        self.fury()
            .is_some_and(|assets| assets.model_bloom.is_some())
    }

    /// The per-stage state: the model that moves, fresh from its first frame.
    #[must_use]
    pub fn live(self: &Arc<Self>) -> Option<Live> {
        if let Self::Scene(assets) = &**self {
            return Some(Live::Scene {
                model: oag_ui::scene_backdrop::Scene::new(assets.widget.clone()),
                assets: Arc::clone(self),
                eye: None,
            });
        }
        let assets = self.fury()?;
        let model = oag_ui::backdrop::Fury::new(assets.settings.clone(), assets.first, fury::SEED)?;
        Some(Live::Fury {
            model: Box::new(model),
            tints: assets.tints.clone(),
            eye: None,
        })
    }

    /// The picture of a captured page: the model run `anim_seconds` in, with
    /// the page's look fully eased in, sized to `viewport`. The Fury trail and
    /// glow are [`Self::settle`]'s: this is the one frame after them.
    #[must_use]
    pub fn still(
        &self,
        page: &str,
        viewport: (f32, f32, f32, f32),
        anim_seconds: Option<f32>,
        fury_path: Option<usize>,
        fury_tint: Option<f32>,
    ) -> Option<Picture> {
        let (_, _, w, h) = viewport;
        match self {
            Self::Fury(_) | Self::Lent(_) => {
                let assets = self.fury_for_still()?;
                let (mut model, frames) = assets.at_start(anim_seconds, fury_path)?;
                for _ in 0..frames {
                    model.tick(&oag_ui::backdrop::SILENCE);
                }
                Some(Picture::from(model.frame(
                    h,
                    w / h,
                    captured_tint(&assets.tints, page, fury_tint),
                )))
            }
            Self::Scene(assets) => {
                let scene = oag_ui::scene_backdrop::Scene::new(assets.widget.clone());
                let seconds = anim_seconds.unwrap_or(0.0);
                let camera = assets.view_projection(
                    oag_ui::scene_backdrop::loop_position(seconds, assets.widget.anim_length),
                    w / h,
                    None,
                );
                Some(Picture::from(scene.settled(
                    seconds,
                    page == "main",
                    camera,
                )))
            }
        }
    }
}

impl MenuBackdrop {
    /// Draws the frames leading up to [`Self::still`]'s, a still of a backdrop
    /// that feeds back having no other way to come by its history. The scene
    /// has none. `layer` is the page's own models, drawn into each of those frames
    /// (`Renderer::settle_fury_backdrop`).
    pub fn settle(
        &self,
        renderer: &mut Renderer,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        page: &str,
        viewport: (f32, f32, f32, f32),
        (anim_seconds, fury_path, fury_tint, adapted_luma): (
            Option<f32>,
            Option<usize>,
            Option<f32>,
            Option<f32>,
        ),
        layer: Option<crate::render::DrawSceneLayer<'_>>,
    ) {
        let Some(assets) = self.fury_for_still() else {
            return;
        };
        let Some((mut model, frames)) = assets.at_start(anim_seconds, fury_path) else {
            return;
        };
        let (_, _, w, h) = viewport;
        let tint = captured_tint(&assets.tints, page, fury_tint);
        let history = frames.min(oag_ui::backdrop::FRAMES_TO_SETTLE);
        for _ in 0..frames - history {
            model.tick(&oag_ui::backdrop::SILENCE);
        }
        let leading_up = (0..history).map(|_| {
            let frame = model.frame(h, w / h, tint);
            model.tick(&oag_ui::backdrop::SILENCE);
            frame
        });
        renderer.pin_fury_adapted(adapted_luma);
        renderer.settle_fury_backdrop(device, queue, leading_up, (w as u32, h as u32), layer);
    }
}

/// The tint a captured page's cloud is drawn under: the skin's row for the
/// page, or the one value a capture states for red, green and blue
/// (`--fury-tint`). The row's alpha stays, as a write of three floats over the
/// original's row leaves its fourth.
fn captured_tint(tints: &oag_ui::backdrop::Tints, page: &str, stated: Option<f32>) -> [f32; 4] {
    let authored = tints.for_root(page == "main");
    stated.map_or(authored, |value| [value, value, value, authored[3]])
}

/// A stage's running backdrop.
#[derive(Debug)]
pub enum Live {
    /// The Fury point-cloud model and the skin's tints.
    Fury {
        model: Box<oag_ui::backdrop::Fury>,
        tints: oag_ui::backdrop::Tints,
        /// The stereo eye the next pictures are drawn for ([`Live::set_eye`]).
        eye: Option<oag_mesh::stereo::Eye>,
    },
    /// The scene's clock and eased look.
    Scene {
        model: oag_ui::scene_backdrop::Scene,
        assets: Arc<MenuBackdrop>,
        eye: Option<oag_mesh::stereo::Eye>,
    },
}

impl Live {
    /// One frame on, off the same fixed step the movie is: the original counts
    /// its clip up once per rendered frame at sixty. `root` is whether the
    /// page showing is the menus' root, the disc's `Main Menu`. `bands` is the
    /// sound system's equaliser this frame, which only the Fury widget reads.
    pub fn tick(&mut self, root: bool, bands: &[f32; oag_ui::backdrop::BANDS]) {
        match self {
            Self::Fury { model, .. } => model.tick(bands),
            Self::Scene { model, .. } => model.tick(root),
        }
    }

    /// The stereo eye [`Self::picture`] draws for, with the front end's backdrop pair; `None`
    /// draws mono. Nothing ticks here: both eyes show the same moment.
    pub fn set_eye(&mut self, to: Option<oag_mesh::stereo::Eye>) {
        match self {
            Self::Fury { eye, .. } | Self::Scene { eye, .. } => *eye = to,
        }
    }

    /// This frame's picture, sized to `viewport` (the Fury sprite size and
    /// colours scale with the picture's line count) for the page showing.
    #[must_use]
    pub fn picture(&self, viewport: (f32, f32, f32, f32), root: bool) -> Picture {
        let (_, _, w, h) = viewport;
        match self {
            Self::Fury { model, tints, eye } => {
                let mut frame = model.frame(h, w / h, tints.for_root(root));
                if let Some(eye) = eye {
                    seen_by((&mut frame.world_view, &mut frame.proj), *eye);
                }
                Picture::from(frame)
            }
            Self::Scene { model, assets, eye } => {
                let MenuBackdrop::Scene(assets) = &**assets else {
                    unreachable!("a scene's state is built from a scene's assets");
                };
                let camera = assets.view_projection(model.seconds(), w / h, *eye);
                Picture::from(model.frame(camera))
            }
        }
    }
}

/// Fury's view and projection moved to stereo eye `eye`.
fn seen_by(
    (view, projection): (&mut [[f32; 4]; 4], &mut [[f32; 4]; 4]),
    eye: oag_mesh::stereo::Eye,
) {
    *view = eye.view(Mat4::from_cols_array_2d(view)).to_cols_array_2d();
    *projection = eye
        .projection(Mat4::from_cols_array_2d(projection))
        .to_cols_array_2d();
}

#[cfg(test)]
mod tests {
    use super::{captured_tint, seen_by};
    use oag_core::math::{Mat4, Vec4, camera};
    use oag_mesh::stereo::{Strength, eyes, pair};

    /// The Fury point cloud takes the same pair as the HD scene: a far point sits about
    /// 18.5 px apart at 1280 wide, uncrossed.
    #[test]
    fn the_fury_camera_is_moved_by_the_same_eye_law() {
        let law = oag_hd::TITLE
            .looks
            .stereo
            .and_then(|law| law.backdrop)
            .expect("HD authors a backdrop pair");
        let [left, right] = eyes(pair(law, Strength::default())).map(|eye| {
            let mut view = Mat4::IDENTITY.to_cols_array_2d();
            let mut projection =
                camera::perspective(1.0, 16.0 / 9.0, 0.1, 1.0e7).to_cols_array_2d();
            seen_by((&mut view, &mut projection), eye);
            let clip = Mat4::from_cols_array_2d(&projection)
                * Mat4::from_cols_array_2d(&view)
                * Vec4::new(0.0, 0.0, -1.0e6, 1.0);
            (clip.x / clip.w + 1.0) * 640.0
        });
        assert!((right - left - 18.489).abs() < 0.05, "{} px", right - left);
    }

    fn tints() -> oag_ui::backdrop::Tints {
        let skin = r#"<Skin><BackgroundAnimFury name="bgAnimFury">
            <ScreenSetting name="default" tint="0xFF202020" equaliser="0"/>
            <ScreenSetting name="Main Menu" tint="0xFFFFFFFF" equaliser="0"/>
        </BackgroundAnimFury></Skin>"#;
        oag_ui::backdrop::Tints::read(&oag_tables::fexml::parse(skin)).expect("the widget")
    }

    /// A capture draws a page under the skin's row unless it states a tint, and
    /// a stated `0` is the hidden cloud of a compare shot on every page.
    #[test]
    fn a_stated_tint_replaces_the_rows_colour_and_keeps_its_alpha() {
        let grey = 0x20 as f32 / 255.0;
        assert_eq!(
            captured_tint(&tints(), "track-select", None),
            [grey, grey, grey, 1.0]
        );
        assert_eq!(captured_tint(&tints(), "main", None), [1.0; 4]);
        for page in ["track-select", "ship-select", "main"] {
            assert_eq!(
                captured_tint(&tints(), page, Some(0.0)),
                [0.0, 0.0, 0.0, 1.0]
            );
        }
        assert_eq!(
            captured_tint(&tints(), "ship-select", Some(0.5)),
            [0.5, 0.5, 0.5, 1.0]
        );
    }
}
