//! What a layout file's pictures are drawn as, and the screen as it stands once everything has
//! faded in, for a program that draws it once and then loads.

use oag_hud::loading_layout::{Draw as Kind, Element, Layout};
use oag_ui::frontend::Draw;

/// A picture in the sheet: where its texels are, and the size the disc's own picture has, which
/// is what an element that gives none draws it at.
#[derive(Debug, Clone, Copy)]
pub struct Art {
    /// `[x, y, w, h]` in sheet pixels.
    pub uv: [f32; 4],
    /// The disc's own width and height, `None` for art that has no size of its own.
    pub size: Option<[f32; 2]>,
}

/// The size in the layout's grid and the texels of an image `element` showing `art`: `None`
/// where neither the element nor the art says a size.
#[must_use]
pub fn placed(element: &Element, art: Art) -> Option<([f32; 2], [f32; 4])> {
    // Without a size it is the disc's picture at its own, however large the one a texture pack
    // put in the sheet.
    let size = if element.size == [0.0, 0.0] {
        art.size?
    } else {
        element.size
    };
    Some((size, cut(art.uv, element.uv)))
}

/// `[x, y, w, h]` of `uv` (a sheet rectangle in sheet pixels) cut to the element's
/// fractions `[u0, v0, u1, v1]`.
#[must_use]
pub fn cut(uv: [f32; 4], fractions: Option<[f32; 4]>) -> [f32; 4] {
    match fractions {
        None => uv,
        Some([u0, v0, u1, v1]) => [
            uv[0] + uv[2] * u0,
            uv[1] + uv[3] * v0,
            uv[2] * (u1 - u0),
            uv[3] * (v1 - v0),
        ],
    }
}

/// The sheet rectangle of a stretched sprite, drawn inside its texels: a texture drawn many
/// times its size is clamped at its own edge by the original, where this sheet's neighbours
/// (a gutter of transparent texels) would fade the end of a long rule. Half a texel in on an
/// axis it is stretched along; a sprite drawn 1:1 is left alone.
#[must_use]
pub fn clamped(uv: [f32; 4], drawn: [f32; 2]) -> [f32; 4] {
    let mut uv = uv;
    if drawn[0] > uv[2] * 1.5 && uv[2] > 1.0 {
        uv[0] += 0.5;
        uv[2] -= 1.0;
    }
    if drawn[1] > uv[3] * 1.5 && uv[3] > 1.0 {
        uv[1] += 0.5;
        uv[3] -= 1.0;
    }
    uv
}

/// The ground and the pictures of `layout` on its own grid, all faded in: no text, no bars and
/// nothing that moves. `art` finds a picture by the element's `asset`, `colour` a role by name;
/// an element whose picture is missing draws nothing.
#[must_use]
pub fn still(
    layout: &Layout,
    art: impl Fn(&str) -> Option<Art>,
    colour: impl Fn(Option<&str>) -> [f32; 4],
) -> Vec<Draw> {
    let [width, height] = layout.grid;
    let mut out = vec![Draw::Fill {
        rect: [0.0, 0.0, width, height],
        color: colour(layout.ground.as_deref().or(Some("ground"))),
    }];
    for element in &layout.elements {
        if element.draw != Kind::Image {
            continue;
        }
        let Some((size, uv)) = element
            .asset
            .as_deref()
            .and_then(&art)
            .and_then(|art| placed(element, art))
        else {
            continue;
        };
        let [x, y] = element.at;
        out.push(Draw::Sprite {
            rect: [x, y, size[0], size[1]],
            uv: clamped(uv, size),
            color: colour(element.colour.as_deref()),
        });
    }
    out
}
