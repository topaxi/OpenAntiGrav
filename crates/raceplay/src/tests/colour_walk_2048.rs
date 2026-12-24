//! 2048's emitters index their colour table forward by age, and those of colour mode 3 draw at
//! twice their table's colour (`docs/ghidra/functions/vita-2048-eu-v104/particle-colour.md`).

use oag_fx::psys::LIGHT;
use oag_title::{Title, engine_effects};

/// `WO_ROCKET_EXPLO`'s root authors colour mode 3 over a table that is white, black on entries 1
/// to 31, a grey ramp to 40 and white from 41: black smoke in the first eighth of its life.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_rocket_blasts_root_is_black_early_in_its_life_and_white_after() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let mut archives = oag_2048::open(&source.display().to_string()).expect("2048 opens");
    let title: &Title = oag_2048::TITLE;
    let (effect, _) = crate::assets::listed_particle_effect(
        &mut archives,
        title.race.effect_dir_for("track"),
        title.effects,
        engine_effects::CRAFT_BLAST_EFFECT,
        false,
        title.effects.colour_walk,
        title.effects,
    )
    .expect("the effect loads");
    let root = &effect.emitters[0];
    assert_eq!(
        (root.name.as_str(), root.authored_colour_mode),
        ("WO_ROCKET_EXPLO", 3)
    );
    for (age, grey) in [(0.0, 255), (0.05, 0), (0.14, 102), (0.5, 255), (0.9, 255)] {
        let colour = root.colour_mode.colour(&root.palette, age, 0, LIGHT);
        // The mode 3 gain taken back out: the loaded entry is the file's by the root of it.
        let got =
            [colour[0], colour[1], colour[2]].map(|c| (c / 2.0_f32.sqrt() * 255.0).round() as u8);
        assert_eq!(got, [grey; 3], "age {age}");
    }
    // Entry 35 is the file's 102 grey. The program draws `texel * colour * kColourScale`, `2.0`
    // for this mode 3 root; ours' shader squares its product, so the entry holds the root of it.
    let held = root.palette[35][0];
    assert!(
        (held - 2.0_f32.sqrt() * 102.0 / 255.0).abs() < 1e-6,
        "{held}"
    );
    // No other emitter of the effect is mode 3, so no other entry passes `1.0`.
    for other in &effect.emitters[1..] {
        assert_ne!(other.authored_colour_mode, 3, "{}", other.name);
        assert!(
            other
                .palette
                .iter()
                .all(|e| e[..3].iter().all(|c| *c <= 1.0))
        );
    }
}
