//! A Single Race of eight on a Pulse circuit: the desktop's own `oag_raceplay` race, loaded
//! headless and ticked with one person's input. The console and the host build the same
//! race from the same options, so their world hashes are compared tick for tick.

use oag_core::math::Mat4;
use oag_gameplay::{InputSnapshot, PlayerInputs};
use oag_mesh::craft_shadow::{Cast, HullScratch, hull_triangles_with};
use oag_mesh::mesh::GpuVertex;
use oag_raceplay::{Options, Race, ViewSetup};
use oag_vex::shadow_occluder::Occluder;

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
    /// Each grid slot's authored shadow hull, where its ship model carries one.
    hulls: Vec<Option<Occluder>>,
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
        let mut disc = oag_source::title::open_source(source, Vec::new(), Vec::new())
            .map_err(|e| format!("{e:#}"))?;
        let hulls = teams
            .iter()
            .map(|team| {
                let model = disc
                    .archives
                    .read_name(&format!(r"Data\Ships\{team}\Ship.vex"));
                Ok(Occluder::of_model(&model.map_err(|e| e.to_string())?).map(|found| found.0))
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            hulls,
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

    /// [`Self::learn`], written out for a machine that cannot afford it.
    ///
    /// # Errors
    ///
    /// As `export_speed_plans`.
    pub fn bake_plans(&mut self) -> Result<Vec<u8>, String> {
        self.race.core.export_speed_plans()
    }

    /// Takes the plans [`Self::bake_plans`] wrote instead of learning them.
    ///
    /// # Errors
    ///
    /// As `import_speed_plans`.
    pub fn take_plans(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.race.core.import_speed_plans(bytes)
    }

    pub fn tick(&mut self, player: InputSnapshot) {
        let slot = self.race.core.player_slot();
        let mut inputs = PlayerInputs::none();
        inputs.set(slot, player);
        self.race.tick(&inputs);
        self.race.core.sim.drain_cues();
        self.race.core.sim.drain_mod_sounds();
    }

    /// Appends the shadow of every craft in `drawn` to `out` as triangles, in world space:
    /// its hull cast along the original's axis and laid on the road, as the desktop's
    /// `original` tier. `model` places a slot's hull as it is drawn. Where `fitted` says no,
    /// the polygon stays on the plane under the craft instead of being laid on the road,
    /// which is what nearly all of the time goes on.
    pub fn cast_shadows(
        &self,
        drawn: &[usize],
        fitted: impl Fn(usize) -> bool,
        model: impl Fn(usize) -> Mat4,
        out: &mut Vec<GpuVertex>,
        scratch: &mut HullScratch,
    ) {
        let sim = &self.race.core.sim;
        let placements =
            sim.shadow_placements_of(|slot| sim.world.ships[slot].physics.body, |_| false);
        for placement in placements {
            let slot = placement.silhouette;
            if let Some(Some(hull)) = self.hulls.get(slot)
                && drawn.contains(&slot)
            {
                let axis = oag_pulse::shadow::WORLD_AXIS.into();
                if fitted(slot) {
                    sim.cast_hull(hull, model(slot), axis, &placement, out, scratch);
                } else {
                    let cast = Cast {
                        hull,
                        model: model(slot),
                        axis,
                        contact: placement.contact,
                        normal: placement.normal,
                        strength: placement.strength,
                    };
                    hull_triangles_with(&cast, out, scratch);
                }
            }
        }
    }

    /// The world hash: every craft's state and everything that moves it.
    pub fn hash(&self) -> u64 {
        self.race.core.sim.state_hash()
    }
}
