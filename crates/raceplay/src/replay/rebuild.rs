//! Rebuilding a recorded race from its header and a source.
//!
//! The header carries the title it was recorded on, the resolved launch request
//! ([`oag_replay::header::Setup`]) and the launch settings (`options`); the **source** - the
//! disc image or extracted package of that title - is the reader's own, so it is an argument.
//! Whether the rebuilt race is the recorded one is the tick-zero hash's to say
//! ([`oag_replay::Verifier::new`]).

use anyhow::{Context, Result, bail};
use oag_gameplay::Controller;
use oag_replay::Header;

use super::Launch;
use crate::extensions::Prepared;
use crate::{Loaded, Options, Race, SimSetup, ViewSetup};

impl Options {
    /// The options a header's race was loaded with, over `source`.
    ///
    /// # Errors
    ///
    /// A header with no `[setup]` (written before the table existed, or by a writer with no
    /// request to record), or a mode token this build does not know.
    pub fn for_replay(header: &Header, source: &str) -> Result<Self> {
        let mut options = Self {
            source: source.to_string(),
            ..Self::default()
        };
        options.apply_replay(header)?;
        Ok(options)
    }

    /// Sets what `header` records of the launch request on these options, leaving the rest (the
    /// source, mods, texture packs) as they are: a caller that built its options from a command
    /// line takes the recorded race's circuit, team, class, mode and seed this way.
    ///
    /// # Errors
    ///
    /// As [`Self::for_replay`].
    pub fn apply_replay(&mut self, header: &Header) -> Result<()> {
        let Some(setup) = &header.setup else {
            bail!("the replay records no launch request ([setup]), so its race cannot be rebuilt");
        };
        let launch = Launch::from_table(&header.options)?;
        self.mode = oag_race::Mode::from_recorded_name(&setup.mode)
            .with_context(|| format!("the replay names the mode {:?}", setup.mode))?;
        self.track = setup.track.clone();
        self.team = recorded(setup.team.as_deref());
        self.hull_variant = recorded(setup.hull_variant.as_deref());
        self.skin = recorded(setup.skin.as_deref());
        // A file is a stranger's: lists are no longer than the grid, names plain ones.
        self.opponent_teams = setup
            .opponent_teams
            .iter()
            .filter_map(|team| recorded(Some(team)))
            .take(OPPONENT_TEAMS_MAX)
            .collect();
        self.opponents = setup.opponents;
        self.no_driver_for_class = setup.no_driver_for_class;
        self.people = setup.people;
        self.views = setup.views;
        self.laps_override = setup.laps_override;
        self.weapons_override = setup.weapons_override;
        self.eliminator_kill_target = setup.eliminator_kill_target;
        self.eliminator_score_target = setup.eliminator_score_target;
        self.eliminator_time_limit = setup.eliminator_time_limit;
        self.zone_battle_target = setup.zone_battle_target;
        self.eliminator_rules = setup
            .eliminator_rules
            .as_deref()
            .and_then(oag_title::eliminator::RuleSet::from_name)
            .unwrap_or_default();
        self.add_on_campaign = setup.add_on_campaign.clone();
        self.campaign_event = setup.campaign_event.clone();
        self.mixed_room = setup.mixed_room.clone();
        let (livery, seats) = picks_of(setup);
        self.livery = recorded(livery.as_deref());
        self.seat_picks = seats
            .iter()
            .take(oag_gameplay::MAX_SHIPS - 1)
            // A seat with no team ends the list: a pick is the next slot's, so none is skipped.
            .map_while(|seat| {
                Some(crate::SeatPick {
                    team: recorded(Some(&seat.team))?,
                    hull_variant: recorded(Some(&seat.hull_variant)),
                    skin: recorded(Some(&seat.skin)),
                    livery: recorded(Some(&seat.livery)),
                })
            })
            .collect();
        self.zone_model = setup.zone_model;
        self.ai_prototypes = setup.ai_prototypes;
        self.class = setup.class.clone();
        self.difficulty = launch.difficulty;
        self.skill_level = launch.skill_level;
        self.seed = Some(header.seed);
        self.roster_seed = setup.roster_seed;
        self.opponent_paint = setup
            .opponent_paint
            .as_deref()
            .and_then(|name| name.parse().ok())
            .unwrap_or_default();
        self.tournament_grid = setup
            .tournament_grid
            .iter()
            .copied()
            .take(oag_gameplay::MAX_SHIPS)
            .collect();
        self.tournament_grid_places_people = setup.tournament_grid_places_people;
        self.recorded_mods = Some(header.mods.clone());
        self.recorded_active_mods = Some(header.active_mods.clone());
        // An online room's race mounted a network race's layers, so its rebuild does too.
        if super::Room::from_table(&header.options)?.is_some() {
            self.network = true;
        }
        Ok(())
    }

    /// [`Self::replay_setup`] with `circuit`, the entry the load settled on, as the track when
    /// none was named, so a rebuild from the header does not depend on the default being the
    /// same one. A Zone race's entry is the zone variant of the circuit named and a foreign
    /// track has no archive entry: both keep what was named.
    #[must_use]
    pub fn replay_setup_on(&self, circuit: &str) -> oag_replay::header::Setup {
        let mut setup = self.replay_setup();
        if setup.track.is_none()
            && self.mode != oag_race::Mode::Zone
            && !circuit.starts_with("foreign:")
        {
            setup.track = Some(circuit.to_string());
        }
        setup
    }

    /// What the grid's roster is drawn from: [`Options::roster_seed`], else the world's seed.
    #[must_use]
    pub(crate) fn roster_seed(&self) -> u64 {
        self.roster_seed.or(self.seed).unwrap_or(crate::SEED)
    }

    /// The request a race loaded with these options is recorded under.
    #[must_use]
    pub fn replay_setup(&self) -> oag_replay::header::Setup {
        oag_replay::header::Setup {
            mode: self.mode.name().to_string(),
            class: self.class.clone(),
            track: self.track.clone(),
            team: self.team.clone(),
            hull_variant: self.hull_variant.clone(),
            // The player's own picture stays on this machine: the file names the normal paint.
            skin: self
                .skin
                .clone()
                .filter(|id| !oag_title::player_skin::is_player_skin(id)),
            livery: self.livery.clone(),
            opponent_teams: self.opponent_teams.clone(),
            opponents: self.opponents,
            no_driver_for_class: self.no_driver_for_class,
            people: self.people,
            views: self.views,
            laps_override: self.laps_override,
            weapons_override: self.weapons_override,
            eliminator_kill_target: self.eliminator_kill_target,
            eliminator_score_target: self.eliminator_score_target,
            eliminator_time_limit: self.eliminator_time_limit,
            zone_battle_target: self.zone_battle_target,
            eliminator_rules: (self.eliminator_rules != oag_title::eliminator::RuleSet::Native)
                .then(|| self.eliminator_rules.name().to_string()),
            add_on_campaign: self.add_on_campaign.clone(),
            campaign_event: self.campaign_event.clone(),
            zone_model: self.zone_model,
            ai_prototypes: self.ai_prototypes,
            roster_seed: Some(self.roster_seed()),
            opponent_paint: (self.opponent_paint != Default::default())
                .then(|| self.opponent_paint.name().to_string()),
            tournament_grid: self.tournament_grid.clone(),
            tournament_grid_places_people: self.tournament_grid_places_people,
            mixed_room: self.mixed_room.clone(),
            seats: self.seats(),
            mixed_seats: Vec::new(),
        }
    }
}

impl Options {
    /// What each person after the first flies.
    fn seats(&self) -> Vec<oag_replay::header::SeatSetup> {
        self.seat_picks
            .iter()
            .map(|pick| oag_replay::header::SeatSetup {
                team: pick.team.clone(),
                hull_variant: pick.hull_variant.clone().unwrap_or_default(),
                skin: pick
                    .skin
                    .clone()
                    .filter(|id| !oag_title::player_skin::is_player_skin(id))
                    .unwrap_or_default(),
                livery: pick.livery.clone().unwrap_or_default(),
            })
            .collect()
    }
}

/// The first person's livery and everybody else's picks, from either spelling.
fn picks_of(
    setup: &oag_replay::header::Setup,
) -> (Option<String>, &[oag_replay::header::SeatSetup]) {
    match setup.mixed_seats.split_first() {
        Some((host, rest)) if setup.seats.is_empty() => (Some(host.livery.clone()), rest),
        _ => (setup.livery.clone(), &setup.seats),
    }
}

/// The longest team, skin or folder name taken from a file. Chosen: over twice any title's.
const NAME_MAX: usize = 64;

/// The most opponent teams taken from a file. Chosen: over twice any title's roster.
const OPPONENT_TEAMS_MAX: usize = 64;

/// A recorded name, none when it is empty or no plain name of a team or skin: it is looked up in
/// an archive that may be a directory, so no path may be spelled with it.
fn recorded(name: Option<&str>) -> Option<String> {
    name.filter(|name| {
        !name.is_empty()
            && name.len() <= NAME_MAX
            && !name.starts_with('\\')
            && !name.contains("..")
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_-@.\\ ".contains(c))
    })
    .map(str::to_string)
}

/// The race `header` was recorded from, loaded from `source`.
///
/// # Errors
///
/// [`Options::for_replay`]'s or the load's.
pub fn load_recorded(header: &Header, source: &str) -> Result<Loaded> {
    let options = Options::for_replay(header, source)?;
    crate::load(&options).context("loading the replay's race")
}

/// The race `header` was recorded from, started from `setup`, `view` and `modules` with the
/// recorded launch settings
/// and its recorded seats, before its first tick.
///
/// The seats are the header's: a split screen makes its slots [`Controller::Local`] after
/// [`Race::start`], and `World::controllers` is hashed, so a race that left them to the start
/// disagrees at tick zero.
///
/// # Errors
///
/// A launch setting this build does not know.
pub fn start_recorded(
    setup: SimSetup,
    view: ViewSetup,
    modules: Prepared,
    header: &Header,
) -> Result<Race> {
    let mut race = Race::start(setup, view, modules);
    apply_recorded(&mut race, header)?;
    Ok(race)
}

/// What a recorded race had written to it after [`Race::start`]: `header`'s launch settings and
/// its seats. [`start_recorded`] does it to a race it starts; a viewer that was handed a race
/// loaded by the ordinary path does it to that one.
///
/// # Errors
///
/// A launch setting this build does not know.
pub fn apply_recorded(race: &mut Race, header: &Header) -> Result<()> {
    crate::extensions::check_recorded(&header.mods, race.core.sim.mods_used()).map_err(|why| {
        anyhow::anyhow!("the replay's simulation modules are not this race's: {why}")
    })?;
    let launch = Launch::from_table(&header.options)?;
    race.core.sim.apply_launch(&launch);
    for &slot in &header.slots {
        if let Some(controller) = race.core.sim.world.controllers.get_mut(usize::from(slot)) {
            *controller = Controller::Local;
        }
    }
    // After the seats: an online room's people are remote, not local.
    if let Some(room) = super::Room::from_table(&header.options)? {
        race.core.sim.apply_room(&room);
    }
    if header.seat > 0 {
        race.set_seat(Some(usize::from(header.seat)));
    }
    if !header.names.is_empty() {
        race.core.set_person_names(recorded_names(&header.names));
    }
    // After the seats, as the session applies the AI choice: which driver flies reads who is
    // human.
    if let Some(ai) = launch.original_ai {
        race.core.sim.use_original_ai(ai.skill, ai.level);
        if let Some((pad_tracking, weapon_avoidance)) = ai.event_skills {
            race.core
                .sim
                .set_original_event_ai_skills(pad_tracking, weapon_avoidance);
        }
    }
    Ok(())
}

/// The people's names a file holds: no more than the grid's, each cut to a lobby name's length.
fn recorded_names(names: &[String]) -> Vec<String> {
    names
        .iter()
        .take(oag_gameplay::MAX_SHIPS)
        .map(|name| name.chars().filter(|c| !c.is_control()).take(24).collect())
        .collect()
}

/// The race `header` was recorded from, loaded from `source` and started as
/// [`start_recorded`] starts it.
///
/// # Errors
///
/// [`load_recorded`]'s and [`start_recorded`]'s.
pub fn rebuild(header: &Header, source: &str) -> Result<Race> {
    let loaded = load_recorded(header, source)?;
    start_recorded(loaded.setup, loaded.view, loaded.modules, header)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A recording of a Tournament's later leg rebuilds on that leg's grid.
    #[test]
    fn a_tournaments_grid_survives_the_recorded_request() {
        let recorded = Options {
            tournament_grid: vec![2, 1, 3],
            tournament_grid_places_people: true,
            ..Options::default()
        };
        assert_eq!(recorded.replay_setup().tournament_grid, [2, 1, 3]);
        let mut header = oag_replay::Header::new("pulse", "t", "tournament", "venom", "d", 7);
        header.setup = Some(recorded.replay_setup());
        let mut rebuilt = Options::default();
        rebuilt.apply_replay(&header).expect("the header applies");
        assert_eq!(rebuilt.tournament_grid, [2, 1, 3]);
        assert!(rebuilt.tournament_grid_places_people);
    }

    /// A recording names the normal paint for the player's own picture, which stays on this
    /// machine.
    #[test]
    fn a_player_picture_is_not_recorded() {
        let options = Options {
            skin: Some("user:Loud".to_string()),
            seat_picks: vec![crate::SeatPick {
                team: "Feisar".to_string(),
                hull_variant: None,
                skin: Some("user:Loud".to_string()),
                livery: None,
            }],
            ..Options::default()
        };
        let setup = options.replay_setup();
        assert_eq!(setup.skin, None);
        assert_eq!(setup.seats[0].skin, "");
        let disc = Options {
            skin: Some("Alternative".to_string()),
            ..Options::default()
        };
        assert_eq!(disc.replay_setup().skin.as_deref(), Some("Alternative"));
    }

    /// A replay of a race that could field a prototype rebuilds one that can.
    #[test]
    fn the_prototype_draw_survives_the_recorded_request() {
        let recorded = Options {
            ai_prototypes: true,
            ..Options::default()
        };
        let mut header = oag_replay::Header::new("2048", "t", "single_race", "venom", "d", 7);
        header.setup = Some(recorded.replay_setup());
        let mut rebuilt = Options::default();
        rebuilt.apply_replay(&header).expect("the header applies");
        assert!(rebuilt.ai_prototypes);
    }

    /// A replay is a file people share: a seat list longer than the grid is cut to it.
    #[test]
    fn a_mixed_rooms_seat_list_is_no_longer_than_the_grid() {
        let mut setup = Options {
            mixed_room: Some("hd-fury".to_string()),
            ..Options::default()
        }
        .replay_setup();
        let seat = oag_replay::header::SeatSetup {
            team: "Feisar".to_string(),
            ..Default::default()
        };
        setup.mixed_seats = vec![seat; 10_000];
        let mut header = oag_replay::Header::new("2048", "t", "single_race", "venom", "d", 7);
        header.setup = Some(setup);
        let mut rebuilt = Options::default();
        rebuilt.apply_replay(&header).expect("the header applies");
        assert_eq!(rebuilt.seat_picks.len(), oag_gameplay::MAX_SHIPS - 1);
    }
}
