//! An online room's picks into the RACE page's (`oag_net`'s room settings).

use oag_raceplay::settings::Race;

/// Takes an online room's race into the RACE page's picks, so ROOM SETTINGS shows what the
/// room has and START sends no pick the owner did not make. Returns each row and its new
/// value. A row the room's mode does not read keeps the stored pick.
pub fn take_room(
    race: &mut Race,
    room: &oag_net::wire::online::RoomSettings,
) -> Vec<(&'static str, String)> {
    let tournament = oag_net::series::mode(&room.mode) == Some(oag_race::Mode::Tournament);
    // A Tournament's races are Single Races, so it keeps their rows.
    let mode = if tournament {
        Some(oag_race::Mode::SingleRace)
    } else {
        oag_net::series::mode(&room.mode)
    };
    let mut rows = vec![("race.mode", room.mode.clone(), &mut race.mode)];
    if tournament {
        rows.push((
            "race.tournament_races",
            (room.legs.len() + 1).to_string(),
            &mut race.tournament_races,
        ));
    }
    rows.extend([("race.class", room.class.clone(), &mut race.class)]);
    // A target of `0` names no row value: the stored pick stays.
    if mode == Some(oag_race::Mode::ZoneBattle) && room.zone_target > 0 {
        rows.push((
            "race.zone_target",
            room.zone_target.to_string(),
            &mut race.zone_target,
        ));
    }
    if mode == Some(oag_race::Mode::SingleRace) {
        let weapons = if room.weapons { "On" } else { "Off" };
        rows.push(("race.weapons", weapons.to_string(), &mut race.weapons));
    }
    if mode == Some(oag_race::Mode::Eliminator) {
        let rules = if room.eliminator_rules.is_empty() {
            oag_title::eliminator::RuleSet::Native.name()
        } else {
            &room.eliminator_rules
        };
        rows.push((
            "race.eliminator_rules",
            rules.to_string(),
            &mut race.eliminator_rules,
        ));
        // A target of `0` names no row value: the stored pick stays.
        if room.eliminator_score_target > 0 {
            rows.push((
                "race.score_target",
                room.eliminator_score_target.to_string(),
                &mut race.score_target,
            ));
        }
        if room.eliminator_kill_target > 0 {
            rows.push((
                "race.kill_target",
                room.eliminator_kill_target.to_string(),
                &mut race.kill_target,
            ));
        }
    }
    rows.into_iter()
        .map(|(key, value, stored)| {
            stored.clone_from(&value);
            (key, value)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ROOM SETTINGS shows the room's own picks: a row the mode reads takes the room's value,
    /// every other row keeps the stored one.
    #[test]
    fn an_edited_rooms_picks_replace_the_stored_ones_where_the_mode_reads_them() {
        let mut race = Race {
            weapons: "On".to_string(),
            kill_target: "15".to_string(),
            ..Race::default()
        };
        let mut room = oag_net::wire::online::RoomSettings {
            mode: "single_race".to_string(),
            weapons: false,
            ..Default::default()
        };
        let rows = take_room(&mut race, &room);
        assert!(
            rows.contains(&("race.weapons", "Off".to_string())),
            "{rows:?}"
        );
        assert_eq!(
            (race.weapons.as_str(), race.kill_target.as_str()),
            ("Off", "15")
        );
        room.mode = "eliminator".to_string();
        room.weapons = true;
        room.eliminator_rules = "fury".to_string();
        room.eliminator_score_target = 300;
        take_room(&mut race, &room);
        assert_eq!(race.weapons, "Off", "no WEAPONS choice in an Eliminator");
        assert_eq!(
            (race.eliminator_rules.as_str(), race.score_target.as_str()),
            ("fury", "300")
        );
        assert_eq!(race.kill_target, "15", "the room names no kill target");
    }

    /// Both launch routes hand the pick to the race: `--race` through `prepare.rs`, a RACE-page
    /// START through `launch_race`, which also clears a campaign cell's target.
    #[test]
    fn both_launch_routes_carry_the_zone_target_pick() {
        let prepare = include_str!("../app/prepare.rs");
        assert!(
            prepare
                .contains("zone_battle_target: self.settings.race.zone_battle_target(self.mode)"),
            "--race must race the stored ZONE TARGET"
        );
        let menus = include_str!("../app/session/menus.rs");
        assert!(
            menus.contains(
                "race_options.zone_battle_target = self.settings.race.zone_battle_target("
            ),
            "a RACE-page launch must race the ZONE TARGET row's pick"
        );
        // The pick is by mode, so it is read once the launch's mode is settled: read before, a
        // first Zone Battle would race the title's default.
        let at = |text| menus.find(text).expect("in the launch path");
        assert!(
            at("race_options.mode = mode_for_people(")
                < at("race_options.zone_battle_target = self.settings.race.zone_battle_target("),
        );
    }
}
