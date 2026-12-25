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
         until stage=race within 6000",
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
    let stderr = run.stderr();
    // A preview's report line starts with `preview `; this is the race's own hull.
    let painted = stderr.lines().any(|line| {
        line.contains("Loud.png: player skin at 256x256")
            && !line.contains("preview ")
            && !line.contains(" 0 texture slot(s)")
    });
    assert!(painted, "the race flew no player skin:\n{stderr}");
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
