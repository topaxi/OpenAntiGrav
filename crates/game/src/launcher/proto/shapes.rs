//! Flat vector shapes as [`Draw`] triangles: convex polygons, rounded rectangles, rings and arcs,
//! and pictures cut to a shape. **Edges are not antialiased** (the quad pipeline is single
//! sample); where an edge must be smooth, rasterise your own SVG in `artwork` instead.

use oag_hud::sprite::Placed;
use oag_ui::frontend::{Corner, Draw};

/// A convex polygon, points in order.
#[must_use]
pub fn polygon(points: &[[f32; 2]], color: [f32; 4]) -> Draw {
    let triangles = fan(points.len())
        .map(|[a, b, c]| [points[a], points[b], points[c]])
        .collect();
    Draw::SolidTriangles { triangles, color }
}

/// Points on a circle from `from` to `to` radians, clockwise on screen from the positive x axis.
#[must_use]
pub fn arc_points(centre: [f32; 2], radius: f32, from: f32, to: f32) -> Vec<[f32; 2]> {
    let steps = (radius * (to - from).abs()).ceil().clamp(4.0, 128.0) as usize;
    (0..=steps)
        .map(|i| {
            let angle = from + (to - from) * i as f32 / steps as f32;
            [
                centre[0] + radius * angle.cos(),
                centre[1] + radius * angle.sin(),
            ]
        })
        .collect()
}

/// A ring segment between `inner` and `outer`; `inner` 0 is a pie slice.
#[must_use]
pub fn arc(centre: [f32; 2], inner: f32, outer: f32, from: f32, to: f32, color: [f32; 4]) -> Draw {
    let out = arc_points(centre, outer, from, to);
    let steps = out.len() - 1;
    let at = |radius: f32, i: usize| {
        let angle = from + (to - from) * i as f32 / steps as f32;
        [
            centre[0] + radius * angle.cos(),
            centre[1] + radius * angle.sin(),
        ]
    };
    let triangles = (0..steps)
        .flat_map(|i| {
            [
                [out[i], out[i + 1], at(inner, i)],
                [out[i + 1], at(inner, i + 1), at(inner, i)],
            ]
        })
        .collect();
    Draw::SolidTriangles { triangles, color }
}

/// The outline of `rect` with corner radii `[top left, top right, bottom right, bottom left]`.
#[must_use]
pub fn rounded_points([x, y, w, h]: [f32; 4], radii: [f32; 4]) -> Vec<[f32; 2]> {
    use std::f32::consts::FRAC_PI_2;
    let [tl, tr, br, bl] = radii;
    let corners = [
        ([x + tl, y + tl], tl, 2.0),
        ([x + w - tr, y + tr], tr, 3.0),
        ([x + w - br, y + h - br], br, 0.0),
        ([x + bl, y + h - bl], bl, 1.0),
    ];
    corners
        .iter()
        .flat_map(|&(centre, radius, quarter)| {
            if radius <= 0.0 {
                vec![centre]
            } else {
                let from = quarter * FRAC_PI_2;
                arc_points(centre, radius, from, from + FRAC_PI_2)
            }
        })
        .collect()
}

/// The part of the sheet entry that fills `rect` without stretching (centre crop): the `uv` of a
/// [`Draw::Sprite`] drawn at `rect`.
#[must_use]
pub fn cover_uv(placed: Placed, rect: [f32; 4]) -> [f32; 4] {
    let (pw, ph) = (placed.width as f32, placed.height as f32);
    let aspect = rect[2] / rect[3];
    let (w, h) = if pw / ph > aspect {
        (ph * aspect, ph)
    } else {
        (pw, pw / aspect)
    };
    // Half a texel in from each side, so no sample reaches the sheet's gutter.
    [
        placed.x as f32 + (pw - w) / 2.0 + 0.5,
        placed.y as f32 + (ph - h) / 2.0 + 0.5,
        w - 1.0,
        h - 1.0,
    ]
}

/// A picture cut to a convex polygon, filling the box `frame` as [`cover_uv`] does, modulated by
/// `color`.
#[must_use]
pub fn clipped_picture(
    points: &[[f32; 2]],
    frame: [f32; 4],
    placed: Placed,
    color: [f32; 3],
) -> Draw {
    let [u, v, w, h] = cover_uv(placed, frame);
    let corner = |i: usize| {
        let [x, y] = points[i];
        Corner {
            at: [x, y],
            uv: [
                u + (x - frame[0]) / frame[2] * w,
                v + (y - frame[1]) / frame[3] * h,
            ],
            color,
        }
    };
    Draw::Triangles(
        fan(points.len())
            .map(|[a, b, c]| [corner(a), corner(b), corner(c)])
            .collect(),
    )
}

fn fan(count: usize) -> impl Iterator<Item = [usize; 3]> {
    (1..count.saturating_sub(1)).map(|i| [0, i, i + 1])
}
