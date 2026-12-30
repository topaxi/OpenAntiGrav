//! A bare quad's pieces, sampled off the profile's sprite, against the profile itself.

use super::*;
use crate::psys::quad::quad;
use crate::psys::sprite::Sheet;

const SIDE: u32 = 64;

type Corner = ([f32; 3], [f32; 2]);

/// The sprite's colour and alpha at `uv` of the sheet, filtered as a GPU filters it.
fn sampled(sheet: &Sheet, uv: [f32; 2]) -> [f32; 2] {
    let pixels = sheet.pixels().expect("placed");
    let [x, y] = uv.map(|c| c * SIDE as f32 - 0.5);
    let texel = |x: f32, y: f32, channel: usize| {
        f32::from(pixels[(y as usize * SIDE as usize + x as usize) * 4 + channel]) / 255.0
    };
    [0, 3].map(|channel| {
        let row = |y: f32| {
            let (a, b) = (
                texel(x.floor(), y, channel),
                texel(x.floor() + 1.0, y, channel),
            );
            a + (b - a) * x.fract()
        };
        row(y.floor()) + (row(y.floor() + 1.0) - row(y.floor())) * y.fract()
    })
}

/// The texture coordinate the laid triangles have at `p`, `None` outside them.
fn coordinate(laid: &[Corner], p: [f32; 2]) -> Option<[f32; 2]> {
    laid.as_chunks::<3>().0.iter().find_map(|t| {
        let [a, b, c] = [0, 1, 2].map(|i| [t[i].0[0], t[i].0[1]]);
        let area = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
            (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        };
        let whole = area(a, b, c);
        if whole.abs() < 1e-6 {
            return None;
        }
        let w = [area(p, b, c), area(a, p, c), area(a, b, p)].map(|part| part / whole);
        w.iter()
            .all(|&w| w >= -1e-4)
            .then(|| [0, 1].map(|axis| (0..3).map(|i| w[i] * t[i].1[axis]).sum()))
    })
}

#[test]
fn a_bare_quad_is_laid_as_the_profile_the_desktop_shades_it_with() {
    let mut sheet = Sheet::sized(SIDE);
    // Something beside it, which must not show.
    sheet.place(&Sprite {
        width: 8,
        height: 8,
        rgba: vec![255; 8 * 8 * 4].into(),
        chain: None,
    });
    let cell = texel_middles(sheet.place(&sprite()).expect("fits"), SIDE);
    for cap in [0.5, 0.3, 0.05] {
        let bare = quad(Vec3::ZERO, Vec3::X, Vec3::Y, cap, [1.0; 3], 1.0);
        for kept in [Kept::Both, Kept::First, Kept::Second] {
            let mut laid: Vec<Corner> = Vec::new();
            let parts = bare.lay(kept, Some(cell), &mut laid, |at, uv| (at.to_array(), uv));
            assert_eq!(laid.len(), usize::from(parts) * 6);
            for (x, y) in (1..40).flat_map(|x| (1..40).map(move |y| (x, y))) {
                let [u, v] = [x, y].map(|c| c as f32 / 40.0);
                let at = [u * 2.0 - 1.0, 1.0 - v * 2.0];
                // The first triangle is the half towards corner 0.
                let side = at[0] + at[1];
                let drawn = match kept {
                    Kept::Both => true,
                    Kept::First => side < -1e-3,
                    Kept::Second => side > 1e-3,
                };
                let uv = coordinate(&laid, at);
                if !drawn {
                    assert!(uv.is_none() || side.abs() <= 1e-3, "{kept:?} {at:?}");
                    continue;
                }
                let got = sampled(&sheet, uv.expect("covered"));
                let want = shaded([u, v], cap);
                for (got, want) in got.iter().zip(want) {
                    assert!(
                        (got - want).abs() < 0.05,
                        "cap {cap}, {kept:?}, {u} {v}: {got} for {want}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_bare_quad_without_the_sprite_is_not_laid() {
    let bare = quad(Vec3::ZERO, Vec3::X, Vec3::Y, 0.2, [1.0; 3], 1.0);
    let mut laid: Vec<Corner> = Vec::new();
    let parts = bare.lay(Kept::Both, None, &mut laid, |at, uv| (at.to_array(), uv));
    assert_eq!((parts, laid.len()), (0, 0));
}
