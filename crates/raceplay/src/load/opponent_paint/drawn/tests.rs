use super::*;

const RULE: &OpponentPaintRule = &oag_pulse::race::OPPONENT_PAINT;

fn team() -> Team {
    crate::catalogue::all_teams(&[r#"<Definition><PI_Team name="Feisar">
        <Values location="Data\Ships\Feisar"/>
        <PI_TeamModel name="Normal">
        <PI_ModelSkin name="Alternative"><Values location="Data\Ships\Feisar\ship_alt.dat"/></PI_ModelSkin>
        <PI_ModelSkin name="Eliminator"><Values location="Data\Ships\Feisar\ship_eliminator.dat"/></PI_ModelSkin>
        </PI_TeamModel>
    </PI_Team></Definition>"#
        .to_string()])
    .remove(0)
}

fn picks<'a>(choice: OpponentPaint, skin: Option<&'a str>, hull: Option<&'a str>) -> Picks<'a> {
    Picks {
        choice,
        skin,
        hull,
        seed: 7,
        forced: false,
    }
}

fn original(skin: Option<&str>, hull: Option<&str>, has_hull: bool) -> Option<Chosen> {
    let picks = picks(OpponentPaint::Original, skin, hull);
    choose(RULE, &picks, 1, Some(&team()), &[], has_hull)
}

#[test]
fn the_field_wears_the_paint_the_player_picked_on_its_own_team() {
    let alt = original(Some("Alternative"), None, false).expect("painted");
    assert_eq!(alt.skin.as_deref(), Some(r"Data\Ships\Feisar\ship_alt.dat"));
    let elim = original(Some("Eliminator"), None, false).expect("painted");
    assert_eq!(
        elim.skin.as_deref(),
        Some(r"Data\Ships\Feisar\ship_eliminator.dat")
    );
}

/// The original searches the picked path, and a player's own picture names neither paint.
#[test]
fn a_players_own_picture_leaves_the_field_in_its_own_paint() {
    assert_eq!(original(Some("user:Alternative"), None, false), None);
    assert_eq!(original(None, None, false), None);
}

#[test]
fn the_field_flies_the_players_model_where_its_team_ships_it() {
    let concept = original(None, Some("concept"), true).expect("the model");
    assert_eq!(concept.hull_variant.as_deref(), Some("concept"));
    assert_eq!(original(None, Some("concept"), false), None);
}

fn random(seed: u64, slot: usize, own: &[(String, String)]) -> Chosen {
    let mut picks = picks(OpponentPaint::Random, None, Some("concept"));
    picks.seed = seed;
    choose(RULE, &picks, slot, Some(&team()), own, true).expect("a paint")
}

#[test]
fn random_draws_every_paint_and_never_the_players_model() {
    let own = [("user:Loud".to_string(), "user:/Loud.png".to_string())];
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..200 {
        let chosen = random(seed, 1, &own);
        assert_eq!(chosen.hull_variant, None);
        assert_eq!(chosen, random(seed, 1, &own), "a restart keeps it");
        seen.insert(chosen.skin);
    }
    assert_eq!(
        seen.len(),
        4,
        "normal, alternative, eliminator, own: {seen:?}"
    );
}

#[test]
fn a_mode_that_paints_the_field_draws_only_the_pictures_for_it() {
    let own = [("user:Loud".to_string(), "user:/Loud.png".to_string())];
    let mut picks = picks(OpponentPaint::Random, None, None);
    picks.forced = true;
    let pick = |own: &[(String, String)]| choose(RULE, &picks, 1, Some(&team()), own, false);

    assert_eq!(
        pick(&own).and_then(|c| c.skin).as_deref(),
        Some("user:/Loud.png")
    );
    assert_eq!(pick(&[]), None, "the mode's own paint");
}

/// A replay has none of the pictures: every opponent that wore a disc paint still does.
#[test]
fn a_missing_picture_changes_no_other_draw() {
    let own = [("user:Loud".to_string(), "user:/Loud.png".to_string())];
    let mut kept = 0;
    for seed in 0..100 {
        let with = random(seed, 3, &own);
        if with.skin.as_deref() == Some("user:/Loud.png") {
            continue;
        }
        kept += 1;
        assert_eq!(random(seed, 3, &[]), with);
    }
    assert!(kept > 40);
}
