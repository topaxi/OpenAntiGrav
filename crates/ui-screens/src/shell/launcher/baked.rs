//! The launcher's vector art as pixels: drawn from the document, or with the `baked-icons`
//! feature, for a program that links no SVG parser, looked up among the icons `build.rs` drew
//! from the same documents. The art is white, so only its coverage is kept, in runs.

#[cfg(any(feature = "baked-icons", test))]
include!(concat!(env!("OUT_DIR"), "/launcher_icons.rs"));

/// `svg`, the drawing named `key` in the sheet, at `width` by `height` pixels: RGBA8 with
/// straight alpha. Nothing, and a warning, when it will not draw or was not baked at that size.
pub fn draw(key: &str, svg: &str, width: u32, height: u32) -> Option<Vec<u8>> {
    #[cfg(not(feature = "baked-icons"))]
    let drawn = oag_hud::svg::VectorIcon::parse(key.to_string(), svg.as_bytes())
        .inspect_err(|e| log::warn!("launcher art {key}: {e}"))
        .ok()?
        .rasterise(width, height);
    #[cfg(feature = "baked-icons")]
    let drawn = {
        let _ = svg;
        rgba(key, width, height)
    };
    if drawn.is_none() {
        log::warn!("launcher art {key}: no drawing of {width}x{height}");
    }
    drawn
}

/// The baked drawing `key` at `width` by `height`.
#[cfg(any(feature = "baked-icons", test))]
fn rgba(key: &str, width: u32, height: u32) -> Option<Vec<u8>> {
    let (.., runs) = ICONS
        .iter()
        .find(|(name, w, h, _)| *name == key && (*w, *h) == (width, height))?;
    Some(
        runs.as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[length, alpha]| {
                let white = if alpha > 0 { 255 } else { 0 };
                std::iter::repeat_n([white, white, white, alpha], usize::from(length))
            })
            .flatten()
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::super::{cards, icons, lettering};

    #[test]
    fn a_baked_drawing_is_what_the_parser_draws() {
        let face = lettering::parse(lettering::TEXT);
        for pixels in icons::BAKED {
            let side = icons::disc_side(pixels);
            let disc = (
                cards::DISC_KEY.to_string(),
                side,
                side,
                icons::DISC_SVG.to_string(),
            );
            let primitives = icons::primitives(pixels)
                .into_iter()
                .map(|(key, side, svg)| (key, side, side, svg));
            let letters = lettering::letters(&face, pixels);
            assert!(!letters.is_empty());
            for (key, width, height, svg) in primitives.chain(letters).chain([disc]) {
                let mut drawn = oag_hud::svg::VectorIcon::parse(key.clone(), svg.as_bytes())
                    .expect("parses")
                    .rasterise(width, height)
                    .expect("a size");
                let mut baked = super::rgba(&key, width, height).expect(&key);
                // The route look sets white under its clear texels; the disc is drawn as is.
                for texels in [&mut drawn, &mut baked] {
                    for texel in texels.as_chunks_mut::<4>().0 {
                        if texel[3] == 0 {
                            texel[..3].fill(0);
                        }
                    }
                }
                assert!(baked == drawn, "{key} at {width}x{height}");
            }
        }
    }
}
