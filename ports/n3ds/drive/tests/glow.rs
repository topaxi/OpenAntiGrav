//! The HUD glow's mesh against the blur's own arithmetic.

use n3ds_drive::glow::{Lit, Mesh, spread};

#[path = "common/plain_glow.rs"]
#[allow(dead_code)]
mod plain_glow;

const GRID: (f32, f32) = (480.0, 272.0);

/// The colour at the mesh's node nearest `at`.
fn near(mesh: &Mesh, at: [f32; 2]) -> [u8; 3] {
    let nearest = |lines: &[f32], at: f32| {
        (0..lines.len())
            .min_by(|&a, &b| (lines[a] - at).abs().total_cmp(&(lines[b] - at).abs()))
            .expect("a line")
    };
    let rows: Vec<f32> = mesh.rows().map(|(&y, _)| y).collect();
    let (_, colors) = mesh.rows().nth(nearest(&rows, at[1])).expect("a row");
    let [r, g, b, _] = colors[nearest(&mesh.columns, at[0])];
    [r, g, b]
}

#[test]
fn a_bright_bar_saturates_and_a_dim_one_keeps_the_blurs_gain() {
    let bar = |level: f32| {
        spread(
            &[Lit {
                rect: [200.0, 200.0, 100.0, 40.0],
                color: [level; 3],
            }],
            GRID,
        )
    };
    assert_eq!(near(&bar(200.0), [251.0, 221.0]), [175; 3]);
    // 40 in, each pass keeps the sum of its bytes, the composite 175/255 of it.
    let pass = |v: u32| {
        [20u32, 30, 40, 50, 64, 64, 64, 50, 40, 30, 20]
            .iter()
            .map(|w| (v * (w + 1)) >> 8)
            .sum::<u32>()
    };
    let expected = (pass(pass(40)).min(255) * 175 / 255) as u8;
    assert_eq!(near(&bar(40.0), [251.0, 221.0]), [expected; 3]);
    // Nothing past the outermost tap.
    assert!(
        corners(&bar(200.0))
            .iter()
            .all(|c| c.at[0] > 185.0 && c.at[0] < 315.0)
    );
}

/// The mesh's triangles as [`plain_glow::spread`] lists them.
fn corners(mesh: &Mesh) -> Vec<plain_glow::Corner> {
    let rows: Vec<_> = mesh.rows().collect();
    let node = |row: usize, column: usize| {
        let (&y, colors) = rows[row];
        let [r, g, b, _] = colors[column];
        plain_glow::Corner {
            at: [mesh.columns[column], y],
            color: [r, g, b],
        }
    };
    let mut out = Vec::new();
    for row in 1..rows.len() {
        for column in 1..mesh.columns.len() {
            let [a, b, c, d] = [
                node(row - 1, column - 1),
                node(row - 1, column),
                node(row, column),
                node(row, column - 1),
            ];
            if [a, b, c, d].iter().any(|c| c.color != [0; 3]) {
                out.extend([a, b, c, a, c, d]);
            }
        }
    }
    out
}

#[test]
fn any_bars_glow_as_they_do_texel_by_texel() {
    let mut state = 1_u32;
    let mut random = |below: u32| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) % below
    };
    for round in 0..400 {
        let places: Vec<([f32; 4], [f32; 3])> = (0..1 + random(10))
            .map(|_| {
                // Half units and thirds, bars thinner than a texel and overlapping ones.
                let mut side = |from: u32, to: u32| (from + random(to)) as f32;
                let rect = [
                    side(0, 900) / 2.0,
                    side(0, 500) / 3.0,
                    side(1, 300) / 2.0,
                    side(1, 90) / 3.0,
                ];
                (rect, [side(0, 256), side(0, 256), side(0, 2560) / 10.0])
            })
            .collect();
        let ours: Vec<Lit> = places
            .iter()
            .map(|&(rect, color)| Lit { rect, color })
            .collect();
        let plain: Vec<_> = places
            .iter()
            .map(|&(rect, color)| plain_glow::Lit { rect, color })
            .collect();
        assert_eq!(
            corners(&spread(&ours, GRID)),
            plain_glow::spread(&plain, GRID),
            "round {round}: {ours:?}"
        );
    }
}

#[test]
fn nothing_stamped_draws_nothing() {
    assert!(spread(&[], GRID).columns.is_empty());
}
