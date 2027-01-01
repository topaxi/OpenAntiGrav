//! A race on a Pulse circuit in any mode of the race page: the desktop's own `oag_raceplay`
//! race, loaded headless and ticked with one person's input. The console and the host build the same
//! race from the same options, so their world hashes are compared tick for tick.

use std::cell::RefCell;

use oag_core::math::{Mat4, Vec3};
use oag_gameplay::{InputSnapshot, PlayerInputs};
use oag_mesh::craft_shadow::{Cast, HullShape, Placement};
use oag_raceplay::craft_light::HullRig;
use oag_raceplay::craft_shadow::CastScratch;
use oag_raceplay::intro_camera::IntroCue;
use oag_raceplay::tournament::Progress;
use oag_raceplay::{Options, Race, SlotWorn, ViewSetup, hull_entry};
use oag_vex::shadow_occluder::{Occluder, OutlineScratch};

pub const TRACK: &str = r"Data\Environments\16_Track\track.vex";

/// What a player picks in the menu.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub mode: oag_race::Mode,
    /// The circuit's `.vex` entry.
    pub track: String,
    pub team: String,
    /// The player's hull stem in place of the team's ordinary one; empty for that one.
    pub hull: String,
    /// The paint picked (a `PI_ModelSkin` name); `None` for `Classic`.
    pub skin: Option<String>,
    /// `VENOM`, `FLASH`, `RAPIER` or `PHANTOM`.
    pub class: String,
    /// The WEAPONS row's pick; a mode that fixes it ignores this.
    pub weapons: bool,
    /// The Eliminator's KILLS row; `None` is the mode's default.
    pub kill_target: Option<u32>,
    /// Opponents fly this project's driver (the AI DRIVER row), not the original's.
    pub ai_ours: bool,
    /// The AI DIFFICULTY row.
    pub difficulty: oag_ai::Difficulty,
    /// What the data folder's mods set on the weapon tables.
    pub tuning: oag_raceplay::front::tuning::Tuning,
    /// The language the race's strings are read in; the source's default when `None`.
    pub language: Option<String>,
    /// The HUD STYLE row, `None` until it is changed.
    pub hud_style: Option<String>,
    /// The campaign cell this race was launched from.
    pub cell: Option<Box<CellRace>>,
    /// The race's luck ([`crate::luck::Dealer`]).
    pub seed: u64,
    /// The seed the opposing field was drawn from, where it is not [`Self::seed`].
    pub roster_seed: Option<u64>,
}

impl Choice {
    /// Whether this is a tournament's leg after its first, which keeps the field.
    #[must_use]
    pub fn later_leg(&self) -> bool {
        let run = self.cell.as_ref().and_then(|cell| cell.tournament.as_ref());
        run.is_some_and(|run| run.progress.leg_number() > 1)
    }

    /// What the opposing field is drawn from.
    #[must_use]
    pub fn roster(&self) -> u64 {
        self.roster_seed.unwrap_or(self.seed)
    }
}

/// A grid cell as `RACE CAMPAIGN` launches it.
#[derive(Debug, Clone, PartialEq)]
pub struct CellRace {
    /// The cell as its race reads it (`oag_raceplay::campaign::cell::raced_cell`).
    pub cell: oag_tables::race_campaign::Cell,
    pub difficulty: oag_tables::race_campaign::Difficulty,
    pub plan: oag_raceplay::campaign::launch::CellPlan,
    /// A Tournament cell's run of legs, standing at the leg this race is.
    pub tournament: Option<Tournament>,
}

/// What a Tournament carries from leg to leg.
#[derive(Debug, Clone, PartialEq)]
pub struct Tournament {
    pub progress: Progress,
    /// The opponents' skill the first leg resolved, which every leg flies at
    /// (`crates/game/src/app/session/campaign.rs`, `ai_skill_scale`).
    pub skill_scale: Option<f32>,
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            mode: oag_race::Mode::SingleRace,
            track: TRACK.to_string(),
            team: "Assegai".to_string(),
            hull: String::new(),
            skin: None,
            class: "VENOM".to_string(),
            weapons: true,
            kill_target: None,
            ai_ours: false,
            difficulty: oag_ai::Difficulty::default(),
            tuning: oag_raceplay::front::tuning::Tuning::default(),
            language: None,
            hud_style: None,
            cell: None,
            seed: crate::luck::TEST_SEED,
            roster_seed: None,
        }
    }
}

/// The race both sides load. `source` is a disc image, or the extraction made of it.
pub fn options(source: &str, choice: &Choice) -> Options {
    let mut options = Options {
        source: source.to_string(),
        server_source: true,
        // No override folder and no mod entries: the weapon values alone.
        race_layering: Some(choice.tuning.layering()),
        track: Some(choice.track.clone()),
        team: Some(choice.team.clone()),
        skin: choice.skin.clone(),
        hull_variant: Some(choice.hull.clone()).filter(|hull| !hull.is_empty()),
        class: choice.class.clone(),
        mode: choice.mode,
        weapons_override: choice.mode.weapons_choosable().then_some(choice.weapons),
        eliminator_kill_target: choice.kill_target,
        seed: Some(choice.seed),
        roster_seed: choice.roster_seed,
        difficulty: choice.difficulty,
        language: choice.language.clone(),
        hud_style: choice.hud_style.clone(),
        ..Options::default()
    };
    if let Some(race) = &choice.cell {
        oag_raceplay::campaign::cell::apply_cell(
            &mut options,
            &race.cell,
            &race.plan,
            Some(race.difficulty),
        );
        options.skill_level =
            oag_raceplay::campaign::cell::campaign_skill_level(true, None, Some(race.difficulty));
        options.campaign = true;
        // A later leg's circuit and grid; the first leg's are the cell's own.
        if let Some(run) = &race.tournament
            && run.progress.leg_number() > 1
        {
            run.progress.set_leg(&mut options, choice.roster_seed);
        }
    }
    options
}

/// The `.vex` of the wreck `team`'s hull becomes in a race of `mode`
/// (`docs/ghidra/functions/psp-pulse-usa/ship-wreck-model.md`): Pulse's Zone craft has its own.
#[must_use]
pub fn wreck_entry(title: &oag_title::Title, mode: oag_race::Mode, team: &str) -> String {
    use oag_pulse::race::ships::{WRECK, ZONE_WRECK};
    let ships = title.race.ships_for(team);
    let own = ships.own_craft(
        mode == oag_race::Mode::Zone,
        mode == oag_race::Mode::Detonator,
    );
    let stem = if own.is_some() { ZONE_WRECK } else { WRECK };
    ships.hull_entry_name(team, None, Some(stem))
}

/// The data folder's name, without extension, for the packed hull `worn` is drawn with: the
/// paint over it is a pack of its own.
#[must_use]
pub fn worn_file(mode: oag_race::Mode, team: &str, worn: &SlotWorn) -> String {
    let plain = hull_file(mode, team, worn.hull.as_deref());
    match &worn.skin {
        Some(skin) => painted_file(&plain, skin),
        None => plain,
    }
}

/// The name of the pack `plain` painted by the skin in the archive entry `skin`: named by the
/// skin's file, so two paints of one hull are two packs.
#[must_use]
pub fn painted_file(plain: &str, skin: &str) -> String {
    let file = skin.rsplit(['/', '\\']).next().unwrap_or(skin);
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    format!("{plain}-{}", stem.to_ascii_lowercase())
}

/// Puts the paint in the archive entry `file`, whose bytes are `data`, over `hull`, as the
/// desktop's loader does, and gives each repainted slot the box-filtered levels the desktop's
/// upload builds, as many as the slot had. Returns how many texture slots it repainted.
pub fn paint_hull(
    hull: &mut oag_mesh::mesh::Model,
    data: &[u8],
    file: &str,
) -> Result<usize, String> {
    use oag_mesh::mesh::Texels;
    let skin = oag_texture::ship_skin::parse(data).map_err(|e| format!("{file}: {e}"))?;
    let levels: Vec<usize> = hull
        .textures
        .iter()
        .map(|slot| match slot.as_deref().map(|slot| &slot.texels) {
            Some(Texels::Chain(levels)) => levels.len(),
            _ => 1,
        })
        .collect();
    let painted = oag_mesh::mesh::ship_skin::apply(hull, &skin, file);
    for (slot, count) in hull.textures.iter_mut().zip(levels) {
        let Some(slot) = slot else { continue };
        let Texels::Rgba8(base) = &slot.texels else {
            continue;
        };
        if count > 1 && oag_mesh::mesh::ship_skin::slot_of(&slot.label).is_some() {
            let chain = oag_mesh::mesh::mip_chain(slot.width, slot.height, base)
                .into_iter()
                .take(count)
                .map(|(_, _, texels)| texels)
                .collect();
            std::sync::Arc::make_mut(slot).texels = Texels::Chain(chain);
        }
    }
    Ok(painted)
}

/// The data folder's name, without extension, for the packed wreck of [`wreck_entry`].
#[must_use]
pub fn wreck_file(mode: oag_race::Mode, team: &str) -> String {
    format!("{}-wreck", hull_file(mode, team, None))
}

/// The data folder's name, without extension, for the packed hull of
/// [`oag_raceplay::hull_entry`].
#[must_use]
pub fn hull_file(mode: oag_race::Mode, team: &str, hull: Option<&str>) -> String {
    let team = team.to_lowercase();
    match hull {
        _ if mode == oag_race::Mode::Zone => format!("ship-{team}-zone"),
        // The title's name for it is a path under the team's directory (`VR\Ship`).
        Some(hull) => {
            let hull: String = hull
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() {
                        c.to_ascii_lowercase()
                    } else {
                        '-'
                    }
                })
                .collect();
            format!("ship-{team}-{hull}")
        }
        None => format!("ship-{team}"),
    }
}

pub struct Field {
    pub race: Box<Race>,
    /// Whose disc the race came from.
    pub title: &'static oag_title::Title,
    /// The hull every craft flies on this circuit, where the title swaps it.
    pub circuit_hull: Option<&'static str>,
    /// Each grid slot's hull file in place of its team's ordinary one.
    pub slot_hulls: Vec<SlotWorn>,
    /// Each grid slot's team, for its hull.
    pub teams: Vec<String>,
    /// Each grid slot's authored shadow hull, where its ship model carries one.
    hulls: Vec<Option<Occluder>>,
    /// Each one's last outline, some half a KiB a hull.
    outlines: RefCell<Vec<OutlineScratch>>,
    /// The way every hull's shadow falls on this circuit
    /// ([`oag_raceplay::craft_shadow::take_locator`]).
    shadow_axis: Vec3,
    /// The circuit's lights as a craft reads them; `None` where it authors none.
    pub lights: Option<HullRig>,
    /// Whether this title's craft wear the gloss pass the converter packs.
    pub glossed: bool,
    /// The road the Quake's wave lifts.
    pub road: crate::road::Road,
    /// The disc's HUD for this race.
    pub hud: oag_hud::Assets,
    /// The track panel over the flight; `None` once it has faded, and where the title and
    /// disc have none.
    pub panel: Option<Box<oag_raceplay::track_panel::Assets>>,
    /// The FIELD OF VIEW row, which a draw composes into the camera.
    pub fov: oag_display::display::Fov,
    /// What a Time Trial's or Speed Lap's HUD chases: the circuit's `stats.xml` figure, and
    /// the player's own best once [`Self::chase`] has run.
    pub(crate) record: Option<oag_hud::RecordTarget>,
    /// The circuit's `stats.xml`, for [`Self::chase`].
    pub(crate) stats: Option<oag_tables::track_stats::TrackStats>,
    /// Which row of the records file this race is, and what it has filed there.
    pub(crate) filing: crate::records::Filing,
    /// The loader's report, for the console's log.
    pub report: Vec<String>,
    /// Whether the person holds the rear view, which draws its own display and none of the
    /// race's.
    looking_back: bool,
    /// The energy bar's flash after a hit and its blink after an absorbed pickup, the
    /// person's craft's.
    flash: oag_hud::shield_flash::ShieldFlash,
    /// The HUD's incoming-weapon warnings, fed by the race's raises.
    warnings: oag_hud::incoming::Warnings,
    /// The lock brackets.
    reticle: crate::reticle::Reticle,
    /// The song-name marquee, where the title authors one and its layout loaded.
    #[cfg(feature = "sound")]
    pub(crate) song: crate::song_line::SongLine,
    /// The DYNAMIC HUD row ([`Self::follow_display`]).
    dynamic_hud: oag_display::display::DynamicHud,
    /// Set where something takes the race's cues after each tick (`sound.rs`); they are
    /// dropped here otherwise.
    pub heard: bool,
    /// What the circuit's file authors of its own sounds, taken while the race's load has the
    /// file: read again for the sound, its megabytes would have to fit beside the pictures.
    #[cfg(feature = "sound")]
    pub(crate) emitters: oag_sound::sfx::TrackEmitters,
    /// What the race was loaded from: a tournament's next leg is made of it.
    choice: Choice,
    /// The opponents' skill a cell's race flies at.
    skill_scale: Option<f32>,
    /// A tournament's standings with this leg scored, from the tick it finished.
    scored: Option<Progress>,
    /// A test's `--give`: the person's pickup slot is filled with this whenever it is empty.
    pub give: Option<oag_tables::weapons::Weapon>,
    /// A test's `arm=` words: the slots whose pickup is refilled like [`Self::give`]'s.
    armed: Vec<(usize, oag_tables::weapons::Weapon)>,
    /// Whether the flight over the grid plays before the start: a player's race, or a test
    /// that asks for it. A test run on the autopilot starts on the grid.
    pub flyby: bool,
    /// Whether the flight has asked for its voice-over and not stopped it since.
    voice_wanted: bool,
    /// The flight's other sound calls, for [`crate::sound::Sound::tick`].
    #[cfg(feature = "sound")]
    pub(crate) intro_effects: Vec<IntroCue>,
}

/// The circuit's voice-over, while the flight that speaks it is still to be flown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlightVoice<'a> {
    /// The disc entry of the clip.
    pub entry: &'a str,
    /// Whether it is to be heard now; before and after it waits at its beginning, ready.
    pub wanted: bool,
}

/// Cached keys for [`Field::record_read`] so repeated race loads skip re-decoding assets that
/// depend only on mode, lineage, track, language, or weapons.
#[derive(Default)]
pub struct RecordCache {
    hud: std::collections::HashSet<(oag_race::Mode, Option<&'static str>)>,
    panel: std::collections::HashSet<(String, Option<String>)>,
    fx: std::collections::HashSet<(oag_race::Mode, &'static str, bool)>,
    cockpit_and_exhaust: bool,
    weapon_fx: bool,
}

/// Minimal metadata returned by [`Field::record_read`] for sound bank loading and coverage tracking.
pub struct RecordedRace {
    pub circuit_hull: Option<&'static str>,
    pub teams: Vec<String>,
    #[cfg(feature = "sound")]
    pub emitters: oag_sound::sfx::TrackEmitters,
}

impl Field {
    /// # Errors
    ///
    /// As `oag_raceplay::load_sim`.
    pub fn load(source: &str, choice: &Choice) -> Result<Self, String> {
        let options = options(source, choice);
        let mut loaded = oag_raceplay::load_sim(&options).map_err(|e| format!("{e:#}"))?;
        let circuit_hull = loaded.circuit_hull;
        let view = ViewSetup::headless_on(&options, &loaded.circuit);
        let teams = loaded.setup.slot_teams.clone();
        let slot_hulls = loaded.slot_hulls;
        let mut record = oag_hud::RecordTarget::new(
            choice.mode,
            &choice.class,
            loaded.track_stats.as_ref(),
            None,
            None,
        );
        let title = loaded.title;
        let mut archives = loaded.archives;
        // The road the Quake's wave lifts, placed before the race takes the course; none
        // where no weapon can be fired.
        let road =
            if title.looks.road_ripple.applies(archives.layout.platform) && options.weapons_on() {
                crate::road::Road::new(oag_raceplay::build_ripples(
                    &loaded.track_blob,
                    &loaded.setup.ai,
                    loaded.setup.course.as_ref(),
                    [oag_raceplay::Held::File; 3],
                    &mut loaded.report,
                ))
            } else {
                Default::default()
            };
        let circuit = loaded.circuit;
        #[cfg(feature = "sound")]
        let emitters = oag_sound::sfx::TrackEmitters::parse(&circuit, &loaded.track_blob);
        let stats = loaded.track_stats;
        let mut race = Box::new(Race::start(loaded.setup, view, loaded.modules));
        // What the desktop does after a load (`oag-game`'s `ai_choice`): the
        // original's driver flies the opponents, on the race box's default rung,
        // unless AI DRIVER says ours. Its own fallbacks keep our driver where the
        // tables do not read.
        let mut skill_scale = None;
        if let Some(cell) = &choice.cell {
            let later = cell
                .tournament
                .as_ref()
                .filter(|run| run.progress.leg_number() > 1);
            let scale = match later {
                Some(run) => run.skill_scale,
                None => oag_raceplay::campaign::cell::skill_scale(
                    &cell.cell,
                    Some(cell.difficulty),
                    stats.as_ref(),
                ),
            };
            skill_scale = scale;
            oag_raceplay::campaign::cell::start_opponents(
                &mut race.core.sim,
                scale,
                Some(cell.difficulty),
                choice.ai_ours,
            );
        } else if !choice.ai_ours {
            race.core
                .sim
                .use_original_ai(None, options.difficulty.level());
        }
        let mut locators = Vec::with_capacity(teams.len());
        let mut hulls: Vec<Option<Occluder>> = teams
            .iter()
            .zip(&slot_hulls)
            .map(|(team, worn)| {
                let hull = worn.hull.as_deref();
                let model = archives
                    .read_name(&hull_entry(title, choice.mode, team, hull))
                    .map_err(|e| e.to_string())?;
                locators.push(Race::hull_locators(&model));
                Ok(Occluder::of_model(&model).map(|found| found.0))
            })
            .collect::<Result<_, String>>()?;
        let mut report = loaded.report;
        let shadow_axis =
            oag_raceplay::craft_shadow::take_locator(&mut hulls, &loaded.track_blob, &mut report)
                .map_or(
                    Vec3::from_array(oag_pulse::shadow::WORLD_AXIS),
                    Vec3::from_array,
                );
        race.set_hull_locators(title, locators);
        let filing = crate::records::Filing::new(title, choice, &circuit);
        let mut lights = HullRig::from_vex(&loaded.track_blob);
        // The circuit's lights colour the hull's extra pass where the craft's title does so.
        let glossed = title.looks.hull_shine_lit.applies(archives.layout.platform);
        if let Some(rig) = lights.as_mut()
            && glossed
            && let Ok(nodes) = oag_vex::vex::nodes(&loaded.track_blob)
        {
            rig.light_shine(&loaded.track_blob, &nodes);
        }
        report.push(match &lights {
            Some(rig) => format!(
                "craft lights: {} directional(s), {} point and spot lights",
                rig.directionals(),
                rig.points.len()
            ),
            None => "craft lights: the circuit authors none".into(),
        });
        let hud = oag_raceplay::race_hud(&mut archives, title, &options, &mut report);
        race.set_destroy_camera(
            title,
            archives.layout.platform,
            &loaded.track_blob,
            &choice.class,
            &mut report,
        );
        let panel = oag_raceplay::load_track_panel(
            &mut archives,
            title,
            &choice.track,
            choice.language.as_deref(),
            &mut report,
        )
        .map(Box::new);
        race.set_cockpit_hit(oag_raceplay::load_cockpit_hit_noise(
            &mut archives,
            title,
            &mut report,
        ));
        #[cfg(feature = "sound")]
        let song = crate::song_line::SongLine::load(&mut archives, title, &hud, &mut report);
        if let Some(record) = &mut record {
            record.total_counts_up = hud.art.total_counts_up;
        }
        Ok(Self {
            title,
            road,
            reticle: crate::reticle::Reticle::new(&hud),
            dynamic_hud: Default::default(),
            #[cfg(feature = "sound")]
            song,
            circuit_hull,
            panel,
            record,
            stats,
            filing,
            hud,
            fov: Default::default(),
            outlines: RefCell::new(hulls.iter().map(|_| OutlineScratch::default()).collect()),
            hulls,
            shadow_axis,
            slot_hulls,
            lights,
            glossed,
            race,
            teams,
            report,
            flash: Default::default(),
            warnings: Default::default(),
            looking_back: false,
            heard: false,
            #[cfg(feature = "sound")]
            emitters,
            choice: choice.clone(),
            skill_scale,
            scored: None,
            give: None,
            armed: Vec::new(),
            flyby: false,
            voice_wanted: false,
            #[cfg(feature = "sound")]
            intro_effects: Vec::new(),
        })
    }

    /// The player's HUD as of the last tick, from the simulation alone.
    #[must_use]
    pub fn readout(&self) -> oag_hud::Readout {
        let slot = self.race.core.player_slot();
        let mut readout = self.race.core.sim_readout(slot);
        readout.shield_absorbing = self.race.absorb_window_active(slot);
        readout.boost_phase = self.race.exhaust_of(slot).boost_phase();
        self.flash.show(&mut readout);
        readout.incoming = self.warnings.shown().clone();
        readout.time_trial_pace = oag_hud::pace_for(
            readout.mode,
            readout.race_ticks,
            readout.lap_ticks,
            None,
            self.record.as_ref(),
        );
        readout.looking_back = self.looking_back;
        if self.looking_back {
            readout.rear_markers = self.rear_markers();
        }
        readout.sight = Some(*self.reticle.sight());
        readout
    }

    /// Where each craft behind the person's own lands on the HUD's grid, through the camera
    /// at that grid's shape. A narrower screen keeps the horizontal field
    /// (`oag_mesh::camera::fit_vertical_fov`), so the grid's fit onto the 3DS's 400x240
    /// lands each marker on its craft there too.
    #[inline(never)]
    fn rear_markers(&self) -> Vec<oag_hud::reverse_view::RearMarker> {
        let (width, height) = self.hud.space.size;
        let aspect = width / height;
        let picture = self.race.camera_picture(self.fov, aspect);
        let projected =
            oag_mesh::camera::projection(picture.fov, aspect, 1.0, 4000.0) * picture.view;
        let slot = self.race.core.player_slot();
        self.race.rear_markers_over(slot, |target, range| {
            let at = self.race.core.sim.world.ships[target].physics.body.position;
            oag_race::sight::project(picture.view, projected, at, [width, height], range)
        })
    }

    /// Takes the DISPLAY rows that apply to this race while it runs.
    pub fn follow_display(&mut self, display: &oag_raceplay::front::options::Display) {
        self.race.set_rear_markers(display.rear_markers);
        self.dynamic_hud = display.dynamic_hud;
        #[cfg(feature = "sound")]
        self.song.follow(display.dynamic_hud);
    }

    /// What the HUD draws this tick, or `None` where the disc authored none that loaded.
    #[must_use]
    pub fn hud_frame(&self) -> Option<oag_hud::Frame> {
        let (mut frame, sight) = self.hud_frame_and_sight()?;
        frame.sprites.extend(sight);
        Some(frame)
    }

    /// [`Self::hud_frame`] with the lock brackets' sprites apart, for a picture of two eyes
    /// that stands them at the marked craft's depth ([`Self::sight_depth`]).
    #[must_use]
    pub fn hud_frame_and_sight(&self) -> Option<(oag_hud::Frame, Vec<oag_ui::frontend::Draw>)> {
        if !self.race.hud_shown() {
            return None;
        }
        let cockpit = self.race.camera_view() == oag_display::display::CameraView::Internal;
        let (shown, bent) = oag_hud::concave::dynamic_hud(self.hud.art, self.dynamic_hud, cockpit);
        // Bare: the look back of a title that hides its HUD, which keeps the markers alone.
        let bare = self.race.hud_bare();
        let hud = &self.hud;
        let layout = hud.layout.as_ref()?;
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
        // HUD STYLE OFF keeps the start word, which the desktop draws with its countdown.
        let mut sight = Vec::new();
        let mut frame = if hud.hidden || !shown {
            oag_hud::Frame::default()
        } else {
            let readout = self.readout();
            if let Some(reticle) = readout.sight.as_ref().filter(|_| !bare) {
                sight = oag_hud::sight_draws(&cx, reticle);
            }
            oag_hud::draw_list_without_sight(&cx, &readout)
        };
        if !bare {
            self.append_start_word(&mut frame, &cx);
        }
        // The warp is the HUD's own: the look back's markers sit on craft and stay flat.
        if bent && !bare && !hud.hidden {
            let bend = oag_hud::concave::Bend::of(hud.art, hud.space.size);
            oag_hud::concave::bend_frame(&mut frame, bend);
        }
        #[cfg(feature = "sound")]
        if shown && !bare && !hud.hidden {
            crate::song_line::append(&mut frame, &self.song, layout.default_border(), &hud.sheet);
        }
        Some((frame, sight))
    }

    /// The view depth of the craft the lock brackets stand on.
    #[must_use]
    pub fn sight_depth(&self) -> Option<f32> {
        self.reticle.depth()
    }

    /// Puts the running race on the OPTIONS rows as the pause page leaves them
    /// (`Race::take_live_choices`, the desktop's), and the picture on their field of view.
    pub fn take_live_choices(&mut self, options: &oag_raceplay::front::options::Options) {
        self.fov = options.graphics.fov;
        let choices = oag_raceplay::LiveChoices {
            scheme: oag_gameplay::ControlScheme::from_name(&options.controls.scheme)
                .unwrap_or_default(),
            pilot_assist: oag_physics::pilot_assist::Level::from_name(
                &options.controls.pilot_assist,
            )
            .unwrap_or_default(),
            camera_view: options.graphics.camera_view,
            chase_camera: options.graphics.chase_camera,
            fov: options.graphics.fov,
            in_room: false,
        };
        self.race.take_live_choices(&choices, self.title);
    }

    /// Takes the camera rows a race reads once, as it loads.
    pub fn load_camera(&mut self, graphics: &oag_raceplay::front::options::Graphics) {
        self.fov = graphics.fov;
        let sinks = self.title.looks.sinking_chase_camera.applies_everywhere();
        self.race
            .set_chase_camera(graphics.chase_camera.flown(sinks));
        self.race.set_boost_fov_kick(graphics.boost_fov_kick);
    }

    /// The start's word widget (`ReadyText`, `GoText`), put in the HUD's frame as the
    /// desktop's single view does.
    #[inline(never)]
    fn append_start_word(&self, frame: &mut oag_hud::Frame, cx: &oag_hud::Context<'_>) {
        let hud = &self.hud;
        let tick = self.race.core.sim.world.tick;
        let Some(word) = oag_hud::start_countdown::shown_at(hud.art.start_countdown, tick)
            .and_then(|shown| shown.word)
        else {
            return;
        };
        let Some(text) = word.text(&hud.strings) else {
            return;
        };
        // A typed word starts where the finished one does, so its width is the whole word's.
        let whole = word.typed.and_then(|_| hud.strings.get(word.string));
        oag_hud::start_word::append(
            frame,
            cx,
            &oag_hud::start_word::StartWord {
                widget: word.widget,
                text: &text,
                typed_width: whole.map(|whole| oag_ui::font::measure(&hud.font, whole)),
                alpha: word.alpha,
                scale: word.scale,
            },
            |label| oag_hud::start_word::WordPlace {
                x: label.x,
                y: label.y,
                fit: 1.0,
            },
        );
    }

    /// Loads the race's craft effects and arms the race with them ([`crate::fx::load`]).
    ///
    /// # Errors
    ///
    /// The source did not open again.
    pub fn load_effects(
        &mut self,
        source: &str,
        choice: &Choice,
    ) -> Result<crate::fx::Effects, String> {
        let mut disc = oag_source::title::open_server_source(source, Vec::new(), Vec::new())
            .map_err(|e| format!("{e:#}"))?;
        let grid = crate::fx::Grid {
            mode: choice.mode,
            teams: &self.teams,
            hulls: &self.slot_hulls,
        };
        Ok(crate::fx::load(
            &mut self.race,
            &mut disc.archives,
            disc.title,
            &grid,
            (&choice.track, choice.weapons),
            &mut self.report,
        ))
    }

    /// Tells the race's effects where `picture` sees from, once a tick.
    pub fn tell_effects(&mut self, picture: &oag_raceplay::race_camera::Picture) {
        let view = picture.view;
        let back = oag_core::math::Vec3::new(view.x_axis.z, view.y_axis.z, view.z_axis.z);
        let hidden = !self.race.draws_own_ship();
        self.race.set_port_eye(back, picture.eye, hidden);
    }

    /// Learns the opponents' speed plans, which the first tick otherwise stalls on. The
    /// same plans either way: no craft has moved.
    pub fn learn(&mut self) {
        self.race.core.ensure_speed_plans();
    }

    /// Performs every disc read that [`Self::load`] and [`Self::load_effects`] make, skipping
    /// non-reading CPU work and assets already read under `cache`, and returns the open
    /// archives for sound bank loading.
    ///
    /// # Errors
    ///
    /// As [`Self::load`].
    pub fn record_read(
        source: &str,
        choice: &Choice,
        cache: &mut RecordCache,
    ) -> Result<
        (
            RecordedRace,
            oag_assets::Archives,
            &'static oag_title::Title,
        ),
        String,
    > {
        let options = options(source, choice);
        let loaded = oag_raceplay::load_sim(&options).map_err(|e| format!("{e:#}"))?;
        let title = loaded.title;
        let mut archives = loaded.archives;
        let circuit_hull = loaded.circuit_hull;
        let teams = loaded.setup.slot_teams;
        let slot_hulls = loaded.slot_hulls;
        #[cfg(feature = "sound")]
        let emitters = oag_sound::sfx::TrackEmitters::parse(&loaded.circuit, &loaded.track_blob);
        let mut report = loaded.report;
        for (team, worn) in teams.iter().zip(&slot_hulls) {
            let hull = worn.hull.as_deref();
            archives
                .read_name(&hull_entry(title, choice.mode, team, hull))
                .map_err(|e| e.to_string())?;
        }
        if choice.weapons {
            for team in &teams {
                let _ = archives.read_name(&wreck_entry(title, choice.mode, team));
            }
        }
        if cache.hud.insert((
            choice.mode,
            oag_raceplay::hud_lineage_key(title, &choice.track),
        )) {
            let hud = oag_raceplay::race_hud(&mut archives, title, &options, &mut report);
            #[cfg(feature = "sound")]
            let _ = crate::song_line::SongLine::load(&mut archives, title, &hud, &mut report);
            #[cfg(not(feature = "sound"))]
            let _ = hud;
        }
        if cache
            .panel
            .insert((choice.track.clone(), choice.language.clone()))
        {
            let _ = oag_raceplay::load_track_panel(
                &mut archives,
                title,
                &choice.track,
                choice.language.as_deref(),
                &mut report,
            );
        }
        if cache.fx.insert((
            choice.mode,
            oag_raceplay::effect_dir_key(title, &choice.track),
            choice.weapons,
        )) {
            let _ = oag_raceplay::craft_fx::console_art(
                &mut archives,
                title,
                &choice.track,
                (choice.mode, choice.weapons),
                crate::fx::SHEET_SIDE,
                &mut report,
            );
        }
        if !cache.cockpit_and_exhaust {
            cache.cockpit_and_exhaust = true;
            let _ = oag_raceplay::load_cockpit_hit_noise(&mut archives, title, &mut report);
            let _ = oag_raceplay::craft_fx::exhaust_art(&mut archives, title, &mut report);
        }
        if choice.weapons && !cache.weapon_fx {
            cache.weapon_fx = true;
            let _ = oag_raceplay::craft_fx::leach_beam_art(&mut archives, &mut report);
            let _ = oag_raceplay::craft_fx::cannon_art(&mut archives, &mut report);
        }
        Ok((
            RecordedRace {
                circuit_hull,
                teams,
                #[cfg(feature = "sound")]
                emitters,
            },
            archives,
            title,
        ))
    }

    /// Loads only the simulation and exports its speed plans, skipping HUD, ship occluders,
    /// ripples, lights, panels, and the second disc open. Also returns whether the original AI
    /// is active (when true, no speed plans are needed for this race).
    ///
    /// # Errors
    ///
    /// As [`Self::load`] and `export_speed_plans`.
    pub fn bake_plans_for(source: &str, choice: &Choice) -> Result<(Vec<u8>, bool), String> {
        let options = options(source, choice);
        let loaded = oag_raceplay::load_sim(&options).map_err(|e| format!("{e:#}"))?;
        let view = ViewSetup::headless_on(&options, &loaded.circuit);
        let mut race = Race::start(loaded.setup, view, loaded.modules);
        if !choice.ai_ours {
            race.core
                .sim
                .use_original_ai(None, options.difficulty.level());
        }
        let original_ai = race.core.sim.original_ai_active();
        let bytes = race.core.export_speed_plans()?;
        Ok((bytes, original_ai))
    }

    /// [`Self::learn`], written out for a machine that cannot afford it.
    ///
    /// # Errors
    ///
    /// As `export_speed_plans`.
    pub fn bake_plans(&mut self) -> Result<Vec<u8>, String> {
        self.race.core.export_speed_plans()
    }

    /// What a saved plan of this race has to have been written with ([`crate::plans::key`]):
    /// the circuit and the handling the race was loaded from.
    ///
    /// # Errors
    ///
    /// The source did not open or does not hold them.
    pub fn plans_key(&self, source: &str, choice: &Choice) -> Result<u64, String> {
        let mut disc = oag_source::title::open_server_source(source, Vec::new(), Vec::new())
            .map_err(|e| format!("{e:#}"))?;
        let mut names = vec![
            choice.track.clone(),
            r"Data\XML\HandlingStats.xml".to_string(),
        ];
        for team in &self.teams {
            let name = format!(r"Data\Ships\{team}\handlingstats.xml");
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let data = names
            .iter()
            .map(|name| disc.archives.read_name(name).map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(crate::plans::key(&data))
    }

    /// Takes the plans [`Self::bake_plans`] wrote instead of learning them.
    ///
    /// # Errors
    ///
    /// As `import_speed_plans`.
    pub fn take_plans(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.race.core.import_speed_plans(bytes)
    }

    /// Takes the plans saved at `path` under `key` ([`Self::plans_key`]); false where there
    /// are none to take, so they have to be learned.
    pub fn take_saved(&mut self, path: &std::path::Path, key: u64) -> bool {
        crate::plans::load(path, key).is_some_and(|plans| self.take_plans(&plans).is_ok())
    }

    /// Learns the plans and saves them at `path` under `key`, for [`Self::take_saved`].
    ///
    /// # Errors
    ///
    /// The plans are learned, but were not saved.
    pub fn learn_and_save(&mut self, path: &std::path::Path, key: u64) -> Result<(), String> {
        self.learn();
        let plans = self.bake_plans()?;
        crate::plans::save(path, key, &plans).map_err(|e| e.to_string())
    }

    /// Arms one craft for a test run from the word `arm=<slot>:<weapon>`; a slot that is not
    /// in the race is never filled. Any other word is ignored.
    pub fn arm(&mut self, word: &str) {
        let Some((slot, name)) = word.strip_prefix("arm=").and_then(|w| w.split_once(':')) else {
            return;
        };
        let weapon = oag_tables::weapons::Weapon::ALL
            .into_iter()
            .find(|weapon| weapon.as_type().eq_ignore_ascii_case(name));
        if let (Ok(slot), Some(weapon)) = (slot.parse(), weapon) {
            self.armed.push((slot, weapon));
        }
    }

    /// Destroys the nearest craft ahead of the person, for a test run: what a depleted shield
    /// does, so the wreck's effects and washes play as in a race.
    pub fn wreck_ahead(&mut self) {
        let player = self.race.core.player_slot();
        let world = &self.race.core.sim.world;
        let own = world.ships[player].physics;
        let nearest = (0..usize::from(world.ship_count))
            .filter(|&slot| slot != player && world.ships[slot].in_world())
            .map(|slot| {
                (
                    slot,
                    world.ships[slot].physics.body.position - own.body.position,
                )
            })
            .filter(|(_, to)| to.dot(own.body.forward()) > 0.0)
            .min_by(|(_, a), (_, b)| a.length_squared().total_cmp(&b.length_squared()));
        if let Some((slot, _)) = nearest {
            self.race.core.sim.force_destroy(slot);
        }
    }

    /// Lands a weapon hit on the person's craft, for a test run.
    pub fn hit_own(&mut self) {
        let player = self.race.core.player_slot();
        self.race.force_weapon_hit(player);
    }

    /// Destroys the person's craft, for a test run.
    pub fn wreck_own(&mut self) {
        let player = self.race.core.player_slot();
        self.race.core.sim.force_destroy(player);
    }

    /// The heaviest moment of weapon effects a race really has, for a test run: `since` ticks
    /// after its start the nearest craft ahead drops a Bomb, then the person and the two
    /// nearest craft each fire their rockets, half a second apart.
    pub fn heavy(&mut self, since: u64) {
        use oag_tables::weapons::Weapon;
        if !matches!(since, 0 | 30 | 60 | 90) {
            return;
        }
        let player = self.race.core.player_slot();
        let world = &self.race.core.sim.world;
        let own = world.ships[player].physics;
        let ahead = |slot: usize| {
            (world.ships[slot].physics.body.position - own.body.position).dot(own.body.forward())
                > 0.0
        };
        let mut others: Vec<usize> = (0..usize::from(world.ship_count))
            .filter(|&slot| slot != player && world.ships[slot].in_world())
            .collect();
        others.sort_by(|&a, &b| {
            let at = |slot: usize| {
                world.ships[slot]
                    .physics
                    .body
                    .position
                    .distance(own.body.position)
            };
            at(a).total_cmp(&at(b))
        });
        let (slot, weapon) = match since {
            0 => (
                others.iter().copied().find(|&slot| ahead(slot)),
                Weapon::Bomb,
            ),
            30 => (Some(player), Weapon::Rocket),
            60 => (others.first().copied(), Weapon::Rocket),
            _ => (others.get(1).copied(), Weapon::Rocket),
        };
        if let Some(slot) = slot {
            self.race.fire_for(slot, weapon);
        }
    }

    /// Has the flight over the grid play, and starts it: the race about to go on screen
    /// draws from the flight's camera from its first picture, not from behind the craft.
    pub fn play_flyby(&mut self) {
        self.flyby = true;
        self.tick(InputSnapshot::EMPTY);
    }

    /// The flight's voice-over (`docs/architecture/console-targets.md`, "The voice over the
    /// flight"), `None` once the flight is over, or where the race has none.
    #[must_use]
    pub fn flight_voice(&self) -> Option<FlightVoice<'_>> {
        if !self.flyby || !self.race.intro_to_play() {
            return None;
        }
        Some(FlightVoice {
            entry: self.race.intro_voice_entry()?,
            wanted: self.voice_wanted,
        })
    }

    /// Takes the flight's sound calls of the tick just flown, the voice's two into
    /// [`Self::flight_voice`].
    fn hear_flight(&mut self) {
        for cue in self.race.take_intro_cues() {
            match cue {
                IntroCue::Start(_) => self.voice_wanted = true,
                IntroCue::Stop => self.voice_wanted = false,
                #[cfg(feature = "sound")]
                other => self.intro_effects.push(other),
                #[cfg(not(feature = "sound"))]
                IntroCue::SilenceEffects | IntroCue::FadeInEffects { .. } => {}
            }
        }
    }

    /// How much of the track panel over the flight this tick shows, `None` for nothing.
    #[must_use]
    pub fn panel_shown(&self) -> Option<crate::panel::Shown> {
        self.panel.as_ref()?;
        self.race.track_panel_progress().map(Into::into)
    }

    pub fn tick(&mut self, player: InputSnapshot) {
        // The panel's pictures go once it has faded and the world has started.
        if self.race.core.sim.world.tick > 0 && self.race.track_panel_progress().is_none() {
            self.panel = None;
        }
        let slot = self.race.core.player_slot();
        self.race
            .set_look_back(player.buttons.is_held(crate::Button::Triangle));
        self.looking_back = self.race.looking_back();
        let mut inputs = PlayerInputs::none();
        inputs.set(slot, player);
        // The flight steps instead of the world, as the desktop's does: the countdown starts
        // when it ends.
        if self.flyby && self.race.intro_to_play() {
            self.race.begin_intro();
            self.race.tick_intro(&inputs);
            self.hear_flight();
            return;
        }
        if let Some(weapon) = self.give {
            let pickup = &mut self.race.core.sim.world.ships[slot].pickup;
            pickup.weapon.get_or_insert(weapon);
        }
        for &(armed, weapon) in &self.armed {
            let world = &mut self.race.core.sim.world;
            if armed < usize::from(world.ship_count) {
                world.ships[armed].pickup.weapon.get_or_insert(weapon);
            }
        }
        self.race.tick(&inputs);
        self.reticle.follow(&self.race, self.fov);
        #[cfg(feature = "sound")]
        self.song.advance();
        self.score_leg();
        let ship = &self.race.core.sim.world.ships[slot];
        let (pool, max) = (ship.physics.shield, ship.handling.dimensions.shield);
        let percent = oag_physics::damage::percent(pool, max);
        let absorbing = self.race.absorb_window_active(slot);
        self.flash
            .advance(percent, absorbing, self.race.core.sim.dt());
        // The title's gate, as the desktop's HUD applies it; the console has one view.
        for look in self.race.take_incoming_raises() {
            if self.hud.art.incoming_warnings {
                self.warnings.raise(look);
            }
        }
        self.warnings.advance(self.race.core.sim.dt());
        // The board fills in as the rest of the field crosses; a no-op until then.
        self.race.core.refresh_results();
        if !self.heard {
            self.race.core.sim.drain_cues();
            self.race.core.sim.drain_mod_sounds();
        }
    }

    /// Scores a tournament's leg once, off the board taken on the finishing tick.
    fn score_leg(&mut self) {
        if self.scored.is_some() {
            return;
        }
        let run = self
            .choice
            .cell
            .as_ref()
            .and_then(|c| c.tournament.as_ref());
        if let (Some(run), Some(board)) = (run, self.race.core.results()) {
            let mut progress = run.progress.clone();
            progress.record_leg(board);
            self.scored = Some(progress);
        }
    }

    /// The tournament's standings with this leg in them; `None` outside a tournament and
    /// before the finish.
    #[must_use]
    pub fn standings(&self) -> Option<&Progress> {
        self.scored.as_ref()
    }

    /// The race of the leg after this one; `None` outside a tournament, before the finish and
    /// on the last leg. The port deals it its luck ([`crate::luck::Dealer::again`]).
    #[must_use]
    pub fn next_leg(&self) -> Option<Choice> {
        let mut progress = self.scored.clone()?;
        if !progress.advance() {
            return None;
        }
        let mut choice = self.choice.clone();
        choice.track = progress.current_track()?.to_string();
        let run = choice.cell.as_mut()?.tournament.as_mut()?;
        run.progress = progress;
        run.skill_scale = self.skill_scale;
        Some(choice)
    }

    /// [`oag_raceplay::RaceSim::hull_shadow_room`] along this circuit's shadow.
    pub fn shadow_room(&self, slot: usize, hull: f32) -> (Vec3, f32) {
        self.race
            .core
            .sim
            .hull_shadow_room(self.shadow_axis, slot, hull)
    }

    /// Hands the shadow of every craft in `drawn` to `each`, in world space, with how dark it
    /// is: its hull cast along the circuit's shadow and laid on the road, as the desktop's
    /// `original` tier. `model` places a slot's hull as it is drawn. Where `fitted` says no,
    /// the polygon stays on the plane under the craft instead of being laid on the road,
    /// which is what nearly all of the time goes on.
    ///
    /// The polygons are not yet pulled towards the eye ([`oag_mesh::craft_shadow::Pull`]):
    /// the caller does it for each picture it draws them in.
    pub fn cast_shadows(
        &self,
        drawn: &[usize],
        fitted: impl Fn(usize) -> bool,
        model: impl Fn(usize) -> Mat4,
        scratch: &mut CastScratch,
        mut each: impl FnMut(&HullShape, f32),
    ) {
        for placement in self.shadow_placements(drawn) {
            let slot = placement.silhouette;
            let Some(cast) = self.flat_cast(&placement, model(slot)) else {
                continue;
            };
            self.cast_kept(slot, &cast, &mut scratch.shape);
            if fitted(slot) {
                self.race.core.sim.lay_on_road(scratch);
            }
            each(&scratch.shape, cast.darkness());
        }
    }

    /// [`Self::cast_shadows`] with every polygon left on the plane under its craft.
    pub fn cast_flat_shadows(
        &self,
        drawn: &[usize],
        model: impl Fn(usize) -> Mat4,
        shape: &mut HullShape,
        mut each: impl FnMut(&HullShape, f32),
    ) {
        for placement in self.shadow_placements(drawn) {
            if let Some(cast) = self.flat_cast(&placement, model(placement.silhouette)) {
                self.cast_kept(placement.silhouette, &cast, shape);
                each(shape, cast.darkness());
            }
        }
    }

    fn cast_kept(&self, slot: usize, cast: &Cast, shape: &mut HullShape) {
        shape.cast_again(cast, &mut self.outlines.borrow_mut()[slot]);
    }

    /// None on a title that authors no shadow (`oag_title::Title::original_shadows`).
    fn shadow_placements(&self, drawn: &[usize]) -> Vec<Placement> {
        if !self.title.original_shadows.draws() {
            return Vec::new();
        }
        let sim = &self.race.core.sim;
        sim.hull_placements_of(
            self.shadow_axis,
            |slot| sim.world.ships[slot].physics.body,
            // The road under a craft whose shadow is not drawn need not be looked for.
            |slot| !drawn.contains(&slot) || self.race.port_wreck_gone(slot),
        )
    }

    fn flat_cast(&self, placement: &Placement, model: Mat4) -> Option<Cast<'_>> {
        Some(Cast {
            hull: self.hulls.get(placement.silhouette)?.as_ref()?,
            model,
            axis: self.shadow_axis,
            contact: placement.contact,
            normal: placement.normal,
            strength: placement.strength,
        })
    }

    /// The world hash: every craft's state and everything that moves it.
    ///
    /// Out of line: it is some 15,000 instructions on the PSP, and inlined into the race's
    /// function it puts a branch there out of MIPS range.
    #[inline(never)]
    pub fn hash(&self) -> u64 {
        self.race.core.sim.state_hash()
    }
}
