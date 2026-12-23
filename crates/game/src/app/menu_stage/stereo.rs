//! What the menus put at depth in stereo 3D (`docs/rendering/stereo.md`, "The menu movie").

use oag_raceplay::stereo::Side;

use super::MenuStage;

impl MenuStage {
    /// Whether the movie behind the menus lies at a depth.
    pub(crate) fn movie_in_depth(&self) -> bool {
        self.backdrop
            .as_ref()
            .is_some_and(|backdrop| backdrop.depth.is_some())
    }
}

/// Where one eye draws a movie that lies `depth` behind the screen (a share of its width at
/// 3D DEPTH 100): moved outwards from the other eye's, and enlarged by the whole offset about
/// its centre so that it still covers `rect`.
pub(super) fn movie_rect(rect: [f32; 4], depth: Option<f32>, eye: Option<(Side, f32)>) -> [f32; 4] {
    let (Some(depth), Some((side, share))) = (depth, eye) else {
        return rect;
    };
    let apart = depth * share * rect[2];
    if apart == 0.0 {
        return rect;
    }
    let grow = (rect[2] + apart) / rect[2];
    let (width, height) = (rect[2] * grow, rect[3] * grow);
    let shift = match side {
        Side::Left => -0.5 * apart,
        Side::Right => 0.5 * apart,
    };
    [
        rect[0] - 0.5 * (width - rect[2]) + shift,
        rect[1] - 0.5 * (height - rect[3]),
        width,
        height,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: [f32; 4] = [0.0, 0.0, 480.0, 272.0];

    #[test]
    fn each_eye_keeps_the_screen_covered_and_the_right_one_sits_further_right() {
        let [left, right] =
            [Side::Left, Side::Right].map(|side| movie_rect(SCREEN, Some(0.01), Some((side, 1.0))));
        assert!(
            (right[0] - left[0] - 4.8).abs() < 1e-4,
            "{left:?} {right:?}"
        );
        for [x, y, width, height] in [left, right] {
            assert!(x <= 1e-4 && x + width >= 480.0 - 1e-4, "{x} {width}");
            assert!(y <= 0.0 && y + height >= 272.0, "{y} {height}");
        }
    }

    #[test]
    fn a_flat_movie_and_no_depth_draw_the_mono_rectangle() {
        assert_eq!(movie_rect(SCREEN, None, Some((Side::Left, 1.0))), SCREEN);
        assert_eq!(movie_rect(SCREEN, Some(0.01), None), SCREEN);
        assert_eq!(
            movie_rect(SCREEN, Some(0.01), Some((Side::Right, 0.0))),
            SCREEN
        );
    }
}
