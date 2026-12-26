//! The seed a port deals reaches the race: a new one draws another field, and RESTART RACE
//! and RACE AGAIN keep it.

use n3ds_drive::field::{Choice, Field};
use n3ds_drive::luck::Dealer;

/// Red if `field::options` stops handing the choice's seed or roster seed to the load.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_new_race_draws_a_new_field_and_a_restart_keeps_it() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let field = |choice: &Choice| Field::load(source, choice).expect("loads").teams;

    let dealer = Dealer { fixed: false };
    let mut choice = Choice::default();
    dealer.start(&mut choice, 1000);
    let first = field(&choice);
    dealer.again(&mut choice, 2000);
    assert_eq!(field(&choice), first, "a restart keeps the field");
    dealer.start(&mut choice, 2000);
    assert_ne!(field(&choice), first, "a new race draws its own field");
}
