//! The HUD and the front end drawn inside their title's `Safe Area Setting`.
//!
//! HD's Game Options carry `Screen Size` (`Safe Area Setting`, a slider in percent) and the
//! original draws its front-end widgets at `value / 100` about the middle of the screen: on
//! the comparison save (value 96) the Ship Select, Track Select and Campaign Select pages
//! span x 192..1728 where an unscaled 1920 layout spans 160..1760. The picture behind the
//! widgets (the Fury backdrop, the scene backdrop, a movie, a full-screen clear) is not
//! inset. See `docs/formats/hd-frontend.md`, "The front end is drawn inside the safe area".

use crate::{Frame, Placement, Readout, place};
use oag_display::space::Space;
use oag_ui::frontend::{Draw, Video};
use std::borrow::Cow;

/// The placement that draws a `space`-sized grid at `scale` about its centre, or `None` at
/// full size.
#[must_use]
pub fn placement(space: Space, scale: f32) -> Option<Placement> {
    ((scale - 1.0).abs() >= f32::EPSILON).then_some(Placement {
        scale,
        offset: [
            (1.0 - scale) * space.size.0 * 0.5,
            (1.0 - scale) * space.size.1 * 0.5,
        ],
        clip: [-1.0e9, -1.0e9, 2.0e9, 2.0e9],
    })
}

/// `draw` inset by `at`, or `None` when it stays as it was because it is a picture rather
/// than a widget: a video or a backdrop, and a fill that covers the whole `space` (the page's
/// clear colour). The fly-by's clip is a widget, a picture in a panel, and moves with it.
#[must_use]
pub fn inset(draw: &Draw, at: &Placement, space: Space) -> Option<Draw> {
    if let Draw::Video {
        rect,
        frame,
        position,
        source: source @ Video::FlyBy,
    } = draw
    {
        return Some(Draw::Video {
            rect: [
                rect[0] * at.scale + at.offset[0],
                rect[1] * at.scale + at.offset[1],
                rect[2] * at.scale,
                rect[3] * at.scale,
            ],
            frame: *frame,
            position: *position,
            source: *source,
        });
    }
    let whole = match draw {
        Draw::Video { .. } | Draw::FuryBackdrop(_) | Draw::SceneBackdrop(_) => true,
        Draw::Fill { rect, .. } => {
            rect[0] <= 0.0
                && rect[1] <= 0.0
                && rect[0] + rect[2] >= space.size.0
                && rect[1] + rect[3] >= space.size.1
        }
        _ => false,
    };
    if whole {
        return None;
    }
    // The clip is the whole plane, so `place` only returns `None` for the three pictures
    // handled above.
    place(draw, at)
}

/// A point of the screen's grid moved back out of the inset, so a pointer lands on the
/// widget drawn under it.
#[must_use]
pub fn uninset(point: (f32, f32), scale: f32, space: Space) -> (f32, f32) {
    let centre = (space.size.0 * 0.5, space.size.1 * 0.5);
    (
        (point.0 - centre.0) / scale + centre.0,
        (point.1 - centre.1) / scale + centre.1,
    )
}

/// A point of the screen's grid as it is drawn inside the inset: [`uninset`] run the other way.
#[must_use]
pub fn inset_point(point: (f32, f32), scale: f32, space: Space) -> (f32, f32) {
    let centre = (space.size.0 * 0.5, space.size.1 * 0.5);
    (
        (point.0 - centre.0) * scale + centre.0,
        (point.1 - centre.1) * scale + centre.1,
    )
}

/// `readout` with what the HUD draws on a craft moved so that the frame's own transforms put it
/// back on the craft: the reticle, the name tags, the look-back markers and the score popups.
/// Those are projected from the world into the screen's grid, so the safe area (`scale`,
/// [`safe_area_frame`]) and the `Dynamic HUD` warp (`bend`, its amplitude; `None` flat) must not
/// move them. `bend` carries the amplitude and how far the screen reaches beyond the grid.
/// Their size still follows the safe area. Call it on a whole-screen readout ahead of
/// the list; a split screen's views take no safe area. The reticle is drawn flat over a bent HUD,
/// so it takes the inset alone. Borrowed back when there is nothing to move.
#[must_use]
pub fn anchor_to_craft(
    readout: &Readout,
    scale: f32,
    space: Space,
    bend: Option<(f32, [f32; 2])>,
) -> Cow<'_, Readout> {
    let inset = (scale - 1.0).abs() >= f32::EPSILON;
    let sighted = inset && readout.sight.is_some_and(|sight| sight.visible());
    let marked = (inset || bend.is_some())
        && (!readout.player_tags.is_empty()
            || !readout.rear_markers.is_empty()
            || readout.score_popups.iter().any(Option::is_some));
    if !sighted && !marked {
        return Cow::Borrowed(readout);
    }
    let anchor = |at: [f32; 2]| {
        let [x, mut y] = at;
        if let Some((amplitude, [mx, my])) = bend {
            let screen = (space.size.0 + 2.0 * mx, space.size.1 + 2.0 * my);
            y = crate::concave::unbend_y(x + mx, y + my, screen, amplitude) - my;
        }
        let (x, y) = uninset((x, y), scale, space);
        [x, y]
    };
    let mut out = readout.clone();
    if let Some(sight) = out.sight.filter(|_| sighted) {
        let [cx, cy] = sight.centre();
        let (x, y) = uninset((cx, cy), scale, space);
        out.sight = Some(sight.shifted([x - cx, y - cy]));
    }
    if marked {
        for tag in &mut out.player_tags {
            tag.screen = anchor(tag.screen);
        }
        for marker in &mut out.rear_markers {
            marker.screen = anchor(marker.screen);
        }
        for popup in out.score_popups.iter_mut().flatten() {
            [popup.x, popup.y] = anchor([popup.x, popup.y]);
        }
    }
    Cow::Owned(out)
}

/// `frame` drawn at `scale` about the centre of a `size` grid: the whole HUD moves in toward the
/// middle of the screen, as a title's `Safe Area Setting` does ([`oag_title::hud::SafeArea`]).
/// A scale of `1.0` returns the frame as it was.
#[must_use]
pub fn safe_area_frame(frame: Frame, scale: f32, size: (f32, f32)) -> Frame {
    if (scale - 1.0).abs() < f32::EPSILON || frame.is_empty() {
        return frame;
    }
    let placement = Placement {
        scale,
        offset: [(1.0 - scale) * size.0 * 0.5, (1.0 - scale) * size.1 * 0.5],
        clip: [-1.0e9, -1.0e9, 2.0e9, 2.0e9],
    };
    frame.into_placed(&placement)
}

/// `list` with every widget moved in by `scale` ([`inset`]), for a host that draws a page's list
/// itself. Borrowed back as it was at `1.0`.
///
/// Such a host plays no movie, so a full-screen sprite is its backdrop picture and stays where
/// it is; on the desktop the movie drawn over it does that.
#[must_use]
pub fn inset_list(list: &[Draw], scale: f32, space: Space) -> std::borrow::Cow<'_, [Draw]> {
    let backdrop = |draw: &Draw| {
        matches!(draw, Draw::Sprite { rect, .. }
            if rect[0] <= 0.0
                && rect[1] <= 0.0
                && rect[0] + rect[2] >= space.size.0
                && rect[1] + rect[3] >= space.size.1)
    };
    match placement(space, scale) {
        Some(at) => list
            .iter()
            .map(|draw| {
                let moved = (!backdrop(draw)).then(|| inset(draw, &at, space));
                moved.flatten().unwrap_or_else(|| draw.clone())
            })
            .collect(),
        None => list.into(),
    }
}

#[cfg(test)]
mod tests;
