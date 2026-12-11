//! A craft with `gift_cannon_time` is handed heavy Cannon rounds on a timer
//! (`docs/ghidra/functions/vita-2048-eu-v104/gift-cannon.md`).

use super::*;
use oag_gameplay::PlayerInputs;
use oag_tables::weapons::Weapon;

/// A Cannon at 20 rounds a second and a gift block at 30, ten rounds every `num_clips`th of
/// thirty. Invented damage and absorb figures.
fn table() -> oag_tables::weapons::WeaponStats {
    oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="Cannon"><Stats absorb="20" rounds="30" rate="20" damage_per_bullet="1" slowdown_time="0"/></Weapon>
             <Weapon type="GiftCannon"><Stats absorb="30" rounds="30" rate="30" damage_per_bullet="6" slowdown_time="0" num_clips="3"/></Weapon>
           </WeaponStats>"#,
    )
    .expect("the fixture table must parse")
}

/// Seconds between gifts in the fixture.
const EVERY: f32 = 0.5;

/// A race past its countdown, which is when the gift timer runs.
fn off_the_grid() -> Race {
    let mut race = race_with_weapon_table(Mode::SingleRace, Vec::new(), 0.0, table());
    race.core.sim.world.tick = oag_race::COUNTDOWN_TICKS;
    race
}

fn gifted() -> Race {
    let mut race = off_the_grid();
    race.core.sim.world.ships[0].armament.gift_cannon_time = Some(EVERY);
    race
}

fn held(race: &Race) -> (Option<Weapon>, u8) {
    let pickup = &race.core.sim.world.ships[0].pickup;
    (pickup.weapon, pickup.cannon_rounds)
}

/// The tick on which a timer summing `dt` first reaches [`EVERY`].
fn gift_tick(dt: f32) -> u32 {
    let mut sum = 0.0f32;
    let mut ticks = 0;
    while sum < EVERY {
        sum += dt;
        ticks += 1;
    }
    ticks
}

#[test]
fn a_gifted_craft_banks_a_clip_each_time_the_timer_runs_out_up_to_a_full_magazine() {
    let mut race = gifted();
    let period = gift_tick(race.core.sim.dt);
    for _ in 1..period {
        race.tick(&PlayerInputs::none());
    }
    assert_eq!(held(&race), (None, 0), "early");
    race.tick(&PlayerInputs::none());
    assert_eq!(held(&race), (Some(Weapon::Cannon), 10));
    for _ in 0..period * 4 {
        race.tick(&PlayerInputs::none());
    }
    assert_eq!(held(&race), (Some(Weapon::Cannon), 30));
    assert_eq!(
        race.core.sim.world.ships[0].gift_timer, 0.0,
        "the timer rests on a full magazine"
    );
}

#[test]
fn the_gift_timer_waits_for_go() {
    let mut race = race_with_weapon_table(Mode::SingleRace, Vec::new(), 0.0, table());
    race.core.sim.world.ships[0].armament.gift_cannon_time = Some(EVERY);
    for _ in 0..gift_tick(race.core.sim.dt) * 2 {
        race.tick(&PlayerInputs::none());
    }
    assert!(race.core.sim.world.ships[0].physics.on_grid, "past GO");
    assert_eq!(held(&race), (None, 0));
}

#[test]
fn a_craft_with_no_gift_is_handed_nothing() {
    let mut race = off_the_grid();
    for _ in 0..120 {
        race.tick(&PlayerInputs::none());
    }
    assert_eq!(held(&race), (None, 0));
}

/// Rounds that leave in half a second of held fire, from a full magazine.
fn rounds_spent(gift: bool) -> u8 {
    let mut race = off_the_grid();
    // A gift too far off to top the magazine up while it is being counted.
    race.core.sim.world.ships[0].armament.gift_cannon_time = gift.then_some(1.0e6);
    let pickup = &mut race.core.sim.world.ships[0].pickup;
    pickup.weapon = Some(Weapon::Cannon);
    pickup.cannon_rounds = 30;
    let mut buttons = Buttons::new();
    for _ in 0..30 {
        race.tick(&PlayerInputs::single(buttons.tick(SQUARE)));
    }
    30 - held(&race).1
}

/// [`rounds_spent`] by the reload law alone, at `rate` seconds a round.
fn rounds_at(dt: f32, rate: f32) -> u8 {
    let mut pickup = oag_weapons::pickup::Held::empty();
    pickup.weapon = Some(Weapon::Cannon);
    pickup.cannon_rounds = 30;
    for _ in 0..30 {
        pickup.advance_cannon_reload(dt, rate, 30);
    }
    30 - pickup.cannon_rounds
}

#[test]
fn a_gifted_cannon_fires_at_its_own_blocks_rate() {
    let dt = off_the_grid().core.sim.dt;
    let (cannon, gift) = (rounds_at(dt, 1.0 / 20.0), rounds_at(dt, 1.0 / 30.0));
    assert!(gift > cannon);
    assert_eq!(rounds_spent(false), cannon);
    assert_eq!(rounds_spent(true), gift);
}

#[test]
fn a_gifted_cannon_absorbs_for_the_share_of_the_magazine_left() {
    let mut race = gifted();
    race.core.sim.world.ships[0].pickup.weapon = Some(Weapon::Cannon);
    race.core.sim.world.ships[0].pickup.cannon_rounds = 10;
    assert_eq!(
        race.core.sim.absorb_figure(0, Weapon::Cannon),
        Some(30.0 * 10.0 / 30.0)
    );
    race.core.sim.world.ships[0].armament.gift_cannon_time = None;
    assert_eq!(race.core.sim.absorb_figure(0, Weapon::Cannon), Some(20.0));
}
