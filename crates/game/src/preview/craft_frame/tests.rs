use super::*;

/// A craft's box as long as Pulse's hulls are: three times as long as it is wide.
fn bounds() -> Bounds {
    Bounds {
        low: Vec3::new(-1.0, -0.4, -3.0),
        high: Vec3::new(1.0, 0.4, 3.0),
    }
}

fn authored() -> oag_ui::screen::Model {
    oag_ui::screen::Model {
        src: String::new(),
        position: [-1.0, 0.5, -15.0],
        rotation: [0.4, 0.7],
        origin: [0.0, 0.0],
        depth: [1.0, 100.0],
    }
}

fn reach(model: &oag_ui::screen::Model, turn: [f32; 2]) -> ([f32; 2], [f32; 2]) {
    let space = Space::PSP;
    let (vp, placed) = refit(&bounds(), model, space, turn).unwrap();
    extents(&bounds(), vp, placed).unwrap()
}

/// A craft at rest is drawn exactly as the authored pose draws it.
#[test]
fn a_craft_at_rest_is_where_the_authored_pose_puts_it() {
    let model = authored();
    let (rest_vp, rest_model) =
        oag_raceplay::ship_select::show::mode3d_view_projection(&model, Space::PSP).unwrap();
    let (vp, placed) = refit(&bounds(), &model, Space::PSP, [0.0; 2]).unwrap();
    assert_eq!(placed, rest_model);
    for (a, b) in vp.to_cols_array().into_iter().zip(rest_vp.to_cols_array()) {
        assert!((a - b).abs() < 1.0e-6, "{a} against {b}");
    }
}

/// Whatever the player turns it to, the craft's box stays inside the window it has at rest and
/// centred in it: side-on, nose up, and every turn between. Dropping the refit leaves the
/// side-on box wider than the window.
#[test]
fn a_turned_craft_stays_inside_its_frame() {
    let model = authored();
    let space = Space::PSP;
    let (rest_vp, rest_model) =
        oag_raceplay::ship_select::show::mode3d_view_projection(&model, space).unwrap();
    let (low, high) = extents(&bounds(), rest_vp, rest_model).unwrap();
    let side_on = [0.0, std::f32::consts::FRAC_PI_2];
    let (turned_vp, turned_model) = {
        let mut turned = model.clone();
        turned.rotation[1] += side_on[1];
        oag_raceplay::ship_select::show::mode3d_view_projection(&turned, space).unwrap()
    };
    let (ulow, uhigh) = extents(&bounds(), turned_vp, turned_model).unwrap();
    assert!(
        (0..2).any(|axis| uhigh[axis] - ulow[axis] > (high[axis] - low[axis]) * 1.05),
        "the unfitted side-on craft should overrun the frame for this to mean anything"
    );
    for turn in [
        [0.0, std::f32::consts::FRAC_PI_2],
        [0.0, 3.0],
        [-1.0, 0.0],
        [1.0, 1.0],
        [-0.97, 1.07],
    ] {
        let (turned_low, turned_high) = reach(&model, turn);
        for axis in 0..2 {
            assert!(
                turned_high[axis] - turned_low[axis] <= (high[axis] - low[axis]) * 1.001 + 1.0e-3,
                "{turn:?} axis {axis}: {turned_low:?} {turned_high:?} against {low:?} {high:?}"
            );
            let centre = 0.5 * (turned_low[axis] + turned_high[axis]);
            let window_centre = 0.5 * (low[axis] + high[axis]);
            assert!(
                (centre - window_centre).abs() < 1.0e-3,
                "{turn:?} axis {axis}"
            );
        }
    }
}
