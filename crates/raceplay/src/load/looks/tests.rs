//! The mode's paint, slot by slot. No game data.

use super::*;

fn teams() -> Vec<String> {
    ["Alpha", "Beta", "Gamma"].map(String::from).to_vec()
}

fn forced() -> Vec<(String, String)> {
    vec![
        ("Alpha".to_string(), "alpha.dat".to_string()),
        ("Beta".to_string(), "beta.dat".to_string()),
    ]
}

fn skins(painted: &[Option<oag_livery::Paint<'_>>]) -> Vec<Option<String>> {
    painted
        .iter()
        .map(|paint| {
            let paint = paint.expect("every slot is painted");
            assert_eq!(paint.hull_variant, None, "the plain hull");
            paint.skin.map(String::from)
        })
        .collect()
}

#[test]
fn every_craft_takes_the_mode_skin_and_a_team_without_one_stays_plain() {
    let forced = forced();
    let painted = force(&teams(), Vec::new(), |_| Some("disc.dat"), &forced);
    assert_eq!(
        skins(&painted),
        [Some("alpha.dat".into()), Some("beta.dat".into()), None]
    );
}

#[test]
fn a_persons_own_picture_beats_the_mode_skin() {
    let forced = forced();
    let painted = force(
        &teams(),
        Vec::new(),
        |slot| (slot == 1).then_some("user:mine.png"),
        &forced,
    );
    assert_eq!(skins(&painted)[1].as_deref(), Some("user:mine.png"));
    assert_eq!(skins(&painted)[0].as_deref(), Some("alpha.dat"));
}

#[test]
fn a_slot_that_has_a_paint_keeps_it() {
    let forced = forced();
    let drawn = oag_livery::Paint {
        skin: Some("drawn.dat"),
        ..oag_livery::Paint::default()
    };
    let painted = force(&teams(), vec![None, Some(drawn)], |_| None, &forced);
    assert_eq!(skins(&painted)[1].as_deref(), Some("drawn.dat"));
    assert_eq!(skins(&painted)[0].as_deref(), Some("alpha.dat"));
}

#[test]
fn only_an_eliminator_of_a_title_with_a_skin_for_it_forces_one() {
    let pulse = oag_pulse::TITLE.race;
    assert!(mode_forces_skin(pulse, Mode::Eliminator));
    assert!(!mode_forces_skin(pulse, Mode::SingleRace));
}
