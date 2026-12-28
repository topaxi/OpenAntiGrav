//! The look-back view: what holding the look-back button does to the picture, and what it
//! leaves alone (`docs/ghidra/functions/psp-pulse-usa/look-back.md`).

use super::*;
use oag_display::display::CameraView;
use oag_gameplay::PlayerInputs;
use oag_race::chase_rig::Target;

fn race() -> Race {
    Race::start(
        setup(Handling::default()),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    )
}

fn flown(race: &mut Race, ticks: u32) {
    let mut input = HeldButtons::new(oag_gameplay::input::Button::Cross.bit());
    for _ in 0..ticks {
        race.tick(&PlayerInputs::single(input.snapshot()));
    }
}

/// Held, the picture is the backward rig's: its eye `length` behind the craft and
/// the rig's rise above, looking back down the craft's tail.
#[test]
fn holding_look_back_selects_the_backward_rig() {
    let mut race = race();
    flown(&mut race, 30);
    let ship = race.core.ship();
    let target = Target {
        position: ship.physics.body.position,
        forward: ship.physics.body.forward(),
        up: ship.physics.body.up(),
    };
    let params = race.view.rig.rigs.backward;
    let lift = ship.quake_lift;

    race.set_look_back(true);
    assert!(race.looks_back());
    let expected = oag_mesh::camera::backward::eye(target, &params, Vec3::Y * lift);
    let eye = race.view.camera_position(&race.core);
    assert!(
        (eye - expected).length() < 1e-3,
        "{eye:?} against {expected:?}"
    );
    // Looking backwards: the view's own -Z is the craft's tail.
    let view = race.view.view(&race.core);
    let looking = view.inverse().transform_vector3(-Vec3::Z);
    assert!(looking.dot(target.forward) < -0.99, "{looking:?}");

    race.set_look_back(false);
    assert!(!race.looks_back());
    let chase = race.view.camera_position(&race.core);
    assert!((chase - target.position).dot(target.forward) < 0.0);
    assert!((chase - expected).length() > 1.0);
}

/// The field is `<BackwardCamera fov>`, not the chase rig's, so a block authoring its own
/// value moves the projection.
#[test]
fn the_look_back_field_is_the_backward_blocks() {
    let mut race = race();
    let aspect = 480.0 / 272.0;
    let fov = oag_display::display::Fov::AUTHORED;
    race.view.rig.rigs.backward.fov = race.view.rig.params.fov + 20.0;
    let chase = race.view.vertical_fov(&race.core, aspect, fov);
    race.set_look_back(true);
    let back = race.view.vertical_fov(&race.core, aspect, fov);
    assert!(back > chase, "{back} against {chase}");
}

/// The own hull leaves the picture with the eye inside it, on every view the player saved,
/// and the HUD with it where the title says so.
#[test]
fn looking_back_hides_the_own_hull_and_the_huds_where_the_title_says() {
    let mut race = race();
    flown(&mut race, 30);
    for view in CameraView::ALL {
        race.set_camera_view(view);
        race.set_look_back(true);
        assert!(!race.view.draws_own_ship(&race.core), "{view}");
        assert!(race.hides_own_hull(), "{view}");
        race.set_look_back(false);
    }
    race.set_camera_view(CameraView::Close);
    assert!(race.hud_shown());
    race.set_look_back(true);
    assert!(race.hud_bare());
    let readout = race.readout_for(race.core.player_slot());
    assert!(readout.hud_bare && readout.sight.is_none());
    race.view.rig.look_back_hides_hud = false;
    assert!(!race.hud_bare());
}

/// The touch buttons draw while [`crate::Race::hud_shown`] answers yes, so looking back must
/// not turn it off.
#[test]
fn looking_back_does_not_take_the_race_off_the_glass() {
    let mut race = race();
    flown(&mut race, 30);
    race.view.rig.look_back_hides_hud = true;
    race.set_look_back(true);
    assert!(race.hud_shown());
}

/// Each press and each release is a cut: the between-ticks blend, the motion blur and a
/// temporal upscaler must not sweep a picture from the nose to the tail.
#[test]
fn each_press_and_release_is_a_camera_cut() {
    let mut race = race();
    let before = race.view.camera_cuts(&race.core);
    race.set_look_back(true);
    race.set_look_back(true);
    assert_eq!(race.view.camera_cuts(&race.core), before + 1);
    race.set_look_back(false);
    assert_eq!(race.view.camera_cuts(&race.core), before + 2);
}

/// A camera that takes the picture over (here an imposed pose, as the intro, the finish
/// director and photo mode impose theirs) refuses the look-back, as the original's
/// `PlayerStatus_Update` does while its override camera is active.
#[test]
fn an_imposed_camera_refuses_the_look_back() {
    let mut race = race();
    race.set_look_back(true);
    assert!(race.looks_back());
    race.view.camera_override = Some(CameraOverride {
        eye: Vec3::new(0.0, 50.0, 0.0),
        orientation: Quat::IDENTITY,
        fov_deg: None,
        shape: None,
    });
    assert!(!race.looks_back());
}

/// Render-only: holding the button for half the run moves no simulation state.
#[test]
fn looking_back_changes_no_simulation_state() {
    let mut control = race();
    let mut held = race();
    let mut a = HeldButtons::new(oag_gameplay::input::Button::Cross.bit());
    let mut b = HeldButtons::new(oag_gameplay::input::Button::Cross.bit());
    for tick in 0..120u32 {
        held.set_look_back(tick % 40 < 20);
        control.tick(&PlayerInputs::single(a.snapshot()));
        held.tick(&PlayerInputs::single(b.snapshot()));
        assert_eq!(
            control.core.ship().physics.body.position,
            held.core.ship().physics.body.position,
            "tick {tick}"
        );
        assert_eq!(
            control.core.sim.world.rng, held.core.sim.world.rng,
            "tick {tick}"
        );
    }
}

/// Split screen: a seat's own button turns its own view round, as the HD family selects each
/// seat's `local player%d backward tripod`, and leaves the player's view alone.
#[test]
fn a_seats_look_back_turns_its_own_view_and_no_other() {
    let mut race = super::local_seat_fx::local_people(2, false);
    let mut input = HeldButtons::new(oag_gameplay::input::Button::Cross.bit());
    for _ in 0..30 {
        race.tick(&PlayerInputs::single(input.snapshot()));
    }
    let player = race.view.view(&race.core);
    race.view.set_viewpoint(&race.core, 1);
    let seat = race.view.view(&race.core);
    let seat_cuts = race.viewed_camera_cuts();
    race.view.reset_viewpoint();

    race.set_seat_look_back(1, true);
    assert!(race.looks_back_from(1));
    assert!(!race.looks_back_from(0));
    assert_eq!(
        race.view.view(&race.core),
        player,
        "the player's view moved"
    );
    assert!(race.view.draws_own_ship(&race.core));

    race.view.set_viewpoint(&race.core, 1);
    let turned = race.view.view(&race.core);
    assert_ne!(turned, seat);
    let forward = race.core.sim.world.ships[1].physics.body.forward();
    let looking = turned.inverse().transform_vector3(-Vec3::Z);
    assert!(looking.dot(forward) < -0.99, "{looking:?}");
    assert!(!race.view.draws_own_ship(&race.core));
    assert!(race.view.hides_hull_of(&race.core, 1));
    assert!(!race.view.hides_hull_of(&race.core, 0));
    assert_eq!(race.viewed_camera_cuts(), seat_cuts + 1);
    race.view.reset_viewpoint();
}

/// The look-back HUD names the craft behind the view and in its look-back camera's sight, and
/// no craft ahead; nothing while the view looks forward.
#[test]
fn the_look_back_hud_marks_the_craft_behind() {
    let mut race = super::local_seat_fx::local_people(2, false);
    assert!(race.core.sim.course.is_some(), "the fixture lays a course");
    // The HD family's look back keeps its HUD and always marks, whatever the head count.
    race.view.rig.look_back_hides_hud = false;
    let place = |race: &mut Race, slot: usize, x: f32, progress: f32| {
        let ship = &mut race.core.sim.world.ships[slot];
        ship.physics.body.position = Vec3::new(x, 0.0, 0.0);
        ship.physics.body.orientation =
            oag_core::math::Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
        ship.standing.progress = Some(progress);
    };
    place(&mut race, 0, 100.0, 100.0);
    place(&mut race, 1, 60.0, 60.0);
    // In the look-back camera's sight but ahead on the lap (a stretch that passes under
    // another): the lap decides, not where the camera happens to see it.
    place(&mut race, 2, 70.0, 140.0);
    assert!(race.rear_markers_for(0).is_empty(), "looking forward");
    race.set_look_back(true);
    let markers = race.rear_markers_for(0);
    let slots: Vec<usize> = markers.iter().map(|marker| marker.slot).collect();
    assert!(slots.contains(&1), "{slots:?}");
    assert!(!slots.contains(&2), "{slots:?}");
}

/// A banked craft at speed in a race flying `title`'s look-back rig and Quake law, the
/// rig built as the loader builds it from a `<BackwardCamera>` block.
fn banked(title: &oag_title::Title) -> Race {
    let mut race = super::local_seat_fx::local_people(2, false);
    race.core.sim.quake_hit = title.weapons.quake_hit;
    race.view.rig.rigs.backward = crate::load::cameras::backward_params(
        title,
        &oag_tables::handling::Camera {
            fov: 65.0,
            headtilt: None,
            height: 9.0,
            length: 3.0,
            pitch: 0.0,
        },
    );
    race.tick(&PlayerInputs::default());
    for ship in &mut race.core.sim.world.ships[..2] {
        let body = &mut ship.physics.body;
        body.orientation = Quat::from_axis_angle(body.forward(), 0.6) * body.orientation;
        body.linear_velocity = body.forward() * 100.0;
        assert!(body.up().dot(Vec3::Y) < 0.9, "the craft must stand banked");
    }
    race
}

/// What the look-back view of the craft in `slot` does with a Quake's height of zero and of
/// eight: the eye's height over the body along its up, and how far the eye moves.
fn eye_and_lift(race: &mut Race, slot: usize) -> (f32, Vec3) {
    let eye = |race: &mut Race, lift: f32| {
        race.core.sim.world.ships[slot].quake_lift = lift;
        race.view.set_viewpoint(&race.core, slot);
        let view = race.view.seat_look_back_view(&race.core, slot);
        let view = view.unwrap_or_else(|| race.view.tick_view_unshaken(&race.core));
        race.view.reset_viewpoint();
        view.inverse().w_axis.truncate()
    };
    let level = eye(race, 0.0);
    let lifted = eye(race, 8.0);
    let body = &race.core.sim.world.ships[slot].physics.body;
    ((level - body.position).dot(body.up()), lifted - level)
}

/// HD, 2048 and Omega: no rise, the Quake's lift along the craft's up, and the field widened
/// with speed as the chase rigs widen theirs, for the player's view and a split seat's
/// (`look-back.md`, "The rig's per-title terms").
#[test]
fn the_hd_familys_look_back_rig_has_no_rise_lifts_along_the_craft_and_widens() {
    for title in [oag_hd::TITLE, oag_2048::TITLE, oag_omega::TITLE] {
        let mut race = banked(title);
        let name = title.name;
        for slot in 0..2 {
            race.set_seat_look_back(slot, true);
            let up = race.core.sim.world.ships[slot].physics.body.up();
            let (rise, moved) = eye_and_lift(&mut race, slot);
            assert!(rise.abs() < 1.0e-3, "{name} seat {slot}: rise {rise}");
            assert!(
                (moved - up * 8.0).length() < 1.0e-3,
                "{name} seat {slot}: the lift moved the eye {moved:?}, not {:?}",
                up * 8.0
            );
            race.view.set_viewpoint(&race.core, slot);
            let widened = race.view.vertical_fov(
                &race.core,
                crate::AUTHORED_ASPECT,
                oag_display::display::Fov::AUTHORED,
            );
            race.view.reset_viewpoint();
            assert!(
                widened.to_degrees() > 66.0,
                "{name} seat {slot}: {} degrees at speed",
                widened.to_degrees()
            );
            race.set_seat_look_back(slot, false);
        }
    }
}

/// Pulse and Pure keep their own: five units up the ship, the lift in world `y`.
#[test]
fn the_psp_look_back_rig_rises_five_and_lifts_in_world_y() {
    for title in [oag_pulse::TITLE, oag_pure::TITLE] {
        let mut race = banked(title);
        race.set_look_back(true);
        let (rise, moved) = eye_and_lift(&mut race, 0);
        assert!((rise - 5.0).abs() < 1.0e-3, "{}: rise {rise}", title.name);
        assert!(
            (moved - Vec3::Y * 8.0).length() < 1.0e-3,
            "{}: the lift moved the eye {moved:?}",
            title.name
        );
    }
}

/// How many particle quads the view being drawn gathers from the stage.
fn burst_quads(race: &Race) -> usize {
    let (mut additive, mut alpha) = (Vec::new(), Vec::new());
    race.extend_stage_vertices(&mut additive, &mut alpha, Vec3::X, Vec3::Y);
    additive.len() + alpha.len()
}

/// Two seats' craft mid absorb burst in a race flying `title`'s look-back rig.
fn absorbing(title: &oag_title::Title, slot: usize) -> Race {
    let mut race = banked(title);
    let blob = super::respawn::one_emitter_pob(
        super::respawn::trigger_name(oag_title::Trigger::ShieldAbsorb),
        0,
    );
    let effect = oag_fx::psys::Effect::parse(&blob, oag_fx::psys::ColourScale::Full)
        .expect("the hand-laid effect parses");
    race.view
        .handles
        .insert(oag_title::Trigger::ShieldAbsorb, effect);
    race.view.absorb.burst = crate::weapon_fx::absorb::absorb_burst_for(title);
    let pair = [Vec3::new(1.0, 0.0, 0.0), Vec3::new(-1.0, 0.0, 0.0)];
    race.view.absorb.anchors = vec![pair.repeat(3), pair.repeat(3)];
    race.view.play_absorb_feedback(slot, true);
    for _ in 0..5 {
        race.tick(&PlayerInputs::default());
    }
    race
}

/// HD, 2048 and Omega: the view looking back from a craft draws neither its engine flame nor
/// its absorb burst, the player's and a split seat's alike, and every other view draws both.
#[test]
fn the_hd_family_hides_the_looking_crafts_flame_and_burst_in_that_view_alone() {
    for title in [oag_hd::TITLE, oag_2048::TITLE, oag_omega::TITLE] {
        let name = title.name;
        for seat in 0..2 {
            let mut race = absorbing(title, seat);
            race.view.set_viewpoint(&race.core, seat);
            assert!(
                race.flame_drawn(seat),
                "{name} seat {seat}: looking forward"
            );
            assert!(
                burst_quads(&race) > 0,
                "{name} seat {seat}: looking forward"
            );
            race.view.reset_viewpoint();

            race.set_seat_look_back(seat, true);
            race.view.set_viewpoint(&race.core, seat);
            assert!(!race.flame_drawn(seat), "{name} seat {seat}: own flame");
            assert!(race.flame_drawn(1 - seat), "{name} seat {seat}: a rival's");
            assert_eq!(burst_quads(&race), 0, "{name} seat {seat}: own burst");
            race.view.reset_viewpoint();

            race.view.set_viewpoint(&race.core, 1 - seat);
            assert!(race.flame_drawn(seat), "{name} seat {seat}: the other view");
            assert!(burst_quads(&race) > 0, "{name} seat {seat}: the other view");
            race.view.reset_viewpoint();
        }
        let mut race = absorbing(title, 0);
        race.set_camera_view(CameraView::Internal);
        assert!(race.flame_drawn(0), "{name}: the cockpit keeps the flame");
    }
}

/// Pulse and Pure draw both while looking back.
#[test]
fn the_psp_look_back_keeps_the_flame_and_burst() {
    for title in [oag_pulse::TITLE, oag_pure::TITLE] {
        let mut race = absorbing(title, 0);
        race.set_look_back(true);
        assert!(race.flame_drawn(0), "{}", title.name);
        assert!(burst_quads(&race) > 0, "{}", title.name);
    }
}

/// HD's look-back draws no magstrip arcs on the craft it looks from (`look-back.md`, "The rig's
/// per-title terms"); every other view of that craft still does.
#[test]
fn a_look_back_from_the_craft_draws_no_magstrip_arcs_on_it() {
    let mut race = banked(oag_hd::TITLE);
    race.view.magstrip_wake = Some(crate::magstrip_wake::Wakes::new(
        [Some(Mat4::IDENTITY); MAX_SHIPS],
    ));
    race.core.sim.world.ships[1].physics.body.position = Vec3::new(30.0, 6.0, 0.0);
    let mut blend = race.core.sim.world.ships[1].physics.mag_lock_blend;
    for _ in 0..20 {
        blend = oag_physics::maglock::ramp(blend, true);
        race.core.sim.world.ships[1].physics.mag_lock_blend = blend;
        race.advance_magstrip();
    }
    race.set_seat_look_back(1, true);
    let drawn = |race: &Race| race.magstrip_wake_vertices().0.len();
    assert!(drawn(&race) > 0, "the player's view of another craft");
    race.view.set_viewpoint(&race.core, 1);
    assert_eq!(drawn(&race), 0, "the craft's own look-back");
    race.view.reset_viewpoint();
}

/// A craft past the reticle's 250 units still has its look-back marker, faded by distance
/// (`oag_hud::reverse_view`, gone at 750), and at 750 there is none.
#[test]
fn a_look_back_marker_reaches_past_the_reticle_range() {
    let mut race = super::local_seat_fx::local_people(2, false);
    race.view.rig.look_back_hides_hud = false;
    let place = |race: &mut Race, slot: usize, x: f32| {
        let ship = &mut race.core.sim.world.ships[slot];
        ship.physics.body.position = Vec3::new(x, 0.0, 0.0);
        ship.physics.body.orientation =
            oag_core::math::Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
    };
    place(&mut race, 0, 100.0);
    race.core.sim.world.ships[0].standing.progress = Some(100.0);
    race.core.sim.world.ships[1].standing.progress = Some(60.0);
    race.set_look_back(true);
    let marker = |race: &mut Race, behind: f32| {
        place(race, 1, 100.0 - behind);
        race.rear_markers_for(0).into_iter().find(|m| m.slot == 1)
    };
    let found = marker(&mut race, 400.0).expect("a craft 400 units back is marked");
    assert!((380.0..420.0).contains(&found.distance), "{found:?}");
    let alpha = oag_hud::reverse_view::alpha(found.distance);
    assert!(
        (alpha - (1.0 - found.distance / 750.0)).abs() < 1e-6,
        "{alpha}"
    );
    assert!(marker(&mut race, 760.0).is_none(), "gone past 750");
}

/// A name tag reaches as far as its title's law, not the reticle's 250: Pure's fades to 300.
#[test]
fn a_name_tag_reaches_as_far_as_its_law() {
    let mut race = super::local_seat_fx::local_people(2, false);
    let law = oag_pure::TITLE.hud.player_tags.expect("Pure's tags").law;
    race.set_player_tags(true);
    race.set_player_tag_law(Some(law));
    race.view.huds[0].tag_fade = [1.0; oag_gameplay::MAX_SHIPS];
    let tagged = |race: &mut Race, ahead: f32| {
        race.core.sim.world.ships[1].physics.body.position = Vec3::new(ahead, 0.0, 0.0);
        race.player_tags_for(0).iter().any(|tag| tag.name == "P2")
    };
    assert!(tagged(&mut race, 270.0), "270 is inside Pure's reach");
    assert!(!tagged(&mut race, 320.0), "gone past 300");
}
