//! The colour-table laws against the worked values of `docs/ghidra/functions/ps3-hdfury-eu/ship-destroy.md`
//! ("`colour_mode` 3 is a blend toward the scene light"): HD's `WO_SHIP_EXPLOSION` root table.

use super::*;
use crate::psys::Stage;
use crate::psys::tests::effect;
use oag_core::math::Vec3;

/// The root's table: entry 0 white, entries 1 to 31 black (red 0), 32 to 40 a grey ramp whose
/// red is `0.10 .. 0.90`, then white.
fn hd_root_table() -> Box<[[f32; 4]; 256]> {
    let mut table = Box::new([[1.0; 4]; 256]);
    for entry in &mut table[1..32] {
        *entry = [0.0, 0.0, 0.0, 1.0];
    }
    for (i, entry) in table[32..41].iter_mut().enumerate() {
        let grey = (26 + 26 * i) as f32 / 255.0;
        *entry = [grey, grey, grey, 1.0];
    }
    table
}

const L: [f32; 3] = [51.0 / 255.0, 102.0 / 255.0, 153.0 / 255.0];

#[test]
fn light_blend_at_life_zero_is_the_light() {
    // Index 0 weighs entry 0 by its own red, 1.0.
    assert_eq!(
        light_blend(&hd_root_table(), 0.0, L),
        [L[0], L[1], L[2], 1.0]
    );
}

#[test]
fn light_blend_at_an_eighth_is_entry_zero_not_the_blacks() {
    // `trunc(0.125 * 255.99997) = 31`: red 0, so weight 0, so entry 0, white.
    assert_eq!(light_blend(&hd_root_table(), 0.125, L), [1.0; 4]);
}

#[test]
fn light_blend_at_half_is_the_light() {
    // Index 127: red 1.0.
    assert_eq!(
        light_blend(&hd_root_table(), 0.5, L),
        [L[0], L[1], L[2], 1.0]
    );
}

#[test]
fn light_blend_truncates_a_partial_weight() {
    // Index 36 has red 130; white toward (50, 100, 150): 255 + (50 - 255) * 130/255 = 150.49,
    // 255 + (100 - 255) * 130/255 = 175.98, 255 + (150 - 255) * 130/255 = 201.47. Truncated
    // 150, 175, 201; rounding would give 150, 176, 201.
    let light = [50.0 / 255.0, 100.0 / 255.0, 150.0 / 255.0];
    let out = light_blend(&hd_root_table(), 36.0 / 255.99997 + 1e-4, light);
    assert_eq!(out[..3], [150.0 / 255.0, 175.0 / 255.0, 201.0 / 255.0]);
}

fn with_word(word: u32, law: ColourLaw) -> ColourMode {
    let mut effect = (*effect("x", true, 10.0)).clone();
    let spec = &mut effect.emitters[0];
    spec.colour_mode = ColourMode::authored(word);
    spec.authored_colour_mode = word;
    effect.with_colour_law(law);
    effect.emitters[0].colour_mode
}

#[test]
fn a_laws_words() {
    use ColourLaw::{Forward, LightBlend};
    for (law, word, want) in [
        (Forward, 3, ColourMode::OverLife),
        (LightBlend, 3, ColourMode::LightBlend),
        (LightBlend, 1, ColourMode::OverLife),
        (LightBlend, 0, ColourMode::OverLife),
        (LightBlend, 2, ColourMode::RandomEntry),
    ] {
        assert_eq!(with_word(word, law), want, "{law:?} word {word}");
    }
}

#[test]
fn a_law_applied_again_replaces_the_first() {
    let mut effect = (*effect("x", true, 10.0)).clone();
    effect.emitters[0].colour_mode = ColourMode::OverLife;
    effect.emitters[0].authored_colour_mode = 3;
    effect.with_colour_law(ColourLaw::LightBlend);
    assert_eq!(effect.emitters[0].colour_mode, ColourMode::LightBlend);
    effect.with_colour_law(ColourLaw::Forward);
    assert_eq!(effect.emitters[0].colour_mode, ColourMode::OverLife);
}

/// `DetonatorMine_Explode`'s entry for Detonator stage 1, `Sub Venom`, mine colour
/// `122 25 255 255`: `0.8` of the way to white is `228, 209, 255`, and the packing's shifts of
/// `9` and `1` move green and red one bit up, so red keeps its low seven bits, green takes red's
/// top bit and blue green's (`docs/ghidra/functions/ps3-hdfury-eu/detonator-mine.md`, "The
/// blast's colour").
#[test]
fn a_live_mine_blast_entry_is_the_executables_packing_not_a_plain_lerp() {
    assert_eq!(
        detonator_mine_blast_entry([122, 25, 255, 255]),
        [200, 163, 255, 255]
    );
    // Stage 2, `Venom`, `0 142 224`: `204, 232, 248`.
    assert_eq!(
        detonator_mine_blast_entry([0, 142, 224, 255]),
        [152, 209, 249, 255]
    );
    // The authored alpha byte rides through; it is never drawn.
    assert_eq!(detonator_mine_blast_entry([255, 255, 255, 0])[3], 0);
}

#[test]
fn one_colour_fills_every_emitters_whole_table() {
    let mut effect = (*effect("x", true, 10.0)).clone();
    effect.emitters.push(effect.emitters[0].clone());
    effect.with_one_colour([51, 102, 153, 255]);
    for spec in &effect.emitters {
        assert!(
            spec.palette
                .iter()
                .all(|entry| *entry == [0.2, 0.4, 0.6, 1.0]),
            "every entry of {} is the one colour",
            spec.name
        );
    }
}

/// One lit emitter, table white with every weight 1, so a particle's RGB is the light itself.
fn lit_effect() -> std::sync::Arc<Effect> {
    let mut effect = (*effect("lit", true, 10.0)).clone();
    effect.emitters[0].colour_mode = ColourMode::LightBlend;
    effect.emitters[0].authored_colour_mode = 3;
    std::sync::Arc::new(effect)
}

fn drawn_rgb(stage: &Stage) -> Vec<[f32; 3]> {
    let (additive, alpha_over) = stage.vertices(Vec3::X, Vec3::Y);
    additive
        .iter()
        .chain(&alpha_over)
        .map(|v| [v.colour[0], v.colour[1], v.colour[2]])
        .collect()
}

#[test]
fn relight_paints_a_lit_instance_with_the_light_sampled_at_its_position() {
    let dark = [50.0 / 255.0, 74.0 / 255.0, 100.0 / 255.0];
    let mut stage = Stage::new();
    let mut rng = oag_core::rng::Rng::new(4);
    let lit = lit_effect();
    stage.play(&lit, Vec3::new(536.0, -22.0, -5.0), 1.0);
    stage.play(&effect("unlit", true, 10.0), Vec3::ZERO, 1.0);
    let mut asked = Vec::new();
    for _ in 0..3 {
        stage.advance(1.0 / 60.0, &mut rng);
        stage.relight(|at| {
            asked.push(at);
            dark
        });
    }
    assert!(
        asked.iter().all(|at| *at == Vec3::new(536.0, -22.0, -5.0)),
        "only the lit instance is sampled, at its own position: {asked:?}"
    );
    assert_eq!(asked.len(), 3, "once per update");
    let rgb = drawn_rgb(&stage);
    let lit_rgb: Vec<_> = rgb.iter().filter(|c| **c != [1.0; 3]).collect();
    assert!(!lit_rgb.is_empty(), "{rgb:?}");
    assert!(lit_rgb.iter().all(|c| **c == dark), "{lit_rgb:?}");
}

#[test]
fn an_instance_nothing_relights_keeps_the_stand_in() {
    let mut stage = Stage::new();
    let mut rng = oag_core::rng::Rng::new(5);
    stage.play(&lit_effect(), Vec3::ZERO, 1.0);
    stage.advance(1.0 / 60.0, &mut rng);
    let rgb = drawn_rgb(&stage);
    assert!(!rgb.is_empty());
    assert!(rgb.iter().all(|c| *c == LIGHT), "{rgb:?}");
}

/// 2048's draw, measured on one particle with its colour byte and the gain poked: only
/// `min(colour * gain, 1)` shows, and the scene is linear in it, where this engine's shader
/// squares the entry.
#[test]
fn a_linear_colour_program_clamps_the_gain_and_holds_the_root() {
    let mut built = (*effect("probe", false, 1.0)).clone();
    for (mode, gained) in [(3, true), (2, false)] {
        built.emitters[0].authored_colour_mode = mode;
        *built.emitters[0].palette = [[0.25, 0.4, 0.75, 0.5]; 256];
        built.with_linear_colour(2.0);
        let want: [f32; 3] = if gained {
            [0.5, 0.8, 1.0]
        } else {
            [0.25, 0.4, 0.75]
        };
        let entry = built.emitters[0].palette[7];
        for (got, want) in entry.iter().zip(want) {
            assert!((got * got - want).abs() < 1e-6, "mode {mode}: {entry:?}");
        }
        assert_eq!(entry[3], 0.5, "alpha is not touched");
    }
    built.emitters[0].authored_colour_mode = 3;
    built.emitters[0].template = true;
    *built.emitters[0].palette = [[0.25; 4]; 256];
    built.with_linear_colour(2.0);
    assert_eq!(
        built.emitters[0].palette[0][0], 0.5,
        "a template takes no gain"
    );
}
