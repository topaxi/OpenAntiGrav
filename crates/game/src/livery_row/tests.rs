//! The livery row at the three loyalty points that matter and in the two forced modes.

use super::*;
use oag_race::Mode;

const T: &oag_title::Title = oag_pulse::TITLE;

/// Pulse's definition shape: `Assegai` declares skins under `Normal` and a `Concept` hull;
/// `Plain` declares a `Concept` hull and no skin at all (a pack's team).
const XML: &str = r#"<Plugin>
<PI_Team name="Assegai"><Values type="Race" location="Data\Ships\Assegai"></Values>
<PI_TeamModel name="Normal"><Values location="ship"></Values>
<PI_ModelSkin name="Alternative"><Values location="Data\Ships\Assegai\ship_alt.dat"></Values>
<Unlock Team="Assegai" loyalty="4000" Exclusive="true"></Unlock>
<Unlock Team="any" loyalty="60000" Exclusive="true"></Unlock></PI_ModelSkin>
<PI_ModelSkin name="Eliminator"><Values location="Data\Ships\Assegai\ship_eliminator.dat"></Values>
<Unlock Team="Assegai" loyalty="8000" Exclusive="true"></Unlock></PI_ModelSkin>
</PI_TeamModel>
<PI_TeamModel name="Concept"><Values location="extra"></Values>
<Unlock Team="Assegai" loyalty="25000" Exclusive="true"></Unlock></PI_TeamModel>
</PI_Team>
<PI_Team name="Plain"><Values type="Race" location="Data\Ships\Plain"></Values>
<PI_TeamModel name="Normal"><Values location="ship"></Values></PI_TeamModel>
<PI_TeamModel name="Concept"><Values location="extra"></Values>
<Unlock Team="Plain" loyalty="25000" Exclusive="true"></Unlock></PI_TeamModel>
</PI_Team></Plugin>"#;

fn teams() -> Vec<Team> {
    catalogue::teams(XML)
}

fn row(team: &str, loyalty: u32, mode: Mode) -> Livery {
    let mut records = Store::default();
    records.record_loyalty(T, team, loyalty);
    let teams = teams();
    ship_livery(
        T,
        team,
        teams.iter().find(|candidate| candidate.id == team),
        &oag_ui::language::StringTable::default(),
        &records,
        &crate::unlock::ModelGate::none(),
        (mode, None),
    )
}

fn ids(livery: &Livery) -> Vec<&str> {
    livery.variants.iter().map(|(id, _)| id.as_str()).collect()
}

/// **The reported bug.** A fresh profile has every skin locked; the row used to read that as "no
/// skins" and switch to the variant table, offering a locked Concept hull.
#[test]
fn a_fresh_profile_offers_classic_alone_and_never_the_locked_concept_hull() {
    let livery = row("Assegai", 0, Mode::TimeTrial);
    assert!(livery.skinned);
    assert_eq!(ids(&livery), [""], "Classic only");
}

/// Alternative's own-team price is 4,000: the maintainer's repro, where Concept used to vanish.
#[test]
fn the_first_unlocked_skin_joins_classic_and_nothing_else_appears() {
    let livery = row("Assegai", 4000, Mode::TimeTrial);
    assert_eq!(ids(&livery), ["", "Alternative"]);
}

/// A team on the variant table offers its Concept hull only once the hull's own rows pass.
#[test]
fn a_team_with_no_skins_hides_concept_until_it_is_unlocked_then_offers_both() {
    for (loyalty, expected) in [
        (0, vec!["Ship"]),
        (4000, vec!["Ship"]),
        (25_000, vec!["Ship", "extra"]),
    ] {
        let livery = row("Plain", loyalty, Mode::TimeTrial);
        assert!(!livery.skinned);
        assert_eq!(ids(&livery), expected, "loyalty {loyalty}");
    }
}

#[test]
fn an_eliminator_row_holds_the_eliminator_skin_alone_with_nothing_unlocked() {
    let livery = row("Assegai", 0, Mode::Eliminator);
    assert_eq!(ids(&livery), ["Eliminator"]);
    assert_eq!(livery.skins.len(), 1);
    assert!(livery.skins[0].1.ends_with("ship_eliminator.dat"));
}

#[test]
fn a_zone_row_holds_the_zone_hull_alone() {
    for team in ["Assegai", "Plain"] {
        for mode in [Mode::Zone, Mode::Detonator] {
            let livery = row(team, 100_000, mode);
            assert_eq!(livery.variants.len(), 1, "{team} {mode:?}");
            assert!(livery.skins.is_empty(), "{team} {mode:?}");
        }
    }
}

/// The RACE page's VARIANT row goes through the same gate.
#[test]
fn the_variant_row_is_cut_by_the_hull_gate() {
    let teams = teams();
    let mut records = Store::default();
    assert_eq!(
        gated_variant_choices(
            T,
            "Plain",
            &teams,
            &records,
            &crate::unlock::ModelGate::none()
        )
        .len(),
        1
    );
    records.record_loyalty(T, "Plain", 25_000);
    assert_eq!(
        gated_variant_choices(
            T,
            "Plain",
            &teams,
            &records,
            &crate::unlock::ModelGate::none()
        )
        .len(),
        2
    );
}

/// The row is the mode's own where the race flies the mode's craft (Zone, Detonator) and in an
/// Eliminator race, where the screen shows its `skin fixed` label in place of the cycler, and the
/// player's own in every other mode.
#[test]
fn the_row_is_fixed_for_a_modes_own_craft_and_an_eliminator_race_only() {
    for mode in Mode::ALL {
        let forced = matches!(mode, Mode::Zone | Mode::Detonator | Mode::Eliminator);
        assert_eq!(fixed_row(T, "Feisar", mode), forced, "Pulse {mode:?}");
    }
    // HD has no mode-forced skin (`eliminator_skin` is `None`), so only Zone fixes its row.
    assert!(fixed_row(oag_hd::TITLE, "Feisar", Mode::Zone));
    assert!(fixed_row(oag_hd::TITLE, "Feisar", Mode::Detonator));
    assert!(!fixed_row(oag_hd::TITLE, "Feisar", Mode::Eliminator));
}

/// A native 2048 craft flies its own hull in Zone, so its row goes on picking the craft; the
/// HD-era teams beside it fly the one Zone hull. Detonator's hull is one for both.
#[test]
fn a_native_2048_teams_row_stays_the_players_in_zone() {
    for title in [oag_2048::TITLE, oag_omega::TITLE] {
        let name = title.name;
        assert!(!fixed_row(title, "Feisar2048", Mode::Zone), "{name}");
        assert!(fixed_row(title, "Feisar", Mode::Zone), "{name}");
        assert!(fixed_row(title, "Feisar2048", Mode::Detonator), "{name}");
    }
}

const RATED: &str = r#"<Plugin>
<PI_Team name="Assegai"><Values type="Race" location="Data\Ships\Assegai"></Values>
<FE speed="8" thrust="8" handling="9" shield="7"/></PI_Team>
<PI_Team name="Unrated"><Values type="Race" location="Data\Ships\Unrated"></Values></PI_Team>
</Plugin>"#;

/// Pulse's `TeamSelection_Update` forces the four bars to 10 in mode 6 whatever the team's record
/// says (`zone-mode.md`): the craft is one shared hull. A team with no authored ratings reads full
/// too, and every other mode shows the team's own.
#[test]
fn zone_forces_every_rating_bar_full_on_pulse_alone() {
    let teams = catalogue::teams(RATED);
    let assegai = teams.iter().find(|team| team.id == "Assegai");
    let unrated = teams.iter().find(|team| team.id == "Unrated");
    let full = Rating {
        speed: 10,
        thrust: 10,
        handling: 10,
        shield: 10,
    };
    assert_eq!(ship_rating(T, assegai, Mode::Zone), Some(full));
    assert_eq!(ship_rating(T, unrated, Mode::Zone), Some(full));
    assert_eq!(
        ship_rating(T, assegai, Mode::TimeTrial),
        Some(Rating {
            speed: 8,
            thrust: 8,
            handling: 9,
            shield: 7
        })
    );
    assert_eq!(ship_rating(T, unrated, Mode::TimeTrial), None);
    // HD's Zone screen was not read, so its team's own ratings stand there.
    assert_eq!(
        ship_rating(oag_hd::TITLE, assegai, Mode::Zone),
        ship_rating(oag_hd::TITLE, assegai, Mode::TimeTrial)
    );
}

/// The player's own pictures follow the team's variants, under their file names, with nothing to
/// unlock.
#[test]
fn the_players_pictures_follow_the_teams_variants() {
    let found = oag_livery::user_skin::UserSkin {
        name: "Loud".to_string(),
        path: "/skins/Loud.png".into(),
        stamp: Default::default(),
        info: Default::default(),
        hull: None,
    };
    oag_livery::user_skin::publish([("Assegai".to_string(), vec![found])].into());

    let livery = row("Assegai", 4000, Mode::TimeTrial);
    let zone = row("Assegai", 4000, Mode::Zone);

    assert_eq!(ids(&livery), ["", "Alternative", "user:Loud"]);
    assert_eq!(livery.variants[2].1, "Loud");
    assert_eq!(
        livery.skins.last(),
        Some(&("user:Loud".to_string(), "user:/skins/Loud.png".to_string()))
    );
    assert_eq!(
        ids(&zone).len(),
        1,
        "a mode with its own craft takes no skin"
    );
    oag_livery::user_skin::publish(Default::default());
}
