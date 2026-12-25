//! A score Eliminator floats a `+N` over a craft the person damages or destroys, through the
//! title's own `ScoreFeedBack` widgets (`docs/ghidra/functions/ps3-hdfury-eu/eliminator-score.md`,
//! "The popup").
//!
//! **`#[ignore]`d and never run in CI**: each needs its title's disc image.

use super::*;
use oag_gameplay::PlayerInputs;
use oag_title::eliminator::RuleSet;
use oag_ui::frontend::Draw;

/// The `+N` faces the HUD draws: text and scale, the shadow of each pair dropped.
fn popups(race: &Race, hud: &oag_hud::Assets) -> Vec<(String, f32, f32, f32)> {
    let context = hud.context().expect("the Eliminator layout loaded");
    let frame = oag_hud::draw_list(&context, &race.readout());
    let mut shown: Vec<(String, f32, f32, f32)> = Vec::new();
    for draw in frame
        .small_text
        .iter()
        .chain(&frame.hud_text)
        .chain(&frame.default_text)
        .chain(&frame.skin_text)
    {
        if let Draw::Text {
            text, x, y, scale, ..
        } = draw
            && text.starts_with('+')
        {
            // The shadow is the same string just off the face; keep the later of the two.
            shown.retain(|(t, sx, sy, _)| {
                !(t == text && (sx - x).abs() < 5.0 && (sy - y).abs() < 5.0)
            });
            shown.push((text.clone(), *x, *y, *scale));
        }
    }
    shown
}

/// Puts `craft` `ahead` units down the player's camera's own axis and `right` of it.
fn place(race: &mut Race, craft: usize, right: f32, ahead: f32) {
    let at = race
        .view
        .view(&race.core)
        .inverse()
        .transform_point3(Vec3::new(right, 0.0, -ahead));
    race.core.sim.world.ships[craft].physics.body.position = at;
}

/// A damage award and a kill over two different craft, through the real tick for the kill.
fn check_a_persons_awards_float_over_their_victim(
    source: String,
    rules: oag_title::eliminator::RuleSet,
    scale: f32,
    odd: &str,
) {
    let loaded = crate::load(&crate::Options {
        source,
        class: "VENOM".to_string(),
        mode: Mode::Eliminator,
        eliminator_rules: rules,
        seed: Some(1),
        no_effects: true,
        ..crate::Options::default()
    })
    .expect("loading an Eliminator");
    let hud = loaded.hud;
    let mut race = Race::start(loaded.setup, loaded.view, loaded.modules);
    race.tick(&PlayerInputs::none());
    let player = race.core.player_slot();
    let victim = (player + 1) % 8;
    let other = (player + 2) % 8;
    assert!(popups(&race, &hud).is_empty(), "nothing awarded yet");

    // Damage: 0.1 of a 30-point blow, the law's own.
    place(&mut race, victim, 0.0, 30.0);
    race.core.sim.credit_hit_points(victim, player as u8, 30.0);
    race.view.update_score_popups(&race.core);
    race.core.sim.score_awards.clear();
    let shown = popups(&race, &hud);
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_eq!((shown[0].0.as_str(), shown[0].3), ("+  3", scale));
    let x = shown[0].1;

    // An amount with a fraction: whole on HD, two decimals on 2048 and Omega.
    race.core.sim.score_awards.clear();
    place(&mut race, other, -6.0, 30.0);
    race.core.sim.credit_hit_points(other, player as u8, 35.0);
    race.view.update_score_popups(&race.core);
    race.core.sim.score_awards.clear();
    let shown = popups(&race, &hud);
    assert!(
        shown.iter().any(|p| p.0 == odd),
        "a 3.5 point hit reads {odd}: {shown:?}"
    );

    // It stands on the craft, not where the craft was.
    place(&mut race, victim, 6.0, 30.0);
    let moved = popups(&race, &hud)[0].1;
    assert!(moved > x + 20.0, "it follows the victim right: {x} {moved}");

    // A kill, through the tick that finds the wreck: the 20 the law pays, and no more.
    place(&mut race, other, 0.0, 30.0);
    race.core.sim.last_damager[other] = Some(player as u8);
    race.core.sim.last_weapon_hit[other] = race.core.sim.world.tick + 1;
    race.core.sim.world.ships[other].physics.craft_state = oag_physics::CraftState::Eliminated;
    race.tick(&PlayerInputs::none());
    let shown = popups(&race, &hud);
    let texts: Vec<&str> = shown.iter().map(|p| p.0.as_str()).collect();
    assert!(texts.contains(&"+ 20"), "{texts:?}");
    race.core.sim.score_awards.clear();

    // An opponent's award raises nothing on the person's screen.
    let before = popups(&race, &hud).len();
    race.core.sim.credit_hit_points(player, victim as u8, 80.0);
    race.view.update_score_popups(&race.core);
    race.core.sim.score_awards.clear();
    assert_eq!(popups(&race, &hud).len(), before);
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn an_hd_eliminator_floats_the_persons_awards() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    check_a_persons_awards_float_over_their_victim(
        image.display().to_string(),
        RuleSet::Native,
        1.2,
        "+  4",
    );
}

#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_2048_eliminator_floats_the_persons_awards() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    check_a_persons_awards_float_over_their_victim(
        source.display().to_string(),
        RuleSet::Native,
        0.6,
        "+3.50",
    );
}

#[test]
#[ignore = "needs the decrypted PS4 packages"]
fn an_omega_eliminator_floats_the_persons_awards() {
    let Some(source) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    check_a_persons_awards_float_over_their_victim(
        source.display().to_string(),
        RuleSet::Native,
        0.6,
        "+3.50",
    );
}

/// Pulse's FURY rules score as HD does, and float it the same way through the field strip
/// fragment's widgets.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn a_pulse_fury_eliminator_floats_the_persons_awards() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let source = image.display().to_string();
    check_a_persons_awards_float_over_their_victim(source, RuleSet::Fury, 1.2, "+  4");
}

/// In stereo 3D each eye's popup sits at the depth of the craft it stands on: it moves between
/// the eyes as the craft itself does, where the drawn scene's camera puts the craft, and by the
/// pair's law at that depth (`docs/rendering/stereo.md`, "Tags and score popups").
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_popup_sits_at_its_victims_depth_in_each_eye() {
    use oag_core::math::Vec4;
    use oag_mesh::stereo::{Eye, EyePair, Side};

    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    // HD 02.51's race pair at full power, stated here and not read back from the code.
    let pair = EyePair {
        a: 0.12,
        b: 0.040_625,
    };
    let loaded = crate::load(&crate::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: Mode::Eliminator,
        eliminator_rules: RuleSet::Native,
        seed: Some(1),
        no_effects: true,
        ..crate::Options::default()
    })
    .expect("loading an Eliminator");
    let mut race = Race::start(loaded.setup, loaded.view, loaded.modules);
    race.tick(&PlayerInputs::none());
    let player = race.core.player_slot();
    let victim = (player + 1) % 8;
    place(&mut race, victim, 3.0, 30.0);
    race.core.sim.credit_hit_points(victim, player as u8, 30.0);
    race.view.update_score_popups(&race.core);
    race.core.sim.score_awards.clear();

    let screen = race.view.sight.screen();
    let popup = |race: &Race| {
        let readout = race.readout();
        let mut shown = readout.score_popups.iter().flatten();
        let popup = *shown.next().expect("a popup");
        assert!(shown.next().is_none(), "one award, one popup");
        popup
    };
    // The craft's column through the camera the scene is drawn with.
    let craft = |race: &Race, eye: Option<Eye>| {
        race.view.set_eye(eye);
        let view = race.view.view(&race.core);
        let projection = race.view.projection(
            &race.core,
            screen[0] / screen[1],
            10_000.0,
            oag_display::display::Fov::AUTHORED,
        );
        race.view.set_eye(None);
        let at = race.core.sim.world.ships[victim].physics.body.position;
        let clip = projection * view * Vec4::new(at.x, at.y, at.z, 1.0);
        (
            screen[0] * 0.5 * (clip.x / clip.w),
            clip.w,
            projection.x_axis.x,
        )
    };
    let mono = popup(&race);
    let (mono_craft, w, m00) = craft(&race, None);
    let mut columns = [0.0; 2];
    for side in Side::BOTH {
        let eye = Eye { side, pair };
        race.view.set_hud_eye(Some(eye));
        let drawn = popup(&race);
        race.view.set_hud_eye(None);
        let own = craft(&race, Some(eye)).0 - mono_craft;
        let moved = drawn.x - mono.x;
        let sign = if side == Side::Left { 1.0 } else { -1.0 };
        let law = screen[0] * 0.5 * sign * (pair.a * m00 / w - pair.b);
        assert!(
            (moved - own).abs() < 0.1 && (own - law).abs() < 0.1,
            "{side:?}: the popup moved {moved}, the craft {own}, the law at w {w} says {law}"
        );
        assert!((drawn.y - mono.y).abs() < 0.05, "{side:?}: only sideways");
        columns[side.index()] = drawn.x;
    }
    assert!(columns[0] < columns[1] - 5.0, "uncrossed: {columns:?}");
    assert_eq!(popup(&race), mono, "mono again");

    // Behind the camera: neither eye draws it, as the mono camera does not.
    place(&mut race, victim, 0.0, -20.0);
    for side in Side::BOTH {
        race.view.set_hud_eye(Some(Eye { side, pair }));
        assert!(
            race.readout().score_popups.iter().all(Option::is_none),
            "{side:?}"
        );
    }
    // Past the screen's edge both eyes keep it, the text clipped where it is.
    place(&mut race, victim, 60.0, 30.0);
    for side in Side::BOTH {
        race.view.set_hud_eye(Some(Eye { side, pair }));
        assert!(
            race.readout().score_popups.iter().any(Option::is_some),
            "{side:?}"
        );
    }
    race.view.set_hud_eye(None);
}
