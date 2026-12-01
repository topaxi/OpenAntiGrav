//! HD's absorb burst plays its `glow` template: the original draws one white-cyan quad per burst
//! instance beside the streak and the rings (`docs/rendering/weapon-absorb-pairs.md`, "HD: the
//! burst's glow template").

use oag_title::engine_effects::ABSORB_EFFECT;

use crate::assets::listed_particle_effect;

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_plays_the_absorb_bursts_glow_template() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("HD opens");
    let title = oag_hd::TITLE;
    let (effect, note) = listed_particle_effect(
        &mut archives,
        title.race.effect_dir_for(""),
        title.effects,
        ABSORB_EFFECT,
        false,
        title.effects.colour_walk,
        title.effects,
    )
    .expect("the burst loads");
    let names: Vec<&str> = effect.emitters.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, [ABSORB_EFFECT, "rings", "glow"], "{note}");
    let glow = &effect.emitters[2];
    assert!(glow.template, "the glow is the file's template");
    assert_ne!(glow.per_emission, (0, 0), "the glow emits");
    assert!(glow.sprite.is_some(), "the glow has its own sprite");
}
