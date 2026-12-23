//! The campaign map's lattice on a window of another shape than its grid.

use super::campaign_wave::on_the_map;
use super::*;

/// The window sizes: the grid's own shape, 16:9, wider, 32:9 and narrower.
const WINDOWS: [(f32, f32); 6] = [
    (960.0, 544.0),
    (1280.0, 720.0),
    (1720.0, 720.0),
    (2560.0, 720.0),
    (3840.0, 1080.0),
    (1024.0, 768.0),
];

#[test]
fn the_lattice_covers_the_whole_window_at_any_scroll() {
    let (mut frontend, _) = on_the_map();
    let Space {
        size,
        display_aspect,
    } = frontend.space();
    let mut uncovered = Vec::new();
    for window in WINDOWS {
        frontend.set_window((0.0, 0.0, window.0, window.1));
        // The grid fitted into the window at its display shape, and what the
        // window shows past it, worked out apart from the code under test.
        let wider = window.0 / window.1 / display_aspect;
        let half = (
            size.0 * 0.5 * wider.max(1.0),
            size.1 * 0.5 * (1.0 / wider).max(1.0),
        );
        for step in 0..40 {
            let at = step as f32;
            frontend.campaign.scroll[0].set(at * 137.0 - 2000.0);
            frontend.campaign.scroll[1].set(at * 61.0 - 900.0);
            let mut out = Vec::new();
            frontend.draw_map_lattice(&mut out);
            let rects: Vec<[f32; 4]> = out
                .iter()
                .filter_map(|draw| match draw {
                    Draw::Sprite { rect, .. } => Some(*rect),
                    _ => None,
                })
                .collect();
            let missed = (0..=64).any(|i| {
                (0..=48).any(|j| {
                    let point = (
                        size.0 * 0.5 + (i as f32 / 32.0 - 1.0) * (half.0 - 0.5),
                        size.1 * 0.5 + (j as f32 / 24.0 - 1.0) * (half.1 - 0.5),
                    );
                    !rects.iter().any(|&[x, y, w, h]| {
                        (x..=x + w).contains(&point.0) && (y..=y + h).contains(&point.1)
                    })
                })
            });
            if missed {
                uncovered.push((window, step));
            }
        }
    }
    assert!(uncovered.is_empty(), "bare canvas at {uncovered:?}");
}
