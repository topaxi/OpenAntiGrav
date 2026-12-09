//! The embedder's pack band ([`super::super::pack`]): a craft ahead of the field's middle
//! eases its throttle, a craft behind adds `catch_up` on top of it, and with `catch_up` at
//! zero a craft behind is driven bit for bit as with the band off.

use super::*;

const FRONT_ONLY: PackBand = PackBand {
    catch_up: 0.0,
    ..PackBand::SITE
};

/// The tests read a share off a straight at full throttle; a craft ahead is never eased to
/// nothing by the site's tuning.
const _: () = assert!(PackBand::SITE.ease < 1.0);

/// One tick on the straight, `band` on with `lead`, against the band off.
fn with_and_without(band: PackBand, lead: f32) -> (ShipControls, ShipControls) {
    let line = straight();
    let off = Tuning::default();
    let on = Tuning {
        pack_band: Some(band),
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
fn a_craft_behind_a_front_only_band_drives_exactly_as_with_the_band_off() {
    for lead in [-2000.0, -300.0, -1.0, 0.0] {
        let (banded, plain) = with_and_without(FRONT_ONLY, lead);
        assert_eq!(banded, plain, "lead {lead}");
    }
}

#[test]
fn a_craft_ahead_of_the_pack_eases_its_throttle_and_nothing_else() {
    let (half, plain) = with_and_without(PackBand::SITE, PackBand::SITE.range * 0.5);
    let (full, _) = with_and_without(PackBand::SITE, PackBand::SITE.range * 4.0);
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

#[test]
fn a_craft_behind_the_pack_opens_its_throttle_past_full_by_the_catch_up() {
    let (half, plain) = with_and_without(PackBand::SITE, -PackBand::SITE.range * 0.5);
    let (full, _) = with_and_without(PackBand::SITE, -PackBand::SITE.range * 4.0);
    assert_eq!(plain.thrust, 1.0);
    assert!(
        (half.thrust - (1.0 + PackBand::SITE.catch_up * 0.5)).abs() < 1e-6,
        "{half:?}"
    );
    assert!(
        (full.thrust - (1.0 + PackBand::SITE.catch_up)).abs() < 1e-6,
        "{full:?}"
    );
    let (middle, plain) = with_and_without(PackBand::SITE, 0.0);
    assert_eq!(middle, plain);
}
