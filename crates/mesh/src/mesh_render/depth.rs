//! The depth role a model's pipelines are built for.

/// Which depth state [`super::build`] gives a model's pipelines.
///
/// The race pass clears depth to 1.0 and everything else compares `Less`, so a
/// sky drawn at the far plane would fail the test and be invisible. Rather than
/// place it in depth by its geometry, [`Depth::Sky`] writes nothing and
/// compares `LessEqual`, and the race draws it after the solid circuit with its
/// viewport's depth range pinned to 1.0 - so it passes on exactly the samples
/// still at the clear value, the ones no solid geometry covers. See
/// `race::Scene::draw_track`. Drawn first instead, it passes everywhere (its
/// cube sits well short of the far plane) and every later draw covers it,
/// which is how it was drawn until 2026-10-03 and costs a full frame of
/// shading. Either way the sky needs no far plane large enough to contain it,
/// which matters because its authored cube is tens of units across while a
/// track is thousands.
///
/// **The one size constraint that remains: a sky's half-extent must exceed the
/// near plane.** Taking depth out of the question does not take *clipping* out
/// of it, and a cube centred on the eye whose faces fall inside the near plane is
/// clipped away entirely. Pulse's shipped skies have radii of 18.4 to 61.7
/// against a near plane of 1.0, so the margin is wide - but that is a property of
/// the data rather than of this code, and it is why the sky is never scaled down
/// to fit anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Depth {
    /// Scene geometry: test `Less`, write depth.
    #[default]
    Scene,
    /// The sky: occludes nothing and is occluded by everything.
    Sky,
    /// A second pass over geometry already drawn - the absorb hull overlay,
    /// `crate::hull_overlay`: test `LessEqual` so a coplanar redraw passes,
    /// write nothing. The original tests `EQUAL`; this is the chosen stand-in.
    ///
    /// **An overlay draws every list through [`super::Built::blend_pipeline`] and nothing else**
    /// (the hull overlays, the hull and track shine, the caustic pass), so [`super::build_with`]
    /// builds that pair alone and every other pipeline of the `Built` holds its two-sided
    /// half: drawing one with [`super::Built::pipeline`] or a stamp would draw it blended.
    Overlay,
}
