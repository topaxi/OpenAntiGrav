//! A document parsed and drawn: what [`super::VectorIcon`] does, on `resvg` alone, so that a
//! build script can draw the same pixels ahead of time for a program that links no parser
//! (`oag-ui-screens`' `build.rs`).

use resvg::{tiny_skia, usvg};

/// `bytes` as a tree that reads no file.
///
/// # Errors
///
/// The parser's own message, when the document is not a usable SVG.
pub fn tree(bytes: &[u8]) -> Result<usvg::Tree, String> {
    let tree = usvg::Tree::from_data(bytes, &usvg::Options::default(), &no_images())
        .map_err(|e| e.to_string())?;
    let size = tree.size();
    if !(size.width() > 0.0 && size.height() > 0.0) {
        return Err("the drawing has no size".into());
    }
    Ok(tree)
}

/// `tree` at exactly `width` by `height` pixels: RGBA8, straight alpha, laid on the whole
/// pixel grid.
#[must_use]
pub fn raster(tree: &usvg::Tree, width: u32, height: u32) -> Option<Vec<u8>> {
    let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
    let size = tree.size();
    let transform = tiny_skia::Transform::from_scale(
        width as f32 / size.width(),
        height as f32 / size.height(),
    );
    resvg::render(tree, transform, &mut pixmap.as_mut());
    Some(
        pixmap
            .pixels()
            .iter()
            .flat_map(|p| {
                let c = p.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect(),
    )
}

/// Resolvers that load no `<image>`. The library's own open any path the document names, and a
/// mod's drawing must not choose which of the player's files are read.
fn no_images() -> usvg::Resolvers<'static> {
    usvg::Resolvers {
        image_href: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _, _| None),
            resolve_string: Box::new(|_, _, _| None),
        },
    }
}
