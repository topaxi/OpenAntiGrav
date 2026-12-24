//! The HUD glow's mesh against the blur's own arithmetic.

use n3ds_drive::glow::{Corner, Lit, spread};

/// The colour at the mesh's corner nearest `at`.
fn near(mesh: &[Corner], at: [f32; 2]) -> [u8; 3] {
    let far = |c: &Corner| (c.at[0] - at[0]).powi(2) + (c.at[1] - at[1]).powi(2);
    mesh.iter()
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .map_or([0; 3], |c| c.color)
}

#[test]
fn a_bright_bar_saturates_and_a_dim_one_keeps_the_blurs_gain() {
    let bar = |level: f32| {
        spread(
            &[Lit {
                rect: [200.0, 200.0, 100.0, 40.0],
                color: [level; 3],
            }],
            (480.0, 272.0),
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
        bar(200.0)
            .iter()
            .all(|c| c.at[0] > 185.0 && c.at[0] < 315.0)
    );
}

#[test]
fn nothing_stamped_draws_nothing() {
    assert!(spread(&[], (480.0, 272.0)).is_empty());
}
