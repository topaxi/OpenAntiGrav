//! Pure's size blocks step one baked segment an update
//! (`docs/ghidra/functions/psp-pure-usa/particle-channels.md`).

use oag_title::engine_effects::MISSILE_BOUNCE_EFFECT;

#[test]
#[ignore = "needs data/images/pure-psp-usa.chd"]
fn pures_missile_bounce_steps_its_size() {
    let Some(image) = oag_testdata::image("pure-psp-usa.chd") else {
        return;
    };
    let mut archives = oag_pure::open(&image.display().to_string()).expect("Pure opens");
    let title = oag_pure::TITLE;
    let platform = archives.layout.platform;
    let (effect, _) = crate::assets::listed_particle_effect(
        &mut archives,
        title.race.effect_dir_for(""),
        title.effects,
        MISSILE_BOUNCE_EFFECT,
        title.looks.particle_laws.applies(platform),
        title.effects.colour_walk,
        title.effects,
    )
    .expect("the effect loads");
    let drift = effect
        .emitters
        .iter()
        .find(|e| e.name == "drift_down")
        .expect("the bounce's drift_down");
    assert!(drift.size_steps.is_some());
    for emitter in &effect.emitters {
        let want = !emitter.template && emitter.authored_size_steps.is_some();
        assert_eq!(emitter.size_steps.is_some(), want, "{}", emitter.name);
    }
}
