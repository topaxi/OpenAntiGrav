//! What the glow-reach tests of the chains share: a picture with one bright spot, drawn whole or
//! squeezed into a packed eye's columns or rows, and how far the glow reaches from it in the
//! whole picture's pixels.

use crate::split_fixture;

/// Half the spot's side in the whole picture's pixels.
const SPOT: f32 = 8.0;

/// The share of the picture's columns and rows each way of drawing it has.
pub(crate) const PACKINGS: [(&str, (f32, f32)); 2] =
    [("side by side", (0.5, 1.0)), ("top and bottom", (1.0, 0.5))];

/// The target's size for `picture` drawn with `share` of its columns and rows.
pub(crate) fn drawn_size(picture: (u32, u32), share: (f32, f32)) -> (u32, u32) {
    (
        (picture.0 as f32 * share.0) as u32,
        (picture.1 as f32 * share.1) as u32,
    )
}

/// Writes a black scene with the spot at its middle, at `level`, into the half-float `texture`.
pub(crate) fn paint_spot(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    share: (f32, f32),
    level: f32,
) {
    let size = texture.size();
    let lit = |at: u32, side: u32, share: f32| {
        ((at as f32 + 0.5) - side as f32 / 2.0).abs() < SPOT * share
    };
    split_fixture::paint(queue, texture, |x, y| {
        let on = lit(x, size.width, share.0) && lit(y, size.height, share.1);
        if on { level } else { 0.0 }
    });
}

/// How far from the middle, in the whole picture's pixels, the glow round the spot falls to half
/// of what it is just outside it: `[across, down]`.
pub(crate) fn half_widths(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    frame: &wgpu::Texture,
    share: (f32, f32),
) -> [f32; 2] {
    let red: Vec<f32> = split_fixture::read_red(device, queue, frame)
        .into_iter()
        .map(f32::from)
        .collect();
    let size = frame.size();
    let (width, height) = (size.width as usize, size.height as usize);
    let black = red[0];
    let at = |x: usize, y: usize| red[y * width + x] - black;
    let along = |length: usize, share: f32, texel: &dyn Fn(usize) -> f32| {
        // Pixel centres past the middle, as distances in the whole picture.
        let samples: Vec<(f32, f32)> = (length / 2..length)
            .map(|i| (((i - length / 2) as f32 + 0.5) / share, texel(i)))
            .collect();
        let value = |distance: f32| {
            let next = samples.partition_point(|s| s.0 < distance);
            let (a, b) = (samples[next - 1], samples[next]);
            a.1 + (b.1 - a.1) * (distance - a.0) / (b.0 - a.0)
        };
        let start = SPOT + 4.0;
        let half = value(start) / 2.0;
        assert!(half > 2.0, "the spot has no glow to measure: {half}");
        let beyond = samples
            .iter()
            .position(|s| s.0 > start && s.1 <= half)
            .expect("the glow ends inside the picture");
        let (a, b) = (samples[beyond - 1], samples[beyond]);
        a.0 + (b.0 - a.0) * (a.1 - half) / (a.1 - b.1).max(1e-3)
    };
    [
        along(width, share.0, &|x| {
            (at(x, height / 2 - 1) + at(x, height / 2)) / 2.0
        }),
        along(height, share.1, &|y| {
            (at(width / 2 - 1, y) + at(width / 2, y)) / 2.0
        }),
    ]
}
