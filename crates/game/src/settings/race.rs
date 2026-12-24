//! The `[race]` section: what the RACE page last chose.
//!
//! Its own module rather than another block in [`crate::settings`] for the
//! same reason [`crate::settings::Controls`] has one: it is a
//! self-contained unit, here a menu-picked launch configuration rather than a
//! pilot preference.

use serde::{Deserialize, Serialize};

/// What the Race page of the menus last chose.
///
/// Persisted for the same reason `source.image` is: a player who always races
/// one team on one circuit should not have to say so twice. These are archive
/// path components and speed-class names, **not display names** - the words the
/// original shows a player for a circuit are content this project does not ship.
/// See `docs/architecture/adr/0006-no-copyrighted-content.md`.
///
/// The command line still wins for the run it is given on, and `--race` skips
/// the menus entirely, so these are what the menus set rather than a second
/// place to configure a race from.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Race {
    /// Which mode's rules run: `time_trial`, `speed_lap` or `zone`.
    ///
    /// One of `oag_race::Mode::ALL`'s tokens. A file carrying anything else
    /// leaves the mode at the default rather than failing the boot, the same way
    /// an unknown speed class does.
    #[serde(default = "default_mode")]
    pub mode: String,
    /// Speed class: `venom`, `flash`, `rapier` or `phantom`.
    #[serde(default = "default_class")]
    pub class: String,
    /// Team id, as the source's own plugin definition spells it.
    ///
    /// **Not `oag_pulse::race::TEAMS`**, which is Pulse's base eight and was what this
    /// said while a stand-in in `boot::load_teams` could still put that list in
    /// front of a player on any source. The roster is the disc's now, so what
    /// is storable here is whatever that disc declares - twelve on the PS2
    /// pressing and on Wipeout HD, nine on Pure.
    #[serde(default = "default_team")]
    pub team: String,
    /// Whether the player has ever picked a team: moved Ship Select's cursor
    /// or changed a TEAM row. Pure opens that screen on Feisar for a profile
    /// that has not - see [`Self::opening_team`] - and [`Self::team`] alone
    /// cannot say "chose the default team" from "never chose".
    #[serde(default)]
    pub team_chosen: bool,
    /// Which circuit, by the id its own plugin definition gives it.
    ///
    /// **A race, not a directory.** `16_Track` and `32_Track` are two entries
    /// and one folder, the second being the first driven the other way, so this
    /// is not a path component and must not be turned into one here - only the
    /// source can say which `.vex` an id loads. See [`oag_raceplay::catalogue`].
    #[serde(default = "default_track")]
    pub track: String,
    /// Which numbered variant of `team`, as a plain digit or the raw suffix
    /// its own directory uses (`"1"`, `"_c1"`), or empty when `team` offers
    /// none. See [`oag_title::RaceDefaults::team_variants`].
    ///
    /// Empty is not "the first variant"; it is "this team has no second
    /// directory at all", which is every team but Wipeout 2048's five and
    /// Wipeout HD/Fury's twelve.
    #[serde(default)]
    pub variant: String,
    /// Whether the player has ever picked a model on Ship Select. Wipeout
    /// HD/Fury opens that screen on `concept1` for a profile that has not -
    /// see [`Self::opening_variant`] - and an empty [`Self::variant`] alone
    /// cannot say "chose the classic hull" from "never chose".
    #[serde(default)]
    pub variant_chosen: bool,
    /// The HD-derived craft picked on Wipeout 2048's HD grid for its downloadable campaigns,
    /// apart from [`Self::team`]: `TeamHD`, one of the guest roster's ids, or empty for
    /// "untouched", which flies the campaign's own craft.
    #[serde(default)]
    pub hd_team: String,
    /// The title's own team and variant a Racebox pick of a pack guest replaced, which its
    /// campaign flies meanwhile.
    #[serde(default)]
    pub native_team: String,
    #[serde(default)]
    pub native_variant: String,
    /// [`Self::hd_team`]'s craft suffix (`""`, `"_c1"`, `"_n1"`): `PlayerLiveryHD`.
    #[serde(default)]
    pub hd_variant: String,
    /// Which `PI_ModelSkin` of `team` the craft is painted in, by the name
    /// the definition declares (`Alternative`), or empty for the baseline
    /// paint. What Ship Select's livery row picks on a title whose teams
    /// declare skins - Pulse - and what a race's `--skin` reads. See
    /// `oag_livery::ship_skin`.
    #[serde(default)]
    pub skin: String,
    /// The Eliminator kill target the `KILLS` row holds, as the disc's own
    /// list spells it (`"5"` to `"25"`), or empty for "untouched", which races
    /// [`oag_race::Mode::ELIMINATOR_KILL_TARGET_DEFAULT`]. Read only in an
    /// Eliminator; see [`Self::eliminator_kill_target`].
    #[serde(default)]
    pub kill_target: String,
    /// The Eliminator score target the `TARGET` row holds, as the disc's slider steps spell it
    /// (`"200"` to `"600"` on HD), or empty for "untouched", which races the slider's minimum.
    /// Read only in an Eliminator; see [`Self::eliminator_score_target`].
    #[serde(default)]
    pub score_target: String,
    /// The zone target the `ZONE TARGET` row holds, as the disc's `NitroTarget` slider steps
    /// spell it (`"15"` to `"55"`), or empty for "untouched", which races the title's default.
    /// Read only in a Zone Battle; see [`Self::zone_battle_target`].
    #[serde(default)]
    pub zone_target: String,
    /// The Eliminator rule set the `RULES` row holds, as `oag_title::eliminator::RuleSet::name`
    /// spells it, or empty for "untouched", which races the title's own. Read only in an
    /// Eliminator; see [`Self::eliminator_rules`].
    #[serde(default)]
    pub eliminator_rules: String,
    /// How many races a network Tournament runs, `"2"` to `"8"`.
    #[serde(default = "default_tournament_races")]
    pub tournament_races: String,
    /// The `WEAPONS` row's pick, as the disc's own `Weapons` list spells it
    /// (`"On"` or `"Off"`), or empty for "untouched", which is the list's
    /// authored default (`On`). Read only in a single race, the one mode whose
    /// row is editable; see [`Self::weapons_override`].
    #[serde(default)]
    pub weapons: String,
    /// The windows the layout screen last chose, spelled as `--window-seats` spells them
    /// (`"3,1"`, `"4,2v"`), or empty for one window, which is a split screen in the one.
    /// What the screen starts from next time; another head count is dealt anew from it
    /// ([`oag_ui_screens::window_layout::Picker::new`]). **Chosen, not measured.**
    #[serde(default)]
    pub window_seats: String,
    /// The monitor of each further window of [`Self::window_seats`], by the name the platform
    /// gives it, window 2 first. A name this machine no longer has is its first monitor.
    #[serde(default)]
    pub window_monitors: Vec<String>,
    /// Who sat in each pane of [`Self::window_seats`] the last time the seat assignment screen
    /// went on, one device key per pane in pane order (`oag_game::split_screen::device_key`:
    /// `keyboard`, `keyboard 2`, a pad's name and its number among pads of that name). The next
    /// screen opens with each seated device back in its pane. **Chosen, not measured.**
    #[serde(default)]
    pub window_panes: Vec<String>,
}

/// Time trial: the mode the RACE page opens on, and the one the reference
/// captures under `data/traces/` were taken in.
fn default_mode() -> String {
    oag_race::Mode::TimeTrial.name().to_string()
}
/// The length the campaign's own tournament cells author (`docs/networking/tournament.md`).
fn default_tournament_races() -> String {
    "4".to_string()
}
fn default_class() -> String {
    "venom".to_string()
}
fn default_team() -> String {
    oag_raceplay::DEFAULT_TEAM.to_string()
}
/// The circuit the reference scenario is on, so the default run is the one
/// every capture under `data/traces/` was taken against.
fn default_track() -> String {
    "16_Track".to_string()
}

impl Default for Race {
    fn default() -> Self {
        Self {
            mode: default_mode(),
            class: default_class(),
            team: default_team(),
            team_chosen: false,
            track: default_track(),
            variant: String::new(),
            variant_chosen: false,
            hd_team: String::new(),
            native_team: String::new(),
            native_variant: String::new(),
            hd_variant: String::new(),
            skin: String::new(),
            kill_target: String::new(),
            score_target: String::new(),
            zone_target: String::new(),
            eliminator_rules: String::new(),
            tournament_races: default_tournament_races(),
            weapons: String::new(),
            window_seats: String::new(),
            window_monitors: Vec::new(),
            window_panes: Vec::new(),
        }
    }
}

impl Race {
    /// Whether the MODE row holds Tournament, which only a network RACE page lists.
    #[must_use]
    pub fn picks_tournament(&self) -> bool {
        self.mode == oag_race::Mode::Tournament.name()
    }

    /// The mode a race off the RACE page runs: the MODE row's, a Tournament being a run of
    /// Single Races. `None` for a token no mode has.
    #[must_use]
    pub fn page_mode(&self) -> Option<oag_race::Mode> {
        if self.picks_tournament() {
            Some(oag_race::Mode::SingleRace)
        } else {
            oag_race::Mode::from_name(&self.mode)
        }
    }

    /// The weapons switch a launch in `mode` carries, or `None` to leave it to
    /// [`oag_race::Mode::weapons_enabled`].
    ///
    /// Only a single race honours the `WEAPONS` row: the original greys it in
    /// every other mode and forces its value there (Time Trial, Speed Lap and
    /// Zone `Off`, Eliminator `On` - `docs/formats/race-setup.md`), which is
    /// what `Mode::weapons_enabled` already says.
    #[must_use]
    pub fn weapons_override(&self, mode: oag_race::Mode) -> Option<bool> {
        if mode != oag_race::Mode::SingleRace {
            return None;
        }
        match self.weapons.as_str() {
            "On" => Some(true),
            "Off" => Some(false),
            _ => None,
        }
    }

    /// The kill target a launch in `mode` carries: the `KILLS` row's pick in an
    /// Eliminator, and `None` in every other mode (nothing reads it there) or
    /// while the row is untouched, which leaves the default to `Race::start`.
    #[must_use]
    pub fn eliminator_kill_target(&self, mode: oag_race::Mode) -> Option<u32> {
        (mode == oag_race::Mode::Eliminator)
            .then(|| self.kill_target.parse().ok())
            .flatten()
    }

    /// The score target a launch in `mode` carries: the `TARGET` row's pick in an Eliminator,
    /// and `None` in every other mode or while the row is untouched, which leaves the
    /// slider's minimum to `oag_raceplay::score_law`.
    #[must_use]
    pub fn eliminator_score_target(&self, mode: oag_race::Mode) -> Option<u32> {
        (mode == oag_race::Mode::Eliminator)
            .then(|| self.score_target.parse().ok())
            .flatten()
    }

    /// The zone target a launch in `mode` carries: the `ZONE TARGET` row's pick in a Zone
    /// Battle, and `None` in every other mode or while the row is untouched, which leaves the
    /// title's default (`oag_title::zone_battle::ZoneBattle::default_target`).
    #[must_use]
    pub fn zone_battle_target(&self, mode: oag_race::Mode) -> Option<u16> {
        (mode == oag_race::Mode::ZoneBattle)
            .then(|| self.zone_target.parse().ok())
            .flatten()
    }

    /// Takes an online room's race into the RACE page's picks, so ROOM SETTINGS shows what the
    /// room has and START sends no pick the owner did not make. Returns each row and its new
    /// value. A row the room's mode does not read keeps the stored pick.
    pub fn take_room(
        &mut self,
        room: &oag_net::wire::online::RoomSettings,
    ) -> Vec<(&'static str, String)> {
        let tournament = oag_net::series::mode(&room.mode) == Some(oag_race::Mode::Tournament);
        // A Tournament's races are Single Races, so it keeps their rows.
        let mode = if tournament {
            Some(oag_race::Mode::SingleRace)
        } else {
            oag_net::series::mode(&room.mode)
        };
        let mut rows = vec![("race.mode", room.mode.clone(), &mut self.mode)];
        if tournament {
            rows.push((
                "race.tournament_races",
                (room.legs.len() + 1).to_string(),
                &mut self.tournament_races,
            ));
        }
        rows.extend([("race.class", room.class.clone(), &mut self.class)]);
        // A target of `0` names no row value: the stored pick stays.
        if mode == Some(oag_race::Mode::ZoneBattle) && room.zone_target > 0 {
            rows.push((
                "race.zone_target",
                room.zone_target.to_string(),
                &mut self.zone_target,
            ));
        }
        if mode == Some(oag_race::Mode::SingleRace) {
            let weapons = if room.weapons { "On" } else { "Off" };
            rows.push(("race.weapons", weapons.to_string(), &mut self.weapons));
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
                &mut self.eliminator_rules,
            ));
            // A target of `0` names no row value: the stored pick stays.
            if room.eliminator_score_target > 0 {
                rows.push((
                    "race.score_target",
                    room.eliminator_score_target.to_string(),
                    &mut self.score_target,
                ));
            }
            if room.eliminator_kill_target > 0 {
                rows.push((
                    "race.kill_target",
                    room.eliminator_kill_target.to_string(),
                    &mut self.kill_target,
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

    /// The Eliminator rule set a launch in `mode` carries: the `RULES` row's pick in an Eliminator,
    /// the title's own in every other mode or while the row is untouched.
    #[must_use]
    pub fn eliminator_rules(&self, mode: oag_race::Mode) -> oag_title::eliminator::RuleSet {
        if mode != oag_race::Mode::Eliminator {
            return oag_title::eliminator::RuleSet::Native;
        }
        oag_title::eliminator::RuleSet::from_name(&self.eliminator_rules).unwrap_or_default()
    }

    /// The team Ship Select opens on: the stored team, or the title's
    /// fresh-profile row ([`oag_title::RaceDefaults::fresh_team`]) while the
    /// player has not picked one. A stored team other than the unpicked
    /// default always wins, so a config written before [`Self::team_chosen`]
    /// existed keeps what it had.
    #[must_use]
    pub fn opening_team(&self, title: &oag_title::Title) -> &str {
        match title.race.fresh_team {
            Some(fresh) if !self.team_chosen && self.team == default_team() => fresh.team,
            _ => self.team_on(title.race),
        }
    }

    /// Ship Select opened showing `shown`: stored as the team, unless it is the title's
    /// fresh-profile row standing in for a team never picked. That row is shown, not stored, so
    /// a profile that only looked at Pure's list still opens Pulse's on its own first row;
    /// [`Self::pick_team`] stores it once confirmed. Whether anything changed.
    pub fn open_team(&mut self, title: &oag_title::Title, shown: &str) -> bool {
        let fresh_row = !self.team_chosen
            && self.team == default_team()
            && title
                .race
                .fresh_team
                .is_some_and(|fresh| fresh.team == shown);
        if fresh_row || self.team == shown {
            return false;
        }
        self.team = shown.to_string();
        true
    }

    /// The team Ship Select opens on, and a room is entered with: the title's fresh-profile row
    /// where nobody has picked one, else the stored team.
    #[must_use]
    pub fn opening_team(&self, title: &oag_title::Title) -> &str {
        match title.race.fresh_team {
            Some(fresh) if !self.team_chosen && self.team == default_team() => fresh.team,
            _ => &self.team,
        }
    }

    /// The player picked `team`: moved the cursor to it, confirmed it or chose it on a TEAM row.
    /// [`Self::team`], or empty where it is the never-picked default and names a pack guest:
    /// that default stays a team this title does not offer, so a fresh profile flies its own.
    #[must_use]
    pub fn team_on(&self, race: &oag_title::RaceDefaults) -> &str {
        if !self.team_chosen && self.team == default_team() && race.is_pack_guest(&self.team) {
            ""
        } else {
            &self.team
        }
    }

    /// Keeps the current team as the title's own pick, when it is one: what its campaign
    /// flies while the stored team is a pack guest. Called where a pick is committed, not as a
    /// row is cycled past.
    pub fn note_native(&mut self, race: &oag_title::RaceDefaults) {
        if self.team_chosen && !self.team.is_empty() && !race.is_pack_guest(&self.team) {
            self.native_team.clone_from(&self.team);
            self.native_variant.clone_from(&self.variant);
        }
    }

    pub fn pick_team(&mut self, team: &str) {
        self.team = team.to_string();
        self.team_chosen = true;
    }

    /// The model Ship Select opens on: the stored variant, or on Wipeout
    /// HD/Fury the fresh-profile default (`oag_hd::race::FRESH_PROFILE_VARIANT`)
    /// while the player has not picked one. A non-empty stored variant always
    /// wins, so a config written before [`Self::variant_chosen`] existed keeps
    /// what it had.
    #[must_use]
    pub fn opening_variant(&self, title: &oag_title::Title) -> &str {
        match title.race.fresh_variant {
            Some(fresh) if self.variant.is_empty() && !self.variant_chosen => fresh.variant,
            _ => &self.variant,
        }
    }

    /// These settings as a network room opens Ship Select on them and races them: the
    /// classic hull where nobody has picked a model, so that a Fury player meets a plain HD
    /// one, and where this install lacks the model the stored pick asks for (`lacked`, on a
    /// [`Self::variant`]). A pick somebody made otherwise stands. Never saved.
    #[must_use]
    pub fn in_a_room(&self, title: &oag_title::Title, lacked: impl Fn(&str) -> bool) -> Self {
        let mut race = self.clone();
        let fresh = title.race.fresh_variant.map(|fresh| fresh.variant);
        let unpicked = fresh.is_some_and(|fresh| !self.variant_chosen && self.variant == fresh);
        if unpicked || lacked(&self.variant) {
            race.variant = String::new();
        }
        // The empty id now means the classic hull, not "nobody chose".
        if fresh.is_some() && race.variant.is_empty() {
            race.variant_chosen = true;
        }
        race
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_race::Mode;

    /// A Pure profile that has never picked a team opens Team Selection on Feisar,
    /// the definition's first row, where the original's fresh memory stick rests
    /// (`docs/ui/selection-screens.md`, "The row a fresh profile opens on"); Pulse
    /// keeps its stored default, Assegai, its own first row. A pick, or a stored
    /// team from before the flag existed, wins.
    #[test]
    fn pure_opens_team_selection_on_feisar_until_a_team_is_picked() {
        let mut race = Race::default();
        assert_eq!(race.opening_team(oag_pure::TITLE), "Feisar");
        assert_eq!(race.opening_team(oag_pulse::TITLE), "Assegai");

        race.team_chosen = true;
        assert_eq!(race.opening_team(oag_pure::TITLE), "Assegai");

        let stored = Race {
            team: "Qirex".to_string(),
            ..Race::default()
        };
        assert_eq!(stored.opening_team(oag_pure::TITLE), "Qirex");
    }

    /// Opening Pure's list on its fresh row does not store it: the profile is still unpicked, and
    /// Pulse's Ship Select still opens on Assegai. Confirming stores it as a pick, for both.
    #[test]
    fn a_fresh_row_only_shown_is_not_another_titles_team() {
        let mut race = Race::default();
        assert!(!race.open_team(oag_pure::TITLE, "Feisar"));
        assert_eq!(race.opening_team(oag_pure::TITLE), "Feisar");
        assert_eq!(race.opening_team(oag_pulse::TITLE), "Assegai");

        race.pick_team("Feisar");
        assert_eq!(race.opening_team(oag_pure::TITLE), "Feisar");
        assert_eq!(race.opening_team(oag_pulse::TITLE), "Feisar");
    }

    /// The TARGET row reaches a launch only in an Eliminator, and only once touched.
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
        let rows = race.take_room(&room);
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
        race.take_room(&room);
        assert_eq!(race.weapons, "Off", "no WEAPONS choice in an Eliminator");
        assert_eq!(
            (race.eliminator_rules.as_str(), race.score_target.as_str()),
            ("fury", "300")
        );
        assert_eq!(race.kill_target, "15", "the room names no kill target");
    }

    #[test]
    fn the_target_pick_is_an_eliminator_launch_option_only() {
        let untouched = Race::default();
        assert_eq!(untouched.eliminator_score_target(Mode::Eliminator), None);
        let picked = Race {
            score_target: "400".to_string(),
            ..Race::default()
        };
        assert_eq!(picked.eliminator_score_target(Mode::Eliminator), Some(400));
        assert_eq!(picked.eliminator_score_target(Mode::SingleRace), None);
        assert_eq!(picked.eliminator_kill_target(Mode::Eliminator), None);
    }

    #[test]
    fn the_zone_target_pick_is_a_zone_battle_launch_option_only() {
        let untouched = Race::default();
        assert_eq!(untouched.zone_battle_target(Mode::ZoneBattle), None);
        let picked = Race {
            zone_target: "45".to_string(),
            ..Race::default()
        };
        assert_eq!(picked.zone_battle_target(Mode::ZoneBattle), Some(45));
        assert_eq!(picked.zone_battle_target(Mode::Zone), None);
        assert_eq!(picked.eliminator_score_target(Mode::Eliminator), None);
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

    /// Online a Fury player nobody picked for flies the classic hull; a pick stands, unless
    /// this install does not ship it.
    #[test]
    fn a_room_starts_an_unpicked_fury_player_on_the_classic_hull() {
        let room = |variant: &str, chosen: bool, lacked: &str| {
            let race = Race {
                variant: variant.to_string(),
                variant_chosen: chosen,
                ..Race::default()
            };
            let room = race.in_a_room(oag_hd::TITLE, |v| v == lacked);
            room.opening_variant(oag_hd::TITLE).to_string()
        };
        assert_eq!(room("", false, "-"), "");
        assert_eq!(room("_c1", false, "-"), "", "opened on, never picked");
        assert_eq!(room("_c1", true, "-"), "_c1");
        assert_eq!(room("_n1", false, "-"), "_n1");
        assert_eq!(room("_c1", true, "_c1"), "");
        let offline = Race::default().opening_variant(oag_hd::TITLE).to_string();
        assert_eq!(offline, "_c1", "offline is as it was");
    }
}
