//! Wipeout 2048's downloadable campaigns, as the boot hands them to the front
//! end and the session launches them.
//!
//! The HD and Fury packages (`dlc1.psarc`, `dlc2.psarc`) open two campaigns
//! whose cells are Wipeout HD's own `PI_Cell`s: the sixteen
//! `Data\Plugins\grids\grid_NN.xml` the base package and `data2.psarc` ship,
//! `grid_00` to `grid_07` tagged `Campaign="HD"` and `grid_08` to `grid_15`
//! `"Fury"`. A circuit those cells race that a package supplies is why the
//! package is the gate: every circuit the `HD` grids race is in `dlc1.psarc`
//! or the base package, every one the `Fury` grids race is in `dlc2.psarc`
//! (`docs/formats/2048-dlc.md`).
//!
//! **What this reads and what it chooses.** Read off the disc: the cells, their
//! circuits, modes, classes, laps, weapons flags, and where each node sits
//! relative to the others (`oag_2048::campaign::tier`). Chosen, not measured, and
//! each said where it is made: the icon a mode draws, that a cell this build
//! cannot race (HD's Nitro Battle) is drawn closed, and that the
//! campaign flies the HD roster's own default craft until the player picks
//! another HD one.

use oag_raceplay::catalogue::Track;
use oag_tables::race_campaign::{Cell, Difficulty, Grid, Medal, Mode};
use oag_title::NodeMap;
use oag_title::canvas_shape::TierGlyph;
use oag_title::{AddOn, TrackAlias};
use oag_ui::frontend::{CardTarget, CardTargets, EventCard, EventIcon, MapEvent, Tier, TierLook};
use oag_ui::language::{CircuitNames, StringTable};

use super::campaign2048::{card_tabs, class_icon, class_label, class_ordinal, weapons_off};

/// One mounted package's campaign: the package and the grids that carry its
/// `Campaign=` tag, in file order.
#[derive(Debug, Clone)]
pub struct TierGrids {
    pub add_on: &'static oag_title::AddOn,
    pub grids: Vec<Grid>,
}

/// The campaigns of the packages `archives` mounted, each with its grids. A
/// package whose grids will not read is reported and has no campaign.
pub fn read(archives: &mut oag_assets::Archives, report: &mut Vec<String>) -> Vec<TierGrids> {
    let mounted = archives.add_ons.clone();
    mounted
        .into_iter()
        .filter_map(|add_on| {
            match oag_raceplay::campaign::read_grids(archives, add_on.grids, None) {
                Ok(grids) => {
                    let grids: Vec<Grid> = grids
                        .into_iter()
                        .filter(|grid| grid.campaign.as_deref() == Some(add_on.campaign))
                        .collect();
                    report.push(format!(
                        "{}: {} {} grid(s), {} cell(s), opened by {}",
                        add_on.grids,
                        grids.len(),
                        add_on.campaign,
                        grids.iter().map(|grid| grid.cells.len()).sum::<usize>(),
                        add_on.archive
                    ));
                    Some(TierGrids { add_on, grids })
                }
                Err(error) => {
                    report.push(format!(
                        "{}: {error:#} - the {} campaign has no cells",
                        add_on.grids, add_on.campaign
                    ));
                    None
                }
            }
        })
        .collect()
}

/// The map of every mounted package's campaign, read off `archives`: what the
/// front end is given at boot. Empty where no package is mounted.
pub(super) fn load(
    archives: &mut oag_assets::Archives,
    tracks: &[Track],
    names: &CircuitNames,
    aliases: &[TrackAlias],
    strings: &StringTable,
    report: &mut Vec<String>,
) -> Vec<Tier> {
    tiers(&read(archives, report), tracks, names, aliases, strings)
}

/// The cell called `name`, with the campaign and grid it is in.
#[must_use]
pub fn find<'a>(tiers: &'a [TierGrids], name: &str) -> Option<(&'a TierGrids, &'a Grid, &'a Cell)> {
    tiers.iter().find_map(|tier| {
        tier.grids.iter().find_map(|grid| {
            grid.cells
                .iter()
                .find(|cell| cell.name == name)
                .map(|cell| (tier, grid, cell))
        })
    })
}

/// The index in `grid0`, `grid12`: the number the node table is keyed on.
fn grid_index(grid: &Grid) -> Option<usize> {
    grid.name
        .trim_start_matches(|c: char| !c.is_ascii_digit())
        .parse()
        .ok()
}

/// The map of each mounted package's campaign. A cell whose circuit this source
/// does not offer is still a node (the card says which circuit); launching it is
/// refused by name when it is tapped.
#[must_use]
pub fn tiers(
    grids: &[TierGrids],
    tracks: &[Track],
    names: &CircuitNames,
    aliases: &[TrackAlias],
    strings: &StringTable,
) -> Vec<Tier> {
    grids
        .iter()
        .map(|tier| Tier {
            tile: tier.add_on.tile.to_string(),
            labels: tier.add_on.labels.iter().map(|&l| l.to_string()).collect(),
            emblems: Some(tier.add_on.tier_map.emblems),
            events: tier
                .grids
                .iter()
                .flat_map(|grid| {
                    let index = grid_index(grid);
                    grid.cells
                        .iter()
                        .filter_map(move |cell| Some((index?, cell)))
                })
                .filter_map(|(index, cell)| {
                    node(tier.add_on, index, cell, tracks, names, aliases, strings)
                })
                .collect(),
        })
        .collect()
}

fn node(
    add_on: &AddOn,
    grid: usize,
    cell: &Cell,
    tracks: &[Track],
    names: &CircuitNames,
    aliases: &[TrackAlias],
    strings: &StringTable,
) -> Option<MapEvent> {
    let (x, y) = add_on.nodes.node(grid, cell.grid_coords()?)?;
    let flat = NodeMap {
        odd_column_drop: 0,
        ..add_on.nodes
    };
    let (anchor_x, anchor_y) = flat.node(grid, cell.grid_coords()?)?;
    let track = cell
        .track
        .as_deref()
        .and_then(|id| tracks.iter().find(|track| track.id == id));
    let circuit = match (track, cell.track.as_deref()) {
        (Some(track), _) => oag_raceplay::catalogue::label(track, names, strings, tracks),
        (None, Some(id)) => id.to_string(),
        (None, None) => "no circuit".to_string(),
    };
    let kind = icon(&cell.mode);
    let mut detail = format!("{circuit} / {}", cell.mode);
    detail.push_str(&format!(" / {}", cell.class));
    if let Some(laps) = cell.laps.filter(|&laps| laps > 0) {
        detail.push_str(&format!(" / {laps} laps"));
    }
    Some(MapEvent {
        shape: &oag_title::canvas_shape::HEXAGON,
        tier: Some(TierLook {
            glyph: glyph(&cell.mode),
            ring: add_on.tier_map.ring,
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a canvas cell is under 401 across and 120 down"
            )]
            anchor: (anchor_x as u16, anchor_y as u16),
        }),
        name: cell.name.clone(),
        #[expect(
            clippy::cast_precision_loss,
            reason = "a canvas cell is under 401 across and 120 down"
        )]
        x: x as f32,
        #[expect(
            clippy::cast_precision_loss,
            reason = "a canvas cell is under 401 across and 120 down"
        )]
        y: y as f32,
        detail,
        requires: None,
        kind,
        forced_craft: None,
        refused_craft: Vec::new(),
        card: card(
            add_on,
            cell,
            track,
            &card_title(cell, &circuit, aliases, strings),
            kind,
            strings,
        ),
        role: oag_title::MapRole::default(),
        rank_gated: false,
        rank_required: None,
    })
}

/// The name the title's alias table gives circuit `id`: the string table entry of
/// the row's key, else the key itself. `None` where the table has no row, which
/// is every circuit of a title with no table and 2048's own ten: the caller keeps
/// the name its other screens use, because the original's own answer there
/// (`99_Track` or a guess) is not read.
#[must_use]
pub fn alias_title(aliases: &[TrackAlias], id: &str, strings: &StringTable) -> Option<String> {
    let key = oag_title::track_alias::key_for(aliases, id)?;
    Some(
        strings
            .get(key)
            .or_else(|| strings.find_ignoring_case(key))
            .unwrap_or(key)
            .to_string(),
    )
}

/// What a track row and the network screens call `track`: [`alias_title`] with the
/// `FE_REVERSE` word on a reverse, which the alias names no differently from its twin, else
/// [`oag_raceplay::catalogue::label`].
#[must_use]
pub fn list_name(
    aliases: &[TrackAlias],
    track: &Track,
    names: &oag_ui::language::CircuitNames,
    strings: &StringTable,
    every: &[Track],
) -> String {
    let Some(name) = alias_title(aliases, &track.id, strings) else {
        return oag_raceplay::catalogue::label(track, names, strings, every);
    };
    match strings.get("FE_REVERSE").filter(|_| track.reversed) {
        Some(reverse) => format!("{name} {reverse}"),
        None => name,
    }
}

/// The title of a cell's event card: [`alias_title`] of its circuit, else `circuit`.
/// Not [`oag_raceplay::catalogue::label`]: the original draws a reverse's own
/// entry without the `FE_REVERSE` word that label appends
/// (`docs/ghidra/functions/vita-2048-eu-v104/circuit-name-key.md`, "The card's
/// key: the track alias table").
#[must_use]
pub fn card_title(
    cell: &Cell,
    circuit: &str,
    aliases: &[TrackAlias],
    strings: &StringTable,
) -> String {
    cell.track
        .as_deref()
        .and_then(|id| alias_title(aliases, id, strings))
        .unwrap_or_else(|| circuit.to_string())
}

/// The glyph the tier painter gives a cell's mode: its switch on the mode
/// ordinal (`0x810f7d68`). `Head2Head`, `CustomGrid` and `AiRace` take the race
/// glyph; no shipped downloadable grid authors the last two.
fn glyph(mode: &Mode) -> TierGlyph {
    match mode {
        Mode::Race | Mode::Head2Head | Mode::CustomGrid | Mode::AiRace => TierGlyph::SingleRace,
        Mode::Tournament => TierGlyph::Tournament,
        Mode::TimeTrial => TierGlyph::TimeTrial,
        Mode::SpeedLap => TierGlyph::SpeedLap,
        Mode::Zone => TierGlyph::Zone,
        Mode::Elimination => TierGlyph::Elimination,
        Mode::Other(name) if name.eq_ignore_ascii_case("NitroBattle") => TierGlyph::ZoneBattle,
        Mode::Other(_) => TierGlyph::Detonator,
    }
}

/// The icon a cell's mode draws. **Chosen, not measured**: the four icons are
/// 2048's own mode glyphs (`EventIcon`), and HD's Detonator and Nitro Battle
/// have none - a crosshair (Elimination's) and a radar (Zone's) are the nearest.
fn icon(mode: &Mode) -> EventIcon {
    match mode {
        Mode::Race | Mode::Tournament | Mode::Head2Head | Mode::CustomGrid | Mode::AiRace => {
            EventIcon::Race
        }
        Mode::TimeTrial | Mode::SpeedLap => EventIcon::SpeedLap,
        Mode::Zone => EventIcon::Zone,
        Mode::Elimination => EventIcon::Elimination,
        Mode::Other(name) if name.eq_ignore_ascii_case("NitroBattle") => EventIcon::Zone,
        Mode::Other(_) => EventIcon::Elimination,
    }
}

fn card(
    add_on: &AddOn,
    cell: &Cell,
    track: Option<&Track>,
    circuit: &str,
    kind: EventIcon,
    strings: &StringTable,
) -> EventCard {
    let ordinal = class_ordinal(&cell.class);
    let has_class = kind != EventIcon::Zone;
    let kind_id = match (kind, &cell.mode) {
        (EventIcon::Race, _) => "IG_HUD_RACE",
        (EventIcon::SpeedLap, Mode::SpeedLap) => "Speed Lap",
        (EventIcon::SpeedLap, _) => "Time Trial",
        (EventIcon::Zone, _) => "Zone",
        (EventIcon::Elimination, _) => "FE_GAMEMODE_ELIM",
    };
    let laps = cell.laps.filter(|&laps| laps > 0);
    // The circuit's photo is a file of its own per circuit; a circuit driven
    // backwards shows its forward twin's.
    let photo = cell.track.as_deref().map(|id| {
        let forward = id.trim_suffix("_R");
        format!(r"Data\FE\NewImages\trackscreens\{forward}.gtf")
    });
    // The white-on-clear picture the card tints: the plain one carries a faint square behind
    // the glyph (`campaign-event-card.md`, "The grid cell's card").
    let emblem = track.map(|track| format!(r"{}\fe\TrackSelectEmblem_BW.gtf", track.location));
    EventCard {
        // A Tournament cell has no circuit of its own: the original titles it with the word.
        title: match cell.mode {
            Mode::Tournament => strings.get_or_id("Tournament").to_string(),
            _ => circuit.to_string(),
        },
        // The cell's card words nothing under its title (`campaign-event-card.md`, "The
        // grid cell's card").
        kind_label: None,
        description: None,
        target: Some(targets(cell, strings, add_on)),
        mode_body: super::campaign2048::mode_body(strings, kind_id),
        has_objective: false,
        laps,
        class_icon: ordinal.filter(|_| has_class).and_then(class_icon),
        class_label: ordinal
            .filter(|_| has_class)
            .and_then(|o| class_label(strings, o)),
        lap_label: laps.and_then(|laps| {
            let id = if laps == 1 {
                "Callout_Lap"
            } else {
                "Callout_Laps"
            };
            Some(strings.get(id)?.replace("%d", &laps.to_string()))
        }),
        weapons: (!cell.weapons).then(|| weapons_off(strings)).flatten(),
        tabs: card_tabs(strings),
        photo,
        emblem,
        ..EventCard::default()
    }
}

/// The difficulties in the order the profile's index names them.
const RUNGS: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard];

/// The difficulty a downloadable campaign's cells race and read at: the profile's, which is
/// one value for every package, else the package's default
/// (`docs/ghidra/functions/vita-2048-eu-v104/campaign-event-card.md`, "The rung").
#[must_use]
pub fn difficulty(
    add_on: &AddOn,
    records: &oag_records::Store,
    campaign_title: &str,
) -> Difficulty {
    records.campaign_difficulty(campaign_title).map_or(
        add_on.default_difficulty,
        oag_raceplay::campaign::unlock::to_campaign_difficulty,
    )
}

/// `difficulty`'s index in [`RUNGS`].
fn rung_of(difficulty: Difficulty) -> usize {
    RUNGS
        .iter()
        .position(|rung| *rung == difficulty)
        .unwrap_or_default()
}

/// The difficulty at `index`, as the card turns it.
#[must_use]
pub fn difficulty_at(index: usize) -> Difficulty {
    RUNGS[index.min(2)]
}

/// The cell card's target page at every difficulty (`FUN_8104eb54`).
fn targets(cell: &Cell, strings: &StringTable, add_on: &AddOn) -> CardTargets {
    CardTargets {
        rungs: RUNGS.map(|difficulty| target(cell, strings, difficulty)),
        rung: rung_of(add_on.default_difficulty),
    }
}

fn target(cell: &Cell, strings: &StringTable, difficulty: Difficulty) -> CardTarget {
    use oag_ui_screens::campaign::hd;
    let rung = strings.get_or_id(hd::medal::hd_difficulty_id(difficulty));
    let label = hd::medal::hd_target_label(cell, strings, difficulty);
    let targets = cell.targets_for_difficulty(difficulty);
    let (art, badge) = match difficulty {
        Difficulty::Easy => ("easy", "novice"),
        Difficulty::Medium => ("medium", "skilled"),
        Difficulty::Hard => ("hard", "elite"),
    };
    let medal = |name: &str, value: i64| {
        let value = match cell.mode {
            Mode::Zone => format!("{value} {}", strings.get_or_id("IG_HUD_ZONES")),
            _ => hd::hd_target_value(value, cell, strings),
        };
        (
            format!(r"Data\FE\NewImages\callout\HD_{name}_{art}.gtf"),
            value,
        )
    };
    CardTarget {
        mode_icon: format!(
            r"Data\FE\NewImages\callout\{}_HDMode.gtf",
            mode_glyph(&cell.mode)
        ),
        title: format!("{label} ({rung})"),
        badge: format!(r"Data\FE\NewImages\callout\HD_target_{badge}.gtf"),
        medals: [
            medal("gold", targets.gold),
            medal("silver", targets.silver),
            medal("bronze", targets.bronze),
        ],
    }
}

/// The cell panel's glyph for a mode (`FUN_81060f24`'s switch on the cell's mode word).
fn mode_glyph(mode: &Mode) -> &'static str {
    match mode {
        Mode::Race | Mode::Head2Head | Mode::CustomGrid | Mode::AiRace => "Race",
        Mode::Tournament => "Tourn",
        Mode::TimeTrial => "TTrial",
        Mode::SpeedLap => "SpeedLap",
        Mode::Zone => "Zone",
        Mode::Elimination => "Elim",
        Mode::Other(name) if name.eq_ignore_ascii_case("NitroBattle") => "Nitro",
        Mode::Other(_) => "Deton",
    }
}

/// The textures the cards of `tiers` ask for beyond the fixed set.
pub(super) fn card_textures(tiers: &[Tier]) -> Vec<&str> {
    let mut names: Vec<&str> = tiers
        .iter()
        .filter_map(|tier| tier.emblems.as_ref())
        .flatten()
        .copied()
        .collect();
    for card in tiers
        .iter()
        .flat_map(|tier| &tier.events)
        .map(|event| &event.card)
    {
        let weapon_icons = card.weapons.iter().flat_map(|weapons| weapons.icons.iter());
        let target = card.target.iter().flat_map(CardTargets::textures);
        for name in weapon_icons
            .chain(card.photo.iter())
            .chain(card.emblem.iter())
            .map(String::as_str)
            .chain(target)
        {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
}

/// Whether `name`, a cell, is closed: the grid it is in has not earned the
/// points the grid before it asks, or this build cannot race its mode.
///
/// The grid law is the one HD's own campaign screens apply
/// (`CampaignStage::grid_slot_is_unlocked`): a grid is open when it authors no lock,
/// when it has earned any points, or when the grid it names in its
/// `<Unlock Grid>` has earned its `RequiredPoints`. **Inherited, not measured on
/// 2048**: the executable's own gate on these nodes is unread. A cell whose mode
/// this build cannot race is closed whatever the save holds, so the player is not
/// offered a card whose launch would refuse - **chosen, not measured**.
///
/// `unlock_all` (`--unlock-all`, a debug build's `[dev] unlock_everything`)
/// opens the grids and leaves the modes closed.
#[must_use]
pub fn closed(
    tiers: &[TierGrids],
    records: &oag_records::Store,
    title: &str,
    unlock_all: bool,
    name: &str,
) -> bool {
    let Some((tier, grid, cell)) = find(tiers, name) else {
        return false;
    };
    if oag_raceplay::campaign::race_mode_for_cell(cell.mode.clone()).is_none() {
        return true;
    }
    if unlock_all {
        return false;
    }
    let medal_of: &dyn Fn(&str) -> Option<Medal> =
        &oag_raceplay::campaign::unlock::campaign_medal_of(
            records,
            title,
            oag_tables::race_campaign::MedalTiers::standard(),
        );
    let open = !grid.locked
        || grid.points_earned(oag_tables::race_campaign::MedalTiers::standard(), medal_of) > 0
        || grid.unlock_grid.as_deref().is_none_or(|target| {
            oag_tables::race_campaign::grid_points_met(
                &tier.grids,
                oag_tables::race_campaign::MedalTiers::standard(),
                target,
                medal_of,
            )
        });
    !open
}

/// Closes the nodes of `frontend`'s downloadable campaigns that `records` has
/// not opened: [`closed`] over the grids `source` carries. A no-op on a title
/// with no packages, and on a source whose packages are not mounted.
///
/// `grids` are the boot's own ([`super::reveals2048::MapReads`]), so this reads nothing.
pub fn refresh_locks(
    frontend: &mut oag_ui::frontend::Frontend,
    title: &'static oag_title::Title,
    grids: &[TierGrids],
    records: &oag_records::Store,
    campaign_title: &str,
) {
    if title.archives.add_ons.is_empty() {
        return;
    }
    let unlock_all = oag_raceplay::campaign::unlock::unlock_all();
    frontend
        .refresh_campaign_locks(|name| closed(grids, records, campaign_title, unlock_all, name));
    if let Some(tier) = grids.first() {
        frontend.set_cell_rung(rung_of(difficulty(tier.add_on, records, campaign_title)));
    }
}
