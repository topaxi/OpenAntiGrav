//! What a slot flies and wears, by hull kind. No game data.

use super::*;

fn teams() -> Vec<String> {
    ["Alpha", "Beta", "Gamma"].map(String::from).to_vec()
}

fn race(mode: Mode) -> crate::Options {
    crate::Options {
        mode,
        ..crate::Options::default()
    }
}

/// The hulls of a three-craft Pulse grid with `variant` picked, where no team but Alpha ships
/// it.
fn flown(
    options: &crate::Options,
    variant: &str,
    circuit: Option<&'static str>,
) -> Vec<Option<String>> {
    hulls(
        oag_pulse::TITLE,
        &teams(),
        options,
        (Some(variant), circuit),
        |entry| entry.contains("Alpha"),
    )
}

#[test]
fn a_normal_grid_swaps_no_hull() {
    assert_eq!(
        flown(&race(Mode::SingleRace), "Ship", None),
        [None, None, None]
    );
}

#[test]
fn a_picked_variant_reaches_the_field_where_the_team_ships_it_and_the_player_regardless() {
    let flown = flown(&race(Mode::SingleRace), "Concept", None);
    assert_eq!(flown, [Some("Concept".into()), None, None]);
    let mine = hulls(
        oag_pulse::TITLE,
        &teams(),
        &race(Mode::SingleRace),
        (Some("Concept"), None),
        |_| false,
    );
    assert_eq!(mine[0].as_deref(), Some("Concept"));
}

#[test]
fn a_zone_race_flies_its_own_craft_and_swaps_none() {
    assert_eq!(
        flown(&race(Mode::Zone), "Concept", Some("Other")),
        [None, None, None]
    );
}

#[test]
fn a_circuits_hull_beats_every_pick() {
    let flown = flown(&race(Mode::SingleRace), "Concept", Some("Other"));
    assert_eq!(flown, vec![Some("Other".to_string()); 3]);
}

#[test]
fn an_eliminator_swaps_no_hull_for_a_variant() {
    assert_eq!(
        flown(&race(Mode::Eliminator), "Concept", None),
        [None, None, None]
    );
    assert_eq!(
        variant(
            oag_pulse::TITLE,
            0,
            &race(Mode::Eliminator),
            Some("Concept")
        ),
        None
    );
}

#[test]
fn only_an_eliminator_of_a_title_with_a_skin_for_it_forces_one() {
    assert!(mode_forces_skin(oag_pulse::TITLE.race, Mode::Eliminator));
    assert!(!mode_forces_skin(oag_pulse::TITLE.race, Mode::SingleRace));
}

#[cfg(feature = "view")]
mod paint {
    use super::*;

    fn forced() -> Vec<(String, String)> {
        vec![
            ("Alpha".to_string(), "alpha.dat".to_string()),
            ("Beta".to_string(), "beta.dat".to_string()),
        ]
    }

    fn skins(worn: &[Option<Worn<'_>>]) -> Vec<Option<String>> {
        worn.iter()
            .map(|worn| {
                let worn = worn.expect("every slot is painted");
                assert_eq!(worn.hull_variant, None, "the plain hull");
                worn.skin.map(String::from)
            })
            .collect()
    }

    #[test]
    fn every_craft_takes_the_mode_skin_and_a_team_without_one_stays_plain() {
        let forced = forced();
        let worn = force(&teams(), Vec::new(), |_| Some("disc.dat"), &forced);
        assert_eq!(
            skins(&worn),
            [Some("alpha.dat".into()), Some("beta.dat".into()), None]
        );
    }

    #[test]
    fn a_persons_own_picture_beats_the_mode_skin() {
        let forced = forced();
        let own = |slot| (slot == 1).then_some("user:mine.png");
        let worn = force(&teams(), Vec::new(), own, &forced);
        assert_eq!(skins(&worn)[1].as_deref(), Some("user:mine.png"));
        assert_eq!(skins(&worn)[0].as_deref(), Some("alpha.dat"));
    }

    #[test]
    fn a_slot_that_has_a_paint_keeps_it() {
        let forced = forced();
        let drawn = Worn {
            skin: Some("drawn.dat"),
            ..Worn::default()
        };
        let worn = force(&teams(), vec![None, Some(drawn)], |_| None, &forced);
        assert_eq!(skins(&worn)[1].as_deref(), Some("drawn.dat"));
        assert_eq!(skins(&worn)[0].as_deref(), Some("alpha.dat"));
    }
}
