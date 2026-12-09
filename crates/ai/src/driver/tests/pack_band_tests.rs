//! The embedder's pack band ([`super::super::pack`]): only a craft ahead of the field's
//! middle eases its throttle; a craft behind is driven bit for bit as with the band off,
//! so nobody is handed speed for being behind.

use super::*;

/// One tick on the straight, the band on with `lead`, against the band off.
fn with_and_without(lead: f32) -> (ShipControls, ShipControls) {
    let line = straight();
    let off = Tuning::default();
    let on = Tuning {
        pack_band: Some(PackBand::SITE),
        ..Tuning::default()
    };
    let state = craft(Vec3::ZERO, 50.0);
    let banded = Driver::default().drive(
        &state,
        &Context {
            pack_lead: Some(lead),
            ..Context::new(&line, &on)
        },
    );
    let plain = Driver::default().drive(&state, &Context::new(&line, &off));
    (banded, plain)
}

#[test]
fn a_craft_behind_the_pack_drives_exactly_as_with_the_band_off() {
    for lead in [-2000.0, -300.0, -1.0, 0.0] {
        let (banded, plain) = with_and_without(lead);
        assert_eq!(banded, plain, "lead {lead}");
    }
}

#[test]
fn a_craft_ahead_of_the_pack_eases_its_throttle_and_nothing_else() {
    let (half, plain) = with_and_without(PackBand::SITE.range * 0.5);
    let (full, _) = with_and_without(PackBand::SITE.range * 4.0);
    assert_eq!(plain.thrust, 1.0);
    assert!(
        (half.thrust - (1.0 - PackBand::SITE.ease * 0.5)).abs() < 1e-6,
        "{half:?}"
    );
    assert!(
        (full.thrust - (1.0 - PackBand::SITE.ease)).abs() < 1e-6,
        "{full:?}"
    );
    assert_eq!(
        ShipControls {
            thrust: plain.thrust,
            ..half
        },
        plain
    );
}
