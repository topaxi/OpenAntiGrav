//! A Single Race of eight on a Pulse circuit: the desktop's own `oag_raceplay` race, loaded
//! headless and ticked with one person's input. The console and the host build the same
//! race from the same options, so their world hashes are compared tick for tick.

use oag_core::math::{Mat4, Vec3};
use oag_gameplay::{InputSnapshot, PlayerInputs};
use oag_mesh::craft_shadow::{
    Cast, FADE_REACH, HullScratch, Placement, hull_corners, hull_triangles_with,
};
use oag_mesh::mesh::GpuVertex;
use oag_raceplay::{Options, Race, ViewSetup};
use oag_vex::shadow_occluder::Occluder;

pub const TRACK: &str = r"Data\Environments\16_Track\track.vex";

/// What a player picks in the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// The circuit's `.vex` entry.
    pub track: String,
    pub team: String,
    /// `VENOM`, `FLASH`, `RAPIER` or `PHANTOM`.
    pub class: String,
    pub weapons: bool,
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            track: TRACK.to_string(),
            team: "Assegai".to_string(),
            class: "VENOM".to_string(),
            weapons: true,
        }
    }
}

/// The race both sides load. `source` is a disc image, or the extraction made of it.
pub fn options(source: &str, choice: &Choice) -> Options {
    Options {
        source: source.to_string(),
        server_source: true,
        no_overrides: true,
        track: Some(choice.track.clone()),
        team: Some(choice.team.clone()),
        class: choice.class.clone(),
        mode: oag_race::Mode::SingleRace,
        opponents: true,
        weapons_override: Some(choice.weapons),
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
    /// The disc's HUD for this race.
    pub hud: oag_hud::Assets,
    /// The loader's report, for the console's log.
    pub report: Vec<String>,
}

impl Field {
    /// # Errors
    ///
    /// As `oag_raceplay::load_sim`.
    pub fn load(source: &str, choice: &Choice) -> Result<Self, String> {
        let options = options(source, choice);
        let loaded = oag_raceplay::load_sim(&options).map_err(|e| format!("{e:#}"))?;
        let view = ViewSetup::headless_on(&options, &loaded.circuit);
        let teams = loaded.setup.slot_teams.clone();
        let mut race = Box::new(Race::start(loaded.setup, view, loaded.modules));
        // What the desktop does after a load (`oag-game`'s `ai_choice`): the
        // original's driver flies the opponents, on the race box's default rung.
        // Its own fallbacks keep our driver where the tables do not read.
        race.core
            .sim
            .use_original_ai(None, options.difficulty.level());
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
        let mut report = loaded.report;
        let hud = oag_raceplay::race_hud(&mut disc.archives, disc.title, &options, &mut report);
        Ok(Self {
            hud,
            hulls,
            race,
            teams,
            report,
        })
    }

    /// The player's HUD as of the last tick, from the simulation alone.
    #[must_use]
    pub fn readout(&self) -> oag_hud::Readout {
        self.race.core.sim_readout(self.race.core.player_slot())
    }

    /// Lays this tick's HUD out into `painter`: atlas 0 the value face, 1 the captions', 2
    /// the rows', 3 the skin's. `false` where the disc authored none that loaded.
    pub fn paint_hud(&self, readout: &oag_hud::Readout, screen: &mut crate::ui::Screen) -> bool {
        let hud = &self.hud;
        let Some(layout) = hud.layout.as_ref() else {
            return false;
        };
        let cx = oag_hud::Context {
            layout,
            strings: &hud.strings,
            sheet: &hud.sheet,
            art: hud.art,
            hud_line_height: hud.font.line_height,
            small_line_height: hud.small_font.line_height,
            default_line_height: hud.default_font.line_height,
            skin_line_height: hud.skin_font.line_height,
            skin_atlas: Some(&hud.skin_font),
            template_digit: oag_hud::TemplateDigit::of(&hud.font),
            default_border: layout.default_border(),
            tag_label: hud.tag_label.as_ref(),
        };
        let frame = oag_hud::draw_list(&cx, readout);
        let style = self.text_style();
        screen.list(&frame.sprites, &hud.font, 0, style);
        screen.list(&frame.hud_text, &hud.font, 0, style);
        screen.list(&frame.small_text, &hud.small_font, 1, style);
        screen.list(&frame.default_text, &hud.default_font, 2, style);
        screen.list(&frame.skin_text, &hud.skin_font, 3, style);
        true
    }

    /// Lays `overlay` over what `painter` holds, in the HUD's faces.
    pub fn paint_over(&self, overlay: &crate::screens::Overlay, screen: &mut crate::ui::Screen) {
        let style = self.text_style();
        screen.list(&overlay.rows, &self.hud.default_font, 2, style);
        screen.list(&overlay.large, &self.hud.font, 0, style);
    }

    /// How the title's HUD text is laid out.
    fn text_style(&self) -> oag_ui::quads::HudStretch {
        let mut style = oag_ui::quads::HudStretch::default();
        style.take_hud_text(self.hud.art);
        style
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
        // The board fills in as the rest of the field crosses; a no-op until then.
        self.race.core.refresh_results();
        self.race.core.sim.drain_cues();
        self.race.core.sim.drain_mod_sounds();
    }

    /// A sphere that holds the shadow of the craft in `slot` wherever the road under it is, for
    /// a view test: a craft just outside the picture can throw its shadow into it. `hull` is
    /// the radius of a sphere about the craft that holds its hull.
    pub fn shadow_room(&self, slot: usize, hull: f32) -> (Vec3, f32) {
        let ship = &self.race.core.sim.world.ships[slot];
        // The deepest road a shadow is drawn on, as `shadow_placements_of` looks for it.
        let reach = FADE_REACH
            * oag_physics::hover::target_height(
                &ship.handling,
                ship.physics.mag_lock_blend,
                ship.physics.slowdown_timer,
            );
        let [x, y, z] = oag_pulse::shadow::WORLD_AXIS;
        let slant = (x * x + z * z).sqrt() / y.abs();
        let body = &ship.physics.body;
        (
            body.position - body.up() * (reach * 0.5),
            hull + reach * 0.5 + slant * (hull + reach),
        )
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
        for placement in self.shadow_placements(drawn) {
            let slot = placement.silhouette;
            let Some(cast) = self.flat_cast(&placement, model(slot)) else {
                continue;
            };
            if fitted(slot) {
                sim.cast_hull(cast.hull, cast.model, cast.axis, &placement, out, scratch);
            } else {
                hull_triangles_with(&cast, out, scratch);
            }
        }
    }

    /// [`Self::cast_shadows`] with every polygon on the plane under its craft, each corner
    /// handed to `corner` with how dark it is, for a renderer with a vertex of its own.
    pub fn cast_flat_shadows(
        &self,
        drawn: &[usize],
        model: impl Fn(usize) -> Mat4,
        scratch: &mut HullScratch,
        mut corner: impl FnMut(Vec3, f32),
    ) {
        for placement in self.shadow_placements(drawn) {
            if let Some(cast) = self.flat_cast(&placement, model(placement.silhouette)) {
                let darkness = cast.darkness();
                hull_corners(&cast, scratch, |at| corner(at, darkness));
            }
        }
    }

    fn shadow_placements(&self, drawn: &[usize]) -> Vec<Placement> {
        let sim = &self.race.core.sim;
        sim.shadow_placements_of(
            |slot| sim.world.ships[slot].physics.body,
            // The road under a craft whose shadow is not drawn need not be looked for.
            |slot| !drawn.contains(&slot),
        )
    }

    fn flat_cast(&self, placement: &Placement, model: Mat4) -> Option<Cast<'_>> {
        Some(Cast {
            hull: self.hulls.get(placement.silhouette)?.as_ref()?,
            model,
            axis: oag_pulse::shadow::WORLD_AXIS.into(),
            contact: placement.contact,
            normal: placement.normal,
            strength: placement.strength,
        })
    }

    /// The world hash: every craft's state and everything that moves it.
    pub fn hash(&self) -> u64 {
        self.race.core.sim.state_hash()
    }
}
