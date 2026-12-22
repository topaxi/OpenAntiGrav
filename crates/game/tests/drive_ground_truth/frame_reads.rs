//! The menus and a race read nothing on the thread that draws them: a debug build logs
//! `frame-thread read:` for every disc, archive or file read it makes there
//! (`oag_thread::frame`, `docs/architecture/frame-thread-reads.md`), so a walk that opens the
//! screens and races to the results must log none. Dropping a worker here turns a line up.

use std::path::PathBuf;

use super::{drive_with, hd, official_remix, pulse};

fn pure() -> Option<PathBuf> {
    oag_testdata::exact("data/images/pure-psp-eu.chd")
}

fn vita() -> Option<PathBuf> {
    oag_testdata::exact("data/extracted/vita/PCSF00007")
}

/// 2048 boots into its own front end and its first event, wrecked and raced out to the end
/// pages and back to the campaign map.
const VITA: &str = "boot; until stage=race within 3000; ticks 300; wreck; ticks 900; \
     press cross; ticks 60; press cross; ticks 60; press cross; ticks 120; press cross; \
     ticks 200; press cross; ticks 200";

/// The lines a run logged for reads made on the frame thread.
pub(super) fn frame_reads(stderr: &str) -> Vec<&str> {
    stderr
        .lines()
        .filter(|line| line.contains("frame-thread read:"))
        .collect()
}

/// The menu pages, then a race wrecked through to the end screens.
const PULSE: &str = "boot; SHOTS drop DROPPED; ticks 60; key; ticks 3; \
     select records; press cross; ticks 60; press circle; ticks 30; \
     select replays; press cross; ticks 60; press circle; ticks 30; \
     select options; press cross; until page=options; set language=French; \
     until background_reads=idle within 3000; ticks 60; press circle; ticks 60; \
     select campaign; press cross; until screen=campaign within 3000; ticks 60; \
     press circle; ticks 60; \
     select racebox; press cross; until page=race; set race.mode=single_race; \
     select launch_race; press cross; until screen=picker within 900; select 03_Track; \
     press cross; until screen.id=ship-select within 900; select Feisar; press cross; \
     until stage=race within 6000; ticks 600; wreck; ticks 900; press cross; ticks 120";

/// RACE REMIX's rows, listed from every disc on the search path, and a launch off them.
const REMIX: &str = "boot; select remix; press cross; until page=oag.remix/remix; \
     until background_reads=idle within 3000; ticks 60; \
     set \"mod.oag.remix.track_title=Wipeout Pure\"; set \"mod.oag.remix.craft_title=Wipeout HD\"; \
     until background_reads=idle within 3000; ticks 30; \
     set mod.oag.remix.team=Piranha; ticks 30; \
     set \"mod.oag.remix.track_title=Wipeout Pulse\"; set \"mod.oag.remix.craft_title=Wipeout Pulse\"; \
     ticks 30; select launch_remix; press cross; until stage=race within 6000";

/// HD's campaign screens, and a race through to the end screens.
const HD: &str = "boot; until stage=menu within 3000; \
     select campaign; press cross; until screen=campaign within 3000; ticks 60; press cross; \
     ticks 120; press cross; ticks 120; press circle; ticks 60; press circle; ticks 60; \
     press circle; ticks 60; select racebox; press cross; \
     until page=race; select launch_race; press cross; until screen=picker within 900; \
     press cross; until screen.id=ship-select within 900; press cross; \
     until stage=race within 6000; ticks 600; wreck; until endrace=other within 30000; \
     ticks 60; press cross; ticks 120";

/// Pure's chain, moving the cursor over its art, and a race to its own end pages.
const PURE: &str = "boot; select campaign; press cross; until screen=pure-chain within 3000; \
     ticks 60; press down; ticks 60; press cross; ticks 60; press down; ticks 60; \
     press triangle; ticks 30; press triangle; ticks 30; \
     select racebox; press cross; until page=race; select launch_race; press cross; \
     until screen=picker within 900; press cross; until screen.id=ship-select within 900; \
     press cross; until stage=race within 6000; ticks 600; wreck; ticks 900; press cross; \
     ticks 120";

fn assert_reads_nothing(image: Option<PathBuf>, tag: &str, script: &str) {
    let Some(image) = image else { return };
    // No mod campaigns, or RACE CAMPAIGN opens a picker of them first.
    let mods = oag_testdata::scratch::dir(&format!("frame-reads-mods-{tag}"));
    // A screen filter of the player's, so the folder is read, and a file to drop on the window.
    let profile = oag_testdata::scratch::dir(&format!("frame-reads-profile-{tag}"));
    let shaders = profile.join("oag/shaders");
    std::fs::create_dir_all(&shaders).expect("the profile's shaders folder");
    std::fs::write(shaders.join("mine.wgsl"), "// not a filter\n").expect("a user file");
    let dropped = profile.join("dropped.png");
    std::fs::write(&dropped, b"not a screenshot of ours").expect("a file to drop");
    // The screen filters are re-read on every 60th drawn frame, and only a shot draws one.
    let shot = profile.join("shot.png");
    let shots = format!("screenshot {}; ", shot.display()).repeat(61);
    let script = script
        .replace("SHOTS", &shots)
        .replace("DROPPED", dropped.to_str().expect("a UTF-8 path"));
    let run = drive_with(
        &image,
        tag,
        &script,
        None,
        &[
            ("OAG_MODS", mods.to_str().expect("a UTF-8 path")),
            ("XDG_CONFIG_HOME", profile.to_str().expect("a UTF-8 path")),
        ],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let stderr = run.stderr();
    assert_eq!(frame_reads(&stderr), Vec::<&str>::new(), "{tag}");
}

#[test]
#[ignore = "needs a Pulse disc image in data/images/"]
fn pulses_menus_and_race_read_nothing_on_the_frame() {
    assert_reads_nothing(pulse(), "frame-reads-pulse", PULSE);
}

#[test]
#[ignore = "needs a Pulse disc image in data/images/ and the official mods"]
fn remixs_rows_and_launch_read_nothing_on_the_frame() {
    let Some(image) = pulse() else { return };
    if !official_remix() {
        return;
    }
    let run = drive_with(&image, "frame-reads-remix", REMIX, None, &[]);
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let stderr = run.stderr();
    assert_eq!(frame_reads(&stderr), Vec::<&str>::new());
}

#[test]
#[ignore = "needs an HD disc image in data/images/"]
fn hds_campaign_screens_read_nothing_on_the_frame() {
    assert_reads_nothing(hd(), "frame-reads-hd", HD);
}

#[test]
#[ignore = "needs a Pure disc image in data/images/"]
fn pures_chain_and_race_read_nothing_on_the_frame() {
    assert_reads_nothing(pure(), "frame-reads-pure", PURE);
}

#[test]
#[ignore = "needs the decrypted 2048 package in data/extracted/vita/"]
fn vitas_race_and_map_read_nothing_on_the_frame() {
    assert_reads_nothing(vita(), "frame-reads-vita", VITA);
}

/// A mod switched on the MODS page: the menus' lists are read again, through the new set.
#[test]
#[ignore = "needs a Pulse disc image in data/images/ and the official mods"]
fn a_mod_switch_reads_the_menus_lists_again() {
    let Some(image) = pulse() else { return };
    if !official_remix() {
        return;
    }
    let reads = |script: &str, tag: &str| {
        let run = drive_with(&image, tag, script, None, &[("RUST_LOG", "oag_game=debug")]);
        assert!(run.output.status.success(), "{}", run.why_not_success());
        run.stderr()
            .lines()
            .filter(|line| line.contains("reading it for the menus' lists"))
            .count()
    };
    let visit = "select remix; press cross; until page=oag.remix/remix; \
                 until background_reads=idle within 3000; press circle; until page=main; ";
    let switch = "select mods; press cross; until page=mods; select oag.hillside; press cross; \
                  until page=mod_detail; set mods.enabled=off; ticks 30; press circle; \
                  until page=mods; press circle; until page=main; ";
    let once = reads(&format!("boot; {visit}{visit}"), "lists-once");
    let twice = reads(&format!("boot; {visit}{switch}{visit}"), "lists-twice");
    assert!(once > 0);
    assert_eq!(
        twice,
        once * 2,
        "one read a source before the switch and one after"
    );
}
