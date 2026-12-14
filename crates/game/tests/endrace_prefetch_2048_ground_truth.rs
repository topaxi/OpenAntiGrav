//! 2048's end-of-race pages are read and built on the EndRace worker while the race runs, so
//! the finishing frame only words the result (`docs/rendering/frame-thread-cpu.md`,
//! "2048's end-of-race pages").

/// A 2048 race wrecked to its end logs the worker's line before the race's finishing line,
/// and the pages open.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_2048_pages_are_built_before_the_race_finishes() {
    let Some(image) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("endrace-prefetch-2048");
    let log = scratch.join("state.jsonl");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(&image)
        .args([
            "--no-audio",
            "--no-effects",
            "--no-soundtrack",
            "--no-intro",
        ])
        .args([
            "--drive",
            "boot; until stage=race within 6000; ticks 600; wreck; \
             until endrace=other within 3000",
        ])
        .arg("--state-log")
        .arg(&log)
        .env("RUST_LOG", "oag_game=debug,oag_thread=debug")
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .env("OAG_MODS", scratch.join("no-mods"))
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .current_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .output()
        .expect("running oag-game");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");

    let line = |needle: &str| stderr.lines().position(|line| line.contains(needle));
    let built = line("endrace: the touch pages are built").expect("the pages are built");
    let finished = line("race finished").expect("the race finishes");
    // The pages upload their own textures: the front end's whole sheet (40 Mpx) cost the
    // race's first frames.
    let (width, height) = stderr
        .lines()
        .find_map(|line| {
            line.split_once("endrace: the touch sheet is ")?
                .1
                .split_once('x')
        })
        .expect("the sheet's size is logged");
    let texels =
        width.parse::<u64>().expect("a width") * height.trim().parse::<u64>().expect("a height");
    assert!(texels < 4_000_000, "the pages upload {width}x{height}");
    // A debug build reports the reads of the thread that draws frames; the finishing frame's
    // screens make none (`docs/architecture/frame-thread-reads.md`).
    if cfg!(debug_assertions) {
        assert!(
            line("frame-thread reads are reported from here").is_some(),
            "nothing marked the thread that draws frames"
        );
        // The control for the absence below: this walk's menu boot does read on the frame.
        assert!(
            line("frame-thread read: ").is_some(),
            "no read was reported at all"
        );
        let endrace: Vec<&str> = stderr
            .lines()
            // The call site alone: the file named in brackets may sit anywhere.
            .filter_map(|line| line.split_once("frame-thread read:")?.1.split(" (").next())
            .filter(|site| site.contains("endrace"))
            .collect();
        assert!(endrace.is_empty(), "the finishing frame read: {endrace:#?}");
    }
    assert!(
        built < finished,
        "the pages were built on the finishing frame (line {built} against {finished})"
    );
}
