//! What the menus put at depth in stereo 3D (`docs/rendering/stereo.md`, "The menu movie").

use oag_raceplay::stereo::Side;
use oag_ui::frontend::Draw;

use super::MenuStage;

impl MenuStage {
    /// Whether something the menus draw this frame is at a depth: the movie behind them, or
    /// a page change under `page_depth`.
    pub(crate) fn draws_at_depth(&self, page_depth: Option<f32>) -> bool {
        let movie = self
            .backdrop
            .as_ref()
            .is_some_and(|backdrop| backdrop.depth.is_some());
        movie || page_depth.is_some() && (self.change.is_some() || self.change_tail.is_some())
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
    let shift = eye_shift(apart, side);
    [
        rect[0] - 0.5 * (width - rect[2]) + shift,
        rect[1] - 0.5 * (height - rect[3]),
        width,
        height,
    ]
}

/// Moves a page half that is at `scale` through a change to its depth for this eye. At rest,
/// scale one, it stays where it is.
pub(super) fn page_in_depth(
    body: &mut [Draw],
    scale: f32,
    width: f32,
    depth: Option<f32>,
    eye: Option<(Side, f32)>,
) {
    let (Some(depth), Some((side, share))) = (depth, eye) else {
        return;
    };
    let shift = eye_shift(depth * (1.0 - scale) * share * width, side);
    if shift != 0.0 {
        body.iter_mut().for_each(|draw| draw.shift_x(shift));
    }
}

/// One eye's half of `apart`, what is drawn that far apart and behind the screen: the left
/// eye's goes left.
fn eye_shift(apart: f32, side: Side) -> f32 {
    match side {
        Side::Left => -0.5 * apart,
        Side::Right => 0.5 * apart,
    }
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

    /// Where `eye` draws something of a page half at `scale`.
    fn x_at(scale: f32, eye: Option<(Side, f32)>) -> f32 {
        let mut body = [Draw::Fill {
            rect: [100.0, 50.0, 10.0, 10.0],
            color: [1.0; 4],
        }];
        page_in_depth(&mut body, scale, 480.0, Some(0.03), eye);
        match body[0] {
            Draw::Fill { rect, .. } => rect[0],
            _ => unreachable!(),
        }
    }

    #[test]
    fn a_page_comes_forward_as_it_grows_and_arrives_from_behind() {
        let apart =
            |scale| x_at(scale, Some((Side::Right, 1.0))) - x_at(scale, Some((Side::Left, 1.0)));
        // Half way through a change: the page left at 1.25, the one arriving at 0.85.
        assert!(
            (apart(1.25) + 0.03 * 0.25 * 480.0).abs() < 1e-4,
            "{}",
            apart(1.25)
        );
        assert!(
            (apart(0.85) - 0.03 * 0.15 * 480.0).abs() < 1e-4,
            "{}",
            apart(0.85)
        );
        assert_eq!(apart(1.0), 0.0);
        assert_eq!(x_at(0.85, None), 100.0);
        assert_eq!(x_at(0.85, Some((Side::Left, 0.0))), 100.0);
    }
}
