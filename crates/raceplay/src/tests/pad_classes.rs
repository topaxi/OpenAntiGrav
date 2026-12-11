//! A 2048-lineage weapon pad hands out its own class's weapons alone: a yellow pad offensive
//! ones, a green pad defensive ones, a pad of neither class both
//! (`docs/gameplay/pickups.md`, "2048's pad sets"). The craft's own `<WeaponSet>` gates the
//! same pads: one that holds nothing of a pad's class is not answered, and no pad hands it a
//! weapon it clears.

use super::*;
use oag_gameplay::PlayerInputs;
use oag_tables::handling::WeaponSet;
use oag_tables::weapons::Weapon;
use oag_title::weapon_pad::WeaponPadSets;
use oag_vex::pads::{PadClass, PadSet};
use std::collections::BTreeSet;

/// One offensive and one defensive weapon at equal odds, so either class can be drawn.
fn turbo_and_rocket() -> oag_tables::weapons::WeaponStats {
    oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="Turbo"><Stats absorb="23" time="0.75"/></Weapon>
             <Pickupodds class="Venom">
               <Weapon type="Turbo"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
               <Weapon type="Rocket"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
             </Pickupodds>
           </WeaponStats>"#,
    )
    .expect("the fixture table must parse")
}

fn classed_pad(class: PadClass) -> Vec<oag_vex::pads::PadVolume> {
    let mut pad = enveloping_pad();
    pad[0].set = PadSet {
        class,
        elimination: false,
    };
    pad
}

/// What forty crossings of one pad of `class` hand the player.
fn grants(class: PadClass, sets: Option<WeaponPadSets>) -> BTreeSet<Weapon> {
    grants_to(WeaponSet::default(), class, sets)
}

/// [`grants`] for a craft with `set`.
fn grants_to(set: WeaponSet, class: PadClass, sets: Option<WeaponPadSets>) -> BTreeSet<Weapon> {
    let pad = classed_pad(class);
    let mut race = race_with_weapon_table(Mode::SingleRace, pad.clone(), 0.0, turbo_and_rocket());
    race.core.sim.weapon_pad_sets = sets;
    race.core.sim.world.ships[0].armament.set = set;
    let far_away = pad_at(Vec3::splat(1.0e6), 1.0);
    let place = |race: &mut Race, pad: oag_vex::pads::PadVolume| {
        Arc::make_mut(&mut race.core.sim.weapon_pads)[0] = pad;
        race.core.sim.weapon_pad_distance[0][0] = 0.0;
    };
    let mut out = BTreeSet::new();
    for _ in 0..40 {
        race.tick(&PlayerInputs::none());
        out.extend(race.core.ship_pickup());
        race.core.sim.world.ships[0].pickup.weapon = None;
        race.core.sim.world.ships[0].pickup.last = None;
        place(&mut race, far_away);
        race.tick(&PlayerInputs::none());
        place(&mut race, pad[0]);
    }
    out
}

#[test]
fn a_yellow_pad_hands_out_offensive_weapons_alone() {
    assert_eq!(
        grants(PadClass::Offensive, Some(WeaponPadSets::LINEAGE)),
        BTreeSet::from([Weapon::Rocket])
    );
}

#[test]
fn a_green_pad_hands_out_defensive_weapons_alone() {
    assert_eq!(
        grants(PadClass::Defensive, Some(WeaponPadSets::LINEAGE)),
        BTreeSet::from([Weapon::Turbo])
    );
}

#[test]
fn a_pad_of_neither_class_and_a_title_without_sets_hand_out_both() {
    let both = BTreeSet::from([Weapon::Turbo, Weapon::Rocket]);
    assert_eq!(grants(PadClass::Other, Some(WeaponPadSets::LINEAGE)), both);
    assert_eq!(grants(PadClass::Offensive, None), both);
}

const NO_OFFENCE: [Weapon; 5] = [
    Weapon::Rocket,
    Weapon::Missile,
    Weapon::Quake,
    Weapon::Cannon,
    Weapon::Plasma,
];
const NO_DEFENCE: [Weapon; 5] = [
    Weapon::Turbo,
    Weapon::Shield,
    Weapon::Autopilot,
    Weapon::Bomb,
    Weapon::Mine,
];

/// What one crossing hands a craft with `set`, and the pad's refresh stamp after it.
fn crossing(set: WeaponSet, class: PadClass) -> (Option<Weapon>, f32) {
    let mut race = race_with_weapon_table(
        Mode::SingleRace,
        classed_pad(class),
        5.0,
        turbo_and_rocket(),
    );
    race.core.sim.weapon_pad_sets = Some(WeaponPadSets::LINEAGE);
    race.core.sim.world.ships[0].armament.set = set;
    race.tick(&PlayerInputs::none());
    (
        race.core.ship_pickup(),
        race.core.sim.weapon_pad_refresh_left[0],
    )
}

#[test]
fn a_pad_of_a_class_the_craft_holds_nothing_of_is_not_stamped() {
    let no_offence = WeaponSet::without(&NO_OFFENCE);
    let no_defence = WeaponSet::without(&NO_DEFENCE);
    assert_eq!(crossing(no_offence, PadClass::Offensive), (None, 0.0));
    assert_eq!(crossing(no_defence, PadClass::Defensive), (None, 0.0));
    assert_eq!(
        crossing(no_offence, PadClass::Defensive),
        (Some(Weapon::Turbo), 5.0)
    );
    assert_eq!(
        crossing(no_defence, PadClass::Offensive),
        (Some(Weapon::Rocket), 5.0)
    );
}

#[test]
fn no_pad_hands_out_a_weapon_the_craft_clears() {
    let no_rocket = WeaponSet::without(&[Weapon::Rocket]);
    assert_eq!(
        grants_to(no_rocket, PadClass::Other, Some(WeaponPadSets::LINEAGE)),
        BTreeSet::from([Weapon::Turbo])
    );
}

#[test]
fn an_opponent_does_not_steer_for_a_pad_that_would_not_answer_it() {
    const SLOT: usize = 1;
    let mut race = race_with_a_grid();
    let len = race.core.sim.racing_line.len() as u32;
    let here = race.core.sim.world.ships[SLOT].driver.index % len;
    race.core.sim.weapon_pads = Arc::from(classed_pad(PadClass::Offensive));
    race.core.sim.weapon_pad_line = Arc::from(vec![Some(((here + 4) % len, 0.0))]);
    race.core.sim.weapon_pad_refresh_left = vec![0.0];
    let ahead = |race: &Race| {
        race.core
            .sim
            .armed_pad_ahead(SLOT, race.core.sim.ai_tuning.stale_absorb_reach)
            .is_some()
    };
    assert!(
        ahead(&race),
        "the pad is not in reach, so the fixture proves nothing"
    );
    race.core.sim.world.ships[SLOT].armament.set = WeaponSet::without(&NO_OFFENCE);
    assert!(!ahead(&race));
}

/// A refused pad says so once to a person's craft, naming its class, and not at all to a
/// driven one; a held weapon ends the flash.
#[test]
fn a_refused_pad_cues_and_flashes_for_a_person_alone() {
    use oag_gameplay::cue::Cue;
    let mut race = race_with_weapon_table(
        Mode::SingleRace,
        classed_pad(PadClass::Offensive),
        5.0,
        turbo_and_rocket(),
    );
    race.core.sim.weapon_pad_sets = Some(WeaponPadSets::LINEAGE);
    race.core.sim.world.ships[0].armament.set = WeaponSet::without(&NO_OFFENCE);
    let refusals = |race: &Race| {
        race.core
            .sim
            .cues
            .iter()
            .filter(|event| event.cue == Cue::PadRefused)
            .count()
    };
    race.tick(&PlayerInputs::none());
    assert_eq!(refusals(&race), 1);
    let flash = race.core.sim.pad_refusals[0];
    assert!(flash.offensive && flash.left > 0.9, "{flash:?}");
    let shown = race
        .readout()
        .pad_refused
        .expect("the flash reaches the HUD");
    assert_eq!((shown.offensive, shown.left), (true, flash.left));

    race.core.sim.refuse_pad(0, 0);
    assert_eq!(refusals(&race), 1, "a running flash says nothing again");
    race.core.sim.refuse_pad(1, 0);
    assert_eq!(race.core.sim.pad_refusals[1].left, 0.0, "a driven craft");

    race.core.sim.world.ships[0].pickup.grant(Weapon::Turbo);
    race.core.sim.tick_pad_refusals();
    assert_eq!(race.core.sim.pad_refusals[0].left, 0.0);
}
