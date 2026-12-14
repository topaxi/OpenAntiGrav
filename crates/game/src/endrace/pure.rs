//! Wipeout Pure's race-ending pages, read off an open source - the
//! `oag_title::EndRaceDialect::Pure` half of [`super`]. The model and the drawing are
//! [`oag_ui_screens::endrace::pure`]; this reads the disc.

use anyhow::{Context, Result};
use oag_ui::language::StringTable;
use oag_ui_screens::endrace::Layout;
use oag_ui_screens::endrace::pure::reveal;
use oag_ui_screens::endrace::pure::{BOX_AREA, Page};
use oag_ui_screens::picker::FaceScales;

use super::Trophy;

/// What [`load`] reads: the box every page sits in, each page's layout, and the trophies.
#[derive(Debug)]
pub struct PureScreens {
    pub box_area: Layout,
    pub pages: Vec<(Page, Layout)>,
    /// The three trophies' meshes, from `Race End Results`'s `TrophyPanel`; each page places
    /// them by its own `Mode3D` ([`Self::layout`]).
    pub trophies: Vec<Trophy>,
}

impl PureScreens {
    /// The layout of `page`.
    ///
    /// # Panics
    ///
    /// Never for a value [`load`] returned: it reads every page or fails.
    #[must_use]
    pub fn layout(&self, page: Page) -> &Layout {
        self.pages
            .iter()
            .find(|(candidate, _)| *candidate == page)
            .map(|(_, layout)| layout)
            .expect("load reads every page")
    }
}

/// Reads `entry` (the title's [`oag_title::FrontEnd::endrace_entry`]) off `archives`.
/// `fallback_globals` is the front end's own `Skin.xml` colour table.
///
/// # Errors
///
/// A missing or unreadable file, or one without `EndRace BoxArea` or any page.
pub fn load(
    archives: &mut oag_assets::Archives,
    entry: &str,
    strings: &StringTable,
    faces: FaceScales,
    grid: [f32; 2],
    fallback_globals: &[(&str, &str)],
) -> Result<PureScreens> {
    let blob = archives
        .read_name(entry)
        .with_context(|| format!("reading {entry}"))?;
    let xml = oag_tables::fexml::text(&blob).context("expanding the Pure EndRace screens")?;
    let screens = oag_ui::screen::Screens::from_xml_with_fallback_globals(&xml, fallback_globals);
    let box_area = Layout::read(&screens, BOX_AREA, strings, faces, grid)
        .with_context(|| format!("{BOX_AREA} is not on this screen"))?;
    let mut pages = Vec::new();
    for page in Page::ALL {
        let layout = Layout::read(&screens, page.screen(), strings, faces, grid)
            .with_context(|| format!("{} is not on this screen", page.screen()))?;
        pages.push((page, layout));
    }
    let results = &pages[0].1;
    let trophies = super::load_trophies(archives, results);
    Ok(PureScreens {
        box_area,
        pages,
        trophies,
    })
}

/// `Show Unlocks Root`, the screen a race is left through, off the front end's own `Skin.xml`
/// (`root`, the title's [`oag_title::FrontEnd::root`]).
///
/// # Errors
///
/// A missing or unreadable file, or one without the screen.
pub fn load_reveal(
    archives: &mut oag_assets::Archives,
    root: &str,
    strings: &StringTable,
    faces: FaceScales,
    grid: [f32; 2],
    fallback_globals: &[(&str, &str)],
) -> Result<Layout> {
    let blob = archives
        .read_name(root)
        .with_context(|| format!("reading {root}"))?;
    let xml = oag_tables::fexml::text(&blob).context("expanding the front end's screens")?;
    reveal_layout(&xml, strings, faces, grid, fallback_globals)
}

/// [`load_reveal`] over the root file already read and expanded.
///
/// # Errors
///
/// A file without the screen.
pub fn reveal_layout(
    xml: &str,
    strings: &StringTable,
    faces: FaceScales,
    grid: [f32; 2],
    fallback_globals: &[(&str, &str)],
) -> Result<Layout> {
    let screens = oag_ui::screen::Screens::from_xml_with_fallback_globals(xml, fallback_globals);
    Layout::read(&screens, reveal::SCREEN, strings, faces, grid)
        .with_context(|| format!("{} is not on this screen", reveal::SCREEN))
}

/// What a finished race hands [`model`].
#[derive(Debug)]
pub struct Facts<'a> {
    /// The race's board, `None` before it is captured.
    pub board: Option<&'a oag_raceplay::scoreboard::Board>,
    /// The grid's team ids in slot order.
    pub roster: &'a [String],
    /// The source's teams, which name a roster id that its own key does not (a pack's).
    pub teams: &'a [oag_raceplay::catalogue::Team],
    /// The player's lap times, in ticks, first lap first.
    pub laps: &'a [u32],
    /// A Zone run's own numbers.
    pub zone: Option<oag_ui_screens::endrace::ZoneResults>,
    /// The run's Tournament, when this race is one of its legs.
    pub tournament: Option<&'a oag_raceplay::tournament::Progress>,
    /// The medal the race (or, on a Tournament's last leg, the series) earned.
    pub medal: Option<oag_tables::race_campaign::Medal>,
}

/// The string of lap `n`'s label: the disc authors `Lap 1` to `Lap 5` and the table has five rows.
const LAP_ROWS: usize = 5;

fn time(ticks: u64) -> String {
    oag_ui_screens::endrace::draw::format_ticks(oag_race::race_clock_ticks(ticks))
}

/// The pages' words off a finished race, in the disc's own strings (`title`'s team keys).
#[must_use]
pub fn model(
    facts: &Facts<'_>,
    title: &oag_title::Title,
    strings: &StringTable,
) -> oag_ui_screens::endrace::pure::Model {
    use oag_ui_screens::endrace::pure::{Leg, Model, Plan, Row};
    let keys = super::super::results_tables::team_keys(title, facts.roster);
    let team = |slot: u8| {
        keys.get(usize::from(slot))
            .map(|key| {
                let named = facts.teams.iter().find(|team| &team.id == key);
                named.map_or_else(
                    || strings.get_or_id(key).to_string(),
                    |team| team.label(strings).to_string(),
                )
            })
            .unwrap_or_default()
    };
    let player = facts.board.and_then(|board| board.player());
    let plan = Plan {
        zone: facts.zone.is_some(),
        field: facts.board.is_some_and(|board| board.rows.len() > 1) && facts.zone.is_none(),
        tournament: facts.tournament.map(|progress| {
            if progress.is_last_leg() {
                Leg::Last
            } else {
                Leg::HasNext
            }
        }),
    };
    let laps = facts
        .laps
        .iter()
        .take(LAP_ROWS)
        .enumerate()
        .map(|(index, ticks)| Row {
            root: strings.get_or_id(&format!("Lap {}", index + 1)).to_string(),
            value: time(u64::from(*ticks)),
            ..Row::default()
        })
        .collect();
    let total = player.and_then(|row| row.finish_tick).map(|tick| Row {
        root: strings.get_or_id("Total Time").to_string(),
        value: time(tick),
        ..Row::default()
    });
    let zone = facts
        .zone
        .as_ref()
        .map(|zone| {
            [
                ("Total Zones Clear", Some(zone.zones_cleared)),
                ("Total Laps Clear", zone.laps_cleared),
                ("Perfect Laps", zone.perfect_laps),
            ]
            .into_iter()
            .filter_map(|(id, count)| {
                Some(Row {
                    root: strings.get_or_id(id).to_string(),
                    value: count?.to_string(),
                    ..Row::default()
                })
            })
            .collect()
        })
        .unwrap_or_default();
    let field = facts
        .board
        .map(|board| {
            board
                .rows
                .iter()
                .map(|row| Row {
                    root: team(row.slot),
                    value: row
                        .finish_tick
                        .map_or_else(|| strings.get_or_id("DNF").to_string(), time),
                    extra: row
                        .best_lap_ticks
                        .map(|ticks| time(u64::from(ticks)))
                        .unwrap_or_default(),
                    ..Row::default()
                })
                .collect()
        })
        .unwrap_or_default();
    let (race_standing, tournament_standing) = match (facts.board, facts.tournament) {
        (Some(board), Some(progress)) => {
            let leg = board
                .rows
                .iter()
                .map(|row| Row {
                    root: row.place.to_string(),
                    value: team(row.slot),
                    time: row.finish_tick.map(time).unwrap_or_default(),
                    extra: oag_race::tournament::points_for_place(row.place, row.in_the_race())
                        .to_string(),
                })
                .collect();
            let mut slots: Vec<u8> = board.rows.iter().map(|row| row.slot).collect();
            slots.sort_by_key(|&slot| progress.rank(usize::from(slot)));
            let totals = slots
                .into_iter()
                .enumerate()
                .map(|(index, slot)| Row {
                    root: (index + 1).to_string(),
                    value: team(slot),
                    extra: progress.points(usize::from(slot)).to_string(),
                    ..Row::default()
                })
                .collect();
            (leg, totals)
        }
        _ => (Vec::new(), Vec::new()),
    };
    Model {
        plan,
        outcome: Some(match player.and_then(|row| row.finish_tick) {
            Some(_) => "Race Complete",
            None => "Ship Destroyed",
        }),
        laps,
        total,
        zone,
        field,
        race_standing,
        tournament_standing,
        medal: facts.medal,
        progress: facts
            .tournament
            .map(|progress| format!("{}/{}", progress.leg_number(), progress.leg_count())),
    }
}
