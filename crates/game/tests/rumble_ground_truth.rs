//! A disc's rumble pattern, read by the probe's own reader and played by the
//! player, on HD/Fury's real image.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game rumble_ground_truth:: --run-ignored all
//! ```
//!
//! What only real data says: the path spellings `oag_raceplay::rumble_library::disc_pattern`
//! tries resolve a pattern in HD's archive, and the player plays the file's own
//! bytes out under HD's small-motor law.

use oag_input::rumble::{Mode, Player, StepContext};
use oag_tables::rumble::{Kind, Library};

fn hd() -> Option<oag_assets::Archives> {
    let image = oag_testdata::image("hdfury-ps3-eu-dec.iso")?;
    Some(
        oag_source::title::open_source(&image.to_string_lossy(), Vec::new(), Vec::new())
            .expect("HD opens")
            .archives,
    )
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_plays_its_own_missile_pattern_under_the_ps3_law() {
    let Some(mut archives) = hd() else { return };
    let pattern = oag_raceplay::rumble_library::disc_pattern(&mut archives, "Missile_Fired_Rumble")
        .expect("the disc has it");
    assert_eq!(pattern.kind, Kind::OneShot);
    let (large, small) = (pattern.large.clone(), pattern.small.clone());
    assert!(!large.is_empty() && small.iter().any(|&b| b != 0));

    let law = Mode::Original
        .law(oag_game::rumble::original_law(oag_hd::TITLE.rumble))
        .expect("HD's original plays patterns");
    let mut library = Library::new();
    library.insert("missile", pattern);
    let mut player = Player::new(library, law);
    assert!(player.one_shot(0, None));
    let ctx = StepContext {
        race: true,
        ..StepContext::default()
    };
    for (frame, &want) in large.iter().enumerate() {
        let motors = player.step(ctx);
        assert_eq!(motors.large, want, "large, frame {frame}");
        let on = small.get(frame).copied().unwrap_or(0) != 0;
        assert_eq!(
            motors.small,
            if on { 255 } else { 0 },
            "small, frame {frame}"
        );
    }
    assert_eq!(player.step(ctx), oag_input::rumble::Motors::OFF);
    assert_eq!(player.active_voices(), 0);
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn a_name_the_disc_does_not_have_is_refused_by_name() {
    let Some(mut archives) = hd() else { return };
    let err = oag_raceplay::rumble_library::disc_pattern(&mut archives, "No_Such_Pattern")
        .expect_err("not on the disc");
    assert!(err.to_string().contains("No_Such_Pattern"), "{err}");
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn pulse_has_no_patterns_and_its_original_offers_none() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let mut opened =
        oag_source::title::open_source(&image.to_string_lossy(), Vec::new(), Vec::new())
            .expect("Pulse opens");
    assert!(
        oag_raceplay::rumble_library::disc_pattern(&mut opened.archives, "Missile_Fired_Rumble")
            .is_err()
    );
    assert_eq!(
        Mode::Original.law(oag_game::rumble::original_law(opened.title.rumble)),
        None
    );
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn every_pattern_the_disc_numbers_is_fired_or_unfired_with_a_reason() {
    use oag_input::rumble::map::{UNFIRED, pattern_names};
    let Some(mut archives) = hd() else { return };
    let mut names: Vec<&str> = pattern_names()
        .chain(UNFIRED.iter().map(|(n, _)| *n))
        .collect();
    names.sort_unstable();
    let total = names.len();
    names.dedup();
    assert_eq!(names.len(), total, "a pattern is both fired and unfired");
    for name in &names {
        oag_raceplay::rumble_library::disc_pattern(&mut archives, name)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    assert_eq!(
        names.len(),
        64,
        "ids 0..=64 span 65 slots with 64 files (id 11 has none)"
    );
}

/// 2048 ships HD's 69 files and Omega reads them; both resolve every mapped
/// pattern through the same loader, so the map plays 2048's own files
/// (inherited from Omega) and Omega's (`docs/gameplay/rumble.md`, "Provenance
/// per title").
#[test]
#[ignore = "needs data/images/omega-ps4-eu.pkg and data/extracted/vita/PCSF00007"]
fn omega_and_2048_resolve_every_mapped_pattern_through_the_same_loader() {
    let extracted = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted");
    let omega = oag_testdata::image("omega-ps4-eu.pkg");
    let vita = extracted.join("vita/PCSF00007");
    let sources = [
        ("omega-ps4-eu.pkg", omega),
        ("2048 extracted", vita.exists().then_some(vita)),
    ];
    for (image, path) in sources {
        let Some(path) = path else {
            continue;
        };
        let mut opened =
            oag_source::title::open_source(&path.to_string_lossy(), Vec::new(), Vec::new())
                .unwrap_or_else(|e| panic!("{image}: {e:#}"));
        let mut missing = Vec::new();
        for name in oag_input::rumble::map::pattern_names() {
            if oag_raceplay::rumble_library::disc_pattern(&mut opened.archives, name).is_err() {
                missing.push(name);
            }
        }
        assert!(missing.is_empty(), "{image}: not found: {missing:?}");
        println!("{image}: all mapped patterns resolve");
    }
}

mod library {
    use oag_input::rumble::map::pattern_names;

    fn open(image: &str) -> Option<oag_assets::Archives> {
        let image = oag_testdata::image(image)?;
        Some(
            oag_source::title::open_source(&image.to_string_lossy(), Vec::new(), Vec::new())
                .expect("the title opens")
                .archives,
        )
    }

    fn distinct() -> usize {
        pattern_names().count()
    }

    fn load(image: &str) -> Option<(oag_tables::rumble::Library, Vec<String>)> {
        let mut archives = open(image)?;
        let mut report = Vec::new();
        let library = oag_raceplay::rumble_library::load(&mut archives, &mut report);
        Some((library, report))
    }

    #[test]
    #[ignore = "needs data/images/pulse-psp-eu.chd"]
    fn pulse_plays_every_mapped_pattern_from_our_own_fallback() {
        let Some((library, report)) = load("pulse-psp-eu.chd") else {
            return;
        };
        assert_eq!(library.len(), distinct(), "{report:?}");
        assert!(report[0].contains(&format!(
            "patterns {} from this project's own fallback",
            distinct()
        )));
    }

    #[test]
    #[ignore = "needs data/images/pure-psp-eu.chd"]
    fn pure_plays_every_mapped_pattern_from_our_own_fallback() {
        let Some((library, report)) = load("pure-psp-eu.chd") else {
            return;
        };
        assert_eq!(library.len(), distinct(), "{report:?}");
    }

    #[test]
    #[ignore = "needs data/images/pulse-ps2-eu.chd"]
    fn pulse_ps2_has_the_same_library_as_the_psp() {
        let Some((ps2, _)) = load("pulse-ps2-eu.chd") else {
            return;
        };
        let Some((psp, _)) = load("pulse-psp-eu.chd") else {
            return;
        };
        assert_eq!(ps2, psp);
    }

    /// The fallback answers only a name the disc lacks: on HD every mapped name is the disc's.
    #[test]
    #[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
    fn hd_keeps_its_own_patterns_over_ours() {
        let Some((_, report)) = load("hdfury-ps3-eu-dec.iso") else {
            return;
        };
        assert!(report[0].contains("from the disc"), "{report:?}");
        assert!(!report[0].contains("overrides"), "{report:?}");
    }
}

mod race {
    use oag_gameplay::PlayerInputs;
    use oag_input::rumble::{MotorOutput, Motors};
    use oag_physics::collide::Surface;
    use std::path::PathBuf;

    #[derive(Default)]
    struct Recorder {
        sent: Vec<Motors>,
        silenced: u32,
    }

    impl MotorOutput for Recorder {
        fn set(&mut self, _seat: usize, motors: Motors) {
            self.sent.push(motors);
        }
        fn silence(&mut self) {
            self.silenced += 1;
        }
    }

    type Fired = Vec<(&'static str, u32)>;

    /// `tower` has the most surface-3 triangles of any 2048 base-package
    /// circuit; Altima, the default, has none.
    const TOWER_2048: &str = r"Data\art\published\environments\tower\track.vex";
    const TOWER_OMEGA: &str = r"Data\Environments2048\tower\track.vex";

    /// The first magstrip the craft crosses, read off its own mag-lock blend:
    /// contact begins on the first tick it leaves zero and ends on the first
    /// tick it falls. The pad's three voices must start on those ticks.
    #[derive(Debug, Default)]
    struct Strip {
        entered: Option<usize>,
        left: Option<usize>,
        previous: f32,
    }

    impl Strip {
        fn check(&mut self, tick: usize, blend: f32, fired: &Fired) {
            if self.left.is_some() {
                return;
            }
            if self.entered.is_none() && blend > 0.0 {
                self.entered = Some(tick);
            }
            if self.entered.is_some() && blend < self.previous {
                self.left = Some(tick);
            }
            self.previous = blend;
            let count = |name| {
                fired
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map_or(0, |(_, c)| *c)
            };
            let entered = u32::from(self.entered.is_some());
            let left = u32::from(self.left.is_some());
            assert_eq!(
                count("enter_mag_rumble"),
                entered,
                "tick {tick}: enter starts with the contact, not before (blend {blend})"
            );
            assert_eq!(count("travel_mag_rumble"), entered, "tick {tick}: travel");
            assert_eq!(
                count("exit_mag_rumble"),
                left,
                "tick {tick}: exit starts as the contact ends (blend {blend})"
            );
        }
    }

    struct Flight {
        fired: Fired,
        pad: Recorder,
        strip: Strip,
        /// The circuit authors a magstrip collider.
        has_strips: bool,
    }

    /// A lone craft on the autopilot for `ticks`, its pad recorded under `token`
    /// and held to its first magstrip on every tick.
    fn fly(
        image: PathBuf,
        track: Option<&str>,
        title: &oag_title::Title,
        token: &str,
        ticks: usize,
    ) -> Option<Flight> {
        let loaded = oag_raceplay::load(&oag_raceplay::Options {
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            mode: oag_race::Mode::TimeTrial,
            seed: Some(1),
            track: track.map(str::to_string),
            ..oag_raceplay::Options::default()
        })
        .expect("the race loads");
        let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
        race.core.sim.set_autopilot(true);
        let mut out = Recorder::default();
        let rumbler = oag_game::rumble::Rumbler::new(&race, token, title.rumble);
        if matches!(token, "none" | "original") {
            assert!(rumbler.is_none(), "{token} plays nothing");
            return None;
        }
        let mut rumbler = rumbler
            .unwrap_or_else(|| panic!("{} arms rumble from our fallback patterns", title.name));
        let has_strips = race
            .core
            .sim
            .collision()
            .colliders()
            .iter()
            .any(|c| c.surface() == Surface::MagFloor);
        let mut strip = Strip::default();
        for tick in 0..ticks {
            race.tick(&PlayerInputs::none());
            rumbler.tick(&race, false, &mut out);
            race.core.sim.drain_cues();
            let blend = race.core.sim.world.ships[0].physics.mag_lock_blend;
            strip.check(tick, blend, &rumbler.fired());
        }
        let fired = rumbler.fired();
        rumbler.stop(&mut out);
        Some(Flight {
            fired,
            pad: out,
            strip,
            has_strips,
        })
    }

    fn assert_rumbles(
        image: Option<PathBuf>,
        track: Option<&str>,
        title: &oag_title::Title,
        ticks: usize,
    ) -> Option<Flight> {
        let flight = fly(image?, track, title, "ps4", ticks)?;
        let fired = &flight.fired;
        assert!(!fired.is_empty(), "no pattern fired in {ticks} ticks");
        assert!(flight.pad.sent.iter().any(|m| m.large > 0), "{fired:?}");
        assert_eq!(flight.pad.silenced, 1, "the race's end silences the pad");
        eprintln!("{} fired {fired:?}, {:?}", title.name, flight.strip);
        Some(flight)
    }

    fn assert_crosses_a_strip(flight: Option<Flight>) {
        let Some(flight) = flight else { return };
        assert!(flight.has_strips);
        assert!(flight.strip.entered.is_some(), "never reached a magstrip");
        assert!(flight.strip.left.is_some(), "never left the magstrip");
    }

    #[test]
    #[ignore = "needs data/images/pulse-psp-eu.chd"]
    fn a_pulse_race_rumbles_from_our_own_patterns() {
        let image = oag_testdata::image("pulse-psp-eu.chd");
        assert_crosses_a_strip(assert_rumbles(image, None, oag_pulse::TITLE, 3000));
    }

    #[test]
    #[ignore = "needs data/images/pulse-ps2-eu.chd"]
    fn a_pulse_ps2_race_rumbles_from_our_own_patterns() {
        let image = oag_testdata::image("pulse-ps2-eu.chd");
        assert_crosses_a_strip(assert_rumbles(image, None, oag_pulse::TITLE, 3000));
    }

    /// Pure authors no magstrip collision, so the strip's three patterns never play.
    #[test]
    #[ignore = "needs data/images/pure-psp-eu.chd"]
    fn a_pure_race_rumbles_from_our_own_patterns() {
        let image = oag_testdata::image("pure-psp-eu.chd");
        let Some(flight) = assert_rumbles(image, None, oag_pure::TITLE, 3000) else {
            return;
        };
        assert!(!flight.has_strips, "Pure authors no Mag Floor Collision");
        assert_eq!(flight.strip.entered, None);
    }

    #[test]
    #[ignore = "needs the extracted Vita package in data/extracted/vita"]
    fn a_2048_race_rumbles_over_towers_magstrip() {
        let image = oag_testdata::exact("data/extracted/vita/PCSF00007");
        assert_crosses_a_strip(assert_rumbles(
            image,
            Some(TOWER_2048),
            oag_2048::TITLE,
            5600,
        ));
    }

    #[test]
    #[ignore = "needs the extracted PS4 packages in data/extracted/ps4"]
    fn an_omega_race_rumbles_over_towers_magstrip() {
        let image = oag_testdata::exact("data/extracted/ps4");
        assert_crosses_a_strip(assert_rumbles(
            image,
            Some(TOWER_OMEGA),
            oag_omega::TITLE,
            5600,
        ));
    }

    #[test]
    #[ignore = "needs data/images/pulse-psp-eu.chd"]
    fn the_none_setting_and_original_play_nothing_on_pulse() {
        let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
            return;
        };
        for token in ["none", "original"] {
            assert!(
                fly(image.clone(), None, oag_pulse::TITLE, token, 10).is_none(),
                "{token}"
            );
        }
    }
}
