//! Pulse's size blocks step one baked segment an update, on the PSP and, by inheritance, the PS2
//! (`docs/ghidra/functions/psp-pulse-usa/particle-channels.md`). The two platforms reach the
//! flag by different loader paths: a PSP effect keeps every Pulse PSP draw law, a PS2 one is
//! reset to the laws its title names.

use oag_title::engine_effects::MISSILE_BOUNCE_EFFECT;

fn check_the_missile_bounce_steps(image: &str) {
    let Some(image) = oag_testdata::image(image) else {
        return;
    };
    let mut archives = oag_pulse::open(&image.display().to_string()).expect("Pulse opens");
    let title = oag_pulse::TITLE;
    let platform = archives.layout.platform;
    let (effect, _) = crate::assets::listed_particle_effect(
        &mut archives,
        title.race.effect_dir_for("track"),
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
    assert!(drift.size_steps.is_some(), "{platform:?}");
    for emitter in &effect.emitters {
        let want = !emitter.template && emitter.authored_size_steps.is_some();
        assert_eq!(emitter.size_steps.is_some(), want, "{}", emitter.name);
    }
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn pulses_missile_bounce_steps_its_size_on_the_psp() {
    check_the_missile_bounce_steps("data/images/pulse-psp-usa.chd");
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn pulses_missile_bounce_steps_its_size_on_the_ps2() {
    check_the_missile_bounce_steps("data/images/pulse-ps2-eu.chd");
}
