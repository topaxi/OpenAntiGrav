use super::*;

/// An eye 11.2 behind the craft and nothing in the way.
fn open_road() -> (Vec3, Vec3) {
    (
        Vec3::new(100.0, 5.0, 0.0),
        Vec3::new(100.0 - 11.2, 5.0, 0.0),
    )
}

#[test]
fn the_sweep_looks_three_units_past_the_eye_and_less_when_the_eye_is_close() {
    let (craft, eye) = open_road();
    assert!((Sweep::new(craft, eye).to - (eye - Vec3::X * 3.0)).length() < 1e-5);
    let close = craft - Vec3::X * 2.5;
    assert!((Sweep::new(craft, close).to - (close - Vec3::X * 1.5)).length() < 1e-5);
}

#[test]
fn an_eye_with_nothing_behind_it_closes_half_the_way_each_frame() {
    let (craft, eye) = open_road();
    let mut pull = PullIn::settled(craft, eye - Vec3::X * 4.0);
    for left in [2.0, 1.0, 0.5] {
        pull.advance(&Sweep::new(craft, eye), None);
        assert!((pull.distance - (11.2 + left)).abs() < 1e-5, "{pull:?}");
    }
}

/// A wall met head on stops the eye at the wall; one the line grazes keeps it off by the part
/// swept past the eye. One further out than the eye allows changes nothing.
#[test]
fn what_the_sweep_meets_holds_the_eye_short_of_it() {
    let (craft, eye) = open_road();
    let sweep = Sweep::new(craft, eye);
    let at = |distance: f32| craft - Vec3::X * distance;
    assert!((sweep.allowed(Some((at(9.0), Vec3::X))) - 9.0).abs() < 1e-5);
    assert!((sweep.allowed(Some((at(9.0), Vec3::Y))) - 6.0).abs() < 1e-5);
    assert!((sweep.allowed(Some((at(13.0), Vec3::X))) - 11.2).abs() < 1e-5);
}

#[test]
fn an_eye_nearer_than_seven_and_a_half_is_raised_by_half_of_what_it_is_short() {
    let (craft, eye) = open_road();
    let near = PullIn { distance: 4.5 };
    let raised = near.eye(craft, eye);
    assert!((raised - (craft - Vec3::X * 4.5 + Vec3::Y * 1.5)).length() < 1e-5);
    let far = PullIn { distance: 7.5 };
    assert!((far.eye(craft, eye).y - craft.y).abs() < 1e-5);
}

/// The pull-in moves the eye and never turns the view.
#[test]
fn the_view_keeps_the_rigs_direction() {
    let (craft, eye) = open_road();
    let rig = oag_core::math::camera::look_at(eye + Vec3::Y * 3.0, craft + Vec3::Z, Vec3::Y);
    let pull = PullIn { distance: 5.0 };
    let view = pull.view(craft, rig);
    let (turned, before) = (view.inverse(), rig.inverse());
    assert!((turned.z_axis - before.z_axis).length() < 1e-5);
    let wanted = pull.eye(craft, eye + Vec3::Y * 3.0);
    assert!((turned.w_axis.truncate() - wanted).length() < 1e-4);
}
