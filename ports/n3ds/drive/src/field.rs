//! A Single Race of eight on a Pulse circuit: the desktop's own `oag_raceplay` race, loaded
//! headless and ticked with one person's input. The console and the host build the same
//! race from the same options, so their world hashes are compared tick for tick.

use oag_gameplay::{InputSnapshot, PlayerInputs};
use oag_raceplay::{Options, Race, ViewSetup};

pub const TRACK: &str = r"Data\Environments\16_Track\track.vex";

/// The race both sides load. `source` is a disc image, or the extraction made of it.
pub fn options(source: &str) -> Options {
    Options {
        source: source.to_string(),
        server_source: true,
        no_overrides: true,
        track: Some(TRACK.to_string()),
        mode: oag_race::Mode::SingleRace,
        opponents: true,
        weapons_override: Some(false),
        seed: Some(1),
        ..Options::default()
    }
}

pub struct Field {
    pub race: Box<Race>,
    /// Each grid slot's team, for its hull.
    pub teams: Vec<String>,
    /// The loader's report, for the console's log.
    pub report: Vec<String>,
}

impl Field {
    /// # Errors
    ///
    /// As `oag_raceplay::load_sim`.
    pub fn load(source: &str) -> Result<Self, String> {
        let options = options(source);
        let loaded = oag_raceplay::load_sim(&options).map_err(|e| format!("{e:#}"))?;
        let view = ViewSetup::headless_on(&options, &loaded.circuit);
        let teams = loaded.setup.slot_teams.clone();
        let race = Box::new(Race::start(loaded.setup, view, loaded.modules));
        Ok(Self {
            race,
            teams,
            report: loaded.report,
        })
    }

    /// Learns the opponents' speed plans, which the first tick otherwise stalls on. The
    /// same plans either way: no craft has moved.
    pub fn learn(&mut self) {
        self.race.core.ensure_speed_plans();
    }

    pub fn tick(&mut self, player: InputSnapshot) {
        let slot = self.race.core.player_slot();
        let mut inputs = PlayerInputs::none();
        inputs.set(slot, player);
        self.race.tick(&inputs);
        self.race.core.sim.drain_cues();
        self.race.core.sim.drain_mod_sounds();
    }

    /// The world hash: every craft's state and everything that moves it.
    pub fn hash(&self) -> u64 {
        self.race.core.sim.state_hash()
    }
}
