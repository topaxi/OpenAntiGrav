//! What the composition root in [`super`] is asserted to do: trace-row poses,
//! the backdrop playhead and picture carried into the menus, and the
//! conversion-state flag.
//!
//! Its own file rather than a `#[cfg(test)]` block at the end of `app.rs`, and
//! `app/tests.rs` rather than the `crates/game/tests/` beside it: an integration
//! test sees only the library's public items, and `pose_from_trace`,
//! `menu_playhead` and `parse_progress` are private to `oag_game::app`. This is
//! `crates/physics/src/airbrake.rs`'s arrangement - `#[cfg(test)] mod tests;` and
//! a `tests.rs` in the module's own directory. See `scripts/check-file-size.py`,
//! the rule as a gate.

use super::*;

/// A two-row capture in exactly the shape `psp-trace.py --camera` writes:
/// the required columns plus the all-or-nothing camera group. Hand-authored
/// like `oag_trace::trace`'s own fixtures - a real capture cannot be
/// committed.
const FIXTURE: &str = "\
tick,dt,grounded,throttle,brake,steer,airbrake_l,airbrake_r,speed_cached,\
right_x,right_y,right_z,up_x,up_y,up_z,fwd_x,fwd_y,fwd_z,\
pos_x,pos_y,pos_z,vel_x,vel_y,vel_z,speed,\
cam_right_x,cam_right_y,cam_right_z,cam_up_x,cam_up_y,cam_up_z,\
cam_fwd_x,cam_fwd_y,cam_fwd_z,cam_pos_x,cam_pos_y,cam_pos_z
5,0.016683,1,100,0,0,0,0,22,1,0,0,0,1,0,0,0,1,10,2.5,-30,0,0,22,22,1,0,0,0,1,0,0,0,1,10,8,-45
6,0.016683,1,100,0,0,0,0,22,1,0,0,0,1,0,0,0,1,10,2.5,-29.6,0,0,22,22,1,0,0,0,1,0,0,0,1,10,8,-44.6
";

/// The file, and the guard of the directory it is in.
fn fixture_file(name: &str, text: &str) -> (oag_testdata::scratch::TempDir, std::path::PathBuf) {
    let dir = oag_testdata::scratch::dir(&format!("pose-from-{name}"));
    let path = dir.join("trace.csv");
    std::fs::write(&path, text).expect("a writable scratch dir");
    (dir, path)
}

#[test]
fn a_pose_from_a_trace_row_is_exact_and_carries_the_camera() {
    let (_scratch, path) = fixture_file("carries-camera", FIXTURE);
    let (pose, camera) = pose_from_trace(&path, 5, false, Some(70.0)).expect("the fixture row");
    let race::PoseRequest::Exact(pose) = pose else {
        panic!("--pose-from must not re-derive the pose from the spline");
    };
    assert_eq!(pose.position, oag_core::math::Vec3::new(10.0, 2.5, -30.0));
    let camera = camera.expect("the fixture has camera columns");
    assert_eq!(camera.eye, oag_core::math::Vec3::new(10.0, 8.0, -45.0));
    assert_eq!(camera.fov_deg, Some(70.0));
}

#[test]
fn no_camera_keeps_the_chase_camera_even_when_the_capture_has_one() {
    let (_scratch, path) = fixture_file("no-camera", FIXTURE);
    let (_, camera) = pose_from_trace(&path, 5, true, None).expect("the fixture row");
    assert!(camera.is_none());
}

const FIELD: &str = "\
slot,team,left_x,left_y,left_z,up_x,up_y,up_z,fwd_x,fwd_y,fwd_z,pos_x,pos_y,pos_z
1,Feisar,1,0,0,0,1,0,0,0,1,10,2.5,-30
2,Qirex,0,0,-1,0,1,0,1,0,0,-5,3,8
";

#[test]
fn a_field_row_is_an_exact_pose_and_names_its_team() {
    let (_scratch, path) = fixture_file("field", FIELD);
    let field = pose::field_from_csv(&path).expect("the fixture field");
    assert!(field.player.is_none(), "no slot 0 row, no player pose");
    let field = field.opponents;
    assert_eq!(field.len(), 2);
    assert_eq!(field[0].team, "Feisar");
    assert_eq!(field[1].team, "Qirex");
    assert_eq!(
        field[1].pose.position,
        oag_core::math::Vec3::new(-5.0, 3.0, 8.0)
    );
    // The same reading `--pose-from` gives a row of the same basis.
    let frame_pose = oag_trace::replay::orientation_of_rows(
        oag_core::math::Vec3::X,
        oag_core::math::Vec3::Y,
        oag_core::math::Vec3::Z,
        oag_trace::replay::Basis::LeftUpForward,
    );
    assert_eq!(field[0].pose.orientation, frame_pose);
}

#[test]
fn a_field_rows_lean_and_roll_phase_are_read_when_both_columns_exist() {
    let text = format!("{},steer_lean,roll_phase\n1,Feisar,1,0,0,0,1,0,0,0,1,10,2.5,-30,0.5,-0.25\n2,Qirex,0,0,-1,0,1,0,1,0,0,-5,3,8,-0.1,0.0\n", FIELD.lines().nth(1).map(|_| "slot,team,left_x,left_y,left_z,up_x,up_y,up_z,fwd_x,fwd_y,fwd_z,pos_x,pos_y,pos_z").unwrap());
    let (_scratch, path) = fixture_file("field-lean", &text);
    let leans = pose::field_from_csv(&path)
        .expect("a field with lean columns")
        .leans();
    assert_eq!(leans.len(), 2);
    let first = leans[0].expect("slot 1 carries its lean");
    assert_eq!((first.steer_lean, first.roll_phase), (0.5, -0.25));
    assert_eq!(leans[1].expect("slot 2").steer_lean, -0.1);
    let (_scratch, nolean) = fixture_file("field-nolean", FIELD);
    let plain = pose::field_from_csv(&nolean).expect("an old field");
    assert_eq!(
        plain.leans(),
        vec![None, None],
        "an old file has no lean, not a zero one"
    );
}

#[test]
fn a_slot_zero_row_is_the_players_exact_pose() {
    let text = FIELD.replace(
        "\n1,Feisar",
        "\n0,Player,0,0,-1,0,1,0,1,0,0,7,8,9\n1,Feisar",
    );
    let (_scratch, path) = fixture_file("field-player", &text);
    let field = pose::field_from_csv(&path).expect("a field with a player row");
    let player = field.player.expect("slot 0 is the player");
    assert_eq!(player.position, oag_core::math::Vec3::new(7.0, 8.0, 9.0));
    assert_eq!(field.opponents.len(), 2, "the player is not an opponent");
    assert_eq!(field.opponents[0].team, "Feisar");
}

#[test]
fn a_field_of_the_player_alone_is_a_field() {
    // A Zone run has no opponents; `--field-warmup` still warms the player's exhaust.
    let text = "slot,team,left_x,left_y,left_z,up_x,up_y,up_z,fwd_x,fwd_y,fwd_z,pos_x,pos_y,pos_z,vel_x,vel_y,vel_z\n\
                0,Assegai,0,0,-1,0,1,0,1,0,0,7,8,9,10,0,0\n";
    let (_scratch, path) = fixture_file("field-player-alone", text);
    let field = pose::field_from_csv(&path).expect("a player-only field");
    assert!(field.opponents.is_empty());
    assert_eq!(
        field.velocities().expect("the player's velocity"),
        vec![oag_core::math::Vec3::new(10.0, 0.0, 0.0)]
    );
}

#[test]
fn a_field_with_a_gap_in_its_slots_is_refused() {
    let text = FIELD.replace("\n2,Qirex", "\n3,Qirex");
    let (_scratch, path) = fixture_file("field-gap", &text);
    let error = pose::field_from_csv(&path).expect_err("slot 3 follows slot 1");
    assert!(format!("{error:#}").contains("in order"), "{error:#}");
}

#[test]
fn a_hud_state_is_place_lap_and_two_clocks_in_ticks() {
    let hud = pose::parse_hud_state("6,1,30.0,31.5").expect("four values");
    assert_eq!(
        hud,
        race::CaptureHud {
            place: 6,
            lap: 1,
            lap_ticks: 1800,
            race_ticks: 1890,
            speed_kmh: None,
            shield_percent: None,
            best_lap_ticks: None,
            best_lap_centiseconds: None,
            boost_phase: None,
            autopilot_seconds: None,
            held_pickup: None,
            shield_flash: None,
            song: None,
            head_to_head: None,
            zone: None,
        }
    );
    assert_eq!(
        hud.autopilot_seconds, None,
        "the Autopilot countdown is its own flag, not a column"
    );
    let full = pose::parse_hud_state("5,2,21.0,31.0,571.5,99.0").expect("six values");
    assert_eq!(
        (full.speed_kmh, full.shield_percent),
        (Some(571.5), Some(99.0))
    );
    let best = pose::parse_hud_state("5,2,21.0,31.0,571.5,99.0,56.25").expect("seven values");
    assert_eq!(best.best_lap_ticks, Some(3375));
    // The original keeps a best lap in whole centiseconds, which a 60 Hz tick count cannot hold:
    // `56.34` is 3380.4 ticks, and the frame printed `0.56.34`.
    let hundredth = pose::parse_hud_state("5,2,21.0,31.0,571.5,99.0,56.34").expect("seven values");
    assert_eq!(hundredth.best_lap_centiseconds, Some(5634));
    let zone = pose::parse_hud_state("1,1,0,0,500.0,99.0,0,12,151921,2.5").expect("ten values");
    assert_eq!(
        zone.zone,
        Some(race::CaptureZone {
            zone: 12,
            score: Some(151_921),
            timer_seconds: Some(2.5)
        })
    );
    assert_eq!(best.zone, None);
    let none = pose::parse_hud_state("5,2,21.0,31.0,571.5,99.0,0").expect("seven values");
    assert_eq!(none.best_lap_ticks, None);
    assert!(pose::parse_hud_state("6,1,30.0").is_err());
    assert!(pose::parse_hud_state("0,1,3,3").is_err());
    assert!(pose::parse_hud_state("1,1,-3,3").is_err());
}

#[test]
fn a_head_to_head_pin_is_a_gap_and_who_leads() {
    let ahead = pose::parse_head_to_head("150,lead").expect("a gap and a leader");
    assert_eq!((ahead.gap, ahead.player_leads), (150.0, true));
    let behind = pose::parse_head_to_head(" 42.5 , trail ").expect("spaces are allowed");
    assert_eq!((behind.gap, behind.player_leads), (42.5, false));
    assert!(pose::parse_head_to_head("150").is_err());
    assert!(pose::parse_head_to_head("150,ahead").is_err());
    assert!(pose::parse_head_to_head("-3,lead").is_err());
}

#[test]
fn a_shield_flash_pin_is_the_timer_and_the_blink_accumulator() {
    let pin = pose::parse_shield_flash("0.1335, 0").expect("a timer and a blink");
    assert_eq!((pin.timer, pin.blink), (0.1335, 0.0));
    assert!(pose::parse_shield_flash("0.1335").is_err());
    assert!(pose::parse_shield_flash("x,0").is_err());
    assert!(pose::parse_shield_flash("-0.1,0").is_err());
}

/// One frame of the PSP's backdrop, to the nanosecond.
const BACKDROP_FRAME: f64 = 1001.0 / 30_000.0;

#[test]
fn the_menus_open_on_the_playhead_the_front_end_was_running() {
    // The bug this is here for: the boot sequence handed over a backdrop
    // that was 400 frames into its loop and the menus started a new one at
    // zero, so the picture jumped back to the start of the movie the instant
    // START was pressed.
    let mut running = frontend::Player::new(270, true, frontend::FRAME_RATE);
    for _ in 0..400 {
        running.update(BACKDROP_FRAME);
    }
    assert_eq!(running.position(), 400);

    let opened = menu_playhead(Some(running), 270, frontend::FRAME_RATE);
    assert_eq!(
        opened.position(),
        400,
        "the menus continue the playback rather than restarting it"
    );
    assert_eq!(opened.frame(), 400 % 270, "and it is mid-loop, not at zero");
    assert!(!opened.is_finished());
}

#[test]
fn a_playhead_carried_across_keeps_running_from_where_it_was() {
    // Not just the position at the handoff: the next frame after it has to
    // be the next frame of the same playback, wrap included.
    let mut running = frontend::Player::new(270, true, frontend::FRAME_RATE);
    for _ in 0..269 {
        running.update(BACKDROP_FRAME);
    }
    let mut opened = menu_playhead(Some(running), 270, frontend::FRAME_RATE);
    opened.update(BACKDROP_FRAME);
    assert_eq!(opened.position(), 270);
    assert_eq!(opened.frame(), 0, "it wraps rather than ending");
}

#[test]
fn with_nothing_to_carry_the_menus_start_the_loop_themselves() {
    // Leaving a race: the stage that owned the playhead is gone, and
    // `open_menus` restarts the feed to match this. See `menu_playhead`.
    let fresh = menu_playhead(None, 270, frontend::FRAME_RATE);
    assert_eq!(fresh.position(), 0);
    assert_eq!(fresh.frames(), 270);
    assert!(!fresh.is_finished(), "270 frames of loop are not an ending");
}

/// A `HeldFrame` distinguishable from any other by its index alone - the
/// picture is never inspected by [`backdrop_seed`], only carried.
fn held(index: usize) -> HeldFrame {
    HeldFrame {
        index,
        picture: movie::VideoFrame::default(),
    }
}

/// Task #8: `escape` -> menus used to show one to three black frames while a
/// freshly restarted feed produced its first picture, because nothing carried
/// a picture across the race the way the boot path already carried one from
/// the front end. `backdrop_seed` is the decision at the heart of the fix;
/// `Session::open_menus` is the GPU-touching caller around it, which is why
/// the assertions are on this pure core rather than on a live `Session`.
#[test]
fn escape_seeds_the_menus_from_the_race_side_backdrop_not_the_frontend_side_one() {
    let from_frontend = held(11);
    let from_race = held(22);
    let seeded = backdrop_seed(Some(&from_frontend), true, Some(&from_race))
        .expect("a race that carried a picture seeds one");
    assert_eq!(
        seeded.index, 22,
        "escape reads held_menu_backdrop, not the frontend's held_backdrop, \
         which is stale or absent once a race has run"
    );
}

#[test]
fn booting_into_the_menus_seeds_from_the_frontend_side_backdrop() {
    let from_frontend = held(11);
    let seeded = backdrop_seed(Some(&from_frontend), false, None)
        .expect("the boot path seeds from the front end's held frame");
    assert_eq!(seeded.index, 11);
}

#[test]
fn a_source_with_no_backdrop_seeds_nothing_on_either_path() {
    assert!(
        backdrop_seed(None, false, None).is_none(),
        "no front-end picture, boot path"
    );
    assert!(
        backdrop_seed(None, true, None).is_none(),
        "no held race picture, escape path"
    );
}

/// The two figures, and the three fields that follow from them.
#[test]
fn a_stated_conversion_state_is_read_as_the_worker_would_report_it() {
    let midway = parse_progress("37/115").expect("37 of 115");
    assert!(!midway.planning, "a stated total means planning is over");
    assert!(!midway.finished);
    assert_eq!((midway.done, midway.total), (37, 115));
    assert!(midway.current.is_some(), "something is converting");

    let done = parse_progress("115/115").expect("all of them");
    assert!(done.finished);
    assert_eq!(done.fraction(), 1.0);
    assert_eq!(done.current, None, "nothing is converting any more");
}

/// Every rejection names what to write instead, because the flag is typed
/// by hand and the shape is not guessable.
#[test]
fn a_state_that_is_not_two_numbers_is_refused() {
    for spec in ["37", "37/", "a/b", "37 115", ""] {
        let error = parse_progress(spec).expect_err("{spec} is not a state");
        assert!(error.to_string().contains("DONE/TOTAL"), "{spec}: {error}");
    }
    let error = parse_progress("200/115").expect_err("more than all of them");
    assert!(error.to_string().contains("more than all"), "{error}");
}

#[test]
fn a_missing_tick_is_an_error_that_names_the_range() {
    let (_scratch, path) = fixture_file("missing-tick", FIXTURE);
    let error = pose_from_trace(&path, 99, false, None).expect_err("tick 99 is not there");
    assert!(error.to_string().contains("no tick 99"), "{error}");
}

/// `--icon-size` is `requires = "write_icon"` with its own `default_value_t`,
/// which is the exact clap footgun where a defaulted arg counts as "present"
/// for requirement validation and every ordinary run - none of which pass
/// `--write-icon` - refuses to start. Clap 4 scopes `requires` to arguments
/// actually seen on the command line, so this passes today; it exists to
/// catch a clap upgrade (or a copy-pasted `requires` on some future flag)
/// that changes that.
#[test]
fn the_icon_flags_do_not_make_themselves_required() {
    Cli::try_parse_from(["oag-game"]).expect("no flags at all must still parse");
}

/// A group left out of `Cli`'s flattening drops its flags from the command line
/// without a compile error: nothing reads some of them but a script.
#[test]
fn every_flag_group_is_flattened_into_the_command() {
    use clap::CommandFactory as _;
    let command = Cli::command();
    command.clone().debug_assert();
    for id in [
        "no_video",
        "loading_screen",
        "no_effects",
        "fury_path",
        "size",
        "craft_source",
        "zone_stage",
        "force_shake",
        "anisotropy",
        "pose_from",
        "hud_state",
        "world_clock_offset",
        "flame_clock",
        "advert_seed",
        "pose_boost",
    ] {
        assert!(
            command.get_arguments().any(|arg| arg.get_id() == id),
            "--{} is not on the command line",
            id.replace('_', "-")
        );
    }
}

/// A one-page, one-row definition whose row is a binding for `button` -
/// [`menu::tests::an_unbound_button_draws_the_word_rather_than_nothing`]'s
/// fixture shape, reused here for `Session::maybe_begin_binding` rather than
/// for drawing.
fn binding_menu(button: &str) -> menu::Menu {
    let definition = menu::Definition::parse(
        &format!(
            r#"
            toml-schema = {{ location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }}
            root = "main"
            [[page]]
            id = "main"
            [[page.entry]]
            kind = "binding"
            label = "ROW"
            button = "{button}"
            "#
        ),
        &language::StringTable::default(),
    )
    .expect("a one-row binding definition parses");
    menu::Menu::new(definition)
}

#[test]
fn confirming_a_binding_row_starts_a_capture_for_its_button() {
    let menu = binding_menu("cross");
    let mut controls = Controls::without_pad();
    let mut awaiting = None;
    controls
        .buttons_mut()
        .begin_frame(oag_gameplay::input::Button::Cross.bit());

    Session::maybe_begin_binding(&mut awaiting, &mut controls, &menu);

    assert_eq!(awaiting, Some(oag_gameplay::input::Button::Cross));
}

#[test]
fn confirming_with_start_works_the_same_as_cross() {
    let menu = binding_menu("up");
    let mut controls = Controls::without_pad();
    let mut awaiting = None;
    controls
        .buttons_mut()
        .begin_frame(oag_gameplay::input::Button::Start.bit());

    Session::maybe_begin_binding(&mut awaiting, &mut controls, &menu);

    assert_eq!(awaiting, Some(oag_gameplay::input::Button::Up));
}

#[test]
fn nothing_pressed_leaves_the_capture_closed() {
    let menu = binding_menu("cross");
    let mut controls = Controls::without_pad();
    let mut awaiting = None;

    Session::maybe_begin_binding(&mut awaiting, &mut controls, &menu);

    assert_eq!(awaiting, None);
}

/// A capture already open must not be disturbed by a second confirm - holding
/// Cross down through the capture must not restart it against whatever row
/// the cursor has since moved to.
#[test]
fn a_capture_already_open_is_left_alone() {
    let menu = binding_menu("up");
    let mut controls = Controls::without_pad();
    controls
        .buttons_mut()
        .begin_frame(oag_gameplay::input::Button::Cross.bit());
    let mut awaiting = Some(oag_gameplay::input::Button::Circle);

    Session::maybe_begin_binding(&mut awaiting, &mut controls, &menu);

    assert_eq!(awaiting, Some(oag_gameplay::input::Button::Circle));
}

/// `app.rs` diverts every keyboard event away from `Controls::set_key` for as
/// long as a capture is open, so the key that confirmed this row never gets
/// to report its own release - the same failure `Keyboard::release_all`'s own
/// doc comment describes for a window losing focus while a key is held.
/// Without the release in `maybe_begin_binding`, Cross would still read held
/// on the very next tick's snapshot, with nobody touching a keyboard.
#[test]
fn opening_a_capture_releases_whatever_confirmed_it() {
    let menu = binding_menu("cross");
    let mut controls = Controls::without_pad();
    controls.set_key(&winit::keyboard::Key::Character("x".into()), true);
    controls
        .buttons_mut()
        .begin_frame(oag_gameplay::input::Button::Cross.bit());
    let mut awaiting = None;

    Session::maybe_begin_binding(&mut awaiting, &mut controls, &menu);
    assert_eq!(awaiting, Some(oag_gameplay::input::Button::Cross));

    let next_tick = controls.snapshot();
    assert!(
        !next_tick
            .buttons
            .is_held(oag_gameplay::input::Button::Cross),
        "the swallowed key-up must not leave Cross stuck held"
    );
}

#[test]
fn a_warm_up_needs_every_velocity_and_never_guesses_one() {
    let (_scratch, path) = fixture_file("field-novel", FIELD);
    let field = pose::field_from_csv(&path).expect("a field without velocities");
    assert!(field.velocities().is_err(), "no vel columns, no warm-up");

    let text = "\
slot,team,left_x,left_y,left_z,up_x,up_y,up_z,fwd_x,fwd_y,fwd_z,pos_x,pos_y,pos_z,vel_x,vel_y,vel_z
0,Player,0,0,-1,0,1,0,1,0,0,7,8,9,1,2,3
1,Feisar,1,0,0,0,1,0,0,0,1,10,2.5,-30,4,5,6
";
    let (_scratch, path) = fixture_file("field-vel", text);
    let velocities = pose::field_from_csv(&path)
        .and_then(|field| field.velocities())
        .expect("a complete field");
    assert_eq!(
        velocities,
        [
            oag_core::math::Vec3::new(1.0, 2.0, 3.0),
            oag_core::math::Vec3::new(4.0, 5.0, 6.0)
        ]
    );
}

#[cfg(feature = "dev-cli")]
#[test]
fn a_development_build_accepts_seed_and_give() {
    let cli = Cli::try_parse_from(["oag-game", "--race", "--seed", "7", "--give", "rocket"])
        .expect("dev-cli builds take --seed and --give");
    assert_eq!(cli.seed(), Some(7));
    assert_eq!(cli.give(), Some("rocket"));
    assert!(!cli.give_once(), "--give tops the slot up by default");
    let once = Cli::try_parse_from(["oag-game", "--race", "--give", "shield", "--give-once"])
        .expect("dev-cli builds take --give-once");
    assert!(once.give_once());
    assert!(Cli::try_parse_from(["oag-game", "--race", "--give-once"]).is_err());
}

#[cfg(feature = "dev-cli")]
#[test]
fn a_development_build_reads_the_struck_crafts_velocity() {
    let cli = Cli::try_parse_from([
        "oag-game",
        "--race",
        "--force-rocket-hit",
        "717:7",
        "--force-rocket-hit-velocity",
        "-88.5,11,55.25",
    ])
    .expect("a negative component parses");
    assert_eq!(
        crate::app::args::velocity(cli.force_rocket_hit_velocity()).expect("three numbers"),
        Some(oag_core::math::Vec3::new(-88.5, 11.0, 55.25))
    );
    for bad in ["88,11", "88,11,55,0", "88,x,55", "88,NaN,55"] {
        assert!(crate::app::args::velocity(Some(bad)).is_err(), "{bad}");
    }
    assert!(
        Cli::try_parse_from(["oag-game", "--race", "--force-rocket-hit-velocity", "1,2,3"])
            .is_err(),
        "the velocity needs a forced hit to apply to"
    );
}

#[cfg(feature = "dev-cli")]
#[test]
fn a_development_build_reads_a_forced_volley() {
    let cli = Cli::try_parse_from([
        "oag-game",
        "--race",
        "--force-rocket-hit-at",
        "709:525.15,-28.26,-34.80",
        "--force-rocket-hit-at",
        "714:533.12,-27.12,-27.35:2",
        "--force-rocket-hit-velocity",
        "89.3,13.9,96.8",
    ])
    .expect("two waves and their velocity, with no --force-rocket-hit");
    let waves = crate::app::args::rocket_hits_at(cli.force_rocket_hit_at()).expect("two waves");
    let wave = |tick, x, y, z, count| crate::race_capture::tick::ForcedRocketHit {
        tick,
        at: oag_core::math::Vec3::new(x, y, z),
        count,
    };
    assert_eq!(
        waves,
        [
            wave(709, 525.15, -28.26, -34.80, 1),
            wave(714, 533.12, -27.12, -27.35, 2),
        ]
    );
    for bad in [
        "709",
        "709:1,2",
        "x:1,2,3",
        "709:1,2,3:0",
        "709:1,2,3:two",
        "709:1,2,3:1:1",
        "709:1,NaN,3",
    ] {
        assert!(
            crate::app::args::rocket_hits_at(&[bad.to_string()]).is_err(),
            "{bad}"
        );
    }
    Cli::try_parse_from([
        "oag-game",
        "--race",
        "--force-rocket-hit",
        "9:1",
        "--force-rocket-hit-at",
        "9:1,2,3",
    ])
    .expect("the two forced hits go together");
}

#[cfg(feature = "dev-cli")]
#[test]
fn a_development_build_reads_a_launch_pose() {
    let pose = "717:344.28,-39.61,-147.97,0.446,0.241,-0.862,-0.211,0.964,0.161,0.870,0.110,0.481";
    let cli = Cli::try_parse_from([
        "oag-game",
        "--race",
        "--pose-hold",
        "--pose-hold-ticks",
        "--pose-hold-launch",
        pose,
    ])
    .expect("a launch pose with the every-tick hold");
    let launch = crate::app::args::pose_launch(cli.pose_hold_launch())
        .expect("twelve numbers")
        .expect("given");
    assert_eq!(launch.until, 717);
    assert_eq!(
        launch.pose.position(),
        oag_core::math::Vec3::new(344.28, -39.61, -147.97)
    );
    for bad in [
        "717",
        "717:1,2,3",
        "x:1,2,3,1,0,0,0,1,0,0,0,1",
        "717:1,2,3,1,0,0,0,1,0,0,0,NaN",
    ] {
        assert!(crate::app::args::pose_launch(Some(bad)).is_err(), "{bad}");
    }
    assert!(
        Cli::try_parse_from(["oag-game", "--race", "--pose-hold-launch", pose]).is_err(),
        "the launch pose needs the every-tick hold"
    );
}

#[cfg(not(feature = "dev-cli"))]
#[test]
fn a_release_build_rejects_seed_and_give() {
    for flag in [
        vec!["--seed", "7"],
        vec!["--give", "rocket"],
        vec!["--force-rocket-hit-at", "9:1,2,3"],
        vec![
            "--force-rocket-hit",
            "9:1",
            "--force-rocket-hit-velocity",
            "1,2,3",
        ],
    ] {
        let error = Cli::try_parse_from(["oag-game", "--race"].into_iter().chain(flag.clone()))
            .expect_err("a build without dev-cli has no such flag");
        assert_eq!(
            error.kind(),
            clap::error::ErrorKind::UnknownArgument,
            "{flag:?}"
        );
    }
}

#[test]
fn pose_parses_in_every_build() {
    Cli::try_parse_from(["oag-game", "--race", "--pose", "0,0,0"])
        .expect("--pose is a capture flag");
}

#[test]
fn a_run_with_no_window_opens_no_gamepad() {
    assert!(!handler::controls_for(true).pad().is_available());
}

/// The first-run name prompt opens only for a person at a plain launch: every capture, script,
/// trace, comparison or race flag is automation and never gets it.
#[test]
fn only_a_plain_launch_is_interactive() {
    assert!(
        Cli::try_parse_from(["oag-game"])
            .expect("parses")
            .is_interactive()
    );
    for flags in [
        &["--screenshot", "x.png"][..],
        &["--original-menu"],
        &["--race"],
        &["--dry-run"],
        &["--trace"],
        &["--script", "1:down"],
        &["--preseat"],
        &["--prefetch"],
        &["--probe-pad"],
        &["--until", "Home"],
    ] {
        let mut args = vec!["oag-game"];
        args.extend_from_slice(flags);
        let cli = Cli::try_parse_from(&args).expect("parses");
        assert!(!cli.is_interactive(), "{flags:?} is automation");
    }
}

#[test]
fn zone_bands_take_sixteen_levels_and_conflict_with_the_ramp() {
    let levels = (0..16)
        .map(|i| format!("0.{i:02}"))
        .collect::<Vec<_>>()
        .join(",");
    let cli = Cli::try_parse_from(["oag-game", "--race", "--zone-bands", &levels])
        .expect("sixteen levels parse");
    let bands = cli.race_debug.zone_bands.expect("the flag was given");
    assert!((bands[15] - 0.15).abs() < 1e-6);
    assert_eq!(cli.race_debug.zone_bands_raw, None);

    let short = (0..15).map(|_| "0.5").collect::<Vec<_>>().join(",");
    for bad in [short.as_str(), "NaN,0.5", "-0.5,0.5"] {
        Cli::try_parse_from(["oag-game", "--race", "--zone-bands", bad])
            .expect_err("a wrong count, NaN or a negative level is refused");
    }
    let error = Cli::try_parse_from([
        "oag-game",
        "--race",
        "--zone-bands",
        &levels,
        "--zone-spectrum-test",
    ])
    .expect_err("the ramp and the original's bands are two feeds");
    assert_eq!(error.kind(), clap::error::ErrorKind::ArgumentConflict);
    let error = Cli::try_parse_from(["oag-game", "--race", "--zone-bands-raw", &levels])
        .expect_err("raw levels alone mean nothing");
    assert_eq!(
        error.kind(),
        clap::error::ErrorKind::MissingRequiredArgument
    );
}

const HUD_PINS: [&[&str]; 7] = [
    &["--hud-state", "5,2,29.4,39.3,562.9,99.4,56.34"],
    &["--hud-state", "1,1,0,0", "--hud-boost-phase", "0.5"],
    &["--hud-state", "1,1,0,0", "--hud-autopilot", "5"],
    &["--hud-state", "1,1,0,0", "--hud-pickup", "Turbo"],
    &["--hud-state", "1,1,0,0", "--hud-song", "Title"],
    &["--hud-state", "1,1,0,0", "--hud-head-to-head", "150,lead"],
    &["--hud-state", "1,1,0,0", "--hud-shield-flash", "0.1335,0"],
];

const WEATHER_PINS: [&[&str]; 3] = [
    &["--weather-off"],
    &["--weather-lens-dry"],
    &["--weather-mist", "0.3,0,0,0,0,0,0,0,0.5,0,0,0,0,0,0"],
];

const CERT_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Every route that is a race a person plays or joins: a menu launch, `--race`, `--drive`,
/// `--connect` and `--online`. None passes `--screenshot`.
fn live_routes() -> Vec<Vec<&'static str>> {
    vec![
        vec![],
        vec!["--race"],
        vec!["--drive", "down"],
        vec!["--connect", "host:1", "--cert-hash", CERT_HASH],
        vec!["--online", "host", "--lobby-hash", CERT_HASH],
    ]
}

#[test]
fn a_hud_pin_without_a_capture_is_refused_on_every_live_route() {
    for route in live_routes() {
        for pin in HUD_PINS.iter().chain(&WEATHER_PINS) {
            let args = std::iter::once("oag-game")
                .chain(route.iter().copied())
                .chain(pin.iter().copied());
            let error = Cli::try_parse_from(args)
                .map(|_| ())
                .expect_err(&format!("{route:?} with {pin:?} must not parse"));
            let text = error.to_string();
            let (kind, named) = match route.first() {
                None | Some(&"--race") => (
                    clap::error::ErrorKind::MissingRequiredArgument,
                    "--screenshot",
                ),
                Some(flag) => (clap::error::ErrorKind::ArgumentConflict, *flag),
            };
            assert_eq!(error.kind(), kind, "{route:?} with {pin:?}: {text}");
            assert!(
                text.contains(named),
                "{route:?} with {pin:?} was refused for another reason: {text}"
            );
        }
    }
}

#[test]
fn a_hud_pin_is_refused_on_a_captured_network_race() {
    for route in [
        ["--connect", "host:1", "--cert-hash", CERT_HASH],
        ["--online", "host", "--lobby-hash", CERT_HASH],
    ] {
        let error = Cli::try_parse_from(
            [
                "oag-game",
                "--screenshot",
                "out.png",
                "--hud-state",
                "1,1,0,0",
            ]
            .into_iter()
            .chain(route),
        )
        .map(|_| ())
        .expect_err("a network race is never pinned");
        assert_eq!(error.kind(), clap::error::ErrorKind::ArgumentConflict);
        assert!(error.to_string().contains(route[0]), "{error}");
    }
}

#[test]
fn a_weather_pin_is_refused_on_a_captured_network_race() {
    for pin in WEATHER_PINS {
        let error = Cli::try_parse_from(
            [
                "oag-game",
                "--screenshot",
                "out.png",
                "--connect",
                "host:1",
                "--cert-hash",
                CERT_HASH,
            ]
            .into_iter()
            .chain(pin.iter().copied()),
        )
        .map(|_| ())
        .expect_err("a network race is never pinned");
        assert_eq!(error.kind(), clap::error::ErrorKind::ArgumentConflict);
    }
}

#[test]
fn a_capture_with_no_weather_flag_pins_nothing() {
    let cli = Cli::try_parse_from(["oag-game", "--race", "--screenshot", "out.png"]).unwrap();
    assert_eq!(cli.weather.pin().unwrap(), None);
}

#[test]
fn the_weather_flags_reach_the_pin() {
    let cli = Cli::try_parse_from([
        "oag-game",
        "--race",
        "--screenshot",
        "out.png",
        "--weather-lens-dry",
        "--weather-mist",
        "0.3,0.25,1,2,3,4,0.5,0.6,0.75,5,6,7,8,0.1,0.2",
    ])
    .unwrap();
    let pin = cli.weather.pin().unwrap().expect("a pin");
    assert!(pin.lens_dry && !pin.off);
    let mist = pin.mist.expect("mist");
    assert_eq!(mist.opacity, 0.3);
    assert_eq!(mist.layers[0].phase, 0.25);
    assert_eq!(mist.layers[0].turn, [3.0, 4.0]);
    assert_eq!(mist.layers[1].phase, 0.75);
    assert_eq!(mist.layers[1].offset, [0.1, 0.2]);
}

/// `psp-pulse-pair.py`'s argv shape for a posed race shot: the pins reach `race::Options`.
#[test]
fn a_pair_scripts_capture_still_pins_the_hud() {
    let cli = Cli::try_parse_from([
        "oag-game",
        "disc.chd",
        "--race",
        "--track",
        r"Data\Environments\16_Track\track.vex",
        "--pose-from",
        "pose.csv",
        "--pose-tick",
        "0",
        "--hud-state",
        "5,2,29.4,39.3,562.9,99.4,56.34",
        "--hud-pickup",
        "Turbo",
        "--hud-boost-phase",
        "0.457",
        "--hud-head-to-head",
        "150,trail",
        "--hud-shield-flash",
        "0.1335,0",
        "--ticks",
        "0",
        "--screenshot",
        "ours.png",
    ])
    .expect("a pair script's capture parses");
    let hud = capture_hud(&cli)
        .expect("the pins are valid")
        .expect("a capture with --hud-state pins the HUD");
    assert_eq!((hud.place, hud.lap), (5, 2));
    assert_eq!(hud.boost_phase, Some(0.457));
    assert!(hud.held_pickup.is_some());
    assert_eq!(hud.shield_flash.map(|pin| pin.timer), Some(0.1335));
    assert!(hud.head_to_head.is_some_and(|pin| !pin.player_leads));
}

#[test]
fn a_run_without_the_pins_has_no_pinned_hud() {
    let cli = Cli::try_parse_from(["oag-game", "--race", "--screenshot", "out.png"])
        .expect("an ordinary capture parses");
    assert!(capture_hud(&cli).expect("nothing to parse").is_none());
}

#[test]
fn a_forced_shot_position_reads_its_tick_and_point_and_refuses_anything_else() {
    use crate::app::args::shot_at;
    assert_eq!(
        shot_at(Some("766:-137.17,-49.55,-175.12")).expect("parses"),
        Some((766, oag_core::math::Vec3::new(-137.17, -49.55, -175.12)))
    );
    assert_eq!(shot_at(None).expect("absent"), None);
    for bad in ["766", "766:1,2", "x:1,2,3", "-137,-49,-175"] {
        assert!(shot_at(Some(bad)).is_err(), "{bad}");
    }
}

/// `--camera-shape` reads back the nine numbers a shot's flags write, and refuses a matrix that
/// flattens the picture.
#[test]
fn a_camera_shape_is_read_back_as_its_columns() {
    let shape =
        oag_core::math::Mat3::from_cols_array(&[0.995, 0.0, 0.0, 0.0, 0.995, 0.0, 0.0, 0.1, 1.0]);
    let text = crate::shot_meta::list(&shape.to_cols_array());
    assert_eq!(pose::parse_camera_shape(&text).expect("parses"), shape);
    assert!(pose::parse_camera_shape("1,0,0,0,1,0,0,0").is_err());
    assert!(pose::parse_camera_shape("0,0,0,0,0,0,0,0,0").is_err());
}
