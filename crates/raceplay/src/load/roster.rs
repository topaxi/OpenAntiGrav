//! Which teams the grid may fly, when the caller named none itself.

/// A recording's team the craft source ships no handling file for is the title's default: a file
/// is a stranger's, and a team this disc does not have must not stop it opening. The tick-zero
/// hash then says the race is not the recorded one.
pub(super) fn recorded_team(
    team: String,
    archives: &oag_assets::Archives,
    craft_title: &'static oag_title::Title,
    report: &mut Vec<String>,
) -> String {
    let entry = super::handling::entry_name_in(craft_title.race.handling_dir_for(&team), &team);
    if archives.locate(&entry).is_some() {
        return team;
    }
    let fallback = craft_title.race.team;
    log::warn!(
        "replay: {} ships no team {team:?}; flying {fallback}",
        craft_title.name
    );
    report.push(format!(
        "replay: no team {team:?} on this source; flying {fallback}"
    ));
    fallback.to_string()
}

#[cfg(feature = "view")]
mod model_livery;

/// The team the player races as, resolved to `craft_title`'s own default
/// when the caller named none - the first point the title is known, and
/// craft content, so it follows `craft_title` rather than the track's own
/// title. See `race::Options::team`.
///
/// Here rather than in `load.rs` under the 1,000-line rule in
/// `scripts/check-file-size.py`; a move, with no behaviour change, and this
/// is the file that already answers "which team".
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
#[inline(never)]
pub(super) fn resolve_team(
    asked: Option<&str>,
    craft_title: &'static oag_title::Title,
    report: &mut Vec<String>,
) -> String {
    match asked {
        Some(asked) => asked.to_string(),
        None => {
            report.push(format!(
                "no team named: {}'s own default, {}",
                craft_title.name, craft_title.race.team
            ));
            craft_title.race.team.to_string()
        }
    }
}

/// The grid's pool in a room that takes in another title: the family's own roster, in the one
/// order both titles author, so each machine draws the same field whatever its definition or
/// its menus list.
pub(super) fn family_pool(title: &oag_title::Title) -> Vec<String> {
    title
        .race
        .team_variants
        .map(|variants| variants.teams.iter().map(ToString::to_string).collect())
        .unwrap_or_default()
}

/// One hull, plume and nozzle per grid slot, each off its own team's
/// directory - see [`oag_livery`], which also records what is recovered
/// here (the paths) and what is this project's (which team flies which
/// slot). Slot 0 is the player's.
///
/// The caller's own `opponent_teams` wins when the craft source can fly every
/// team in it (see [`own_instead`]). When it is empty the disc's own plugin
/// definition is read here instead, which is what makes `--race`, a capture and
/// a test field a varied grid rather than eight identical ships.
///
/// **The definition is `title`'s own**, and reaching for Pulse's constant
/// regardless of title is one of the two ways this same grid went uniform on
/// an HD source: HD names its game plugin where the PSP titles number it, so
/// the read missed. See [`oag_title::Title::plugin_definition`]. This is
/// craft content - a two-title race passes `craft_title`'s archives here, not the
/// track's.
///
/// **The other way was `fexml::expand` rather than `fexml::text`**, and it is
/// the trap that page already records for the PS2 in-race HUD: shortening is
/// per *file*, not per platform, and HD's definition is plain `<?xml`.
/// `expand` refuses a file with no `<code>` dictionary, so a perfectly good
/// document came back as `NoDictionary` and the roster was empty again - with
/// the path already fixed. `text` decides from the blob.
///
/// Both failures used to read out as `0 team(s)`, which is why the reason is
/// reported now: an empty roster and an unreadable one are the same grid and
/// very different bugs.
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
#[inline(never)]
pub(super) fn available(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    opponent_teams: &[String],
    report: &mut Vec<String>,
) -> Vec<String> {
    if !opponent_teams.is_empty() {
        return own_instead(archives, title, opponent_teams, report)
            .unwrap_or_else(|| opponent_teams.to_vec());
    }
    let definition = title.plugin_definition;
    let declared = archives
        .read_name(definition)
        .map_err(|error| error.to_string())
        .and_then(|blob| oag_tables::fexml::text(&blob).map_err(|error| error.to_string()))
        .map(|xml| crate::catalogue::teams(&xml));
    let declared = match declared {
        Ok(declared) => {
            report.push(format!(
                "{definition}: {} team(s) for the grid, read here because the caller passed \
                 none",
                declared.len()
            ));
            declared
        }
        Err(error) => {
            report.push(format!(
                "{definition}: {error} - no team declared, so the whole grid wears the \
                 player's hull"
            ));
            Vec::new()
        }
    };
    declared.into_iter().map(|team| team.id).collect()
}

#[cfg(feature = "view")]
/// What a player reads for each slot's craft ([`crate::ViewSetup::row_names`]): the team's
/// own declaration, the source's and its packs', resolved as Team Selection labels it
/// ([`crate::catalogue::Team::label`]). A team nothing declares is its string table key.
pub(super) fn row_names(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    slot_teams: &[String],
    row_teams: &[String],
    strings: &oag_ui::language::StringTable,
) -> Vec<String> {
    let documents = crate::catalogue::documents(archives, &[title.plugin_definition]);
    let mut declared = crate::catalogue::all_teams(&documents);
    let key_by_name = title.pack_string_table.is_some();
    for team in &mut declared {
        team.key_by_name = key_by_name;
    }
    slot_teams
        .iter()
        .zip(row_teams)
        .map(|(slot, key)| row_name(&declared, title, (slot, key), strings))
        .collect()
}

#[cfg(feature = "view")]
/// One slot of [`row_names`]: `slot` is the team the slot flies, `key` its string table key.
fn row_name(
    declared: &[crate::catalogue::Team],
    title: &oag_title::Title,
    (slot, key): (&str, &str),
    strings: &oag_ui::language::StringTable,
) -> String {
    let base = title.race.base_team(slot).unwrap_or(slot);
    declared
        .iter()
        .find(|team| team.id.eq_ignore_ascii_case(slot))
        .or_else(|| {
            declared
                .iter()
                .find(|team| team.id.eq_ignore_ascii_case(base))
        })
        .map_or_else(
            || strings.get_or_id(key).to_string(),
            |team| team.label(strings).to_string(),
        )
}

/// The craft source's own roster, for a caller's list that names a team the
/// source cannot fly: a two-title race keeps the booted title's list, and each
/// such slot would wear the player's hull. `None` keeps the caller's list.
fn own_instead(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    asked: &[String],
    report: &mut Vec<String>,
) -> Option<Vec<String>> {
    let documents = crate::catalogue::documents(archives, &[title.plugin_definition]);
    let own: Vec<String> = crate::catalogue::raceable_teams(
        archives,
        title.race,
        crate::catalogue::all_teams(&documents),
    )
    .into_iter()
    .map(|team| team.id)
    .collect();
    let foreign: Vec<&str> = asked
        .iter()
        .filter(|team| !own.contains(team))
        .map(String::as_str)
        .collect();
    if foreign.is_empty() || own.is_empty() {
        return None;
    }
    report.push(format!(
        "grid: the caller's roster names {}, which {} cannot fly, so the grid is drawn from its \
         own {} team(s)",
        foreign.join(", "),
        title.name,
        own.len()
    ));
    Some(own)
}

#[cfg(feature = "view")]
/// Wipeout HD's red-trail flag per grid slot, from each slot's own ship
/// directory.
///
/// The runtime sets it by the model-variant name
/// (`concept1`/`nitro`/`detonator`/`chrome_c1`), and on the disc those
/// variants live in `*_c1`, `*_n1` and `detonator` directories. See
/// `Loaded::hd_trail_red`. Case-blind: `--team ASSEGAI_C1` names the same
/// directory as `assegai_c1`, and read as classic it lit the Fury hull blue.
///
/// Here rather than in `load.rs` under the 1,000-line rule in
/// `scripts/check-file-size.py`; a move, with no behaviour change, and this is
/// the file that already answers "which team flies which slot".
pub(super) fn hd_trail_red(slot_teams: &[String]) -> [f32; oag_gameplay::MAX_SHIPS] {
    std::array::from_fn(|slot| {
        let fury = slot_teams.get(slot).is_some_and(|team| {
            let team = team.to_ascii_lowercase();
            team.ends_with("_c1") || team.ends_with("_n1") || team == "detonator"
        });
        if fury { 1.0 } else { 0.0 }
    })
}

/// Overlays [`crate::Options::grid_teams`] onto `slot_teams` - the
/// disc's own authored AI grid, where an event carries one, in place of the
/// roster draw.
///
/// **Per-slot, not all-or-nothing.** `grid_teams[i]` is grid slot `i + 1`
/// (slot `0` stays the player's, always); a `None` entry, or an index past
/// what `grid_teams` carries, leaves that one slot exactly what the draw
/// already gave it. `event_field` is the rival count a campaign event fields
/// ([`crate::spawn::authored_rivals`]), past which no slot is raced; without one
/// the fallback answers for the rest, and the report says which.
fn apply_grid_teams(
    slot_teams: &mut [String],
    grid_teams: &[Option<String>],
    event_field: Option<u8>,
    report: &mut Vec<String>,
) {
    if grid_teams.is_empty() {
        return;
    }
    let ai_slots = oag_gameplay::MAX_SHIPS - 1; // slot 0 is always the player's own.
    let mut overridden = 0usize;
    for (offset, over) in grid_teams.iter().enumerate() {
        let slot = offset + 1;
        let Some(team_id) = over else { continue };
        let Some(dest) = slot_teams.get_mut(slot) else {
            continue;
        };
        *dest = team_id.clone();
        overridden += 1;
    }
    let rest = match event_field {
        Some(rivals) => format!("the event races {rivals} rival(s)"),
        None => format!(
            "{} left on the chosen, not measured, fallback",
            ai_slots - overridden
        ),
    };
    report.push(format!(
        "grid: {overridden} of {ai_slots} AI slot(s) authored by the event's own \
         M_PGRIDSHIPMODELDATA; {rest}"
    ));
}

/// Puts each seated person's team in their own slot and keeps every team on
/// the grid once.
///
/// `picks[i]` is slot `i + 1`'s; slot `0` is the player's and untouched. The
/// grid was drawn for one person (the draw flies every other team before any
/// repeats), so a seated person who took an id the draw gave an opponent would
/// meet themselves: the opponent that held it takes a team a person's pick
/// displaced instead. **A person may take the player's own team, or another
/// person's**, and then two craft wear it - the draw never offered it to an
/// opponent, so there is nobody to move (**chosen, not measured**). No picks is
/// no change at all, and the draw's own report line stands.
pub(super) fn apply_seat_picks(
    slot_teams: &mut [String],
    picks: &[crate::SeatPick],
    report: &mut Vec<String>,
) {
    let humans = (1 + picks.len()).min(slot_teams.len());
    if humans <= 1 {
        return;
    }
    let mut spare: std::collections::VecDeque<String> =
        slot_teams[1..humans].iter().cloned().collect();
    for (offset, pick) in picks.iter().enumerate().take(humans - 1) {
        slot_teams[offset + 1].clone_from(&pick.team);
    }
    let taken: Vec<String> = slot_teams[..humans].to_vec();
    spare.retain(|team| !taken.contains(team));
    for opponent in slot_teams.iter_mut().skip(humans) {
        if taken.contains(opponent)
            && let Some(team) = spare.pop_front()
        {
            *opponent = team;
        }
    }
    report.push(format!(
        "seat picks: slot(s) 1..{humans} fly {} (their own choice); the opponents keep every other team once",
        picks
            .iter()
            .map(|pick| pick.team.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    ));
}

#[cfg(feature = "view")]
/// What the grid's slot list decides for the picture: what each slot draws, and HD's
/// per-slot trail flag.
pub(super) struct Grid {
    /// Wipeout HD's red-trail flag per slot; see [`hd_trail_red`].
    pub hd_trail_red: [f32; oag_gameplay::MAX_SHIPS],
    /// One hull, plume, nozzle and shield per slot.
    pub liveries: Vec<oag_livery::Livery>,
}

#[cfg(feature = "view")]
/// Whether this race draws our own shield: the player's `graphics.own_shield`, on a craft title
/// that offers it (`oag_title::Looks::own_shield`).
pub(super) fn own_shield(options: &crate::Options, craft_title: &oag_title::Title) -> bool {
    options.own_shield && craft_title.looks.own_shield.applies_everywhere()
}

#[cfg(feature = "view")]
/// The shell draw of a title whose own lit shell program is read
/// (`oag_title::Looks::shield_shell_lit`): back faces culled by the material's state word, and
/// the lit program's flag. Only a shell that authors `ShieldColour` and binds the program that
/// was read (`hexagonalshield_rich`, known by its scroll entry: Zone's `zonebattle_shield` is
/// unread), and never our own shield. The cockpit sphere keeps its drawing: its draw is unread.
pub(crate) fn lit_shield_shell(
    shell: Option<&mut oag_mesh::mesh::Model>,
    options: &crate::Options,
    craft_title: &oag_title::Title,
) {
    if own_shield(options, craft_title) || !craft_title.looks.shield_shell_lit.applies_everywhere()
    {
        return;
    }
    if let Some(shell) = shell.filter(|shell| shell.shield_shell && scrolls_hexagons(shell)) {
        shell.honour_cull();
        shell.shield_lit = true;
    }
}

#[cfg(feature = "view")]
/// Whether the model's shell program is the hexagon lattice's, which alone binds the scroll
/// entry on HD (`oag_mesh::mesh::rcs::shield_scroll`).
fn scrolls_hexagons(shell: &oag_mesh::mesh::Model) -> bool {
    oag_mesh_render::mesh_render::encode::carries_any(
        &shell.materials,
        &[oag_mesh_render::mesh_render::encode::Program::ShieldLightning],
    )
}

#[cfg(feature = "view")]
/// The cockpit sphere `oag_livery::cockpit_shield` loaded, under our own shader when this race
/// draws our own shield.
pub(super) fn own_cockpit(
    mut sphere: Option<oag_mesh::mesh::Model>,
    options: &crate::Options,
    craft_title: &oag_title::Title,
) -> Option<oag_mesh::mesh::Model> {
    if own_shield(options, craft_title)
        && let Some(sphere) = &mut sphere
    {
        oag_livery::own_shield::cockpit(sphere);
    }
    sphere
}

#[cfg(feature = "view")]
/// Whether a race on `track` is one of 2048's own events, by the shield's test of the mode
/// (`>= 0x17`). One test raises an Autopilot's Shield, slows the shell's colour and picks the
/// cockpit sphere, so [`oag_title::Title::weapon_shields`] answers for all three
/// (`docs/ghidra/functions/vita-2048-eu-v104/shield.md`).
pub(super) fn own_event(
    options: &crate::Options,
    craft_title: &oag_title::Title,
    track: &str,
) -> bool {
    craft_title
        .weapon_shields(track, options.add_on_campaign.as_deref())
        .raised
}

#[cfg(feature = "view")]
/// The shell tint a craft of `craft_title`, loaded from a disc of `platform`,
/// takes. The craft's source, not the track's: the shell is loaded from the
/// craft's archives (`livery::shield::shell`), so a two-title race with a PSP craft
/// on a PS2 circuit must still tint.
///
/// 2048's own events move the colour at their own rate ([`own_event`]).
pub(crate) fn shield_palette(
    options: &crate::Options,
    craft_title: &oag_title::Title,
    (platform, track): (oag_assets::Platform, &str),
) -> oag_fx::shield::Palette {
    if own_shield(options, craft_title) {
        return oag_fx::shield::OWN_PALETTE;
    }
    let palette =
        crate::weapon_fx::shield::palette_of(craft_title.looks.shield_palette.on(platform));
    if own_event(options, craft_title, track) {
        oag_fx::shield::Palette {
            colour_rate: oag_fx::shield::CONTENT_2048_COLOUR_RATE,
            ..palette
        }
    } else {
        palette
    }
}

#[cfg(feature = "view")]
/// Every slot's [`shield_target`] under the palette this race's craft title takes.
pub(super) fn shield_targets(
    options: &crate::Options,
    craft_title: &oag_title::Title,
    source: (oag_assets::Platform, &str),
    (liveries, cockpit_alpha): (&[oag_livery::Livery], f32),
) -> Vec<Option<[f32; 4]>> {
    let palette = shield_palette(options, craft_title, source);
    liveries
        .iter()
        .map(|l| shield_target(l.shield_colour, cockpit_alpha, &palette))
        .collect()
}

#[cfg(feature = "view")]
/// A slot's settled shield colour, with the alpha Omega's and 2048's
/// constructor settles on: the larger of the shell's and the cockpit sphere's
/// (`Palette::target_alpha_from_cockpit`). The other palettes take the shell's
/// colour as authored.
pub(super) fn shield_target(
    shell: Option<[f32; 4]>,
    cockpit_alpha: f32,
    palette: &oag_fx::shield::Palette,
) -> Option<[f32; 4]> {
    shell.map(|mut colour| {
        if palette.target_alpha_from_cockpit {
            colour[3] = colour[3].max(cockpit_alpha);
        }
        colour
    })
}

/// The team each grid slot flies, slot 0 the player's: the title's roster draw
/// off the race seed, then the event's authored grid, the seat picks and the
/// title's variant family, in that order. What the simulation reads of the
/// grid (each slot's handling follows its team); [`grid`] paints it.
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
#[inline(never)]
pub(super) fn teams(
    craft_title: &'static oag_title::Title,
    options: &crate::Options,
    team: &str,
    available: &[String],
    report: &mut Vec<String>,
) -> Vec<String> {
    let seed = options.roster_seed();
    let pool = super::family::pool(craft_title.race, team, available, report);
    let mut grid_teams = options.grid_teams.clone();
    if options.shuffle_grid {
        oag_race::roster::shuffle_grid(&mut grid_teams, options.seed.unwrap_or(crate::SEED));
        report.push("grid: the event deals its authored craft into a new order".to_string());
    }
    let mut slot_teams = pool.draw(team, &grid_teams, oag_gameplay::MAX_SHIPS, seed);
    apply_grid_teams(
        &mut slot_teams,
        &grid_teams,
        crate::spawn::authored_rivals(options),
        report,
    );
    apply_seat_picks(&mut slot_teams, &options.seat_picks, report);
    super::family::follow_player(
        craft_title.race,
        &mut slot_teams,
        options.seat_picks.len(),
        report,
    );
    if options.ai_prototypes
        && matches!(
            options.mode,
            oag_race::Mode::SingleRace | oag_race::Mode::Eliminator
        )
    {
        super::family::field_prototype(
            craft_title.race,
            &mut slot_teams,
            &grid_teams,
            options.seat_picks.len(),
            seed,
            report,
        );
    }
    if options.mode == oag_race::Mode::ZoneBattle
        && let Some(zone_battle) = craft_title.race.zone_battle
    {
        super::family::fly_variant(
            craft_title.race,
            &mut slot_teams,
            zone_battle.hull_variant,
            report,
        );
    }
    slot_teams
}

/// What the player's craft is painted with, read before the grid's teams are drawn: the
/// first half of [`grid`], which a race reads in this order.
#[cfg(feature = "view")]
pub(super) struct Looks {
    skin: Option<String>,
    zone_liveries: Vec<(String, String)>,
    player_livery: Option<(String, String)>,
    forced_skins: Vec<(String, String)>,
}

/// `skin`, or nothing when it is the player's own picture and the race is a network one: nobody
/// else has the file.
#[cfg(feature = "view")]
fn offline_skin<'a>(options: &crate::Options, skin: Option<&'a str>) -> Option<&'a str> {
    skin.filter(|id| !(options.network && oag_title::player_skin::is_player_skin(id)))
}

/// The player's skin, the Zone liveries, the player's livery folder and the skins a mode
/// forces, with their report lines.
#[cfg(feature = "view")]
pub(super) fn looks(
    archives: &mut oag_assets::Archives,
    craft_title: &'static oag_title::Title,
    options: &crate::Options,
    (team, circuit_hull): (&str, Option<&'static str>),
    report: &mut Vec<String>,
) -> Looks {
    let skin = super::skin::resolve(
        archives,
        craft_title,
        team,
        offline_skin(options, options.skin.as_deref()),
        (options.mode, circuit_hull),
        report,
    );
    let zone_liveries = super::zone_livery::resolve(archives, craft_title, options.mode, report);
    let player_livery = model_livery::resolve(
        archives,
        craft_title,
        team,
        options.livery.as_deref(),
        options.mode,
        report,
    );
    let forced_skins = super::looks::mode_skins(archives, craft_title, options.mode, report);
    Looks {
        skin,
        zone_liveries,
        player_livery,
        forced_skins,
    }
}

/// [`model_livery::resolve`]'s `(own, worn)` pair as the hull build reads it.
#[cfg(feature = "view")]
fn folder((own, worn): &(String, String)) -> oag_livery::LiveryFolder<'_> {
    oag_livery::LiveryFolder {
        own,
        worn,
        fall_back: false,
    }
}

/// Fills the grid: a [`oag_livery`] per slot of `slot_teams` off `archives`,
/// painted by [`looks`].
///
/// Here rather than in `load.rs` under the 1,000-line rule in
/// `scripts/check-file-size.py`, and this is the file that already answers
/// "which team flies which slot" - `available` above is its own first half. A
/// move with no behaviour change, taken when the player's paint job joined the
/// player's hull override as a second per-slot-0 pick.
///
/// **Two things here are the player's alone**, and both land on slot 0 because
/// nothing offers an opponent a choice of their own: `hull_variant`, which
/// swaps the model file ([`oag_title::race::HullVariant`]), and
/// [`crate::Options::skin`], which repaints the model this slot just
/// built. The second is resolved here against what the source's own definition
/// declares for the team - see [`oag_livery::ship_skin`], and note that
/// **which** skin a race flies is this project's choice rather than the
/// original's.
///
/// # Errors
///
/// Propagates [`oag_livery::load`]: only the player's own hull failing to
/// read or build, which is not a race.
#[cfg(feature = "view")]
pub(super) fn grid(
    archives: &mut oag_assets::Archives,
    craft_title: &'static oag_title::Title,
    options: &crate::Options,
    looks: Looks,
    slot_teams: &[String],
    (hull_variant, circuit_hull, store): (
        Option<&str>,
        Option<&'static str>,
        oag_display::scene_store::SceneStore,
    ),
    report: &mut Vec<String>,
) -> anyhow::Result<Grid> {
    let Looks {
        skin,
        zone_liveries,
        player_livery,
        forced_skins,
    } = looks;
    let seed = options.roster_seed();
    let seat_skins: Vec<Option<String>> = options
        .seat_picks
        .iter()
        .map(|pick| {
            super::skin::resolve(
                archives,
                craft_title,
                &pick.team,
                offline_skin(options, pick.skin.as_deref()),
                (options.mode, circuit_hull),
                report,
            )
        })
        .collect();
    // Off the slot's team and not the pick's: a mode or the variant family may have moved it.
    let seat_liveries: Vec<Option<(String, String)>> = options
        .seat_picks
        .iter()
        .zip(slot_teams.iter().skip(1))
        .map(|(pick, team)| {
            model_livery::resolve(
                archives,
                craft_title,
                team,
                pick.livery.as_deref(),
                options.mode,
                report,
            )
        })
        .collect();
    let seat_paints: Vec<oag_livery::Paint<'_>> = options
        .seat_picks
        .iter()
        .zip(&seat_skins)
        .enumerate()
        .map(|(seat, (pick, skin))| oag_livery::Paint {
            hull_variant: pick.hull_variant.as_deref(),
            skin: skin.as_deref(),
            livery: seat_liveries.get(seat).and_then(Option::as_ref).map(folder),
        })
        .collect();
    let field = super::opponent_paint::field(
        archives,
        craft_title,
        options,
        slot_teams,
        (hull_variant, circuit_hull),
        report,
    );
    let mut worn: Vec<Option<super::looks::Worn<'_>>> = field
        .iter()
        .map(|chosen| chosen.as_ref().map(super::opponent_paint::Chosen::worn))
        .collect();
    // Read before the mode's own paints fill the slots: a drawn field may give an opponent the
    // craft of a seated person who wears the same, any other field may not.
    let painted_field = !worn.is_empty();
    if super::looks::mode_forces_skin(craft_title.race, options.mode) {
        let picked = |slot: usize| match slot {
            0 => skin.as_deref(),
            _ => seat_paints.get(slot - 1).and_then(|paint| paint.skin),
        };
        worn = super::looks::force(slot_teams, worn, picked, &forced_skins);
    }
    let slot_paints: Vec<Option<oag_livery::Paint<'_>>> = worn
        .iter()
        .map(|worn| {
            worn.map(|worn| oag_livery::Paint {
                hull_variant: worn.hull_variant,
                skin: worn.skin,
                livery: None,
            })
        })
        .collect();
    let hull_variant = super::looks::variant(craft_title, 0, options, hull_variant);
    let mut liveries = oag_livery::load(
        archives,
        slot_teams,
        &oag_livery::LoadContext {
            store,
            race: craft_title.race,
            mode: options.mode,
            flare: craft_title.flare,
            hull_overlay: oag_fx::hull_overlay::DRAWN
                && craft_title.looks.hull_overlay.applies_everywhere(),
            leach_overlay: craft_title
                .effect_on(oag_title::Trigger::LeachbeamEnergy)
                .is_some(),
            hull_shine: oag_render::shine::DRAWN
                && options.hull_shine
                && craft_title
                    .looks
                    .hull_shine
                    .applies(archives.layout.platform),
            hull_wreck: options.hull_wreck
                && craft_title
                    .looks
                    .hull_wreck
                    .applies(archives.layout.platform),
            absorb_shell: craft_title.looks.absorb_shell.applies_everywhere(),
            own_shield: own_shield(options, craft_title),
            zone_liveries: &zone_liveries,
            slot_paints: &slot_paints,
            painted_field,
            circuit_hull,
            player_livery: player_livery.as_ref().map(folder),
        },
        hull_variant,
        skin.as_deref(),
        &seat_paints,
        report,
    )?;
    for livery in &mut liveries {
        lit_shield_shell(livery.shield.as_mut(), options, craft_title);
    }
    // A Zone craft is never a wreck: its end is the death shell and the debris, drawn for the
    // player's craft (`zone-destroy.md`, rows Z7 to Z11). Loaded where the wreck would be.
    if options.hull_wreck
        && let Some(end) = craft_title.destroyed.value.zone_end
        && let Some(player) = liveries.first_mut()
        && let Some(team) = slot_teams.first()
    {
        player.zone_end = oag_livery::zone_end::load(
            archives,
            craft_title.race.ships_for(team),
            options.mode,
            store,
            end,
            report,
        )
        .map(std::sync::Arc::new);
    }
    // An ordinary craft breaks into pieces at the end of its blast (`ship-destroy.md`, "The
    // debris throw"): race-wide models, carried by the player's slot like the Zone end's. Zone and
    // Detonator throw their own.
    if options.hull_wreck
        && !matches!(
            options.mode,
            oag_race::Mode::Zone | oag_race::Mode::Detonator
        )
        && let Some(spec) = craft_title.destroyed.value.ship_debris
        && let Some(player) = liveries.first_mut()
        && let Some(team) = slot_teams.first()
    {
        player.ship_debris = oag_livery::ship_debris::load(
            archives,
            craft_title.race.ships_for(team),
            store,
            spec,
            report,
        )
        .map(std::sync::Arc::new);
    }
    if craft_title
        .effect_on(oag_title::Trigger::WreckNode)
        .is_none()
        && craft_title
            .effect_on(oag_title::Trigger::WreckExplosion)
            .is_none()
    {
        report.push(format!(
            "{}: no wreck effect is read for this title (no node blast, death sparks or big blast) \
             - a wrecked craft draws none",
            craft_title.name
        ));
    }
    report.push(format!(
        "grid liveries: {} - drawn off the roster seed {seed:#x}; the original seeds its draw from \
         the wall clock",
        slot_teams.join(", ")
    ));
    Ok(Grid {
        hd_trail_red: hd_trail_red(slot_teams),
        liveries,
    })
}

#[cfg(test)]
mod tests {
    /// A pack craft the string table has no entry for is read by its declared name, not by
    /// the directory it lives in.
    #[cfg(feature = "view")]
    #[test]
    fn a_craft_the_strings_do_not_know_is_named_as_its_declaration_names_it() {
        let declared = crate::catalogue::teams(
            r#"<Definition><PI_Team name="Van Uber"><Values location="Data\Ships\VanUber"/></PI_Team></Definition>"#,
        );
        let strings = oag_ui::language::StringTable::default();
        let named =
            |slot: &str| super::row_name(&declared, oag_pulse::TITLE, (slot, slot), &strings);
        assert_eq!(named("VanUber"), "Van Uber");
        assert_eq!(named("Nobody"), "Nobody");
    }

    #[cfg(feature = "view")]
    #[test]
    fn omega_target_alpha_is_the_larger_of_shell_and_cockpit() {
        use super::shield_target;
        use oag_fx::shield::{HD_PALETTE, OMEGA_PALETTE};
        let magnetic = Some([0.0, 4.59, 4.59, 0.0]);
        assert_eq!(
            shield_target(magnetic, 1.0, &OMEGA_PALETTE),
            Some([0.0, 4.59, 4.59, 1.0])
        );
        assert_eq!(shield_target(magnetic, 0.0, &OMEGA_PALETTE), magnetic);
        assert_eq!(shield_target(magnetic, 1.0, &HD_PALETTE), magnetic);
        assert_eq!(shield_target(None, 1.0, &OMEGA_PALETTE), None);
    }

    use super::{apply_grid_teams, apply_seat_picks};
    use crate::SeatPick;

    fn pick(team: &str) -> SeatPick {
        SeatPick {
            team: team.to_string(),
            hull_variant: None,
            skin: None,
            livery: None,
        }
    }

    /// A Fury directory is Fury in any case: the CLI's `ASSEGAI_C1` once lit
    /// the Fury hull with the classic engine light.
    #[cfg(feature = "view")]
    #[test]
    fn the_fury_flag_ignores_case() {
        let red = super::hd_trail_red(&slots(&["ASSEGAI_C1", "harimau", "Qirex_N1", "DETONATOR"]));
        assert_eq!(red[..4], [1.0, 0.0, 1.0, 1.0]);
    }

    /// The draw gave slot 3 the team a person then took: slot 3 takes the team
    /// that person's slot held, so every team is still flown once.
    #[test]
    fn a_seat_pick_moves_the_opponent_that_held_it() {
        let mut slot_teams = slots(&["p0", "a", "b", "c", "d"]);
        let mut report = Vec::new();
        apply_seat_picks(&mut slot_teams, &[pick("c")], &mut report);
        assert_eq!(slot_teams, slots(&["p0", "c", "b", "a", "d"]));
        assert!(report[0].contains("slot(s) 1..2 fly c"), "{}", report[0]);
    }

    /// A pick nobody held (a team the draw left off the grid) just lands.
    #[test]
    fn a_seat_pick_the_grid_never_held_just_lands() {
        let mut slot_teams = slots(&["p0", "a", "b", "c"]);
        apply_seat_picks(&mut slot_teams, &[pick("z")], &mut Vec::new());
        assert_eq!(slot_teams, slots(&["p0", "z", "b", "c"]));
    }

    /// Two people may take the same team, and may take the player's.
    #[test]
    fn people_may_share_a_team_and_the_opponents_do_not_double_up() {
        let mut slot_teams = slots(&["p0", "a", "b", "c", "d"]);
        apply_seat_picks(&mut slot_teams, &[pick("p0"), pick("c")], &mut Vec::new());
        assert_eq!(slot_teams, slots(&["p0", "p0", "c", "a", "d"]));
        let mut both = slots(&["p0", "a", "b", "c"]);
        apply_seat_picks(&mut both, &[pick("c"), pick("c")], &mut Vec::new());
        assert_eq!(both[..3], slots(&["p0", "c", "c"])[..], "{both:?}");
        assert!(!both[3..].contains(&"c".to_string()), "{both:?}");
    }

    /// One person is an ordinary race: no change, no report line.
    #[test]
    fn no_seat_picks_changes_nothing() {
        let mut slot_teams = slots(&["p0", "a", "b"]);
        let mut report = Vec::new();
        apply_seat_picks(&mut slot_teams, &[], &mut report);
        assert_eq!(slot_teams, slots(&["p0", "a", "b"]));
        assert!(report.is_empty());
    }

    fn slots(teams: &[&str]) -> Vec<String> {
        teams.iter().map(|t| (*t).to_string()).collect()
    }

    #[test]
    fn empty_grid_teams_changes_nothing() {
        let mut slot_teams = slots(&["a", "b", "c"]);
        let mut report = Vec::new();
        apply_grid_teams(&mut slot_teams, &[], None, &mut report);
        assert_eq!(slot_teams, slots(&["a", "b", "c"]));
        assert!(report.is_empty(), "no line when there is nothing to say");
    }

    /// The full-grid case: every AI slot (index 0 of `grid_teams` is grid
    /// slot 1 - slot 0 is always the player) gets overwritten, in order.
    #[test]
    fn every_authored_slot_overrides_its_own_ai_slot() {
        let mut slot_teams = slots(&["player", "x", "x", "x", "x", "x", "x", "x"]);
        let grid_teams = vec![
            Some("Feisar2048\\1".to_string()),
            Some("Qirex2048\\2".to_string()),
            Some("Feisar2048\\1".to_string()),
            Some("Qirex2048\\2".to_string()),
            Some("Feisar2048\\1".to_string()),
            Some("Qirex2048\\2".to_string()),
            Some("Feisar2048\\1".to_string()),
        ];
        let mut report = Vec::new();
        apply_grid_teams(&mut slot_teams, &grid_teams, None, &mut report);
        assert_eq!(
            slot_teams,
            slots(&[
                "player",
                "Feisar2048\\1",
                "Qirex2048\\2",
                "Feisar2048\\1",
                "Qirex2048\\2",
                "Feisar2048\\1",
                "Qirex2048\\2",
                "Feisar2048\\1",
            ])
        );
        assert!(report[0].contains("7 of 7"));
    }

    /// A `None` slot, and a slot the caller's `grid_teams` does not reach at
    /// all, both keep whatever `teams_for_slots` already placed there -
    /// never overwritten with anything invented.
    #[test]
    fn unresolved_and_unauthored_slots_keep_the_fallback() {
        let mut slot_teams = slots(&["player", "fallback-1", "fallback-2", "fallback-3"]);
        let grid_teams = vec![None, Some("Qirex2048\\2".to_string())];
        let mut report = Vec::new();
        apply_grid_teams(&mut slot_teams, &grid_teams, None, &mut report);
        assert_eq!(
            slot_teams,
            slots(&["player", "fallback-1", "Qirex2048\\2", "fallback-3"]),
            "slot 1 stayed on the fallback (None), slot 2 was overridden, \
             slot 3 was never named by grid_teams at all"
        );
        assert!(report[0].contains("1 of 7"), "{}", report[0]);
    }
}
