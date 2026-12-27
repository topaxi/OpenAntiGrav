//! [`load_event`]: [`load`] with a Wipeout 2048 campaign event resolved onto
//! [`Options`] first, instead of the caller naming a track/class/mode by
//! hand.
//!
//! **A second entry point, not a new [`Options`] field.** [`Options`] is
//! built exhaustively - every field named, no `..Default::default()` - at
//! every call site in this workspace, dozens of ground-truth tests among
//! them; a new required field would have touched every one of them for a
//! feature only the 2048 campaign needs. This overlays an event on top of an
//! already-built [`Options`] instead, through the same
//! [`Options::track`]/[`Options::class`]/[`Options::mode`]/
//! [`Options::laps_override`] fields a caller already sets by hand - see
//! `oag_2048::campaign` for the event schema this reads and
//! `docs/formats/2048-campaign.md` for the census.

use super::*;

/// [`load`], after resolving `event_name` against `data/xml/SP.xml`'s own
/// campaign and overriding `options.track`/`class`/`mode`/`laps_override`
/// with what the event authors.
///
/// # What is overridden, and what is not
///
/// - **Track**: [`oag_2048::campaign::track_vex_entry`] off the event's own
///   `M_TRACKDEF`. `Options::track` stays as the caller left it (usually
///   `None`) for a `Zone` event, which authors no track reference at all -
///   `load` then falls to the title's own default the way it always does,
///   and Zone's own [`oag_title::ZoneCircuit::SameCircuit`] resolution
///   applies from there. See `oag_tables::mjolnir::campaign::Event::track`'s
///   own doc comment.
/// - **Class**: [`oag_2048::campaign::EClass`] off `M_SPEEDCLASS`, spelled
///   the way `handlingstats.xml` spells it (`"FLASH"`, `"SUPERPHANTOM"`,
///   ...). A `Zone` event authors none and races [`Mode::fixed_class`]'s
///   Venom, whatever the caller had.
/// - **Mode**: [`oag_2048::campaign::engine_mode`]'s token, parsed through
///   [`Mode::from_name`]. Every one of the four event kinds this schema
///   carries resolves to a real mode - see that function's own doc comment
///   for why `Elimination` is not refused.
/// - **Laps**: [`Options::laps_override`] only for a lap count of `1` or
///   more. `laps == Some(0)` is Speed Lap's own sentinel (see
///   `oag_tables::mjolnir::campaign::typedef::RACE_A`'s doc comment) and
///   must **not** become `laps_override: Some(0)` - a zero-lap race - so it
///   is left `None` and [`Mode::laps_target`] answers for the `speed_lap`
///   mode instead, the same way every non-campaign Speed Lap already
///   resolves its lap count.
/// - **Team**: overridden only when the event authors
///   `M_PPLAYERSHIPMODELDATA` - `oag_2048::campaign::craft::forced_craft`, 14
///   of `SP.xml`'s 141 events (see that module's own doc comment). Every
///   other event leaves [`Options::team`] as the caller's, **including** one
///   with an `M_bPrevent*Ships` category restriction (6 events, never one
///   that also forces a craft) - this function only reports which
///   categories it forbids on [`Loaded::report`]. The enforcement itself is
///   the campaign map's own job: `oag_ui::frontend::campaign_map::Frontend::launch_selected_event`
///   refuses the tap before this function is ever called, off
///   `oag_2048::campaign::craft::refused_craft` precomputed onto each
///   `MapEvent` at boot (`crates/game/src/boot/campaign2048.rs`) - see that
///   module's own doc for why the refusal lives there and not here: `--event`
///   is also this function's own entry point from a headless capture and the
///   ground-truth suite, neither of which has a map to refuse on, so
///   enforcing here would make every one of those refuse to load a
///   restricted event's own track/mode/objective data too, which is not what
///   `load_event`'s contract has ever promised. See
///   `docs/formats/2048-campaign.md`.
/// - **AI grid**: [`Options::grid_teams`] is always set from
///   `oag_2048::campaign::craft::grid_craft`'s reading of the event's own
///   `M_PGRIDSHIPMODELDATA`, per AI slot - overwriting the caller's, since
///   this is the one field [`Options::opponent_teams`] itself never was: a
///   pool `teams_for_slots` places, not a per-slot pick. An event that
///   authors nothing here sets every entry `None`/leaves the list empty,
///   which changes nothing at [`roster::grid`]'s own overlay - see that
///   function's doc comment for the fallback.
/// - Everything else on [`Options`] (source, DLC, difficulty, ...) is the
///   caller's, untouched.
///
/// # Errors
///
/// - `options.source` does not open, or its title ships no `SP.xml` event campaign
///   (`oag_title::Campaign::event_track_dir`: 2048 and Omega do).
/// - `event_name` does not match any `SP.xml` instance.
/// - The event's own `M_TRACKDEF`/`M_SPEEDCLASS` reference does not resolve
///   inside the same document (a dangling reference, not observed on the
///   real file but not assumed away either).
/// - Everything [`load`] itself can return, once the override is applied.
pub fn load_event(options: &Options, event_name: &str) -> Result<Loaded> {
    load_event_boxed(options, event_name).map(|loaded| *loaded)
}

/// [`load_event`] with the result on the heap; see [`super::load_boxed`].
pub(crate) fn load_event_boxed(options: &Options, event_name: &str) -> Result<Box<Loaded>> {
    let (resolved, plan) = resolve(options, event_name)?;
    let mut loaded = super::load_resolved(&resolved)?;
    #[cfg(feature = "view")]
    let (score_pass, zone_target) = (plan.score_pass, plan.zone_target);
    let progress = plan.apply(&mut loaded.setup, &mut loaded.report, loaded.title);
    // A campaign event is one of the original's CRC-id modes, whose start is
    // `321_NGP` and `Go_NGP` where a named mode's is `ready` and `go`
    // (`docs/ghidra/functions/vita-2048-eu-v104/countdown-voice.md`).
    #[cfg(feature = "view")]
    if loaded.view.sounds.use_event_start() {
        loaded
            .report
            .push("sfx: this race is a campaign event: its start plays the event pair".to_string());
    }
    // The HUD binds the current `SP.xml` event at `hud+4`; this is what says one exists.
    #[cfg(feature = "view")]
    {
        loaded.view.campaign_event = true;
        loaded.view.score_pass = score_pass;
        loaded.view.zone_target = zone_target;
    }
    loaded.campaign_2048_event = Some(progress);
    Ok(loaded)
}

/// [`load_event`]'s simulation half: [`load_sim`] on the resolved options, with the event's
/// weapon set and report lines applied the same way, and the progress a finish is graded
/// against. For a caller that flies the event and reads no picture or sound.
///
/// # Errors
///
/// [`load_event`]'s and [`load_sim`]'s.
pub fn load_event_sim(
    options: &Options,
    event_name: &str,
) -> Result<(SimLoad, Campaign2048Progress)> {
    let (resolved, plan) = resolve(options, event_name)?;
    let mut sim = super::sim::sim_phase(&resolved)?;
    let progress = plan.apply(&mut sim.setup, &mut sim.report, sim.title);
    Ok((sim, progress))
}

/// What an event resolved to besides the [`Options`] it overlays, kept for after the load.
struct EventPlan {
    event_name: String,
    archives: oag_assets::Archives,
    doc: oag_tables::mjolnir::Document,
    event: oag_tables::mjolnir::campaign::Event,
    forced_craft: Option<String>,
    restricted: Vec<&'static str>,
    deals_grid: bool,
    /// [`oag_2048::campaign::RaceTerms::score_pass`], the HUD's alone.
    #[cfg_attr(not(feature = "view"), allow(dead_code))]
    score_pass: Option<u32>,
    /// [`oag_2048::campaign::RaceTerms::zone_target`], the HUD's alone.
    #[cfg_attr(not(feature = "view"), allow(dead_code))]
    zone_target: Option<u32>,
}

fn resolve(options: &Options, event_name: &str) -> Result<(Options, EventPlan)> {
    let oag_source::dlc::Scan {
        pulse: packs,
        pure: pure_packs,
        ..
    } = oag_source::dlc::packs_from_defaults(
        &options.dlc,
        &oag_source::cache::default_dlc_cache_dir(),
    );
    let opened = oag_source::title::open_source(&options.source, packs, pure_packs)
        .with_context(|| format!("opening {:?} for --event", options.source))?;
    let mut archives = opened.archives;
    let Some(track_dir) = opened.title.campaign.event_track_dir else {
        anyhow::bail!(
            "{} ships no SP.xml event campaign - --event only resolves against one that does",
            opened.title.name
        );
    };

    let bytes = archives
        .read_name(oag_2048::campaign::SP_XML)
        .with_context(|| format!("reading {} for --event", oag_2048::campaign::SP_XML))?;
    let text = String::from_utf8(bytes)
        .with_context(|| format!("{} is not valid UTF-8", oag_2048::campaign::SP_XML))?;
    let doc = oag_2048::campaign::parse(&text);

    let instance = doc.instance_named(event_name).ok_or_else(|| {
        anyhow::anyhow!(
            "{event_name:?} names no instance in {}",
            oag_2048::campaign::SP_XML
        )
    })?;
    let event = oag_2048::campaign::Event::from_instance(instance).ok_or_else(|| {
        anyhow::anyhow!(
            "{event_name:?} is instance typedef {}, not one of the four event shapes {} reads",
            instance.typedef_id,
            oag_2048::campaign::SP_XML
        )
    })?;

    let terms = oag_2048::campaign::race_terms(&doc, &event).ok_or_else(|| {
        anyhow::anyhow!(
            "{event_name:?} is a {:?} event, and this engine has no mode for that kind yet",
            event.kind
        )
    })?;
    let mode = Mode::from_name(terms.mode)
        .ok_or_else(|| anyhow::anyhow!("oag_2048::campaign::engine_mode returned {:?}, which oag_race::Mode does not recognise", terms.mode))?;

    let mut resolved = options.clone();
    resolved.mode = mode;
    resolved.eliminator_score_target = terms.score_target;
    resolved.eliminator_time_limit = terms.time_limit;
    // The campaign's own controller flies every class its event authors.
    resolved.no_driver_for_class = false;

    if let Some(track_ref) = event.track {
        let track = oag_2048::campaign::track_for(&doc, track_ref).ok_or_else(|| {
            anyhow::anyhow!(
                "{event_name:?}'s M_TRACKDEF ({}) does not resolve inside {}",
                track_ref.instance_id,
                oag_2048::campaign::SP_XML
            )
        })?;
        resolved.track = Some(oag_2048::campaign::track_vex_entry(track_dir, &track));
    }

    if let Some(class) = event
        .speed_class
        .and_then(oag_2048::campaign::EClass::from_ordinal)
    {
        resolved.class = class.as_str().to_string();
    } else if let Some(class) = mode.fixed_class() {
        resolved.class = class.as_str().to_string();
    }

    // `Some(0)` is Speed Lap's own sentinel, not a zero-lap race - see this
    // function's own doc comment and `Options::laps_override`'s.
    resolved.laps_override = event.laps.filter(|&laps| laps > 0);

    // `m_activeWeaponPads`: which of the circuit's four pad sets the event arms
    // (`docs/gameplay/pickups.md`, "2048's pad sets").
    resolved.active_weapon_pads = Some(terms.active_weapon_pads);
    resolved.speed_pads = Some(terms.speed_pads);

    // Overrides the caller's own team pick, unlike every other field this
    // function leaves alone - see `oag_2048::campaign::craft`'s own doc
    // comment for why: `M_PPLAYERSHIPMODELDATA` is the original forcing a
    // specific craft onto this event, not a default a menu choice should
    // survive.
    let forced_craft = oag_2048::campaign::craft::forced_craft(&doc, instance);
    if let Some(forced) = &forced_craft {
        resolved.team = Some(forced.clone());
    }

    // **Overrides the caller's own `opponent_teams` pool per AI slot**, on
    // the same "authored data wins" footing as `forced_craft` above - see
    // `race::Options::grid_teams`'s own doc comment and
    // `oag_2048::campaign::craft::grid_craft`'s for what fraction of
    // `SP.xml`'s events author this and how fully. A slot this does not
    // resolve keeps `roster::grid`'s own fallback, so an event authoring
    // fewer than all seven still gets the rest filled in rather than left
    // empty.
    (resolved.grid_teams, resolved.shuffle_grid) =
        oag_2048::campaign::craft::authored_grid(&doc, instance);
    resolved.campaign_event = Some(event_name.to_string());

    // `GameModeBase_Apply` copies the event's level to the global `Ship_SetShield` indexes the
    // three shield slots with, whatever the event's kind
    // (`docs/ghidra/functions/vita-2048-eu-v104/craft-laws.md`, "The shield slot").
    resolved.skill_level = Some(oag_tables::mjolnir::campaign::Event::LEVEL);

    let deals_grid = resolved.shuffle_grid;
    let restriction = oag_2048::campaign::craft::restriction(instance);
    let restricted: Vec<&'static str> = ["combat", "agility", "speed", "prototype"]
        .into_iter()
        .zip(restriction)
        .filter_map(|(label, prevented)| prevented.then_some(label))
        .collect();

    Ok((
        resolved,
        EventPlan {
            event_name: event_name.to_string(),
            archives,
            doc,
            event,
            forced_craft,
            restricted,
            deals_grid,
            score_pass: terms.score_pass,
            zone_target: terms.zone_target,
        },
    ))
}

impl EventPlan {
    /// The event's own report lines and weapon set on a loaded race, and its progress record.
    fn apply(
        self,
        setup: &mut SimSetup,
        report: &mut Vec<String>,
        title: &'static oag_title::Title,
    ) -> Campaign2048Progress {
        let Self {
            event_name,
            mut archives,
            doc,
            event,
            forced_craft,
            restricted,
            deals_grid,
            score_pass: _,
            zone_target: _,
        } = self;
        if let Some(forced) = forced_craft {
            report.push(format!("{event_name:?} forces the player craft: {forced}"));
        } else if !restricted.is_empty() {
            report.push(format!(
            "{event_name:?} forbids these craft categories - enforced at the campaign map's own launch gate, not here: {}",
            restricted.join(", ")
        ));
        }

        // **Set on `loaded.setup` rather than threaded through `Options`/`load`**,
        // the way `campaign_2048_event` below already is - a new required
        // `Options` field would have touched every exhaustive call site across
        // this workspace for a feature only this campaign needs (see this
        // module's own doc comment on why `load_event` is a second entry point
        // rather than that). `oag_tables::mjolnir::campaign::WeaponSet::allowed_weapons`
        // only decodes the bits this project has pinned at confidence >= 70 - see
        // `docs/formats/2048-campaign.md`'s "The weapon set gate" section - so an
        // event whose set authors only low-confidence bits races unrestricted,
        // the same "an empty `SimSetup::allowed_weapons` is no override" reading
        // every other race is already in, rather than this project guessing at
        // the bits it could not pin.
        if let Some(weapon_set) = event
            .weapon_set
            .and_then(|reference| oag_2048::campaign::weapon_set_for(&doc, reference))
        {
            let allowed = weapon_set.allowed_weapons();
            if allowed.is_empty() {
                report.push(format!(
                "{event_name:?}'s weapon set {:?} decodes to no weapon this project has pinned at \
                 confidence >= 70; racing unrestricted rather than guessing",
                weapon_set.name
            ));
            } else {
                report.push(format!(
                    "{event_name:?} restricts weapon pads to {:?}'s own set: {}",
                    weapon_set.name,
                    allowed
                        .iter()
                        .map(|weapon| format!("{weapon:?}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            setup.allowed_weapons = allowed;
        }
        // Resolved here, where the parsed `Document` is already in hand, rather
        // than re-opened later at grading time - see `Loaded::campaign_2048_event`'s
        // own doc for why this rides on `Loaded` instead of through `Session` the
        // way Pulse/HD's own `campaign_cell` does.
        // An Elimination event's throttle is a law of 2048's own (`0x81199800`,
        // unread), so its opponents keep this project's driver; see
        // `docs/ghidra/functions/vita-2048-eu-v104/ai-controls.md`.
        let defaults = title
            .race
            .original_driver
            .and_then(|driver| driver.event_ai);
        let ai = if event.kind == oag_tables::mjolnir::campaign::EventKind::Elimination {
            report.push(format!(
                "{event_name:?} is an Elimination event: its opponents keep this project's driver \
             (2048's own Eliminator thrust law is unread)"
            ));
            None
        } else {
            defaults.map(|ai| {
                ai.with_authored(
                    event.skill_scale,
                    event.ai_pad_tracking_skill,
                    event.ai_weapon_avoidance_skill,
                )
            })
        };
        let (objectives, xp_tables, xp_column) =
            oag_2048::campaign::event_progress(&mut archives, &doc, &event);
        let (xp_awards, xp_ranks) = match xp_tables {
            Some((awards, ranks)) => (Some(awards), Some(ranks)),
            None => (None, None),
        };
        Campaign2048Progress {
            deals_grid,
            name: event.name.clone(),
            objectives,
            ai,
            xp_awards,
            xp_ranks,
            xp_column,
        }
    }
}

#[cfg(test)]
mod tests;
