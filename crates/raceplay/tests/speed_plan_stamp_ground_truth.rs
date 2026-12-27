//! Which race a stored speed plan is for: the stamp its bytes begin with
//! (`oag_raceplay`'s `speed_plan/baked.rs`). When a craft is put back is part of what a plan is
//! learned with, so a plan from under other clocks is refused, and the races whose clocks never
//! changed keep every stored plan.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.
#![cfg(feature = "baked-plans")]

use oag_race::recovery::ResetTriggers;
use oag_raceplay as race;

/// The default race of a title, on the image each stamp below was taken from.
fn options(title: &str) -> Option<race::Options> {
    let source = match title {
        "pulse" => oag_testdata::image("data/images/pulse-psp-usa.chd"),
        "pure" => oag_testdata::image("data/images/pure-psp-eu.chd"),
        "hd" => oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso"),
        "2048" => oag_testdata::exact("data/extracted/vita/PCSF00007"),
        "omega" => oag_testdata::image("data/images/omega-ps4-eu.pkg"),
        other => panic!("{other} is no title"),
    }?;
    Some(race::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        seed: Some(1),
        no_effects: true,
        ..race::Options::default()
    })
}

/// The race of `options`, on `triggers` where given. The original's driver flies it, so that
/// writing its plans out learns none: the stamp is the grid's either way.
fn start(options: &race::Options, triggers: Option<ResetTriggers>) -> race::Race {
    let mut loaded =
        race::load_sim(options).unwrap_or_else(|e| panic!("{}: {e:#}", options.source));
    if let Some(triggers) = triggers {
        loaded.setup.reset_triggers = triggers;
    }
    let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    assert!(race.core.sim.use_original_ai(None, 1), "{}", options.source);
    race
}

fn written(race: &mut race::Race) -> Vec<u8> {
    race.core.export_speed_plans().expect("writing the plans")
}

/// The stamp at the head of written plans, a varint of seven bits a byte.
fn stamp(bytes: &[u8]) -> u64 {
    let mut stamp = 0;
    for (index, byte) in bytes.iter().enumerate() {
        stamp |= u64::from(byte & 0x7f) << (7 * index);
        if byte & 0x80 == 0 {
            return stamp;
        }
    }
    panic!("no stamp in {} bytes", bytes.len());
}

/// The stamps of plans stored before the clocks were part of them: where the clocks are Pulse's
/// they still hold, so a port keeps the plans it has.
#[test]
#[ignore = "needs a disc image; see the module docs"]
fn the_older_titles_plans_keep_their_stamps() {
    const STAMPS: [(&str, Option<&str>, u64); 5] = [
        ("pulse", Some("03_Track"), 0x0593_2390_a049_e4de),
        ("pulse", Some("07_Track"), 0xcad9_dca0_3aee_9712),
        ("pulse", Some("16_Track"), 0xf4b1_150c_276f_f7f3),
        ("pure", None, 0xd9dd_ac3d_b297_5312),
        ("hd", None, 0xac31_5980_34cd_7214),
    ];
    for (title, circuit, before) in STAMPS {
        let Some(mut options) = options(title) else {
            continue;
        };
        options.track = circuit.map(|id| format!(r"Data\Environments\{id}\track.vex"));
        let found = stamp(&written(&mut start(&options, None)));
        assert_eq!(found, before, "{title} {circuit:?}: {found:#018x}");
    }
}

/// A plan stored for a race of 2048's or Omega's from under Pulse's clocks carries the stamp it
/// always had, and the race of today refuses it.
#[test]
#[ignore = "needs a disc image; see the module docs"]
fn a_plan_from_under_the_old_clocks_is_refused() {
    for (title, before) in [
        ("2048", 0xbd2d_0dd2_777d_7568),
        ("omega", 0x6fe4_a0fd_0806_2cfc),
    ] {
        let Some(options) = options(title) else {
            continue;
        };
        let stored = written(&mut start(&options, Some(ResetTriggers::PULSE)));
        assert_eq!(stamp(&stored), before, "{title}: {:#018x}", stamp(&stored));
        let mut today = start(&options, None);
        let refused = today.core.import_speed_plans(&stored);
        assert!(refused.is_err(), "{title}: raced on the old clocks' plans");
        let own = written(&mut start(&options, None));
        today.core.import_speed_plans(&own).expect(title);
    }
}

/// A track file's own time in the air makes its plans its own, on a Pulse disc too; the four
/// seconds the disc gives anyway change nothing.
#[test]
#[ignore = "needs a disc image; see the module docs"]
fn a_track_files_own_time_in_the_air_is_part_of_the_stamp() {
    let hillside = "assets/mods/examples/hillside/tracks/hillside.track.toml";
    let (Some(mut options), Some(file)) = (options("pulse"), oag_testdata::exact(hillside)) else {
        return;
    };
    let track = oag_trackfile::read(&file).expect("Hillside reads").track;
    let dir = oag_testdata::scratch::dir("speed-plan-stamp");
    for entry in std::fs::read_dir(file.parent().expect("a folder")).expect("its files") {
        let path = entry.expect("a file").path();
        if path.extension().is_some_and(|e| e == "png") {
            std::fs::copy(&path, dir.join(path.file_name().expect("a name"))).expect("copied");
        }
    }
    let mut with = |air_seconds: Option<f32>| {
        let manifest = dir.join("hillside.track.toml");
        let track = oag_trackfile::Track {
            air_seconds,
            ..track.clone()
        };
        oag_trackfile::write(&track, &manifest).expect("writable");
        options.foreign_track = Some(manifest);
        let mut race = start(&options, None);
        let plans = written(&mut race);
        (race, plans)
    };
    let (mut plain, unset) = with(None);
    let (_, four) = with(Some(4.0));
    let (mut longer, six) = with(Some(6.0));
    let (_, seven) = with(Some(7.0));
    assert_eq!(stamp(&four), stamp(&unset), "the disc's own four seconds");
    assert_ne!(stamp(&six), stamp(&unset));
    assert_ne!(stamp(&six), stamp(&seven));
    assert!(longer.core.import_speed_plans(&unset).is_err());
    assert!(plain.core.import_speed_plans(&six).is_err());
    longer.core.import_speed_plans(&six).expect("its own plans");
}
