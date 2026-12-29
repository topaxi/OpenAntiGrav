//! The sim phase of a load: everything the simulation of a race is built from, read off
//! the source, and what the view phase reads next.
//!
//! Its steps run in the order a whole load runs them, so every archive read, report line
//! and seeded draw the simulation sees is the one it saw when a single pass built both
//! halves; where a view step stood between two of them, a [`Seam`] marks the place for
//! its report lines ([`super::seams`]).

use super::seams::{Seam, Seams};
use super::*;
use oag_trackfile::art::PadPlate;

/// Which of a circuit's authored pads this race keeps, by authored position, for whatever
/// draws a plate per pad. The default keeps every pad.
#[derive(Debug, Clone)]
pub struct PadsArmed {
    /// One answer per authored weapon pad.
    pub weapon: Vec<bool>,
    /// Whether the speed pads are on.
    pub speed: bool,
}

impl Default for PadsArmed {
    fn default() -> Self {
        Self {
            weapon: Vec::new(),
            speed: true,
        }
    }
}

impl PadsArmed {
    /// Whether a plate of `kind` naming pad `index` (`oag_pad_index`) is drawn. A weapon
    /// plate that names none stands for no pad in particular and stays.
    #[must_use]
    pub fn shows(&self, kind: PadPlate, index: Option<u32>) -> bool {
        match kind {
            PadPlate::Speedup => self.speed,
            PadPlate::Weapon => index
                .and_then(|i| self.weapon.get(usize::try_from(i).ok()?))
                .copied()
                .unwrap_or(true),
        }
    }

    /// Whether the race leaves out every pad of `kind` the circuit authors.
    #[must_use]
    pub fn switches_off(&self, kind: PadPlate) -> bool {
        match kind {
            PadPlate::Speedup => !self.speed,
            PadPlate::Weapon => !self.weapon.is_empty() && self.weapon.iter().all(|&on| !on),
        }
    }
}

/// The handling file a race flies in place of the team's, or `None` for the team's own.
///
/// Detonator reads its own file, tested before the Zone mask (`Team_LoadHandlingStats`,
/// `docs/ghidra/functions/ps3-hdfury-eu/detonator-hull.md`, "The handling file"); every other
/// mode on the mask flies a title's Zone file where it reads one (`oag_title::zone_handling`).
#[must_use]
pub fn mode_handling(
    race: &oag_title::RaceDefaults,
    mode: Mode,
) -> Option<oag_title::zone_handling::ZoneHandling> {
    if mode == Mode::Detonator {
        return race.detonator.and_then(|detonator| detonator.handling);
    }
    // Mode `0xd` is tested before the mask too (`detonator-hull.md`, "The handling file").
    if mode == Mode::ZoneBattle {
        return race
            .zone_battle
            .and_then(|zone_battle| zone_battle.handling);
    }
    race.zone_handling.copied().filter(|_| mode.on_zone_mask())
}

/// What [`load_sim`] read: the [`SimSetup`] and the simulation modules, what names the
/// race, and what the view phase builds the picture from.
#[derive(Debug)]
pub struct SimLoad {
    /// The simulation's half of the race.
    pub setup: SimSetup,
    /// The simulation modules the load compiled ([`crate::extensions::prepare`]).
    pub modules: crate::extensions::Prepared,
    /// Which title the track's source is. See [`Loaded::title`].
    pub title: &'static oag_title::Title,
    /// Which title the craft are from: `title`, or [`Options::craft_source`]'s.
    pub craft_title: &'static oag_title::Title,
    /// The `+N` a score Eliminator floats, for the view ([`crate::score_law`]).
    pub eliminator_popups: Option<oag_title::eliminator::PopupStyle>,
    /// The archive entry of the circuit. See [`Loaded::circuit`].
    pub circuit: String,
    /// The sim phase's report lines.
    pub report: Vec<String>,
    /// Where the view phase's report lines go among [`Self::report`].
    pub seams: Seams,
    /// The track's source, open, with the reads memoised.
    pub archives: oag_assets::Archives,
    /// The craft's source, where it is another title's.
    pub craft: Option<oag_assets::Archives>,
    /// The player's texture pack, engaged for this load.
    pub texture_pack: crate::texture_pack::Engaged,
    /// The track's `.vex`, as read. Empty for a foreign track.
    pub track_blob: Vec<u8>,
    /// The track's name as its file gives it.
    pub label: String,
    /// The track file's own class numbering.
    pub track_classes: oag_vex::vex::classes::Classes,
    /// The collision nodes the collision world was built from.
    pub nodes: Vec<oag_vex::collision::CollisionNode>,
    /// The floor triangles marked as water, which only the drawn race reads.
    pub water: Vec<[[f32; 3]; 3]>,
    /// Which authored pads the race keeps.
    pub pads_armed: PadsArmed,
    /// A foreign track's art section, as the file has it.
    pub foreign_art: Option<oag_trackfile::art::Art>,
    /// The team's `stats.xml`, parsed, and its entry name.
    pub stats: oag_tables::handling::Stats,
    pub stats_name: String,
    /// The player's team, resolved.
    pub team: String,
    /// The player's alternate hull and the circuit's own hull, resolved.
    pub hull_variant: Option<&'static str>,
    pub circuit_hull: Option<&'static str>,
    /// Each grid slot's hull file in place of its team's ordinary one.
    pub slot_hulls: Vec<super::looks::SlotWorn>,
    /// Whether the race flies a Zone file's classless block.
    pub zone_file_read: bool,
    /// Every mod on for this race, which a recording of it carries (`Header::active_mods`).
    pub active_mods: Vec<oag_replay::ActiveMod>,
    /// The race-changing mods among them, by content, for its `Header::race_mods`.
    pub race_mods: Vec<oag_replay::RaceMod>,
    /// How they differ from the recording this load rebuilds, `None` when they do not or the
    /// race is not a rebuild.
    pub mods_differ: Option<String>,
    /// The simulation modules' sources, whose assets the view reads.
    pub extension_sources: Vec<crate::extensions::Source>,
    /// The circuit's own `stats.xml`, for the HUD's `RECORD` readout.
    pub track_stats: Option<oag_tables::track_stats::TrackStats>,
    /// Whether the track's art is the `.vex`'s own PSP-shaped geometry.
    pub vex_geometry: bool,
    /// Whether the source is Pulse's PSP disc, whose extents laws apply.
    pub extents: bool,
}

/// Reads the simulation's half of a race: the [`SimSetup`], the simulation modules, and
/// what the view phase (`load_view`) needs next.
///
/// # Errors
///
/// Propagates a missing archive, a missing entry, a `.vex` that does not decode, a
/// `WO Track` payload the spline parser cannot account for, and a `handlingstats.xml`
/// with an attribute missing.
pub fn load_sim(options: &Options) -> Result<SimLoad> {
    #[cfg(feature = "view")]
    if let Some(event) = &options.campaign_event {
        return super::load_event_sim(options, event).map(|(sim, _)| sim);
    }
    sim_phase(options)
}

/// [`load_sim`] once any event's terms are in `options`.
pub(super) fn sim_phase(options: &Options) -> Result<SimLoad> {
    // Named on whatever fails once it is known: a recording raced with a mod that is off now
    // usually cannot even be loaded, and the missing file says less than the missing mod.
    let mut mods_differ = None;
    read_sim(options, &mut mods_differ).map_err(|e| ModsDiffer::over(e, mods_differ.as_deref()))
}

/// How the mods differ from a recording's ([`oag_replay::ActiveMod::differences`]), as the
/// context over what then failed: a screen downcasts to it and says this alone, a log writes the
/// whole chain.
#[derive(Debug)]
pub struct ModsDiffer(pub String);

impl std::fmt::Display for ModsDiffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "mods differ from the recording: {}", self.0)
    }
}

impl ModsDiffer {
    /// `error` under the line, when the mods differ.
    pub fn over(error: anyhow::Error, mods_differ: Option<&str>) -> anyhow::Error {
        match mods_differ {
            Some(differ) => error.context(Self(differ.to_string())),
            None => error,
        }
    }

    /// What the player is told of `error`: the mods that differ when they do, else its chain.
    #[must_use]
    pub fn or_chain(error: &anyhow::Error) -> String {
        error
            .downcast_ref::<Self>()
            .map_or_else(|| format!("{error:#}"), ToString::to_string)
    }
}

/// `title` as it races in a room it shares with its family's other titles
/// ([`oag_title::cross_play::CrossPlay::rules`]).
fn family_rules(
    title: &'static oag_title::Title,
    family: &str,
) -> Result<&'static oag_title::Title> {
    Ok(family_half(title, family)?.rules.unwrap_or(title))
}

/// `title`'s half of `family`.
fn family_half(
    title: &'static oag_title::Title,
    family: &str,
) -> Result<&'static oag_title::cross_play::CrossPlay> {
    title
        .cross_play
        .filter(|half| half.family == family)
        .with_context(|| format!("{} does not race the titles of {family:?}", title.name))
}

/// `options` with the circuit a mixed room names, as `title` keeps it. The name is the host's,
/// so one the family does not share is refused.
fn on_shared_circuit(
    options: &Options,
    title: &'static oag_title::Title,
    family: &str,
) -> Result<Options> {
    let half = family_half(title, family)?;
    let asked = options.track.as_deref().unwrap_or_default();
    let track = half
        .shared_name(asked)
        .map(|_| asked.to_string())
        .or_else(|| half.entry(asked))
        .with_context(|| format!("{} shares no circuit {asked:?}", title.name))?;
    Ok(Options {
        track: Some(track),
        ..options.clone()
    })
}

#[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
fn read_sim(options: &Options, mods_differ: &mut Option<String>) -> Result<SimLoad> {
    let mut report = Vec::new();
    let mut seams = Seams::default();

    // Which archives this source has, rather than which archives a PSP disc has.
    // Every entry name below is the same on both releases - the PS2 build ships
    // `Data\Ships\<Team>\handlingstats.xml` and `Data\Environments\<n>_Track\...`
    // under the names the PSP uses, so only the layout differs (`docs/formats/handling-stats.md`).
    // Downloadable content is mounted behind them. A pack is not tied to the
    // release it was sold for here, so this is the same call whichever image
    // `source` names - see `docs/formats/dlc-pack.md`. **Which of the two lists
    // actually gets mounted** is `oag_source::title::open_source`'s decision, not this
    // call site's - see [`oag_source::dlc::is_pure_pack`] for why a Pure source needs
    // its own list rather than reusing Pulse's.
    oag_assets::load_trace::phase("open sources");
    let oag_source::dlc::Scan {
        pulse: packs,
        pure: pure_packs,
        problems,
        ..
    } = oag_source::dlc::packs_from_defaults(
        &options.dlc,
        &oag_source::cache::default_dlc_cache_dir(),
    );
    // **Opened as whichever title the source turned out to be**, the way the boot
    // path does, so `--race` and the menus' `Launch Game` reach every title.
    let layering = options.layering();
    // **Two sources when `craft_source` names a second title** - see
    // `oag_source::pair::SourcePair`. `archives`/`title` stay the track's; a
    // craft-governed load reads `craft_title` and `craft_of(&mut craft, &mut archives)` instead.
    let pair = if options.server_source {
        oag_source::pair::SourcePair::open_server(&options.source, packs, pure_packs, &layering)?
    } else {
        oag_source::pair::SourcePair::open_in(
            &options.source,
            options.craft_source.as_deref(),
            (packs, pure_packs),
            || {
                let scan = oag_source::dlc::packs_from_defaults(
                    &options.dlc,
                    &oag_source::cache::default_dlc_cache_dir(),
                );
                (scan.pulse, scan.pure)
            },
            &layering,
        )?
    };
    let (opened, craft_opened, title, craft_title) = pair.into_parts();
    let on_shared;
    let (options, title, craft_title) = if let Some(family) = &options.mixed_room {
        on_shared = on_shared_circuit(options, title, family)?;
        (
            &on_shared,
            family_rules(title, family)?,
            family_rules(craft_title, family)?,
        )
    } else {
        (options, title, craft_title)
    };
    #[cfg_attr(not(feature = "view"), allow(unused_mut))]
    let mut archives = opened.archives.memoising_reads();
    // The circuit's reads a prefetch made while the player chose a ship, if this launch is the
    // race it was made for.
    #[cfg(feature = "view")]
    {
        archives = super::prefetch::taking(archives, options);
    }
    let mut craft = craft_opened.map(|opened| opened.archives.memoising_reads());
    report.push(format!("racing on {}", title.name));
    if craft.is_some() {
        report.push(format!("craft from {}", craft_title.name));
    }
    report.push(archives.layout.describe());
    report.extend(archives.layout.update_gap(title));
    let active_mods: Vec<oag_replay::ActiveMod> = layering
        .enabled
        .iter()
        .filter(|m| m.is_for(&[title, craft_title], archives.layout.platform))
        .map(|m| oag_replay::ActiveMod::new(&m.id, &m.version))
        .collect();
    if let Some(recorded) = &options.recorded_active_mods {
        *mods_differ = oag_replay::ActiveMod::differences(recorded, &active_mods);
        if let Some(differ) = mods_differ.as_deref() {
            log::warn!("replay: {}", ModsDiffer(differ.to_string()));
        }
    }
    oag_assets::load_trace::phase("layers and packs");
    refuse_a_mode_without_its_data(
        options.mode,
        craft_title,
        craft_of(&mut craft, &mut archives),
    )?;
    let finder = options.find_texture_packs.as_ref();
    let texture_pack = crate::texture_pack::engage(finder, title, &archives, &mut report);
    for pack in &archives.packs {
        report.push(format!("dlc: {}", pack.label()));
    }
    report.extend(crate::loader_log::dlc_problems(problems));

    oag_assets::load_trace::phase("track inputs");
    // `label`, `track_classes` and `nodes` build only what is drawn.
    let track_inputs::Inputs {
        track,
        ai,
        label,
        track_blob,
        track_classes,
        start_position,
        nodes,
        collision,
        movers,
        water,
        speedup_pads,
        weapon_pads,
        pad_rules,
        air_seconds,
        props: mut track_props,
        art: foreign_art,
    } = track_inputs::resolve(options, &mut archives, title, craft_title, &mut report)?;
    // Detonator charges from the pads it keeps, which this mask does not decide.
    let pad_mask = options
        .weapon_pad_mask(title, &pad_rules)
        .filter(|_| options.mode != oag_race::Mode::Detonator);
    let speed_off = options.speed_pads_off(
        title,
        &pad_rules,
        weapon_pads.iter().any(|pad| pad.set.elimination),
    );
    if let Some(rule) = pad_rules.for_mode(options.mode) {
        report.push(format!(
            "pads: the track file's table for {}: weapon sets {:?}, speed pads {:?}",
            options.mode.name(),
            rule.weapon_sets,
            rule.speed
        ));
    }
    let weapon_pad_sets =
        crate::pads::pad_sets(title, options.foreign_track.is_some(), &weapon_pads);
    let pads_armed = PadsArmed {
        weapon: weapon_pads
            .iter()
            .map(|pad| pad_mask.is_none_or(|mask| pad.set.armed(mask)))
            .collect(),
        speed: !speed_off,
    };
    let weapon_pads = arm_pad_sets(
        weapon_pads,
        &mut track_props.weapon_pads,
        pad_mask,
        &mut report,
    );
    let speedup_pads = if speed_off {
        report.push(format!(
            "speed pads: off for this race, {} pad(s) neither drawn nor triggered",
            speedup_pads.len()
        ));
        Vec::new()
    } else {
        speedup_pads
    };
    seams.mark(Seam::TrackArt, &report);
    oag_assets::load_trace::phase("craft handling");
    let read = |archives: &mut oag_assets::Archives, name: &str| -> Result<Vec<u8>> {
        archives
            .read_name(name)
            .with_context(|| format!("reading {name} out of {}", archives.layout.describe()))
    };

    // **The team this source spells that way**, resolved here for the same
    // reason the circuit above is: this is the first point the title is known.
    // See `roster::resolve_team`.
    let mut team = roster::resolve_team(options.team.as_deref(), craft_title, &mut report);
    if options.recorded_mods.is_some() {
        let craft = craft_of(&mut craft, &mut archives);
        team = roster::recorded_team(team, craft, craft_title, &mut report);
    }

    // The player's own alternate hull file, resolved where `team` is: `variant::resolve`.
    let hull_variant = variant::resolve(options.hull_variant.as_deref(), craft_title, &mut report);
    let circuit_hull =
        variant::circuit_hull(&mut archives, title, craft_title, &track, &mut report);

    let zone_handling = mode_handling(craft_title.race, options.mode);
    let stats_name = match zone_handling {
        Some(zone) => zone.entry.value.to_string(),
        None => handling::entry_name_in(craft_title.race.handling_dir_for(&team), &team),
    };
    let stats_blob = read(craft_of(&mut craft, &mut archives), &stats_name)?;
    let stats = match zone_handling {
        Some(zone) => {
            let unauthored = handling::Unauthored {
                landing_rebound: zone.landing_rebound.value,
                rebound_jump_time: zone.rebound_jump_time.value,
            };
            report.push(format!(
                "{}: flying {stats_name}'s classless block as {}, in place of {team}'s file",
                options.mode.name(),
                options.class
            ));
            handling::from_blob_classless(&stats_blob, &options.class, unauthored)
        }
        None => handling::from_blob(&stats_blob),
    }
    .map_err(|e| anyhow::anyhow!("{stats_name}: {e}"))?;
    let stats = zone_cameras::overlay(
        stats,
        craft_title,
        options.mode,
        &team,
        &mut archives,
        &mut report,
    );
    // **A borrowed pitch response is never silent.** Pure authors no `<pitch>` in any
    // `<Class>`, so `handling_for` substitutes `oag_gameplay::handling::PITCH_STAND_IN` -
    // another title's tuning on a ship whose own is unknown. That is exactly the kind of
    // substitution that looks like a physics bug three sessions later if nobody wrote it
    // down, so it is named here with the classes it applied to.
    let unauthored: Vec<&str> = stats
        .classes
        .iter()
        .filter(|class| class.pitch.is_none())
        .map(|class| class.raw_name.as_str())
        .collect();
    let code_pitch = craft_title
        .race
        .craft_laws
        .and_then(|laws| laws.code_pitch)
        .is_some();
    if !unauthored.is_empty() && code_pitch {
        report.push(format!(
            "{stats_name}: no <pitch> authored; flying on this title's own compiled-in pitch \
             (measured, docs/physics/pure-physics.md)"
        ));
    } else if !unauthored.is_empty() {
        report.push(format!(
            "{stats_name}: {} of {} class(es) author no <pitch> ({}); flying on \
             oag_gameplay::handling::PITCH_STAND_IN, which is Pulse's block and \
             not this title's",
            unauthored.len(),
            stats.classes.len(),
            unauthored.join(", ")
        ));
    }
    oag_assets::load_trace::phase("global tunables");
    // The engine-wide block, out of `Data\XML\HandlingStats.xml` rather than this
    // team's file - see `handling::GLOBAL_ENTRY`. Read on **every** mode now, not
    // only Zone: the speed-pad tunables live here too and every mode has pads.
    // The engine-wide `<Global>` block and the four numbers this race's rung
    // takes out of it. Resolved by **name**, so a title whose ladder is not
    // Pulse's reaches its own block - see `global::resolve`. The craft's disc
    // says how it flies; a second read of the circuit's only where it differs.
    let craft_global = global::read(craft_of(&mut craft, &mut archives), &mut report);
    let circuit_global = craft
        .is_some()
        .then(|| global::read(&mut archives, &mut report));
    let global::GlobalTunables {
        pad_tunables,
        special,
        class_gravity_scale,
        start_boost,
        zone,
        weapon_pad_refresh,
        pilot_assist,
        wall_restitution,
        pair_restitution,
        ai_kill_floor,
    } = global::resolve(
        craft_global.as_ref(),
        circuit_global
            .as_ref()
            .map_or(craft_global.as_ref(), Option::as_ref),
        options,
        &stats,
        title,
        &mut report,
    );
    // Nothing is scaled here: the four pre-scaled fields are converted exactly once and this
    // is not the place it happens, and neither `<SpeedupPads>` nor `<Special>` is one of them.
    // `None` where this team's file does not author the requested rung: a race
    // that cannot be set up, rather than one run on somebody else's tuning.
    let skill_level = family::skill_level(options, craft_title, &mut report);
    let mut handling = handling_for(&stats, &options.class, pad_tunables, special, skill_level)
        .with_context(|| {
            let (class, ladder) = (&options.class, stats.ladder());
            format!("{stats_name} authors no <Class name=\"{class}\"> - it carries {ladder}")
        })?;
    code_laws::apply(
        &mut handling,
        &stats,
        &options.class,
        craft_title.race.craft_laws,
    );
    // `<AirbrakeGraphics>` is the fifth pre-scaled field and it *is* converted
    // here, by its own function: it is per team rather than per class, and it
    // is graphics, so it deliberately never enters `Handling`.
    // The weapon table. Read on every mode even though only a single race arms
    // the pads: which mode is racing is a gameplay question and this is the
    // asset half, and reading it unconditionally is what makes a broken file a
    // reported line on every run rather than one nobody sees until they pick
    // the one mode that needs it.
    //
    // Two failures, two lines, for the reason `<Global>` above gives at length.
    oag_assets::load_trace::phase("weapon tables");
    // The weapons are the craft's title's on a cross-disc race (ADR-0112).
    let weapons = assets::load_weapons(
        craft_of(&mut craft, &mut archives),
        craft_title,
        (options.mode, &track, options.add_on_campaign.as_deref()),
        &options.layering(),
        &mut report,
    );
    let ai_measured = ai_measured(
        &options.layering(),
        craft_title,
        craft_of(&mut craft, &mut archives).layout.platform,
        &mut report,
    );
    let weapon_ai = assets::load_weapon_ai(
        craft_of(&mut craft, &mut archives),
        craft_title,
        &mut report,
    );
    let detonator = assets::load_detonator_layout(
        craft_of(&mut craft, &mut archives),
        craft_title,
        options.mode,
        &mut report,
    );
    let zone_battle = super::zone_battle::load_zone_battle(
        craft_of(&mut craft, &mut archives),
        craft_title,
        options,
        weapons.as_ref(),
        &mut report,
    );
    let rule = crate::score_law::of(options, title, &weapon_ai, &mut archives, &mut report);
    if options.weapons_on() && weapons.is_none() {
        // Only worth saying on a mode that would otherwise hand something out.
        report.push("weapon pads hand nothing out this run".to_string());
    }
    seams.mark(Seam::Cameras, &report);
    // The lock-on's rig, which is all of the cameras the simulation reads, in the title's
    // view matrix: a shear where the original's camera node is one. The rig never draws, so
    // the shear reaches nothing it computes; it is set so the rig equals the drawn far view.
    let chase = {
        let sheared = craft_title
            .race
            .craft_laws
            .is_some_and(|laws| laws.chase_view_sheared.value);
        ChaseParams {
            view_sheared: sheared,
            ..crate::camera::chase_params_for(stats.external_camera_far, craft_title, options.mode)
        }
    };

    #[cfg(all(feature = "camera", not(feature = "view")))]
    let camera_setup = {
        let (far, close, internal, backward) = super::cameras::resolve(
            craft_title,
            craft_of(&mut craft, &mut archives).layout.platform,
            &stats,
            &stats_name,
            options,
            &handling,
            &team,
            zone_handling.is_some(),
            &mut report,
        );
        let pre_race = super::intro::rule(title, &archives).filter(|_| !options.ribbon);
        let intro = super::intro::read(&mut archives, &track, options.mode, pre_race, &mut report);
        let intro_voice =
            super::intro::read_voice(&mut archives, title, &track, pre_race, &mut report);
        crate::race_camera::CameraSetup {
            intro,
            intro_voice,
            hud_waits_for_go: title
                .race
                .hud_waits_for_go
                .value
                .contains(&options.mode.name()),
            look_back_hides_hud: title.race.look_back_hides_hud.value,
            rigs: crate::race_camera::Rigs {
                far,
                close,
                internal,
                backward,
            },
            airbrakes: oag_gameplay::airbrake_graphics_for(&stats),
        }
    };

    stages::checkpoint()?;
    oag_assets::load_trace::phase("roster and opponent tuning");
    // The grid's roster - see `roster::available`.
    let available = if options.mixed_room.is_some() {
        roster::family_pool(craft_title)
    } else {
        roster::available(
            craft_of(&mut craft, &mut archives),
            craft_title,
            &options.opponent_teams,
            &mut report,
        )
    };
    seams.mark(Seam::Looks, &report);
    let slot_teams = roster::teams(craft_title, options, &team, &available, &mut report);
    seams.mark(Seam::Liveries, &report);
    stages::checkpoint()?;
    // Each AI slot's own tuning where the title's variant family says it flies a
    // different team's file than the player's - see `family`.
    let family::OpponentTuning {
        handling: opponent_handling,
        armament: opponent_armament,
        shake_scales,
    } = family::opponent_handling(
        craft_of(&mut craft, &mut archives),
        craft_title.race,
        &slot_teams,
        &family::Shared {
            class: &options.class,
            pad_tunables,
            special,
            skill_level,
        },
        &mut report,
    );
    seams.mark(Seam::Scene, &report);

    // What `vex_geometry` comes to above with nothing built: an `.rcsmodel` that
    // builds and one that does not both leave it false, so only the request,
    // a foreign track and the file's own export decide it. `pulse_psp` below
    // reads it, and through `track_stats` the finished thrust does.
    oag_assets::load_trace::phase("spline, cage, course");
    let vex_geometry = !options.ribbon
        && !track.starts_with("foreign:")
        && !oag_vex::vex::geometry_is_external(&track_blob);

    let whole_sixth = title.race.exact_record_scale;
    let spline = Spline::from_track(&ai).with_record_scale(if whole_sixth {
        oag_gameplay::grid_walk::EXACT_RECORD_SCALE
    } else {
        oag_gameplay::grid_walk::RECORD_SCALE
    });
    report.push(format!(
        "{} spline sample(s), {} per segment, widest half-width {:.1}",
        spline.len(),
        Spline::STEPS_PER_SEGMENT,
        spline.max_half_width()
    ));
    // The collision cage, where the track's own header asks for it, its points carry
    // the bytes and the title runs a cage off that flag: every Pulse circuit; never
    // HD's Chenghou Project, whose header sets the flag but whose original runs no
    // cage (`CraftLaws::cage_from_track_header`); never a foreign or own-format
    // track, which has no header word to read (`crate::cage`).
    let header_flag = oag_vex::track::cage_flag_in_vex(&track_blob);
    let title_runs_it = title
        .race
        .craft_laws
        .is_none_or(|laws| laws.cage_from_track_header.value);
    let cage = oag_gameplay::cage::CageTrack::new(&ai, header_flag && title_runs_it);
    report.push(match &cage {
        Some(cage) => format!(
            "collision cage: on, {} control point(s)",
            cage.point_count()
        ),
        None if header_flag && !title_runs_it => format!(
            "collision cage: off, {} runs no cage off the track header's flag",
            title.name
        ),
        None => "collision cage: off (no header flag, or no cage bytes)".to_string(),
    });
    let spline = spline.with_cage(cage);
    seams.mark(Seam::CollisionModel, &report);
    // The mods' sources are found once, here, and read again by `prepare` below; their
    // own PNGs go into the HUD's sheet, so they are read and decoded first.
    let extension_sources =
        crate::extensions::sources_for_race(options, &craft_title.slug(), &mut report);
    let extents = pulse_psp::is_pulse_psp(title, &archives);
    // The authored `<StartBoost>` is flown where the craft's title carries the rule, and the
    // report names whose law it is.
    let start_boost_origin = craft_title
        .looks
        .start_boost_origin(craft_of(&mut craft, &mut archives).layout.platform);
    let start_boost = start_boost.filter(|_| start_boost_origin.is_some());
    start_boost_report::say(start_boost_origin, start_boost.is_some(), &mut report);
    // A title that compiles its launch in (Pure) flies its own, measured on its own disc.
    let code_start_boost = craft_title
        .race
        .craft_laws
        .and_then(|laws| laws.code_start_boost)
        .map(|b| oag_physics::launch::StartBoost {
            window_start: b.value.window_start,
            window_end: b.value.window_end,
            stall_end: b.value.stall_end,
            overall_duration: b.value.overall_duration,
            stall_mul: b.value.stall_mul,
            normal_mul: b.value.normal_mul,
            boost_mul: b.value.boost_mul,
            graded: options.mode.grades_launch(),
        });
    if code_start_boost.is_some() && start_boost.is_none() {
        report.push(
            "launch boost: this title's own, compiled in (measured, docs/physics/pure-physics.md)"
                .to_string(),
        );
    }
    let start_boost = start_boost.or(code_start_boost);
    seams.mark(Seam::Effects, &report);

    // The ring the lap counter runs on. Reported either way: "this track has no
    // lap counting" is exactly the kind of thing that otherwise gets discovered
    // as a HUD that never counts past one.
    let course = Course::from_track(&ai, start_position.as_ref().map(|s| Vec3::from(s.position)));
    match &course {
        Some(course) => report.push(format!(
            "course: {} points over {:.0} units, start line at point {}, path \
             boundaries at {:?}",
            course.len(),
            course.length(),
            course.start_index(),
            course.path_boundaries()
        )),
        None => report.push(
            "course: the spline's primary chain does not close, so this track has no lap \
             counting"
                .to_string(),
        ),
    }
    let pose_override = pose::resolve(options.pose, &spline, &mut report);
    let pulse_psp = vex_geometry && pulse_psp::is_pulse_psp(title, &archives);
    oag_assets::load_trace::phase("track stats and laws");
    let track_stats = track_stats::read(
        &options.source,
        &mut archives,
        &track,
        pulse_psp,
        &mut report,
    );
    // The driver's tables follow the craft's title, as the weapon sources do; the racing
    // line it flies stays the circuit's.
    let original_laws = original_laws::resolve(
        craft_of(&mut craft, &mut archives),
        craft_title,
        &track,
        &options.class,
        &mut report,
    );
    // The ambient skill follows the same source as the tables: the craft's title reads the
    // circuit's curve.
    let craft_platform = craft_of(&mut craft, &mut archives).layout.platform;
    let skill_from_circuit = vex_geometry
        && craft_title
            .race
            .ambient_skill_from_circuit
            .applies(craft_platform);
    // A circuit that authors no curve (Pure's, raced in Pulse craft) races the craft title's own
    // median curve.
    let track_stats = match track_stats {
        Some(mut stats) if skill_from_circuit && !stats.authors_skill_levels => {
            let craft_source = options.craft_source.as_deref().unwrap_or(&options.source);
            let craft_archives = craft_of(&mut craft, &mut archives);
            let in_fedata = pulse_psp::is_pulse_psp(craft_title, craft_archives);
            if let Some(curves) = track_stats::own_median_curves(
                craft_source,
                craft_archives,
                craft_title,
                in_fedata,
                &mut report,
            ) {
                stats.skill_scale = curves;
            }
            Some(stats)
        }
        other => other,
    };
    let finished_thrust = super::finished_thrust::read(
        craft_of(&mut craft, &mut archives),
        &super::finished_thrust::RaceTerms {
            class: &options.class,
            difficulty: options.difficulty,
            mode: options.mode,
            weapons_on: options.weapons_on(),
            full_grid: options.opponents || options.mode.has_opponents(),
            // The AI's ambient skill reads the file where the craft's title does (Pulse): HD's
            // and Omega's own AI skill is measured without it, and the HUD's `RECORD` is the
            // one other reader.
            track_stats: track_stats.as_ref().filter(|_| skill_from_circuit),
        },
        &mut report,
    );
    let original_tables = super::original_tables::read(
        craft_of(&mut craft, &mut archives),
        craft_title,
        &options.class,
        &track,
        original_laws,
        &mut report,
    );
    oag_assets::load_trace::phase("extension modules");
    let modules = crate::extensions::prepare(
        &extension_sources,
        &craft_title.slug(),
        options.foreign_track.as_deref(),
        crate::extensions::Track {
            name: &track,
            props: &track_props,
            speedup_pads: &speedup_pads,
            weapon_pads: &weapon_pads,
            paths: &ai.paths,
            routes: course.as_ref().map_or(&[], |course| course.routes()),
        },
        options.language.as_deref(),
        &mut report,
    );
    let mounted: Vec<String> = active_mods.iter().map(|m| m.id.clone()).collect();
    let ran = modules.mod_ids();
    let race_mods =
        crate::race_mods::gather(options.find_race_mods.as_ref(), &mounted, &ran, &mut report);
    seams.mark(Seam::Flyby, &report);
    oag_assets::load_trace::phase("assemble sim setup");
    let setup = SimSetup {
        mode: options.mode,
        eliminator_kill_target: rule.target,
        eliminator_time_limit: (options.mode == Mode::Eliminator)
            .then_some(options.eliminator_time_limit)
            .flatten(),
        laps_override: crate::catalogue::launch_laps(title, &track, options),
        weapons_override: options.weapons_override,
        difficulty: options.difficulty,
        ai_measured,
        finished_thrust,
        original_tables,
        class: options.class.clone(),
        opponents: options.opponents,
        no_opponents: options.no_driver_for_class,
        authored_rivals: crate::spawn::authored_rivals(options),
        people: options.people_flying(),
        seed: options.seed.unwrap_or(SEED),
        zone,
        foreign: track.strip_prefix("foreign:").map(str::to_string),
        ai,
        spline,
        course,
        start_position,
        laid_from_rear: craft_title.looks.laid_from_rear.applies_everywhere(),
        laid_mines_outlive_the_last: craft_title
            .looks
            .laid_mines_outlive_the_last
            .applies_everywhere(),
        free_lap_turbo: title.free_lap_turbo(&track, options.add_on_campaign.as_deref()),
        grid_frame_from_sample: extents || whole_sixth,
        grid_drop: title.race.grid_drop,
        grid_holds_whole_pose: craft_title
            .race
            .circuit_lineage(&track)
            .is_some_and(|lineage| lineage.grid_holds_whole_pose),
        slot_teams: slot_teams.clone(),
        hit_shake: crate::hit_shake::HitShakeRules::of(craft_title, &stats, &shake_scales),
        row_teams: slot_teams
            .iter()
            .map(|id| craft_title.team_key(id))
            .collect(),
        sight: super::Sighting::without_view(
            craft_of(&mut craft, &mut archives).layout.platform,
            craft_title,
            &track,
        ),
        collision,
        movers,
        handling,
        opponent_handling,
        armament: oag_weapons::armament::CraftArmament::from_stats(&stats),
        opponent_armament,
        chase,
        #[cfg(all(feature = "camera", not(feature = "view")))]
        camera: camera_setup,
        cannon_flash: muzzle::cannon_flash(
            craft_of(&mut craft, &mut archives),
            craft_title,
            slot_teams.first().map_or("", String::as_str),
            options,
            (hull_variant, circuit_hull),
            &mut report,
        ),
        muzzles: muzzle::per_slot(
            craft_of(&mut craft, &mut archives),
            craft_title,
            &slot_teams,
            options,
            (hull_variant, circuit_hull),
            &mut report,
        ),
        // Positions only: this list feeds the trail-hit sparks' nearest-of search
        // (`RaceView::spark_anchor_of`), which has no live hull orientation to aim along today
        // - see `collision_fx` below for the field that does.
        zone_stages: title.race.zone_stages,
        zone_waves: None,
        countdown_voice: craft_title.race.countdown_voice.is_some(),
        countdown_beat: craft_title
            .race
            .countdown_voice
            .is_some_and(|voice| voice.beat.is_some()),
        // A title whose grid hover skips Zone (HD's `Craft_Update`, modes 6, 13, 14) races Zone from the grid.
        launch_hover: craft_title
            .race
            .launch_hover
            .filter(|hover| !options.mode.on_zone_mask() || hover.in_zone.value),
        // Zone flies the title's Zone hover where it has one (Pulse's `Ship_HoverFourCorner`).
        hover_rig: match craft_title.race.zone_hover_rig {
            Some(zone) if options.mode.on_zone_mask() => Some(zone),
            _ => craft_title.race.hover_rig,
        },
        craft_laws: craft_title.race.craft_laws,
        damage_off_recovery: craft_title.race.damage_off_recovery(&track),
        autopilot_engine: craft_title.race.autopilot_engine,
        opponent_autopilot: craft_title
            .race
            .opponent_autopilot
            .flies(&options.class, options.difficulty.name()),
        // The wreck is the craft's; the camera that watches it stands on the circuit.
        destroyed: oag_title::destroyed::DestroyedCraft {
            camera: title.destroyed.value.camera,
            // The shell and the pieces are the shared Zone hull's; a craft that flies its own
            // hull becomes a wreck, as in any other race.
            zone_end: craft_title
                .destroyed
                .value
                .zone_end
                .filter(|_| !craft_title.race.zone_craft_for(&team).flies_the_pick()),
            ..craft_title.destroyed.value
        },
        weapon_pad_glow: title.weapon_pad_glow,
        leach_drain: craft_title.weapons.leach_drain,
        blast_push: craft_title.weapons.blast_push.value,
        bomb_reach: craft_title.weapons.bomb_reach.value,
        leach_beams: craft_title.weapons.leach_beams.value,
        weapon_shields: craft_title.weapon_shields(&track, options.add_on_campaign.as_deref()),
        quake_hit: craft_title.weapons.quake_hit,
        autopilot_absorb_cancels: craft_title.weapons.autopilot_absorb_cancels.value,
        cannon_absorb_by_magazine: craft_title.weapons.cannon_absorb_by_magazine.value,
        autopilot_pad_grants: craft_title.weapons.autopilot_pad_grants.value,
        launch_normal_is_track_up: craft_title.weapons.launch_normal_is_track_up.value,
        floor_arms_steer_to_ride_point: craft_title.weapons.floor_arms_steer_to_ride_point.value,
        floor_arms_ride_launch_normal: craft_title.weapons.floor_arms_ride_launch_normal.value,
        plasma_release_at_display_scale: craft_title.weapons.plasma_release_at_display_scale.value,
        rocket_launch_at_display_scale: craft_title.weapons.rocket_launch_at_display_scale.value,
        cannon_release_zeroes_clock: craft_title.weapons.cannon_release_zeroes_clock.value,
        own_craft_box_hides_track: craft_title.weapons.own_craft_box_hides_track.value,
        laid_poses: LaidPoses::of(craft_title),
        surface_probe_lengths: craft_title.weapons.surface_probe_lengths.value,
        rocket_open_air: craft_title.weapons.rocket_open_air.value,
        plasma_fall: craft_title.weapons.plasma_fall.value,
        missile_endings: craft_title.weapons.missile_endings.value,
        reset_triggers: crate::respawn::reset_triggers_for(
            &title.reset_enables,
            title.reset_clocks.on(&track),
            air_seconds,
        ),
        contact_cues: craft_title.contact_cues,
        opponent_fire: craft_title.weapons.opponent_fire.value,
        score_law: rule.law,
        score_pace_terms: rule.pace,
        wrong_way_kill_off: !rule.wrong_way_kill,
        flip_law: rule.flip,
        speedup_pads,
        weapon_pads,
        weapons,
        weapon_ai,
        detonator,
        detonator_pads: craft_title.race.detonator.map(|d| d.pads),
        detonator_lap_rewards: craft_title
            .race
            .detonator
            .is_some_and(|d| d.lap_rewards.value),
        zone_battle,
        // A 2048 campaign event replaces this on the `Loaded` this returns. See
        // `SimSetup::allowed_weapons`'s own doc comment.
        allowed_weapons: craft_title.pickup_roster.map_or_else(Vec::new, |roster| {
            roster
                .value
                .enabled(options.mode == oag_race::Mode::Eliminator)
                .to_vec()
        }),
        pickup_roster: craft_title.pickup_roster.map(|roster| roster.value),
        weapon_pad_sets,
        weapon_pad_refresh,
        class_gravity_scale,
        start_boost,
        pilot_assist,
        wall_restitution,
        pair_restitution,
        shares_hull_contacts: craft_title
            .race
            .circuit_lineage(&track)
            .is_some_and(|lineage| lineage.shares_hull_contacts),
        ai_kill_floor,
        pose_override,
        field_poses: options.field.clone(),
        tournament_grid: options.tournament_grid.clone(),
        tournament_grid_places_people: options.tournament_grid_places_people,
        capture_zone: options.hud.as_ref().and_then(|hud| hud.zone),
    };
    seams.mark(Seam::Finish, &report);
    let craft_archives = craft_of(&mut craft, &mut archives);
    // A build with a view reads the skins again for its liveries, which says these lines there.
    #[cfg(feature = "view")]
    let mut unsaid = Vec::new();
    #[cfg(feature = "view")]
    let said = &mut unsaid;
    #[cfg(not(feature = "view"))]
    let said = &mut report;
    let forced = looks::mode_skins(craft_archives, craft_title, options.mode, said);
    let hulls = looks::hulls(
        craft_title,
        &slot_teams,
        options,
        (hull_variant, circuit_hull),
        |entry| craft_archives.read_name(entry).is_ok(),
    );
    let paints = looks::paints(
        craft_archives,
        craft_title,
        options,
        &slot_teams,
        (hull_variant, circuit_hull),
        &forced,
        said,
    );
    let slot_hulls = hulls
        .into_iter()
        .zip(paints)
        .map(|(hull, skin)| looks::SlotWorn { hull, skin })
        .collect();
    Ok(SimLoad {
        slot_hulls,
        active_mods,
        race_mods,
        mods_differ: mods_differ.clone(),
        setup,
        modules,
        title,
        craft_title,
        eliminator_popups: rule.popups,
        circuit: track,
        report,
        seams,
        archives,
        craft,
        texture_pack,
        track_blob,
        label,
        track_classes,
        nodes,
        water,
        foreign_art,
        pads_armed,
        stats,
        stats_name,
        team,
        hull_variant,
        circuit_hull,
        zone_file_read: zone_handling.is_some(),
        extension_sources,
        track_stats,
        vex_geometry,
        extents,
    })
}

/// Refuses a race of `mode` on `title` when the data the mode loads of its own does not resolve in
/// `archives`: the rule the MODE row offers modes by (`crate::catalogue::modes::mode_offered`), applied to a
/// race asked for by flag, by a stale setting or by a campaign cell, so none races a half-built
/// mode. Detonator on Pulse is the case: its data is a mod's (ADR-0100).
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
#[inline(never)]
fn refuse_a_mode_without_its_data(
    mode: oag_race::Mode,
    title: &oag_title::Title,
    archives: &oag_assets::Archives,
) -> Result<()> {
    if mode != oag_race::Mode::Detonator {
        return Ok(());
    }
    let named = title.detonator_data();
    let missing: Vec<&str> = named
        .iter()
        .copied()
        .filter(|entry| archives.locate(entry).is_none())
        .collect();
    if named.is_empty() || !missing.is_empty() {
        let why = if named.is_empty() {
            format!("{} has no Detonator", title.name)
        } else {
            format!(
                "Detonator on {} needs data no disc, DLC pack or enabled mod holds: {}",
                title.name,
                missing.join(", ")
            )
        };
        log::warn!("{why}");
        anyhow::bail!("{why}");
    }
    Ok(())
}

/// The weapon pads the race's mask arms, in authored order: a disabled pad is left out of the
/// trigger list and of everything indexed by it, as the original clears its visible and active
/// bits (`docs/gameplay/pickups.md`, "2048's pad sets"). `props`, a track file's per-pad
/// properties, is indexed by pad, so it is filtered with them; empty means none.
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
#[inline(never)]
fn arm_pad_sets(
    pads: Vec<oag_vex::pads::PadVolume>,
    props: &mut Vec<oag_trackfile::props::Props>,
    mask: Option<u8>,
    report: &mut Vec<String>,
) -> Vec<oag_vex::pads::PadVolume> {
    let Some(mask) = mask else {
        return pads;
    };
    let authored = pads.len();
    let mut kept = pads.iter().map(|pad| pad.set.armed(mask));
    props.retain(|_| kept.next().unwrap_or(false));
    let armed: Vec<_> = pads.into_iter().filter(|pad| pad.set.armed(mask)).collect();
    report.push(format!(
        "weapon pad sets: mask {mask:#06b} arms {} of {authored} weapon pad(s)",
        armed.len()
    ));
    armed
}

/// The tuning our driver's levels degrade from in a race of `title`: the default with the
/// enabled mods' `[ai-aim]` on it (`docs/tools/mods.md`, "AI aim"), each value reported.
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
#[inline(never)]
fn ai_measured(
    layering: &oag_source::layers::Layering,
    title: &oag_title::Title,
    platform: oag_assets::Platform,
    report: &mut Vec<String>,
) -> oag_ai::Tuning {
    let patches = layering.ai_aim_patches(title, platform);
    for (id, patch) in &patches {
        report.push(format!(
            "ai aim: {id} sets {} = {}",
            patch.path(),
            patch.value()
        ));
    }
    let measured = oag_ai::Tuning::default();
    oag_ai::Tuning {
        aim: measured.aim.patched(patches.iter().map(|(_, patch)| patch)),
        ..measured
    }
}
