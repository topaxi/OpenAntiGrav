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
        self.team = setup.team.clone();
        self.hull_variant = setup.hull_variant.clone();
        self.skin = setup.skin.clone();
        self.opponent_teams = setup.opponent_teams.clone();
        self.opponents = setup.opponents;
        self.no_driver_for_class = setup.no_driver_for_class;
        self.people = setup.people;
        self.views = setup.views;
        self.laps_override = setup.laps_override;
        self.weapons_override = setup.weapons_override;
        self.eliminator_kill_target = setup.eliminator_kill_target;
        self.eliminator_score_target = setup.eliminator_score_target;
        self.zone_battle_target = setup.zone_battle_target;
        self.eliminator_rules = setup
            .eliminator_rules
            .as_deref()
            .and_then(oag_title::eliminator::RuleSet::from_name)
            .unwrap_or_default();
        self.add_on_campaign = setup.add_on_campaign.clone();
        self.campaign_event = setup.campaign_event.clone();
        self.mixed_room = setup.mixed_room.clone();
        if setup.mixed_room.is_some() {
            let host = setup.mixed_seats.first();
            self.livery = host.and_then(|seat| named(&seat.livery));
            self.seat_picks = setup
                .mixed_seats
                .iter()
                .skip(1)
                // A file is a stranger's: no more picks than there are other craft.
                .take(oag_gameplay::MAX_SHIPS - 1)
                .map(|seat| crate::SeatPick {
                    team: seat.team.clone(),
                    hull_variant: None,
                    skin: None,
                    livery: named(&seat.livery),
                })
                .collect();
        }
        self.zone_model = setup.zone_model;
        self.ai_prototypes = setup.ai_prototypes;
        self.class = setup.class.clone();
        self.difficulty = launch.difficulty;
        self.skill_level = launch.skill_level;
        self.seed = Some(header.seed);
        self.roster_seed = setup.roster_seed;
        self.tournament_grid = setup.tournament_grid.clone();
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
            skin: self.skin.clone(),
            opponent_teams: self.opponent_teams.clone(),
            opponents: self.opponents,
            no_driver_for_class: self.no_driver_for_class,
            people: self.people,
            views: self.views,
            laps_override: self.laps_override,
            weapons_override: self.weapons_override,
            eliminator_kill_target: self.eliminator_kill_target,
            eliminator_score_target: self.eliminator_score_target,
            zone_battle_target: self.zone_battle_target,
            eliminator_rules: (self.eliminator_rules != oag_title::eliminator::RuleSet::Native)
                .then(|| self.eliminator_rules.name().to_string()),
            add_on_campaign: self.add_on_campaign.clone(),
            campaign_event: self.campaign_event.clone(),
            zone_model: self.zone_model,
            ai_prototypes: self.ai_prototypes,
            roster_seed: Some(self.roster_seed()),
            tournament_grid: self.tournament_grid.clone(),
            tournament_grid_places_people: self.tournament_grid_places_people,
            mixed_room: self.mixed_room.clone(),
            mixed_seats: self.mixed_seats(),
        }
    }
}

impl Options {
    /// What each person of a mixed room flies, the host first; empty in any other race.
    fn mixed_seats(&self) -> Vec<oag_replay::header::SeatSetup> {
        if self.mixed_room.is_none() {
            return Vec::new();
        }
        let seat = |team: Option<&String>, livery: Option<&String>| oag_replay::header::SeatSetup {
            team: team.cloned().unwrap_or_default(),
            livery: livery.cloned().unwrap_or_default(),
        };
        std::iter::once(seat(self.team.as_ref(), self.livery.as_ref()))
            .chain(
                self.seat_picks
                    .iter()
                    .map(|pick| seat(Some(&pick.team), pick.livery.as_ref())),
            )
            .collect()
    }
}

/// A recorded name, none when it was left empty.
fn named(name: &str) -> Option<String> {
    Some(name.to_string()).filter(|name| !name.is_empty())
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
    // After the seats, as the session applies the AI choice: which driver flies reads who is
    // human.
    if let Some(ai) = launch.original_ai {
        race.core.sim.use_original_ai(ai.skill, ai.level);
    }
    Ok(())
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
        setup.mixed_seats = vec![oag_replay::header::SeatSetup::default(); 10_000];
        let mut header = oag_replay::Header::new("2048", "t", "single_race", "venom", "d", 7);
        header.setup = Some(setup);
        let mut rebuilt = Options::default();
        rebuilt.apply_replay(&header).expect("the header applies");
        assert_eq!(rebuilt.seat_picks.len(), oag_gameplay::MAX_SHIPS - 1);
    }
}
