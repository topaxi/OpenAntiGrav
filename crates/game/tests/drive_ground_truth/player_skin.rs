//! A picture in the skin folder is a row of Ship Select and the paint of the race that follows,
//! on both Pulse discs (`docs/gameplay/player-skins.md`).

/// Puts one picture in the profile's own skin folder, takes Ship Select to it and into a race.
fn drive_a_picked_skin(image: &str, tag: &str) {
    let Some(image) = oag_testdata::image(image) else {
        return;
    };
    let scratch = oag_testdata::scratch::dir(&format!("drive-{tag}"));
    let folder = scratch.join("data/oag/skins/wipeout-pulse/Feisar");
    std::fs::create_dir_all(&folder).expect("the skin folder");
    let pixels: Vec<u8> = [200u8, 30, 30, 255].repeat(256 * 256);
    std::fs::write(
        folder.join("Loud.png"),
        oag_texture::png::encode_rgba(256, 256, &pixels),
    )
    .expect("writing the picture");

    let run = super::drive_in(
        scratch,
        "state.jsonl",
        &image,
        "boot; select racebox; press cross; until page=race; select launch_race; press cross; \
         until screen=picker within 600; press cross; until screen.id=ship-select; \
         select Feisar; until screen.preview=Feisar within 3600; \
         press right; press right; press right; ticks 30; press cross; \
         until stage=race within 6000; config graphics.perf_overlay=fps",
        None,
        &[(
            "RUST_LOG",
            "oag_game=debug,oag_raceplay=debug,oag_livery=debug",
        )],
        &[],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    assert!(
        race_flew_it(&run.stderr()),
        "the race flew no player skin:\n{}",
        run.stderr()
    );

    // The next launch: Ship Select opens on the pick, so a bare confirm flies it again.
    const AGAIN: &str = "boot; select racebox; press cross; until page=race; \
        select launch_race; press cross; until screen=picker within 600; press cross; \
        until screen.id=ship-select; until screen.preview=Feisar within 3600; press cross; \
        until stage=race within 6000";
    let again = super::drive_again(run, &image, AGAIN, LOG);
    assert!(again.output.status.success(), "{}", again.why_not_success());
    assert!(
        race_flew_it(&again.stderr()),
        "the pick was not remembered:\n{}",
        again.stderr()
    );

    // The file gone: the same pick races the normal paint and says why at debug level only.
    std::fs::remove_file(
        again
            .profile
            .join("data/oag/skins/wipeout-pulse/Feisar/Loud.png"),
    )
    .expect("removing the picture");
    let gone = super::drive_again(again, &image, AGAIN, LOG);
    assert!(gone.output.status.success(), "{}", gone.why_not_success());
    let stderr = gone.stderr();
    assert!(!race_flew_it(&stderr), "{stderr}");
    assert!(stderr.contains("racing the normal paint"), "{stderr}");
    assert!(!stderr.contains("[ERROR"), "{stderr}");
}

const LOG: &[(&str, &str)] = &[(
    "RUST_LOG",
    "oag_game=debug,oag_raceplay=debug,oag_livery=debug",
)];

/// Whether the race's own hull took the picture: a preview's report line starts with `preview `.
fn race_flew_it(stderr: &str) -> bool {
    stderr.lines().any(|line| {
        line.contains("Loud.png: player skin at 256x256")
            && !line.contains("preview ")
            && !line.contains(" 0 texture slot(s)")
    })
}

#[test]
#[ignore = "needs a disc image"]
fn a_skin_picked_in_ship_select_flies_on_psp() {
    drive_a_picked_skin("data/images/pulse-psp-eu.chd", "player-skin-psp");
}

#[test]
#[ignore = "needs a disc image"]
fn a_skin_picked_in_ship_select_flies_on_ps2() {
    drive_a_picked_skin("data/images/pulse-ps2-eu.chd", "player-skin-ps2");
}
