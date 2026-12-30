//! A console's Pure race throws the absorb burst, and no other weapon effect, when a pickup is
//! absorbed.

use n3ds_drive::field::{Choice, Field};
use oag_gameplay::InputSnapshot;
use oag_gameplay::input::Button;

/// Red if Pure's race stops arming the burst, or starts arming other weapon effects.
#[test]
#[ignore = "needs the Pure PSP disc image"]
fn a_consoles_pure_race_bursts_on_an_absorb_and_throws_no_other_effect() {
    let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let choice = Choice {
        track: r"Data\Environments\01_Vineta_K\track.vex".to_string(),
        ..Choice::default()
    };
    let mut field = Field::load(source, &choice).expect("loads");
    field.load_effects(source, &choice).expect("effects load");
    field.race.core.sim.set_autopilot(true);
    let player = field.race.core.player_slot();
    let mut held = InputSnapshot::new();
    let mut claims = field.race.stage().claimed_after(u64::MAX).0;
    let mut names = Vec::new();
    for tick in 0..900 {
        let press = tick == 600;
        if press {
            field.race.core.sim.world.ships[player].pickup.weapon =
                Some(oag_tables::weapons::Weapon::Rocket);
        }
        held.buttons
            .begin_frame(if press { Button::Circle.bit() } else { 0 });
        field.tick(held);
        let (now, claimed) = field.race.stage().claimed_after(claims);
        claims = now;
        names.extend(claimed.into_iter().map(|(name, ..)| name.to_string()));
    }
    assert!(
        names.iter().any(|name| name.contains("WEAPON_ABSORB")),
        "no burst: {names:?}"
    );
    assert!(
        names.iter().all(|name| name.contains("WEAPON_ABSORB")),
        "other effects: {names:?}"
    );
}
