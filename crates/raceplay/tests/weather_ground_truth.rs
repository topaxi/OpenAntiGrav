//! Which circuits author a `<Weather>` element, pinned against the discs.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay weather_ground_truth:: --run-ignored all
//! ```
//!
//! `TrackStartup_Parse`'s `LevelFx` branch builds `Weather_Construct`'s node
//! from it. Only Outpost 7 (`07_Track`, snow) and Fort Gale (`14_Track`, rain
//! and its lens) author one on the PSP; the PS2 disc authors the same two and
//! a third (`11_Track`). See
//! `docs/ghidra/functions/psp-pulse-usa/weather.md`.

use oag_tables::trackstartup::TrackStartup;

fn weather_circuits(image: &str) -> Option<Vec<(String, String, Option<String>)>> {
    let path = oag_testdata::image(image)?;
    let mut archives = oag_pulse::open(path.to_str().expect("utf-8 path")).expect("open");
    let mut found = Vec::new();
    for n in 1..=16 {
        let name = format!(r"Data\Environments\{n:02}_Track\trackstartup.xml");
        let Ok(blob) = archives.read_name(&name) else {
            continue;
        };
        let manifest = TrackStartup::parse(&String::from_utf8_lossy(&blob));
        if let Some(weather) = manifest.weather {
            found.push((
                format!("{n:02}"),
                weather.env_psys.unwrap_or_default(),
                weather.screen_psys,
            ));
        }
    }
    Some(found)
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn only_outpost_seven_and_fort_gale_author_weather_on_the_psp() {
    let Some(found) = weather_circuits("pulse-psp-usa.chd") else {
        return;
    };
    assert_eq!(
        found,
        [
            ("07".to_string(), r"data\psys\WO_SNOW.POB".to_string(), None),
            (
                "14".to_string(),
                r"data\psys\WO_RAIN.POB".to_string(),
                Some(r"data\psys\WO_RAIN_LENS.POB".to_string())
            ),
        ]
    );
}

/// The PS2 disc authors the same element with the same attributes, and one
/// circuit more: `11_Track`, which the PSP disc does not ship. Outpost 7 and
/// Fort Gale are the same on both.
#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn the_ps2_disc_authors_the_same_element_and_a_third_circuit() {
    let Some(found) = weather_circuits("pulse-ps2-eu.chd") else {
        return;
    };
    let names: Vec<&str> = found.iter().map(|(n, _, _)| n.as_str()).collect();
    assert_eq!(names, ["07", "11", "14"]);
    assert_eq!(found[1].1, r"data\psys\WO_RAIN.POB");
    assert_eq!(found[1].2.as_deref(), Some(r"data\psys\WO_RAIN_LENS.POB"));
}

mod race {
    use oag_fx::psys::field::Frame;
    use oag_gameplay::PlayerInputs;
    use oag_raceplay as race;
    use oag_raceplay::{scenery_fx::Weather, scenery_fx::weather::Setup};

    fn load(track: &str) -> Option<race::Loaded> {
        let image = oag_testdata::image("pulse-psp-usa.chd")?;
        Some(
            race::load(&race::Options {
                source: image.display().to_string(),
                class: "VENOM".to_string(),
                mode: oag_race::Mode::TimeTrial,
                track: Some(format!(r"Data\Environments\{track}")),
                no_effects: true,
                ..race::Options::default()
            })
            .expect("loading the race"),
        )
    }

    fn weather_after(track: &str, ticks: u32) -> Option<(bool, bool, usize)> {
        let loaded = load(track)?;
        let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
        for _ in 0..ticks {
            race.tick(&PlayerInputs::none());
        }
        let weather = race.scenery_fx().weather();
        Some((
            weather.is_authored(),
            weather.is_playing(),
            weather.pool().alive_count(),
        ))
    }

    /// Fort Gale's rain keeps 32 drops alive - 8 a tick for the 4 ticks of a
    /// drop's life, read live. Outpost 7's snow keeps all 64 of its flakes,
    /// as the original's pool does: `WO_SNOW` emits one burst and its
    /// particles are immortal (flag `0x800`), so without that law the pool is
    /// empty five ticks in. A circuit that authors no weather plays none.
    #[test]
    #[ignore = "needs data/images/pulse-psp-usa.chd"]
    fn the_two_circuits_play_their_weather_and_the_rest_do_not() {
        let Some((authored, playing, rain)) = weather_after(r"14_Track\track_reversed.vex", 90)
        else {
            return;
        };
        assert!(authored && playing, "Fort Gale authors rain");
        assert!(
            (28..=32).contains(&rain),
            "{rain} raindrops alive; the original holds 32"
        );
        let (authored, playing, snow) = weather_after(r"07_Track\track.vex", 92).expect("image");
        assert!(authored && playing, "Outpost 7 authors snow");
        assert_eq!(snow, 64, "the original holds 64 flakes, read live");
        let (authored, playing, none) = weather_after(r"01_Track\track.vex", 90).expect("image");
        assert!(
            !authored && !playing && none == 0,
            "Basilico has no weather"
        );
    }

    /// The mode is held state, switched on a section change only: the first
    /// frame leaves "covered" (the startup section is below zero) for an open
    /// section, a covered one puts the field at its anchor, and leaving it puts
    /// the field back on the camera.
    #[test]
    #[ignore = "needs data/images/pulse-psp-usa.chd"]
    fn the_field_sits_at_the_anchor_only_while_the_camera_is_in_a_covered_section() {
        let Some(loaded) = load(r"14_Track\track_reversed.vex") else {
            return;
        };
        let setup: Setup = loaded.view.scenery_fx.weather.clone().expect("weather");
        let covered = setup.anchors.first().expect("an anchor").section;
        let open = (0..64u8)
            .find(|s| !setup.anchors.iter().any(|a| a.section == *s))
            .expect("an open section");
        let mut weather = Weather::new(Some(setup));
        let library = &loaded.view.effects;
        let camera = Frame::IDENTITY;
        let step = |weather: &mut Weather, section: u8| {
            weather.advance(library, 1.0 / 60.0, camera, i32::from(section));
        };
        step(&mut weather, open);
        assert!(!weather.is_anchored(), "an open section rides the camera");
        for _ in 0..3 {
            step(&mut weather, open);
        }
        step(&mut weather, covered);
        assert!(weather.is_anchored(), "a covered section holds the anchor");
        step(&mut weather, covered);
        assert!(
            weather.is_anchored(),
            "and keeps it while the section holds"
        );
        step(&mut weather, open);
        assert!(!weather.is_anchored(), "leaving it returns to the camera");
    }

    /// Fort Gale's lens: eased up to three drops a tick in the open (`4`
    /// is its target and the integer part never reaches it), switched off
    /// 0.3 s after cover is entered with its drops given long lives, and on
    /// again - with the long lives kept - when it is left.
    #[test]
    #[ignore = "needs data/images/pulse-psp-usa.chd"]
    fn the_lens_rains_in_the_open_and_dries_under_cover() {
        let Some(loaded) = load(r"14_Track\track_reversed.vex") else {
            return;
        };
        let setup: Setup = loaded.view.scenery_fx.weather.clone().expect("weather");
        let covered = setup.anchors.first().expect("an anchor").section;
        let open = (0..64u8)
            .find(|s| !setup.anchors.iter().any(|a| a.section == *s))
            .expect("an open section");
        let mut weather = Weather::new(Some(setup));
        let library = &loaded.view.effects;
        let camera = Frame::IDENTITY;
        let dt = 1.0 / 60.0;
        for _ in 0..90 {
            weather.advance(library, dt, camera, i32::from(open));
        }
        let lens = weather.lens();
        assert!(lens.is_loaded() && lens.is_emitting());
        assert_eq!(lens.per_emission(), 3, "4 * (1 - 0.975^90) = 3.6");
        assert!(lens.alive_count() > 20, "{} drops", lens.alive_count());

        weather.advance(library, dt, camera, i32::from(covered));
        assert_eq!(weather.lens().target(), 0.0);
        assert!(weather.lens().is_emitting(), "it runs on for 0.3 s");
        for _ in 0..30 {
            weather.advance(library, dt, camera, i32::from(covered));
        }
        assert!(!weather.lens().is_emitting(), "and then stops");
        for _ in 0..200 {
            weather.advance(library, dt, camera, i32::from(covered));
        }
        assert_eq!(weather.lens().alive_count(), 0, "80 ticks of life, drained");

        weather.advance(library, dt, camera, i32::from(open));
        assert_eq!(weather.lens().target(), 4.0);
        assert!(weather.lens().is_emitting());
    }

    /// Ours, chosen (enhanced weather): the lens's drops slide outward while boosting and the
    /// original's law is untouched without it. A twin that is never asked to boost matches
    /// one told `false` bit for bit; a boosting one spreads its drops from the centre, and
    /// settles back once released.
    #[test]
    #[ignore = "needs data/images/pulse-psp-usa.chd"]
    fn the_lens_drops_slide_outward_while_boosting() {
        let Some(loaded) = load(r"14_Track\track_reversed.vex") else {
            return;
        };
        let setup: Setup = loaded.view.scenery_fx.weather.clone().expect("weather");
        let open = (0..64u8)
            .find(|s| !setup.anchors.iter().any(|a| a.section == *s))
            .expect("an open section");
        let library = &loaded.view.effects;
        let (camera, dt) = (Frame::IDENTITY, 1.0 / 60.0);
        let mut plain = Weather::new(Some(setup.clone()));
        let mut told_off = Weather::new(Some(setup.clone()));
        let mut boosted = Weather::new(Some(setup));
        for _ in 0..90 {
            for w in [&mut plain, &mut told_off, &mut boosted] {
                w.advance(library, dt, camera, i32::from(open));
            }
        }
        for _ in 0..30 {
            told_off.set_lens_boosting(false);
            boosted.set_lens_boosting(true);
            for w in [&mut plain, &mut told_off, &mut boosted] {
                w.advance(library, dt, camera, i32::from(open));
            }
        }
        let (a, b, c) = (plain.lens(), told_off.lens(), boosted.lens());
        assert_eq!(a.alive_count(), b.alive_count());
        assert_eq!(a.mean_radius().to_bits(), b.mean_radius().to_bits());
        assert_eq!(b.boost(), 0.0);
        assert!(c.boost() > 0.9, "eased in: {}", c.boost());
        assert!(
            c.mean_radius() > a.mean_radius() * 1.3,
            "boosting {} vs plain {}",
            c.mean_radius(),
            a.mean_radius()
        );
        boosted.set_lens_boosting(false);
        for _ in 0..90 {
            plain.advance(library, dt, camera, i32::from(open));
            boosted.advance(library, dt, camera, i32::from(open));
        }
        assert_eq!(boosted.lens().boost(), 0.0, "settles back");
    }

    /// The mist overlay at the start line, read live 2026-10-04 on PPSSPP:
    /// Fort Gale White starts in an open section with the opacity at its
    /// `Alpha` of `0.3`; Outpost 7 White starts in section 1, covered, its
    /// target `0` and the opacity eased to `4e-8`. Without the cover edge the
    /// Outpost 7 start would sit at `0.3` too.
    #[test]
    #[ignore = "needs data/images/pulse-psp-usa.chd"]
    fn the_mist_is_on_at_fort_gales_start_and_off_at_outpost_7s() {
        let Some(loaded) = load(r"14_Track\track_reversed.vex") else {
            return;
        };
        let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
        for _ in 0..300 {
            race.tick(&PlayerInputs::none());
        }
        let weather = race.scenery_fx().weather();
        let mist = weather.mist().expect("Fort Gale authors the mist");
        assert!((mist.opacity() - 0.3).abs() < 1e-6, "{}", mist.opacity());
        assert!(mist.vertices(0.6249, 1.0).is_some());

        let loaded = load(r"07_Track\track.vex").expect("image");
        let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
        for _ in 0..300 {
            race.tick(&PlayerInputs::none());
        }
        let weather = race.scenery_fx().weather();
        let mist = weather.mist().expect("Outpost 7 authors the mist");
        assert_eq!(weather.section(), 1, "the start line is in section 1");
        assert!(mist.opacity() < 1e-3, "{}", mist.opacity());
    }

    /// A capture's pin ([`race::CaptureWeather`]) changes only what it names, and an empty one
    /// changes nothing: a race that is not pinned draws what it always drew.
    #[test]
    #[ignore = "needs data/images/pulse-psp-usa.chd"]
    fn a_weather_pin_changes_only_what_it_names() {
        let Some(loaded) = load(r"14_Track\track_reversed.vex") else {
            return;
        };
        let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
        for _ in 0..120 {
            race.tick(&PlayerInputs::none());
        }
        let drawn = |race: &race::Race| {
            let weather = race.scenery_fx().weather();
            let (mut additive, mut over) = (Vec::new(), Vec::new());
            weather.extend_vertices(
                &mut additive,
                &mut over,
                Frame::IDENTITY,
                oag_core::math::Vec3::X,
                oag_core::math::Vec3::Y,
                oag_fx::psys::Cull::NONE,
            );
            let mist = weather.mist().and_then(|m| m.vertices(0.6249, 1.0));
            (
                format!("{additive:?}{over:?}"),
                format!("{mist:?}"),
                weather.lens().alive_count(),
            )
        };
        let (sprites, mist, drops) = drawn(&race);
        assert!(drops > 0 && !sprites.is_empty());

        race.pin_weather(&race::CaptureWeather::default());
        assert_eq!(drawn(&race), (sprites.clone(), mist.clone(), drops));

        race.pin_weather(&race::CaptureWeather {
            lens_dry: true,
            ..race::CaptureWeather::default()
        });
        let (dry_sprites, dry_mist, dry_drops) = drawn(&race);
        assert_eq!((dry_drops, &dry_mist), (0, &mist));
        assert_ne!(dry_sprites, sprites, "the drops left the frame");

        let layer = oag_fx::mist::PinnedLayer {
            phase: 0.25,
            scroll: [0.1, 0.2],
            turn: [0.0, 0.0],
            offset: [0.3, 0.4],
        };
        race.pin_weather(&race::CaptureWeather {
            mist: Some(race::CaptureMist {
                opacity: 0.2,
                layers: [
                    layer,
                    oag_fx::mist::PinnedLayer {
                        phase: 0.75,
                        ..layer
                    },
                ],
            }),
            ..race::CaptureWeather::default()
        });
        assert_eq!(
            race.scenery_fx().weather().mist().map(|m| m.opacity()),
            Some(0.2)
        );
        assert_ne!(drawn(&race).1, mist, "the mist takes the pinned layers");

        race.pin_weather(&race::CaptureWeather {
            off: true,
            ..race::CaptureWeather::default()
        });
        let (none_sprites, none_mist, _) = drawn(&race);
        assert_eq!(
            (none_sprites.as_str(), none_mist.as_str()),
            ("[][]", "None")
        );
    }
}
