//! Wipeout 2048's `XP` and `OBJECTIVE` lines on the extracted package: a campaign event draws the
//! first and neither draws the second; a DLC circuit raced without one draws neither.
//!
//! **`#[ignore]`d and never run in CI.** It needs the extracted Vita packages, base, patch and DLC1,
//! under `data/extracted/vita/PCSF00007`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/vita_2048_hud_event_ground_truth::/)'
//! ```
//!
//! The law is `Hud_BindWidgets` (`0x81192cd0`), which binds the current `SP.xml` event at `hud+4`:
//! `docs/ghidra/functions/vita-2048-eu-v104/race-hud-selection.md`. The originals this is checked
//! against are `data/reference/compare-page/2048-vita/empire-climb` (an event: `XP 0`, no
//! `OBJECTIVE`) and `dlc-vineta-k` (the HD Campaign's Uplift Race: neither).
//!
//! What this fails on: dropping `ViewSetup::campaign_event` from `load_event`, dropping either of
//! `text_for`'s two gates, or a layout that stops authoring the widgets (the vacuity guards).
//!
//! The DLC load also checks the composite's exposure keys
//! ([`the_pack_copy_sets_the_exposure_held_for_a_comparison`]): one load serves both claims.

use std::path::{Path, PathBuf};

use oag_ui::frontend::Draw;

const VINETA_K: &str = r"Data\art\published\DLC1\environments\Vineta_K\track.vex";

fn source() -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita/PCSF00007");
    if path.join("base/PSP2/data.psarc").exists() && path.join("dlc1/PSP2/dlc1.psarc").exists() {
        return Some(path);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but {} is missing",
        path.display()
    );
    println!("skipping: {} not complete", path.display());
    None
}

fn options(source: &Path) -> oag_raceplay::Options {
    oag_raceplay::Options {
        source: source.display().to_string(),
        seed: Some(1),
        no_effects: true,
        ..oag_raceplay::Options::default()
    }
}

/// Every `HUD`-font string the loaded race's first frame draws, and whether the layout authors
/// the two widgets at all.
fn first_frame(loaded: oag_raceplay::Loaded) -> (Vec<String>, bool, bool) {
    let race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    frame_of(&race, &loaded.hud)
}

/// [`first_frame`] of a race already started, as it stands now.
fn frame_of(race: &oag_raceplay::Race, hud: &oag_hud::Assets) -> (Vec<String>, bool, bool) {
    let readout = race.readout();
    let context = hud.context().expect("the layout parses");
    let authored = (
        context.layout.label("RaceXPTxt").is_some(),
        context.layout.label("ObjectiveTxt").is_some(),
    );
    let text = oag_hud::draw_list(&context, &readout)
        .hud_text
        .iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    (text, authored.0, authored.1)
}

/// `2048 - Event 1` authors a pass objective and no `m_options`: the original draws `XP` and no
/// `OBJECTIVE`, and so do we, because `load_event` says an event exists. The same load serves
/// [`a_paid_award_raises_the_authored_plus_line`].
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_campaign_event_draws_xp_and_no_objective() {
    let Some(source) = source() else { return };
    // Also holds the event load, and the race the load thread starts for a forked circuit's
    // speed plans, inside their stack budget (`oag_testdata::stack`).
    let loaded = oag_testdata::stack::within_load_stack_budget(|| {
        let loaded =
            oag_raceplay::load_event(&options(&source), "2048 - Event 1").expect("it loads");
        let course = loaded.setup.course.as_ref().expect("a course");
        assert!(!course.routes().is_empty(), "2048 - Event 1 is forked");
        drop(oag_raceplay::Race::start(
            loaded.setup.clone(),
            loaded.view.clone(),
            loaded.modules.clone(),
        ));
        loaded
    });
    assert!(loaded.campaign_2048_event.is_some());
    assert!(loaded.view.campaign_event);
    let progress = loaded
        .campaign_2048_event
        .clone()
        .expect("the event carries progress");
    let hud = loaded.hud;
    let race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    let (text, xp_authored, objective_authored) = frame_of(&race, &hud);
    assert!(xp_authored && objective_authored, "the layout authors both");
    assert!(text.iter().any(|text| text == "XP"), "{text:?}");
    assert!(
        !text.iter().any(|text| text.contains("OBJECTIVE")),
        "{text:?}"
    );
    a_paid_award_raises_the_authored_plus_line(race, &hud, &progress);
}

/// The DLC's Vineta K raced as the HD Campaign's Race is: no event object. Neither line draws,
/// as in the original's frame, and the rest of the HUD does.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_dlc_circuit_raced_with_no_event_draws_neither() {
    let Some(source) = source() else { return };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        track: Some(VINETA_K.to_string()),
        team: Some("Feisar".to_string()),
        mode: oag_race::Mode::SingleRace,
        exposure_hold: Some(1.15),
        no_effects: true,
        ..options(&source)
    })
    .expect("the DLC circuit loads");
    the_pack_copy_sets_the_exposure_held_for_a_comparison(&loaded);
    assert!(loaded.campaign_2048_event.is_none());
    assert!(!loaded.view.campaign_event);
    let (text, xp_authored, objective_authored) = first_frame(loaded);
    assert!(xp_authored && objective_authored, "the layout authors both");
    assert!(!text.iter().any(|text| text == "XP"), "{text:?}");
    assert!(
        !text.iter().any(|text| text.contains("OBJECTIVE")),
        "{text:?}"
    );
    assert!(
        text.iter().any(|text| text == "POS"),
        "the place still draws: {text:?}"
    );
}

/// Vineta K's exposure keys come from `dlc1.psarc`'s copy of its `track.EnvSettings` (scale 0.5,
/// max 8, gate 0.3), not the base `data.psarc`'s (0.6, 12, 0.2): the original's setters read the
/// pack's on that circuit (`docs/ghidra/functions/vita-2048-eu-v104/exposure.md`). The comparison
/// switch `Options::exposure_hold` lands as a held exposure.
fn the_pack_copy_sets_the_exposure_held_for_a_comparison(loaded: &oag_raceplay::Loaded) {
    use oag_post::wo_composite::{Exposure, Params};
    assert_eq!(
        loaded.wo_composite,
        Some(Params {
            exposure_scale: 0.5,
            exposure_max: 8.0,
            exposure_speed: 0.05,
            bloom_factor: 0.2,
            bloom_gate: 0.3,
            exposure: Exposure::Held(1.15),
        }),
        "{:#?}",
        loaded.report
    );
}

/// The HD Campaign's Zone event reads `Zone_HUD_HD.xml`, which authors the `SCORE` readout top
/// centre and `SpeedClass`/`Zone Txt`/`ZonePlus0` bottom left (the original's frames
/// `67-zone-grid`/`68-zone-5`); the native `Zone_HUD.xml` authors none of them. Fails if
/// `Options::add_on_campaign` stops selecting the layout.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn the_hd_campaigns_zone_reads_its_hd_layout() {
    let Some(source) = source() else { return };
    let load = |campaign: Option<&str>| {
        oag_raceplay::load(&oag_raceplay::Options {
            track: Some(VINETA_K.to_string()),
            team: Some("Feisar".to_string()),
            mode: oag_race::Mode::Zone,
            add_on_campaign: campaign.map(str::to_string),
            no_effects: true,
            ..options(&source)
        })
        .expect("the DLC circuit loads")
    };
    let authored = |loaded: &oag_raceplay::Loaded| {
        let layout = loaded.hud.context().expect("the layout parses").layout;
        ["Score", "SpeedClass", "Zone Txt", "ZonePlus0"].map(|name| layout.label(name).is_some())
    };
    let native = load(None);
    assert_eq!(authored(&native), [false; 4], "{:#?}", native.report);
    let hd = load(Some("HD"));
    assert!(
        hd.report
            .iter()
            .any(|line| line.contains("Zone_HUD_HD.xml")),
        "{:#?}",
        hd.report
    );
    assert_eq!(authored(&hd), [true; 4], "{:#?}", hd.report);
    the_zone_line_names_the_class_in_the_players_language(&hd);
    the_zone_score_is_up_before_the_first_zone(&hd);
    the_zone_medal_badge_follows_the_cells_targets(&hd);
}

/// `HUD_medals_HD.xml`'s `RaceMedalImage`: nothing below the cell's bronze zone, then each
/// tier's own picture on the same rectangle, and none in a race with no cell. The HD cell's
/// Easy targets are zones 10, 9 and 8.
fn the_zone_medal_badge_follows_the_cells_targets(loaded: &oag_raceplay::Loaded) {
    let context = loaded.hud.context().expect("the layout parses");
    let targets = oag_tables::race_campaign::MedalTargets {
        gold: 10,
        silver: 9,
        bronze: 8,
    };
    let badge = |zone: u32, cell: bool| {
        let frame = oag_hud::draw_list(
            &context,
            &oag_hud::Readout {
                mode: oag_race::Mode::Zone,
                zone,
                cell_medals: cell.then_some((targets, oag_tables::race_campaign::Difficulty::Easy)),
                ..oag_hud::Readout::blank()
            },
        );
        frame
            .sprites
            .iter()
            .filter_map(|draw| match draw.unstretched() {
                Draw::Sprite { rect, uv, .. } if rect[2] == 96.0 && rect[3] == 96.0 => {
                    Some((*rect, *uv))
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert!(badge(7, true).is_empty(), "below bronze");
    assert!(badge(12, false).is_empty(), "a race with no cell");
    let tiers = [badge(8, true), badge(9, true), badge(12, true)];
    for tier in &tiers {
        assert_eq!(tier.len(), 1, "{tiers:?}");
        assert_eq!(tier[0].0, [852.0, 7.0, 96.0, 96.0], "centred on (900, 55)");
    }
    assert_ne!(tiers[0][0].1, tiers[1][0].1, "bronze and silver differ");
    assert_ne!(tiers[1][0].1, tiers[2][0].1, "silver and gold differ");
}

/// A Zone run draws its `Score` at zone 0 on 2048's own HD-layout Zone HUD, centred where it
/// stays. Fails if the score waits for the first zone again.
fn the_zone_score_is_up_before_the_first_zone(loaded: &oag_raceplay::Loaded) {
    let context = loaded.hud.context().expect("the layout parses");
    let score_at = |zone: u32| {
        let frame = oag_hud::draw_list(
            &context,
            &oag_hud::Readout {
                mode: oag_race::Mode::Zone,
                zone,
                score: 9_876,
                ..oag_hud::Readout::blank()
            },
        );
        frame
            .hud_text
            .iter()
            .chain(&frame.small_text)
            .filter_map(|draw| match draw.unstretched() {
                Draw::Text { x, align, text, .. } if text == "9876" => Some((*x, *align)),
                _ => None,
            })
            .next_back()
    };
    let start = score_at(0).expect("a score at zone 0");
    assert_eq!(
        Some(start),
        score_at(4),
        "the score moves at the first zone"
    );
}

/// The class name over `ZONE` is the localised string of the table's id, off the zone counter
/// (`FUN_811538c2`, `docs/ghidra/functions/vita-2048-eu-v104/zone-speed-class-text.md`): `FLASH` at
/// zone 5 as `68-zone-5.png` reads, `SUB-FLASH` and `ZEN` and `SUPERSONIC` where the ids are
/// `MSC_*`/`IG_HUD_*` keys of the language plugin. Runs on the load
/// [`the_hd_campaigns_zone_reads_its_hd_layout`] already made.
///
/// Fails if `HudArt::zone_speed_classes` is dropped from 2048 (nothing is drawn), if the ids stop
/// resolving against 2048's own plugins (the raw key is drawn), or if a threshold moves.
fn the_zone_line_names_the_class_in_the_players_language(loaded: &oag_raceplay::Loaded) {
    let context = loaded.hud.context().expect("the layout parses");
    let drawn = |zone: u32| -> Vec<String> {
        let frame = oag_hud::draw_list(
            &context,
            &oag_hud::Readout {
                zone,
                ..oag_hud::Readout::blank()
            },
        );
        frame
            .hud_text
            .iter()
            .chain(&frame.small_text)
            .filter_map(|draw| match draw {
                Draw::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    };
    for (zone, name) in [
        (2, "VENOM"),
        (3, "SUB-FLASH"),
        (5, "FLASH"),
        (35, "ZEN"),
        (75, "SUPERSONIC"),
    ] {
        let text = drawn(zone);
        assert!(
            text.iter().any(|line| line == name),
            "zone {zone}: {text:?}"
        );
        assert!(
            !text
                .iter()
                .any(|line| line.starts_with("MSC_") || line.starts_with("IG_HUD_")),
            "zone {zone} drew a raw string key: {text:?}"
        );
    }
}

/// The HD Campaign's grid with Pilot Assist Extreme on, as the original's frame
/// (`data/reference/compare-page/2048-vita/dlc-vineta-k`): the `PilotAssist` icon is its 256x128
/// texture drawn whole into the layout's 64x32 box (`HUD_assist_indicator.xml` authors no
/// `TxtrWidth`), and `TOTAL` reads hundredths (`0.00.00`) over `CURRENT` in tenths (`0.00.0`).
///
/// Fails if a sprite with no authored texture size goes back to cropping a 64x32 patch off the
/// corner (a solid white bar), if the icon stops following the setting, or if
/// `HudArt::total_time_hundredths` is dropped from 2048. Omega plays HD's layouts and HD authors
/// no widget of this kind (checked over HD's 191 HUD files), so it is **checked, not wired**.
///
/// It ends on [`a_grant_flies_the_missile_icon_to_the_slot_and_widens_the_frame`]: the same
/// 17 s load serves both claims.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn pilot_assist_draws_its_icon_whole_and_the_total_reads_hundredths() {
    let Some(source) = source() else { return };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        track: Some(VINETA_K.to_string()),
        team: Some("Feisar".to_string()),
        mode: oag_race::Mode::SingleRace,
        no_effects: true,
        ..options(&source)
    })
    .expect("the DLC circuit loads");
    let context = loaded.hud.context().expect("the layout parses");
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    let icon_uv = |race: &oag_raceplay::Race| {
        oag_hud::draw_list(&context, &race.readout())
            .sprites
            .iter()
            .find_map(|draw| match draw {
                Draw::Sprite { rect, uv, .. } if rect[2] == 64.0 && rect[3] == 32.0 => Some(*uv),
                _ => None,
            })
    };
    assert_eq!(icon_uv(&race), None, "no icon with the assist off");
    race.core
        .sim
        .set_pilot_assist(oag_physics::pilot_assist::Level::Extreme);
    let uv = icon_uv(&race).expect("the icon is up with Extreme on");
    assert_eq!(&uv[2..], &[256.0, 128.0], "the whole texture: {uv:?}");

    let frame = oag_hud::draw_list(&context, &race.readout());
    let text: Vec<&str> = frame
        .hud_text
        .iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(text.contains(&"0.00.00"), "TOTAL in hundredths: {text:?}");
    assert!(text.contains(&"0.00.0"), "CURRENT in tenths: {text:?}");

    a_grant_flies_the_missile_icon_to_the_slot_and_widens_the_frame(&context, &mut race);
    a_running_shield_drains_manual_shield(&context, &mut race);
}

/// The disc's own `ManualShield` (72x134, the one sprite that wide) over the energy bar: absent
/// with no Shield, its whole box as one starts, and its bottom half half way through with the
/// bottom edge where it was. The played layout authors no `DamageBarShieldBg`, so HD's countdown
/// the executable also carries has nothing to draw on
/// (`docs/ghidra/functions/vita-2048-eu-v104/shield.md`, "The HUD"). Runs on the race
/// [`pilot_assist_draws_its_icon_whole_and_the_total_reads_hundredths`] already loaded.
///
/// Fails if `HudArt::shield_drain_widget` is dropped from 2048, if the draw list loses the drain,
/// or if the race stops filling `Readout::shield_drain_fraction`.
fn a_running_shield_drains_manual_shield(
    context: &oag_hud::Context<'_>,
    race: &mut oag_raceplay::Race,
) {
    assert!(context.layout.sprite("ManualShield").is_some());
    assert!(context.layout.sprite("DamageBarShieldBg").is_none());
    assert!(context.layout.label("ShieldBarText").is_none());
    let drain = |race: &oag_raceplay::Race| {
        oag_hud::draw_list(context, &race.readout())
            .sprites
            .iter()
            .find_map(|draw| match draw {
                Draw::Sprite { rect, .. } if rect[2] == 72.0 => Some(*rect),
                _ => None,
            })
    };
    let slot = race.core.player_slot();
    assert_eq!(drain(race), None, "no drain with no Shield up");

    race.core.sim.world.ships[slot].physics.shield_pickup_timer = 3.0;
    race.tick(&oag_gameplay::PlayerInputs::none());
    let full = drain(race).expect("up as the Shield starts");
    assert_eq!(full[3], 134.0, "{full:?}");

    for _ in 0..90 {
        race.tick(&oag_gameplay::PlayerInputs::none());
    }
    let half = drain(race).expect("still up half way");
    assert!((half[3] - 134.0 * 0.5).abs() < 2.0, "{half:?}");
    assert!(
        ((half[1] + half[3]) - (full[1] + full[3])).abs() < 0.01,
        "the bottom edge holds: {full:?} {half:?}"
    );

    for _ in 0..100 {
        race.tick(&oag_gameplay::PlayerInputs::none());
    }
    assert_eq!(drain(race), None, "gone once the Shield expires");
}

/// 2048's pickup grant on the disc's own layout and Missile icon: the icon sits at the authored
/// top-centre rect while the caption is up, then flies down and left at `dt * 1800.0` a frame
/// with `PickupBgFrame` widening, and settles at the slot (`Hud_UpdatePickupIcon`,
/// `Hud_BindWidgets`). Runs on the race
/// [`pilot_assist_draws_its_icon_whole_and_the_total_reads_hundredths`] already loaded.
///
/// Fails if `Readout::pickup_fly` is dropped from the readout or the draw (the icon snaps), if
/// the slot loses its `2.0` x nudge, or if the frame stops following the flight.
fn a_grant_flies_the_missile_icon_to_the_slot_and_widens_the_frame(
    context: &oag_hud::Context<'_>,
    race: &mut oag_raceplay::Race,
) {
    let slot = race.core.player_slot();
    // Whatever the race held before, a few ticks of nothing re-arm the pop-in (the height runs out
    // at 10/s, then the next frame resets it).
    race.core.sim.world.ships[slot].pickup.weapon = None;
    for _ in 0..20 {
        race.tick(&oag_gameplay::PlayerInputs::none());
    }
    race.core.sim.world.ships[slot].pickup.weapon = Some(oag_tables::weapons::Weapon::Missile);

    // The icon is the one 85x86 sprite (`PickupIcon`'s size) and the frame the one 95 high
    // (`PickupBgFrame`'s height, which the fly leaves alone).
    let frame_of = |race: &oag_raceplay::Race| {
        let mut icon = None;
        let mut frame = None;
        for draw in &oag_hud::draw_list(context, &race.readout()).sprites {
            if let Draw::Sprite { rect, .. } = draw {
                if rect[2..] == [85.0, 86.0] {
                    icon = Some(*rect);
                } else if rect[3] == 95.0 {
                    frame = Some(*rect);
                }
            }
        }
        (icon, frame)
    };
    // The icon pops in over its first ticks (`hud+0x220` falls `10 -> 1` at 70/s, `hud+0x224`
    // rises `0 -> 1` at 7/s): a wide bar about the authored centre, not yet its 85x86 box.
    race.tick(&oag_gameplay::PlayerInputs::none());
    let popping = oag_hud::draw_list(context, &race.readout())
        .sprites
        .iter()
        .find_map(|draw| match draw {
            Draw::Sprite { rect, .. }
                if (rect[0] + rect[2] * 0.5 - 480.0).abs() < 0.01
                    && (rect[1] + rect[3] * 0.5 - 60.0).abs() < 0.01 =>
            {
                Some(*rect)
            }
            _ => None,
        })
        .expect("the popping icon draws about the authored centre");
    assert!(
        popping[2] > 85.0 * 5.0 && popping[3] < 86.0 * 0.3,
        "{popping:?}"
    );
    // Nine more ticks finish the pop (`9 / 70` s wide, `1 / 7` s high); the caption has run ten.
    for _ in 0..9 {
        race.tick(&oag_gameplay::PlayerInputs::none());
    }
    let mut seen = Vec::new();
    for _ in 0..80 {
        race.tick(&oag_gameplay::PlayerInputs::none());
        let (icon, frame) = frame_of(race);
        seen.push((
            race.readout().pickup_announcing,
            (icon.expect("the Missile icon draws once popped"), frame),
        ));
    }
    let announcing = seen.iter().take_while(|(up, _)| *up).count();
    assert!(
        (49..=50).contains(&announcing),
        "{announcing} ticks of caption left after the pop"
    );
    for (_, (icon, frame)) in &seen[..announcing] {
        assert_eq!(
            icon[..2],
            [437.5, 17.0],
            "the authored rect while announcing"
        );
        assert_eq!(*frame, None, "no frame while announcing");
    }
    let flight = &seen[announcing..];
    let moved = flight
        .iter()
        .take_while(|(_, (icon, _))| icon[..2] != [101.5, 404.5])
        .count();
    assert!((12..=14).contains(&moved), "{moved} ticks in flight");
    let mut last = (f32::MIN, f32::MAX, 0.0);
    for (_, (icon, frame)) in &flight[..moved] {
        let width = frame.expect("the frame draws in flight")[2];
        assert!(
            icon[1] > last.0 && icon[0] < last.1 && width > last.2,
            "{icon:?}"
        );
        last = (icon[1], icon[0], width);
    }
    let (_, (icon, frame)) = flight.last().expect("it settled");
    assert_eq!(icon[..2], [101.5, 404.5], "the slot");
    assert_eq!(frame.expect("the frame stays")[2..], [110.0, 95.0]);
}

/// A paid award raises the disc's own `+N` line: the group's localised name and the value under
/// `XP`, which rises toward it while `XP` still prints the tally of before, and takes the tally
/// when the line arrives. Fails if the tally stops queueing lines, `Race` stops advancing them,
/// the layout's travel is not handed over by `watch_laps`, or `AwardXP` stops drawing. Runs on
/// the load [`a_campaign_event_draws_xp_and_no_objective`] already made.
fn a_paid_award_raises_the_authored_plus_line(
    mut race: oag_raceplay::Race,
    hud: &oag_hud::Assets,
    progress: &oag_raceplay::Campaign2048Progress,
) {
    race.watch_laps(hud, None);
    race.core.sim.arm_event_xp(progress);
    let context = hud.context().expect("the layout parses");
    let drawn = |race: &oag_raceplay::Race| -> Vec<(String, f32)> {
        oag_hud::draw_list(&context, &race.readout())
            .hud_text
            .iter()
            .filter_map(|draw| match draw.unstretched() {
                Draw::Text { text, y, .. } => Some((text.clone(), *y)),
                _ => None,
            })
            .collect()
    };
    let line = |race: &oag_raceplay::Race| {
        drawn(race)
            .into_iter()
            .find(|(text, _)| text.ends_with(" +30"))
    };
    let tick = |race: &mut oag_raceplay::Race, count: u32| {
        for _ in 0..count {
            race.tick(&oag_gameplay::PlayerInputs::none());
        }
    };

    tick(&mut race, 2);
    assert_eq!(line(&race), None, "nothing paid yet");
    // Perfect lap, 30 in the race column, `group="agility"`.
    race.core.sim.xp_tally_mut().expect("armed").award(5);
    tick(&mut race, 2);
    let (text, early) = line(&race).expect("the line is up");
    assert_eq!(text, "AGILITY +30");
    assert!(drawn(&race).iter().any(|(text, _)| text == "0"), "XP waits");
    tick(&mut race, 8);
    let (_, later) = line(&race).expect("still rising");
    assert!(later < early, "it rises: {early} then {later}");
    tick(&mut race, 60);
    assert_eq!(line(&race), None, "it arrived");
    assert!(drawn(&race).iter().any(|(text, _)| text == "30"), "XP 30");
}

/// A native circuit's Zone race is painted the same and shows the same HUD from a campaign event
/// and from the race box; only the event has a target to write after the zone's number. Fails if
/// either launch loses the circuit's Zone model, its paint or the native layout's widgets.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn a_native_zone_event_and_a_race_box_zone_draw_the_same_race() {
    let Some(source) = source() else { return };
    let event = oag_raceplay::load_event(
        &oag_raceplay::Options {
            zone_model: true,
            no_effects: true,
            ..options(&source)
        },
        "2048 - Event 3-2",
    )
    .expect("it loads");
    let racing = |loaded: &oag_raceplay::Loaded| {
        let line = loaded
            .report
            .iter()
            .find(|l| l.starts_with("zone: racing "));
        line.expect("a Zone circuit").clone()
    };
    let track = racing(&event);
    let track = track
        .trim_start_matches("zone: racing ")
        .trim_end_matches(" as named");
    let boxed = oag_raceplay::load(&oag_raceplay::Options {
        track: Some(track.to_string()),
        mode: oag_race::Mode::Zone,
        zone_model: true,
        no_effects: true,
        ..options(&source)
    })
    .expect("it loads");
    let seen = |loaded: oag_raceplay::Loaded| {
        let model = loaded
            .report
            .iter()
            .any(|l| l.contains("is this circuit's Zone model"));
        let grade = loaded.zone_grade.as_ref().expect("the circuit's table");
        assert!(model && grade.paints_growing(), "{:#?}", loaded.report);
        let palette = grade.zone_uniform().growing_palette;
        let layout = loaded.hud.context().expect("the layout parses").layout;
        assert!(layout.sprite("ZoneSpeedLogo").is_some() && layout.sprite("ZoneLight9").is_some());
        (palette, first_frame(loaded).0)
    };
    let (event, boxed) = (seen(event), seen(boxed));
    assert!(event.0 == boxed.0, "the two launches are painted apart");
    assert!(event.1.iter().any(|t| t == "0/15"), "{:?}", event.1);
    assert!(boxed.1.iter().any(|t| t == "0"), "{:?}", boxed.1);
    assert!(!boxed.1.iter().any(|t| t.contains('/')), "{:?}", boxed.1);
}

/// Every sprite's source rectangle of the race's HUD as it stands.
fn source_rects(race: &oag_raceplay::Race, hud: &oag_hud::Assets) -> Vec<[f32; 4]> {
    let context = hud.context().expect("the layout parses");
    oag_hud::draw_list(&context, &race.readout())
        .sprites
        .iter()
        .filter_map(|draw| match draw.unstretched() {
            Draw::Sprite { uv, .. } => Some(*uv),
            _ => None,
        })
        .collect()
}

fn mall(source: &Path, team: &str) -> (oag_raceplay::Race, oag_hud::Assets) {
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        track: Some(r"Data\art\published\environments\mall\track.vex".to_string()),
        team: Some(team.to_string()),
        mode: oag_race::Mode::SingleRace,
        no_effects: true,
        ..options(source)
    })
    .expect("Queens Mall loads");
    let hud = loaded.hud;
    let race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    (race, hud)
}

/// The prototypes' two HUD additions on the disc's own craft and sheet: Feisar's draws the pad
/// meter in the thrust bar's place and counts the pads it crosses, Qirex's wears its badge
/// above the ordinary bars (`docs/ghidra/functions/vita-2048-eu-v104/proto-hud.md`). Fails if the
/// loader drops `CraftArmament::pad_meter`, the pad edge stops counting, the meter stops
/// replacing `ThrustBarBG` or the logo rows are dropped.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn the_prototypes_draw_their_own_hud_additions() {
    let Some(source) = source() else { return };
    // Authored rects of `proto_HUD.gxt` and `hud_2048.gxt`, matched on `U` and size: the
    // HUD's atlas shifts each sheet's `V`, so the badge's row is read against the meter's.
    let find = |drawn: &[[f32; 4]], u: f32, size: [f32; 2]| {
        drawn
            .iter()
            .find(|uv| uv[0] == u && [uv[2], uv[3]] == size)
            .map(|uv| uv[1])
    };
    let meter = |drawn: &[[f32; 4]]| find(drawn, 11.0, [270.0, 60.0]);
    let thrust_bg = |drawn: &[[f32; 4]]| find(drawn, 434.0, [271.0, 50.0]);
    let logo = |drawn: &[[f32; 4]]| find(drawn, 11.0, [222.0, 31.0]);

    let (mut race, hud) = mall(&source, r"Feisar2048\4");
    assert_eq!(race.readout().pad_meter, Some(0));
    let drawn = source_rects(&race, &hud);
    // `SpeedPadThrustBarBG` is authored at `V = 10`.
    let sheet = meter(&drawn).expect("the meter's backdrop draws") - 10.0;
    assert_eq!(thrust_bg(&drawn), None, "the meter takes its place");
    assert_eq!(logo(&drawn), None, "Feisar wears no badge");
    race.core.sim.set_autopilot(true);
    let parked = oag_gameplay::PlayerInputs::single(oag_gameplay::InputSnapshot::new());
    // Past the first lap line: the count climbs on the pads and is zeroed on the tick the lap
    // counter steps.
    let (mut most, mut lap, mut counted) = (0, race.readout().lap, 0);
    let mut crossed = false;
    // At no pads the prototype's engine is two thirds down, so the first lap is long
    // (`docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md`, "The engine amount").
    for _ in 0..6000 {
        race.tick(&parked);
        let readout = race.readout();
        let pads = readout.pad_meter.expect("the craft keeps its meter");
        most = most.max(pads);
        if readout.lap > lap {
            assert!(counted > 0, "vacuous: nothing to zero at the line");
            assert_eq!(pads, 0, "the lap line zeroes the count");
            crossed = true;
            break;
        }
        (lap, counted) = (readout.lap, pads);
    }
    assert!(most >= 1, "no pad counted before the line");
    assert!(crossed, "the first lap line was never crossed");

    let (race, hud) = mall(&source, r"Qirex2048\4");
    assert_eq!(race.readout().pad_meter, None);
    let drawn = source_rects(&race, &hud);
    assert_eq!(logo(&drawn), Some(sheet + 310.0), "{drawn:?}");
    assert!(thrust_bg(&drawn).is_some(), "{drawn:?}");
    assert_eq!(meter(&drawn), None);
}
