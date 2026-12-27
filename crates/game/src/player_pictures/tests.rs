use super::*;
use oag_race::Mode;
use oag_raceplay::campaign::unlock::model_gate::ModelGate;
use oag_raceplay::catalogue;
use oag_raceplay::ship_select::livery_row::{RaceOn, ship_livery};

const T: &oag_title::Title = oag_pulse::TITLE;

const XML: &str = r#"<Plugin>
<PI_Team name="Assegai"><Values type="Race" location="Data\Ships\Assegai"></Values>
<PI_TeamModel name="Normal"><Values location="ship"></Values>
<PI_ModelSkin name="Alternative"><Values location="Data\Ships\Assegai\ship_alt.dat"></Values>
<Unlock Team="Assegai" loyalty="4000" Exclusive="true"></Unlock></PI_ModelSkin>
</PI_TeamModel></PI_Team></Plugin>"#;

/// The player's own pictures follow the team's variants, under their file names, with nothing to
/// unlock, and a mode with its own craft takes none.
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
    let teams = catalogue::teams(XML);
    let mut records = oag_records::Store::default();
    records.record_loyalty(T, "Assegai", 4000);
    let row = |mode| {
        ship_livery(
            T,
            "Assegai",
            teams.first(),
            &oag_ui::language::StringTable::default(),
            &records,
            &ModelGate::none(),
            RaceOn {
                mode,
                pictures: &listed(T, "Assegai", (mode, None)),
            },
        )
    };

    let livery = row(Mode::TimeTrial);
    let zone = row(Mode::Zone);

    let ids: Vec<&str> = livery.variants.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["", "Alternative", "user:Loud"]);
    assert_eq!(livery.variants[2].1, "Loud");
    assert_eq!(
        livery.skins.last(),
        Some(&("user:Loud".to_string(), "user:/skins/Loud.png".to_string()))
    );
    assert_eq!(
        zone.variants.len(),
        1,
        "a mode with its own craft takes no skin"
    );
    oag_livery::user_skin::publish(Default::default());
}
