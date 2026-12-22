//! Drawing a picture laid out at one size into a target of another.
//!
//! A packed 3D output shows each eye in half the screen, so an eye's presentation target has half
//! the columns or rows, while the HUD and the menus are laid out for the whole screen
//! (`docs/rendering/stereo.md`, "Outputs"). Only the pixels change, so only the last step does:
//! a pass over that target sets its viewport and scissor through [`viewport`] and [`scissor`],
//! and everything before it goes on in the layout's own pixels.
//!
//! **Held for a span of one thread** ([`fitted`]), as [`crate::timing::stamp`]'s ring is: the
//! passes it reaches are recorded deep inside the screens. Outside a span both are the identity.

use std::cell::Cell;

/// A rectangle in pixels, `(x, y, width, height)`.
pub type Rect = (f32, f32, f32, f32);

/// How many of a target's pixels one pixel of the layout covers, across and down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    pub x: f32,
    pub y: f32,
}

impl Fit {
    /// The target is the layout's own size.
    pub const WHOLE: Self = Self { x: 1.0, y: 1.0 };

    /// Where a rectangle of the layout lands in the target.
    #[must_use]
    pub fn rect(self, (x, y, width, height): Rect) -> Rect {
        (x * self.x, y * self.y, width * self.x, height * self.y)
    }
}

thread_local! {
    static CURRENT: Cell<Fit> = const { Cell::new(Fit::WHOLE) };
}

/// Holds a fit until dropped, then the one before it.
#[derive(Debug)]
pub struct Fitted(Fit);

impl Drop for Fitted {
    fn drop(&mut self) {
        CURRENT.set(self.0);
    }
}

/// Fits what this thread records until the guard drops.
#[must_use = "the fit ends when the guard drops"]
pub fn fitted(fit: Fit) -> Fitted {
    Fitted(CURRENT.replace(fit))
}

/// Where a rectangle of the layout lands in the target being drawn into.
#[must_use]
pub fn viewport(rect: Rect) -> Rect {
    CURRENT.get().rect(rect)
}

/// The share of the layout's columns and rows the target has.
#[must_use]
pub fn share() -> (f32, f32) {
    let fit = CURRENT.get();
    (fit.x, fit.y)
}

/// The size of a target for a picture laid out in `width` by `height`, one pixel at least.
#[must_use]
pub fn size((width, height): (u32, u32)) -> (u32, u32) {
    let [_, _, width, height] = scissor([0, 0, width, height]);
    (width.max(1), height.max(1))
}

/// [`viewport`] for a scissor: whole pixels, each edge rounded, so rectangles that share an edge
/// still do.
#[must_use]
pub fn scissor([x, y, width, height]: [u32; 4]) -> [u32; 4] {
    let fit = CURRENT.get();
    let edges = |low: u32, length: u32, scale: f32| {
        let at = |edge: u32| (edge as f32 * scale).round() as u32;
        [at(low), at(low + length) - at(low)]
    };
    let [x, width] = edges(x, width, fit.x);
    let [y, height] = edges(y, height, fit.y);
    [x, y, width, height]
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF: Fit = Fit { x: 0.5, y: 1.0 };

    #[test]
    fn a_fit_holds_for_its_guard_alone() {
        let whole = (10.0, 20.0, 300.0, 40.0);
        assert_eq!(viewport(whole), whole);
        {
            let _half = fitted(HALF);
            assert_eq!(viewport(whole), (5.0, 20.0, 150.0, 40.0));
            {
                let _rows = fitted(Fit { x: 1.0, y: 0.5 });
                assert_eq!(viewport(whole), (10.0, 10.0, 300.0, 20.0));
            }
            assert_eq!(viewport(whole), (5.0, 20.0, 150.0, 40.0));
        }
        assert_eq!(viewport(whole), whole);
        assert_eq!(scissor([7, 8, 9, 10]), [7, 8, 9, 10]);
    }

    /// An odd screen's half is a pixel short, and a full-screen scissor must not reach past it.
    #[test]
    fn a_scissor_stays_in_the_target_and_shares_its_edges() {
        for width in [1919u32, 1920, 3839, 3840, 1366] {
            let half = width / 2;
            let _fit = fitted(Fit {
                x: half as f32 / width as f32,
                y: 1.0,
            });
            assert_eq!(scissor([0, 0, width, 100]), [0, 0, half, 100]);
            let [_, _, left, _] = scissor([0, 0, 333, 1]);
            let [right, _, rest, _] = scissor([333, 0, width - 333, 1]);
            assert_eq!((left, left + rest), (right, half));
        }
    }
}
