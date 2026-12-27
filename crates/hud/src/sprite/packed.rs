//! A sheet of many small pictures side by side, for a console that holds it whole.
//!
//! The pictures stand in shelves: all of a shelf begin on the same row, and no shelf shares a
//! row with another, so a sheet can be cut into bands between them. Each is drawn inside a ring
//! one texel wide that holds what the sampler reads round it in [`Sheet::build_with`]'s single
//! column, so a picture is filtered at its edges as it is there.

use super::{DecodedImage, MAX_SIDE, Placed, Sheet};

/// The widest a sheet is packed to when no picture is wider: the widest texture a PSP reads.
const PACKED_WIDTH: u32 = 512;

impl Sheet {
    /// [`Self::build_with`] for decoded pictures, side by side instead of in one column, its
    /// width a multiple of four and, where the pictures allow it, no taller than a texture may
    /// be.
    #[must_use]
    pub fn build_packed(images: Vec<DecodedImage>, report: &mut Vec<String>) -> Self {
        let images: Vec<DecodedImage> = images
            .into_iter()
            .filter(|image| {
                let fits = image.width <= u32::from(u16::MAX)
                    && image.height <= u32::from(u16::MAX)
                    && image.rgba.len() == image.width as usize * image.height as usize * 4;
                if !fits {
                    report.push(format!(
                        "image {}: {}x{} does not match the pixels handed over",
                        image.src, image.width, image.height
                    ));
                }
                fits
            })
            .collect();
        if images.is_empty() {
            return Self::default();
        }
        let sizes: Vec<(u32, u32)> = images.iter().map(|i| (i.width, i.height)).collect();
        let mut order: Vec<usize> = (0..sizes.len()).collect();
        order.sort_by(|&a, &b| sizes[b].1.cmp(&sizes[a].1));
        let (width, height, at) = arrange(&sizes, &order);

        let widest = sizes.iter().map(|&(w, _)| w).max().unwrap_or(0);
        let row = width as usize * 4;
        // A console rounds the rows up to its own blocks: room for that, so nothing moves.
        let mut rgba = Vec::with_capacity(height.next_multiple_of(16) as usize * row);
        rgba.resize(height as usize * row, 0);
        let mut placed = Vec::with_capacity(images.len());
        for (index, (image, (x, y))) in images.into_iter().zip(at).enumerate() {
            let DecodedImage {
                src,
                width: w,
                height: h,
                rgba: pixels,
                quad_extent,
                quad_centre,
                blend,
            } = image;
            copy_ringed(
                &mut rgba,
                row,
                (x, y),
                &pixels,
                (w, h),
                index == 0,
                w == widest,
            );
            report.push(format!("image {src}: {w}x{h}"));
            placed.push((
                src,
                Placed {
                    x,
                    y,
                    width: w,
                    height: h,
                    quad_extent,
                    quad_centre,
                    blend,
                    scale: [1.0, 1.0],
                },
            ));
        }
        Self {
            width,
            height,
            rgba,
            placed,
            density: Vec::new(),
        }
    }
}

/// The sheet's width and height and where each picture's own top left goes, laid in `order`:
/// the width that takes the least room.
fn arrange(sizes: &[(u32, u32)], order: &[usize]) -> (u32, u32, Vec<(u32, u32)>) {
    let narrowest = sizes
        .iter()
        .map(|&(w, _)| w + 2)
        .max()
        .unwrap_or(2)
        .next_multiple_of(4);
    let mut width = narrowest;
    let mut height = shelves(sizes, order, width).0;
    for wider in (narrowest..=PACKED_WIDTH).step_by(4) {
        let tall = shelves(sizes, order, wider).0;
        if u64::from(tall) * u64::from(wider) < u64::from(height) * u64::from(width) {
            (width, height) = (wider, tall);
        }
    }
    while height > MAX_SIDE && width < MAX_SIDE {
        width = (width + narrowest).min(MAX_SIDE);
        height = shelves(sizes, order, width).0;
    }
    (width, height, shelves(sizes, order, width).1)
}

/// Shelves of `width`, filled in `order`: the height they take and each picture's top left, in
/// the order of `sizes`.
fn shelves(sizes: &[(u32, u32)], order: &[usize], width: u32) -> (u32, Vec<(u32, u32)>) {
    let mut at = vec![(0, 0); sizes.len()];
    let (mut x, mut y, mut shelf) = (0, 0, 0);
    for &index in order {
        let (w, h) = sizes[index];
        let (w, h) = (w + 2, h + 2);
        if x > 0 && x + w > width {
            (x, y, shelf) = (0, y + shelf, 0);
        }
        at[index] = (x + 1, y + 1);
        x += w;
        shelf = shelf.max(h);
    }
    (y + shelf, at)
}

/// Writes a picture at `(x, y)` of a sheet `row` bytes wide, with its ring. A side of the ring
/// is the picture's own edge where one column would put the picture against the sheet's own edge
/// (`first` at the top, every picture at the left, a `widest` one at the right) and clear
/// elsewhere.
fn copy_ringed(
    sheet: &mut [u8],
    row: usize,
    (x, y): (u32, u32),
    pixels: &[u8],
    (w, h): (u32, u32),
    first: bool,
    widest: bool,
) {
    let (x, y, w, h) = (x as usize, y as usize, w as usize, h as usize);
    if w == 0 || h == 0 {
        return;
    }
    let line = w * 4;
    for down in 0..h {
        let from = &pixels[down * line..(down + 1) * line];
        let to = (y + down) * row + x * 4;
        sheet[to..to + line].copy_from_slice(from);
        sheet[to - 4..to].copy_from_slice(&from[..4]);
        if widest {
            sheet[to + line..to + line + 4].copy_from_slice(&from[line - 4..]);
        }
    }
    if first {
        let top = y * row + (x - 1) * 4;
        let width = if widest { w + 2 } else { w + 1 } * 4;
        sheet.copy_within(top..top + width, top - row);
    }
}

#[cfg(test)]
mod tests;
