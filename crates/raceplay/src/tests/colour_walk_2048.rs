//! 2048's emitters index their colour table forward by age, and its draw is
//! `texel^2 * min(colour * gain, 1)`, the gain being two on colour mode 3
//! (`docs/ghidra/functions/vita-2048-eu-v104/particle-colour.md`).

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
    for (age, grey) in [(0.0, 255), (0.05, 0), (0.14, 204), (0.5, 255), (0.9, 255)] {
        let colour = root.colour_mode.colour(&root.palette, age, 0, LIGHT);
        // The entry is the root of what the program multiplies the squared texel by.
        let got = [colour[0], colour[1], colour[2]].map(|c| (c * c * 255.0).round() as u8);
        assert_eq!(got, [grey; 3], "age {age}");
    }
    // Every entry is the vertex program's clamped output, mode 3 or not.
    for other in &effect.emitters {
        assert!(
            other
                .palette
                .iter()
                .all(|e| e[..3].iter().all(|c| *c <= 1.0))
        );
    }
}
