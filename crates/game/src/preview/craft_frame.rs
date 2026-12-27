//! A craft that turns stays in the frame it rests in.
//!
//! HD refits its craft every frame to a box in a window
//! ([`super::ship_model`], `oag_title::ShipFit`); Pulse's `Ship Select` has no such fit and
//! draws the craft through the screen's authored `<Mode3D>` camera, so a craft the player has
//! turned (side-on, nose up) is longer across the screen than at rest and runs out of its
//! frame. [`refit`] puts it back with the same two moves HD's fit makes: the depth moves away
//! until the turned box fits the window, and the picture slides until the box is centred in it.
//! The window is the craft's own box at rest, so a craft at rest is drawn by the authored pose
//! untouched.

use oag_core::math::{Mat4, Vec3};
use oag_display::space::Space;
use oag_mesh::mesh::Model;

/// The model-space box of a craft's vertices.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    low: Vec3,
    high: Vec3,
}

impl Bounds {
    /// The box of `model`'s vertices, `None` for a model with none.
    #[must_use]
    pub fn of(model: &Model) -> Option<Self> {
        let mut points = model.vertices.iter().map(|v| Vec3::from_array(v.position));
        let first = points.next()?;
        let (low, high) = points.fold((first, first), |(low, high), p| (low.min(p), high.max(p)));
        Some(Self { low, high })
    }

    fn corners(&self) -> impl Iterator<Item = Vec3> + '_ {
        (0..8).map(|corner| {
            Vec3::new(
                if corner & 1 == 0 {
                    self.low.x
                } else {
                    self.high.x
                },
                if corner & 2 == 0 {
                    self.low.y
                } else {
                    self.high.y
                },
                if corner & 4 == 0 {
                    self.low.z
                } else {
                    self.high.z
                },
            )
        })
    }
}

/// How far a box reaches on the screen, in normalised device coordinates: its low and high
/// corners. `None` where a corner is not in front of the lens.
fn extents(bounds: &Bounds, view_projection: Mat4, model: Mat4) -> Option<([f32; 2], [f32; 2])> {
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for corner in bounds.corners() {
        let clip = view_projection * model * corner.extend(1.0);
        if clip.w <= 1.0e-4 {
            return None;
        }
        let at = [clip.x / clip.w, clip.y / clip.w];
        for axis in 0..2 {
            low[axis] = low[axis].min(at[axis]);
            high[axis] = high[axis].max(at[axis]);
        }
    }
    Some((low, high))
}

/// The slack a box may overhang its window by, the float noise of a craft at rest.
const SLACK: f32 = 1.0e-4;

/// The matrices of `rest`'s craft turned by `turn` radians about X and Y (added to its authored
/// rotation) and kept in the frame it has at rest. `None` where the authored camera is unusable
/// ([`oag_raceplay::ship_select::show::mode3d_view_projection`]).
#[must_use]
pub fn refit(
    bounds: &Bounds,
    rest: &oag_ui::screen::Model,
    space: Space,
    turn: [f32; 2],
) -> Option<(Mat4, Mat4)> {
    let (rest_vp, rest_model) =
        oag_raceplay::ship_select::show::mode3d_view_projection(rest, space)?;
    let (window_low, window_high) = extents(bounds, rest_vp, rest_model)?;
    let size = [
        window_high[0] - window_low[0],
        window_high[1] - window_low[1],
    ];
    let centre = [
        0.5 * (window_low[0] + window_high[0]),
        0.5 * (window_low[1] + window_high[1]),
    ];
    let turned_at = |back: f32| {
        let mut turned = rest.clone();
        turned.rotation[0] += turn[0];
        turned.rotation[1] += turn[1];
        turned.position[2] -= back;
        oag_raceplay::ship_select::show::mode3d_view_projection(&turned, space)
    };
    let fits = |back: f32| -> Option<bool> {
        let (vp, model) = turned_at(back)?;
        let (low, high) = extents(bounds, vp, model)?;
        Some((0..2).all(|axis| (high[axis] - low[axis]) <= size[axis] * (1.0 + SLACK) + SLACK))
    };
    // The depth that fits: none at rest, else the nearest by bisection between where the box
    // does not fit and a far one where it does.
    let back = if fits(0.0)? {
        0.0
    } else {
        let mut far = 1.0_f32.max(rest.position[2].abs());
        while !fits(far).unwrap_or(false) && far < 4096.0 {
            far *= 2.0;
        }
        let mut near = 0.0_f32;
        for _ in 0..40 {
            let mid = 0.5 * (near + far);
            if fits(mid).unwrap_or(false) {
                far = mid;
            } else {
                near = mid;
            }
        }
        far
    };
    let (vp, model) = turned_at(back)?;
    let (low, high) = extents(bounds, vp, model)?;
    let slide = [
        centre[0] - 0.5 * (low[0] + high[0]),
        centre[1] - 0.5 * (low[1] + high[1]),
    ];
    Some((
        Mat4::from_translation(Vec3::new(slide[0], slide[1], 0.0)) * vp,
        model,
    ))
}

#[cfg(test)]
mod tests;
