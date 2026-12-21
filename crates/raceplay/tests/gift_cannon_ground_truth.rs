//! The Qirex prototype's gift Cannon on 2048's and Omega's own files
//! (`docs/ghidra/functions/vita-2048-eu-v104/gift-cannon.md`).
//!
//! **`#[ignore]`d**: needs the Vita 2048 and Omega extractions under `data/extracted/`.

use oag_gameplay::PlayerInputs;
use oag_tables::weapons::Weapon;

const PROTOTYPE: &str = r"Qirex2048\4";

fn load(source: &str, mode: oag_race::Mode) -> Option<oag_raceplay::Race> {
    let source = oag_testdata::exact(source)?;
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        team: Some(PROTOTYPE.to_string()),
        mode,
        seed: Some(1),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    Some(oag_raceplay::Race::start(
        loaded.setup,
        loaded.view,
        loaded.modules,
    ))
}

/// Seven seconds past GO, the prototype holds two clips of its heavy Cannon (one every three
/// seconds) and an opponent flying another craft has no gift.
fn check_gift(source: &str) {
    let Some(mut race) = load(source, oag_race::Mode::SingleRace) else {
        return;
    };
    for _ in 0..oag_race::COUNTDOWN_TICKS + 60 * 7 {
        race.tick(&PlayerInputs::none());
    }
    let player = &race.core.sim.world.ships[0];
    assert_eq!(player.pickup.weapon, Some(Weapon::Cannon), "{source}");
    assert_eq!(player.pickup.cannon_rounds, 20, "{source}");
    assert!(
        race.core.sim.world.ships[1]
            .armament
            .gift_cannon_time
            .is_none(),
        "{source}: an opponent was given the player's gift"
    );
}

#[test]
#[ignore = "needs the extracted Vita package under data/extracted/vita/"]
fn the_2048_qirex_prototype_is_handed_its_cannon() {
    check_gift("data/extracted/vita/PCSF00007");
}

#[test]
#[ignore = "needs the extracted Omega packages under data/extracted/ps4/"]
fn the_omega_qirex_prototype_is_handed_its_cannon() {
    check_gift("data/extracted/ps4");
}

#[test]
#[ignore = "needs the extracted Vita package under data/extracted/vita/"]
fn a_time_trial_hands_out_no_gift() {
    let Some(race) = load("data/extracted/vita/PCSF00007", oag_race::Mode::TimeTrial) else {
        return;
    };
    assert!(
        race.core.sim.world.ships[0]
            .armament
            .gift_cannon_time
            .is_none()
    );
}

/// The refused pad's cue is decoded out of each title's own weapons bank, and 2048's HUD layout
/// authors the widget the flash draws.
fn check_refusal_assets(source: &str) {
    let Some(source_path) = oag_testdata::exact(source) else {
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source_path.display().to_string(),
        class: "VENOM".to_string(),
        team: Some(PROTOTYPE.to_string()),
        seed: Some(1),
        mode: oag_race::Mode::SingleRace,
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    assert!(
        loaded
            .view
            .sounds
            .voices_available(oag_gameplay::cue::Cue::PadRefused),
        "{source}: NGP_DenyWeapon did not load"
    );
}

#[test]
#[ignore = "needs the extracted Vita package under data/extracted/vita/"]
fn the_2048_refused_pad_cue_loads() {
    check_refusal_assets("data/extracted/vita/PCSF00007");
}

#[test]
#[ignore = "needs the extracted Omega packages under data/extracted/ps4/"]
fn the_omega_refused_pad_cue_loads() {
    check_refusal_assets("data/extracted/ps4");
}

/// 2048's own arcade layout draws one more sprite while the flash runs.
#[test]
#[ignore = "needs the extracted Vita package under data/extracted/vita/"]
fn the_2048_layout_draws_the_refusal_flash() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        team: Some(PROTOTYPE.to_string()),
        seed: Some(1),
        mode: oag_race::Mode::SingleRace,
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    let context = loaded.hud.context().expect("2048's race has a HUD");
    let quiet = oag_hud::Readout::blank();
    let refused = oag_hud::Readout {
        pad_refused: Some(oag_hud::PadRefused {
            offensive: true,
            left: 1.0,
        }),
        ..quiet.clone()
    };
    assert_eq!(
        oag_hud::draw_list(&context, &refused).sprites.len(),
        oag_hud::draw_list(&context, &quiet).sprites.len() + 1
    );
}

/// A grant just landed in the slot and no caption names it: forcing the announcement onto the
/// same readout draws one string more, so the layout has a caption the gate keeps off.
fn check_no_caption(hud: &oag_hud::Assets, readout: &oag_hud::Readout, source: &str) {
    let gift = readout.gift_cannon.expect("the prototype's HUD");
    assert!(
        gift.held_for.is_some_and(|held| held < 1.0),
        "{source}: not inside the grant's second: {:?}",
        gift.held_for
    );
    assert!(!readout.pickup_announcing, "{source}");
    let context = hud.context().expect("the race has a HUD");
    let strings = |readout: &oag_hud::Readout| oag_hud::draw_list(&context, readout).hud_text.len();
    let mut forced = readout.clone();
    forced.pickup_announcing = true;
    assert_eq!(strings(&forced), strings(readout) + 1, "{source}");
}

/// The line under the ring reads `rounds`: one `SubWeapon` string, in the layout's own font and
/// scale, at the slot (`Hud_BindWidgets` moves `PickupParent` there). The offset from the
/// authored rect is the one from the icon's authored centre to the slot's.
fn check_count(hud: &oag_hud::Assets, readout: &oag_hud::Readout, rounds: &str, source: &str) {
    let context = hud.context().expect("the race has a HUD");
    let label = context.layout.label("SubWeapon").expect("the line");
    let icon = context.layout.sprite("PickupIcon").expect("the icon").rect;
    let frame = context
        .layout
        .sprite("PickupBgFrame")
        .expect("the frame")
        .rect;
    let shift = [
        frame[0] + frame[2] * 0.5 + 2.0 - (icon[0] + icon[2] * 0.5),
        frame[1] + frame[3] * 0.5 - (icon[1] + icon[3] * 0.5),
    ];
    assert!(shift[1] > 300.0, "{source}: {shift:?}");
    let line = |readout: &oag_hud::Readout| {
        let drawn = oag_hud::draw_list(&context, readout);
        let list = match label.font {
            oag_hud::Font::Small => drawn.small_text,
            oag_hud::Font::Default => drawn.default_text,
            oag_hud::Font::Skin => drawn.skin_text,
            oag_hud::Font::Hud => drawn.hud_text,
        };
        list.into_iter()
            .filter_map(|draw| match draw {
                oag_ui::frontend::Draw::Text {
                    x, y, scale, text, ..
                } if text == rounds => Some((x, y, scale)),
                _ => None,
            })
            .next_back()
            .unwrap_or_else(|| panic!("{source}: no {rounds:?} drawn"))
    };
    let mut authored = readout.clone();
    authored.gift_cannon = None;
    authored.pickup_announcing = true;
    let (from, at) = (line(&authored), line(readout));
    assert_eq!(at.2, label.scale, "{source}");
    assert!((at.0 - label.x - shift[0]).abs() < 0.01, "{source}: {at:?}");
    assert!(
        (at.1 - from.1 - shift[1]).abs() < 0.01,
        "{source}: {at:?} {from:?}"
    );
}

/// The HUD a gifted craft gets on 2048's own layouts, drawn whole: the cluster's segments follow
/// the rounds, it sits on the pickup slot, and no pickup icon or caption is drawn beside it.
/// Fails if `Readout::gift_cannon` stops being filled or `GiftCannon` stops being drawn.
fn check_gift_hud(source: &str, track: Option<&str>) {
    let Some(source_path) = oag_testdata::exact(source) else {
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source_path.display().to_string(),
        class: "VENOM".to_string(),
        team: Some(PROTOTYPE.to_string()),
        track: track.map(str::to_string),
        seed: Some(1),
        mode: oag_race::Mode::SingleRace,
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    let hud = loaded.hud;
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    // Inside the second after the first grant, where an ungifted craft announces its weapon.
    let announcing = oag_race::COUNTDOWN_TICKS + 60 * 3 + 25;
    for _ in 0..announcing {
        race.tick(&PlayerInputs::none());
    }
    check_no_caption(&hud, &race.readout(), source);
    check_count(&hud, &race.readout(), "10", source);
    for _ in announcing..oag_race::COUNTDOWN_TICKS + 60 * 7 {
        race.tick(&PlayerInputs::none());
    }
    let readout = race.readout();
    let gift = readout.gift_cannon.expect("the prototype's HUD");
    assert_eq!((gift.rounds, gift.full), (20, 30), "{source}");
    assert!(gift.held_for.is_some_and(|held| held > 1.0), "{source}");
    check_count(&hud, &readout, "20", source);

    let context = hud.context().expect("the race has a HUD");
    let sprites = |readout: &oag_hud::Readout| oag_hud::draw_list(&context, readout).sprites;
    let with_rounds = |rounds: u8| {
        let mut with = readout.clone();
        with.gift_cannon = Some(oag_hud::GiftBar { rounds, ..gift });
        sprites(&with).len()
    };
    assert_eq!(with_rounds(30) - with_rounds(0), 15, "{source}");
    assert_eq!(with_rounds(20) - with_rounds(0), 10, "{source}");

    // The icon the slot would otherwise hold is not drawn beside the cluster.
    let mut empty = readout.clone();
    empty.pickup = None;
    assert_eq!(sprites(&empty).len(), sprites(&readout).len(), "{source}");

    let frame = context
        .layout
        .sprite("PickupBgFrame")
        .expect("the frame")
        .rect;
    let widget = context
        .layout
        .sprite("GiftCannon")
        .expect("the widget")
        .rect;
    let slot = [frame[0] + frame[2] * 0.5 + 2.0, frame[1] + frame[3] * 0.5];
    let on_slot = sprites(&readout).iter().any(|draw| {
        matches!(draw, oag_ui::frontend::Draw::Sprite { rect, .. }
            if (rect[2] - widget[2]).abs() < 0.01
                && (rect[0] + rect[2] * 0.5 - slot[0]).abs() < 0.01
                && (rect[1] + rect[3] * 0.5 - slot[1]).abs() < 0.01)
    });
    assert!(on_slot, "{source}: GiftCannon is not on the pickup slot");
}

#[test]
#[ignore = "needs the extracted Vita package under data/extracted/vita/"]
fn the_2048_hud_draws_the_gift_cannons_ammo_bar() {
    check_gift_hud("data/extracted/vita/PCSF00007", None);
}

#[test]
#[ignore = "needs the extracted Omega packages under data/extracted/ps4/"]
fn the_omega_hud_draws_the_gift_cannons_ammo_bar_on_a_2048_circuit() {
    check_gift_hud(
        "data/extracted/ps4",
        Some(r"Data\environments2048\altima\track.vex"),
    );
}
