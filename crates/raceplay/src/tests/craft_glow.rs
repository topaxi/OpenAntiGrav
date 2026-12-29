//! The decisions the desktop and the console ports read: who wears a hull overlay or a boost
//! plume, how strongly, and where its texture has slid to.

use super::reconcile_predict::fixture;
use super::*;
use crate::craft_glow::{Overlay, PlumeUv};

fn started() -> Race {
    Race::start(
        fixture(),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    )
}

#[test]
fn an_absorb_glows_on_its_own_slot_for_a_second() {
    let mut race = started();
    let pad = oag_gameplay::PlayerInputs::default();
    for _ in 0..10 {
        race.tick(&pad);
    }
    assert_eq!(race.hull_glow(0, Overlay::Absorb), None);
    race.force_absorb(0);
    for _ in 0..30 {
        race.tick(&pad);
    }
    let glow = race
        .hull_glow(0, Overlay::Absorb)
        .expect("half a second in");
    let pulse = race.absorb_overlay_pulse(0).expect("the same window");
    assert_eq!(glow.scroll, oag_fx::hull_overlay::scroll(pulse));
    assert_eq!(
        glow.tint,
        oag_fx::hull_overlay::tint(oag_fx::hull_overlay::alpha(pulse))
    );
    assert!(glow.tint[0] > 0.0 && glow.scroll != 0.0, "{glow:?}");
    assert_eq!(race.hull_glow(0, Overlay::LeachBeam), None);
    assert_eq!(race.hull_glow(1, Overlay::Absorb), None, "another slot");
    for _ in 0..60 {
        race.tick(&pad);
    }
    assert_eq!(
        race.hull_glow(0, Overlay::Absorb),
        None,
        "the window ran out"
    );
}

#[test]
fn a_plume_is_down_before_any_boost_and_its_texture_follows_the_authored_track() {
    let race = started();
    assert!(!race.plume_shown(0));
    let transform = oag_vex::vex::TexTransform {
        offset: oag_vex::vex::TexTransformTrack {
            times: vec![1, 60],
            values: vec![(128, 0), (0, -256)],
        },
        scale: oag_vex::vex::TexTransformTrack {
            times: vec![60],
            values: vec![(256, 512)],
        },
        seconds_per_key: 1.0 / 60.0,
        loop_seconds: 1.0,
        step: false,
    };
    let t = race.plume_clock(0) * 60.0;
    assert_eq!(
        race.plume_uv(0, Some(&transform)),
        PlumeUv {
            scale: transform.scale.sample(t),
            offset: transform.offset.sample(t),
        }
    );
    assert_ne!(transform.scale.sample(t), (1.0, 1.0));
    assert_eq!(
        race.plume_uv(0, None),
        PlumeUv {
            scale: (1.0, 1.0),
            offset: (0.0, 0.0),
        }
    );
}

/// Pure has the absorb overlay and no LeachBeam, so no second picture to look for.
#[test]
fn a_title_wears_the_overlays_its_looks_and_weapons_give() {
    use crate::craft_glow::overlays_worn;
    assert_eq!(overlays_worn(oag_pulse::TITLE), [true, true]);
    assert_eq!(overlays_worn(oag_pure::TITLE), [true, false]);
    assert_eq!(overlays_worn(oag_hd::TITLE), [false, false]);
}
