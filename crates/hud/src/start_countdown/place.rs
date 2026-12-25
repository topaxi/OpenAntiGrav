//! Where a start countdown's `<Mode3D>` widget stands on the screen, and the
//! matrix its pass projects with (`docs/rendering/start-gantry.md`, "The start
//! countdown on the original").

use oag_core::math::{Mat4, Vec3, camera};
use oag_display::space::SCREEN;
use oag_title::hud::CountdownPass;

/// Where a countdown sits in a view of a split. **Chosen, not measured.**
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchor {
    /// Fraction of the way across the view the widget's centre is.
    pub across: f32,
    /// Fraction of the way down.
    pub down: f32,
}

/// Where the widget's origin lands, as fractions of the screen.
///
/// An orthographic block's `x`/`y` are literal HUD pixels. A countdown block
/// is not orthographic and authors `(0, 0)`, the optical axis of its pass,
/// which sits `OriginX` right and `OriginY` **up** from the screen's centre.
///
/// # Errors
///
/// A nonzero `x`/`y` outside the orthographic dialect is unread, so it is refused.
pub fn screen_centre(widget: &crate::Model) -> Result<[f32; 2], String> {
    let [x, y, _z] = widget.position;
    if widget.orthographic {
        return Ok([x / SCREEN.0, y / SCREEN.1]);
    }
    if x != 0.0 || y != 0.0 {
        return Err(format!(
            "countdown widget {:?} authors a nonzero position ({x}, {y}) outside the \
             orthographic <Mode3D> dialect",
            widget.name,
        ));
    }
    let [origin_x, origin_y] = widget.origin;
    Ok([0.5 + origin_x / SCREEN.0, 0.5 - origin_y / SCREEN.1])
}

/// The title's perspective at the HUD screen's aspect, moved so its axis lands
/// on `centre`, or on `anchor` in a `viewport` that is one view of a split.
#[must_use]
pub fn view_projection(
    centre: [f32; 2],
    pass: CountdownPass,
    anchor: Option<Anchor>,
    viewport: (f32, f32, f32, f32),
) -> Mat4 {
    let projection = camera::perspective(pass.fov_y, SCREEN.0 / SCREEN.1, pass.near, pass.far);
    let (across, down, size) = match anchor {
        None => (centre[0], centre[1], [1.0, 1.0]),
        // The screen is fitted into the view with one scale on both axes, so
        // a split's strip does not stretch the glyph. **Chosen.**
        Some(Anchor { across, down }) => {
            let unit = (viewport.2 / SCREEN.0).min(viewport.3 / SCREEN.1);
            (
                across,
                down,
                [unit * SCREEN.0 / viewport.2, unit * SCREEN.1 / viewport.3],
            )
        }
    };
    Mat4::from_translation(Vec3::new(2.0 * across - 1.0, 1.0 - 2.0 * down, 0.0))
        * Mat4::from_scale(Vec3::new(size[0], size[1], 1.0))
        * projection
}
