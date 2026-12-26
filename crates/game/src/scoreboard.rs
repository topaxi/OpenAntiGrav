//! The table a finished race leaves behind: who came where, on which lap, at
//! what time - and the overlay that draws it over the frozen scene.
//!
//! # This is ours, and the original's own race-end chain is not built
//!
//! The disc ends a race in a *sequence* of screens, and the names are recovered:
//! `"Race End Photo"`, `"Race End Save"`, `"Race End Records"`,
//! `"Race End Proceed"` and `"Race End Alone"` are `.rodata` state names in
//! `docs/ghidra/functions/psp-pulse-usa/main-loop.md`, and `Zone_UpdateResults`
//! (`0x0882f438`) fires `"EndRace_Results"`. **None of them has had its screen,
//! its layout or its transitions read**, so none of them is reproduced here.
//!
//! What this draws instead is the same kind of thing `oag_ui::menu` is: our own
//! presentation, built from state the simulation already holds, standing in for
//! a recovered screen nobody has recovered yet. It is deliberately plain - a
//! list of positions in the built-in grid - rather than a plausible imitation of
//! the original's results screen, because a stand-in that *looks* recovered is
//! how a wrong picture survives review. See the do-not-invent rule in
//! `CLAUDE.md`.
//!
//! What would retire it: reading `Race End Records`' layout out of the front-end
//! XML the way `oag_hud` reads `Arcade_HUD.xml`, and the transitions that
//! reach it out of the state machine.
//!
//! # What is not in a row, and why
//!
//! **A craft nobody flew is named by its team**, in the strings the HUD reads
//! ([`oag_raceplay::ViewSetup::row_names`]), as every title's own tables name one. Two
//! craft of one team read alike, as they do there.
//!
//! **A best lap per craft, and a race time only for finishers.** Every craft
//! times its own laps - `oag_race::Standing` carries `best_lap_ticks` beside the
//! lap count - so the `BEST` column is that craft's own quickest lap, not the
//! player's clock repeated eight times. The `TIME` column is the tick a craft
//! crossed for the last time, and empty for one the race ended under.

use oag_hud::{Precision, format_lap_time};
use oag_raceplay::scoreboard::{Board, Row};
#[cfg(test)]
use oag_raceplay::scoreboard::{Craft, build};
use oag_ui::font::Atlas;
use oag_ui::frontend::{Align, Draw};
use oag_ui::menu;

mod series;
#[cfg(test)]
mod tests;

pub use series::{FINAL_HOLD_TICKS, Series, Standing, standings_list, standings_of};

/// The craft column's anchor, for the standings page's sibling module.
const fn craft_column() -> f32 {
    CRAFT_X
}

/// The heading, drawn once whatever the mode.
const TITLE: &str = "RACE COMPLETE";

/// What leaves the board.
///
/// **Deliberately non-committal about where it lands**, because that depends on
/// the route: leaving a race started from the menus hands the window back to
/// them, and leaving one `--race` started quits, there being no level behind it.
/// The composition root keeps those apart as two separate hints
/// (`ESC_TO_MENU` and `ESC_QUITS`), and a caption that named one of them would
/// be wrong on the other path - which is the path this build's own screenshots
/// are taken from.
const HINT: &str = "X OR ESCAPE LEAVES THE RACE";

/// Where the panel sits in the 480x272 grid: left edge, top edge and width.
const PANEL_X: f32 = 40.0;
const PANEL_Y: f32 = 20.0;
const PANEL_W: f32 = 400.0;
/// Breathing room inside the panel, and between its sections.
const PAD: f32 = 8.0;

/// The five columns' anchors, and how each is aligned about them.
const POS_X: f32 = PANEL_X + PAD + 22.0;
const CRAFT_X: f32 = PANEL_X + PAD + 34.0;
const LAPS_X: f32 = PANEL_X + 190.0;
const BEST_X: f32 = PANEL_X + 300.0;
const TIME_X: f32 = PANEL_X + PANEL_W - PAD;

/// The room a name has: up to the `LAPS` column's widest cell and a gap.
const CRAFT_ROOM: f32 = LAPS_X - CRAFT_X - 40.0;

/// The panel, the ordinary row, the player's row, and the quieter captions.
const PANEL: [f32; 4] = [0.0, 0.0, 0.0, 0.78];
const TEXT: [f32; 4] = [0.92, 0.95, 1.0, 1.0];
const PLAYER: [f32; 4] = [1.0, 0.83, 0.24, 1.0];
const CAPTION: [f32; 4] = [0.62, 0.68, 0.78, 1.0];
/// The outline the two HUD fonts bake into their atlas needs a colour of its
/// own, or a glyph fills as a solid box - see `oag_ui::font::Atlas::luma`.
const BORDER: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// What the craft column's own words are for a medal: the disc-inspired,
/// all-caps convention every other label on this panel already uses (`POS`,
/// `LAPS`, `YOU`). See [`oag_records::Medal`] for the law behind which tier a
/// race earns - nothing here recomputes it, only names it.
fn medal_label(medal: oag_records::Medal) -> &'static str {
    match medal {
        oag_records::Medal::Gold => "GOLD",
        oag_records::Medal::Silver => "SILVER",
        oag_records::Medal::Bronze => "BRONZE",
    }
}

/// The RECORDS page's own `TIME` column, one call per class row - see
/// [`class_table`], the only caller. `show_total` picks
/// [`oag_records::Record::best_total_ticks`] over
/// [`oag_records::Record::best_lap_ticks`] for a mode that finishes; a row with
/// nothing recorded yet, or whose recorded field is the wrong one for this
/// mode (an unfinished Speed Lap/Zone row has no total), draws `-` rather
/// than a formatted zero - the same "no time" convention `draw_list` already
/// uses for a craft that never crossed.
#[must_use]
pub fn record_table_value(record: Option<&oag_records::Record>, show_total: bool) -> String {
    record_time(record, show_total).unwrap_or_else(|| "-".to_string())
}

/// The record's time as text, or `None` where none is set - for a screen that draws its own
/// empty value (the track screen's `-.--.--`, `oag_title::FrontEnd::track_record_empty`).
pub fn record_time(record: Option<&oag_records::Record>, show_total: bool) -> Option<String> {
    let ticks: Option<u64> = if show_total {
        record.and_then(|row| row.best_total_ticks)
    } else {
        record.and_then(|row| row.best_lap_ticks).map(u64::from)
    };
    ticks.map(|ticks| format_lap_time(ticks, Precision::Hundredths))
}

/// The page id [`records_table`] answers for - checked explicitly rather
/// than inferred from which rows are on screen, since the RACE page also
/// carries `race.mode`/`race.track` rows and a value-based search would draw
/// this table there too.
const RECORDS_PAGE_ID: &str = "records";

/// Whether `mode` produces a *finished* time worth showing over a lap one.
///
/// [`oag_records::Record::best_total_ticks`] is only ever set when
/// [`oag_records::Observation::finished`] was true, and that field's own module
/// doc names Speed Lap and Zone as the two modes whose race never finishes at
/// all - `oag_race::Mode::laps_target` is `None` for both, so a total column
/// would be permanently empty there. Every other mode does finish, so its
/// total is the more useful number to show than a fastest single lap.
#[must_use]
pub fn show_total(mode: oag_race::Mode) -> bool {
    !matches!(mode, oag_race::Mode::SpeedLap | oag_race::Mode::Zone)
}

/// The RECORDS page's own per-class table: one `(label, time)` pair per
/// entry in `classes`, given an already-resolved title, `.vex` entry name and
/// mode.
///
/// Moved here, alongside [`show_total`] and [`records_table`], from what used
/// to be the `main` binary's own `records_page` module: that module is
/// reachable only from the binary, and `crate::capture::menu_page` - the
/// `--menu-page records` still - needed the identical resolution to avoid
/// silently disagreeing with the live RECORDS page about which classes
/// exist or which column a mode draws. `crates/game/src/app/records_page.rs`
/// is now a thin wrapper over [`records_table`] that supplies the live
/// session's own `Shell::tracks_for`-based track lookup.
#[must_use]
pub fn class_table(
    title_name: &str,
    entry_name: &str,
    mode: oag_race::Mode,
    classes: &[menu::Choice],
    store: &oag_records::Store,
) -> Vec<(String, String)> {
    let want_total = show_total(mode);
    classes
        .iter()
        .map(|choice| {
            let key =
                oag_records::Key::new(title_name, Some(entry_name), mode.name(), &choice.value);
            let value = record_table_value(store.get(&key), want_total);
            (choice.label.clone(), value)
        })
        .collect()
}

/// The speed classes one title offers, in the shape [`menu::Menu::supply`]
/// wants.
///
/// **The value is lowercase and the label is the disc's own spelling.** The
/// value is what a settings file already holds (`race.class` defaults to
/// `"venom"`) and what `oag_tables::handling::SpeedClass::from_name` parses
/// case-insensitively, so lowercasing keeps every existing settings file
/// working; the label is the `<Class name="...">` the title actually
/// authors, so what a reviewer reads on screen is what the file says.
///
/// A title whose ladder is unread (`speed_classes: None`, Wipeout 2048 today)
/// falls back to `oag_tables::handling::SpeedClass::ALL`, which is this build's own
/// list rather than some other title's measurement.
///
/// **Confined to `oag_title::SpeedClasses::is_offered_on_race_page`, not
/// `selectable()` alone.** A ladder's `union_only` rungs (2048's `SUPERPHANTOM`)
/// are left to a two-title race page; Pure's `VECTOR` is on this row. See
/// `docs/architecture/menus.md`, "SPEED CLASS".
///
/// Moved here from `crate::app::session::menus` - which re-exports it under
/// its own name, so every existing call site there keeps working unchanged -
/// for the same reason [`class_table`] moved: [`records_table`] needs the
/// identical list, and a `--menu-page records` capture has no `Session` to
/// read it off.
#[must_use]
pub fn speed_class_choices(title: &'static oag_title::Title) -> Vec<menu::Choice> {
    class_choices(oag_raceplay::campaign::unlock::speed_class_names(title))
}

/// Speed classes by the disc's names, as a `choice` row holds them.
#[must_use]
pub(crate) fn class_choices(names: Vec<&'static str>) -> Vec<menu::Choice> {
    names
        .into_iter()
        .map(|name| menu::Choice::labelled(name.to_lowercase(), name))
        .collect()
}

/// What a `choice` row named `setting` currently holds, as plain text - the
/// row's *value*, not its display label.
fn held_text(model: &menu::Menu, setting: &str) -> Option<String> {
    model
        .page()
        .entries
        .iter()
        .find(|entry| entry.setting() == Some(setting))
        .and_then(menu::Entry::chosen)
        .and_then(|value| match value {
            menu::Value::Text(text) => Some(text),
            menu::Value::Flag(_) => None,
        })
}

/// Whether the lines drawn under a page's rows take a band: the REPLAYS and RECORDS pages',
/// which Omega's light backdrop would otherwise hide.
#[must_use]
pub fn lines_are_banded(page: &str) -> bool {
    page == RECORDS_PAGE_ID || page == crate::replays::page::PAGE
}

/// A Zone record's rows on the RECORDS page: the disc's `Zone Records` columns, one value each
/// for the circuit (it has no class picker). The English is for a table that lacks the id.
fn zone_table(
    title_name: &str,
    entry_name: &str,
    store: &oag_records::Store,
    strings: &oag_ui::language::StringTable,
) -> Vec<(String, String)> {
    let best = store.zone_best(title_name, Some(entry_name));
    [
        ("IG_HUD_ZONES", "ZONES", best.zones),
        ("PRO_STATS_PZONE", "PERFECT ZONES", best.perfect_zones),
        ("IG_HUD_SCORE", "SCORE", best.score),
    ]
    .into_iter()
    .map(|(id, english, value)| {
        let value = if value == 0 {
            "-".to_string()
        } else {
            value.to_string()
        };
        (strings.get(id).unwrap_or(english).to_string(), value)
    })
    .collect()
}

/// The track screen's Zone rows: the best zone and score, `--` before one is set
/// (`TrackSelection_SetIntRow`, `docs/ghidra/functions/psp-pulse-usa/race-box-screens.md`).
#[must_use]
pub fn zone_panel_rows(
    title_name: &str,
    entry_name: &str,
    store: &oag_records::Store,
) -> [String; 2] {
    let best = store.zone_best(title_name, Some(entry_name));
    [best.zones, best.score].map(|value| {
        if value == 0 {
            "--".to_string()
        } else {
            value.to_string()
        }
    })
}

/// The RECORDS page's own live per-class table, resolved off `model`'s
/// current MODE/TRACK rows - `None` off any page but RECORDS, or while
/// `track_entry` cannot resolve the held track at all.
///
/// `track_entry` is the one place a live session and a `--menu-page` capture
/// differ, and the only reason this takes a closure rather than a track list
/// directly: the live session asks `Shell::tracks_for(mode)`, which carries a
/// distinct Zone list, where a capture has only the ordinary list its own
/// boot survey read. A capture whose seeded `race.mode` is `zone` therefore
/// resolves no track and this returns `None` - drawing nothing rather than a
/// table looked up against the wrong list, per `CLAUDE.md`'s
/// do-not-invent rule: an absent table is an honest gap, a table built from
/// the wrong track would not be.
#[must_use]
pub fn records_table(
    model: &menu::Menu,
    title: &'static oag_title::Title,
    store: &oag_records::Store,
    strings: &oag_ui::language::StringTable,
    track_entry: impl Fn(oag_race::Mode, &str) -> Option<String>,
) -> Option<Vec<(String, String)>> {
    if model.page().id != RECORDS_PAGE_ID {
        return None;
    }
    let mode = oag_race::Mode::from_name(&held_text(model, "race.mode")?)?;
    let track_id = held_text(model, "race.track")?;
    let entry_name = track_entry(mode, &track_id)?;
    if oag_records::is_zone_row(mode.name()) {
        return Some(zone_table(title.name, &entry_name, store, strings));
    }
    let mut classes = speed_class_choices(title);
    crate::class_names::relabel(&mut classes, title, Some(&entry_name), strings);
    Some(class_table(title.name, &entry_name, mode, &classes, store))
}

/// How many extra footer lines [`draw_list`] owes [`PersonalBest`] - zero,
/// one or two, depending on which of its two rows have anything to show.
/// Read before the panel height is fixed, so a race with no stored lap yet
/// and no medal in play draws exactly the panel [`crate::scoreboard`] always
/// drew, with nothing tacked on underneath it - see the do-not-invent rule in
/// `CLAUDE.md`: an absent personal best is a shorter panel, never a blank or
/// placeholder line.
///
/// [`PersonalBest`]: oag_records::PersonalBest
fn personal_best_lines(personal_best: Option<&oag_records::PersonalBest>) -> usize {
    let Some(pb) = personal_best else {
        return 0;
    };
    usize::from(pb.best_lap_ticks.is_some()) + usize::from(pb.best_medal.is_some())
}

/// Builds the draw list for a board, in the 480x272 grid every other overlay
/// here draws in.
///
/// `line_height` is the font's own, so the table spaces itself to whatever face
/// the source supplied - the disc's `HUDSmall` where there is one, the built-in
/// 5x7 set where there is not.
///
/// `personal_best` is `Session::frame`'s finish-transition arm's own
/// [`oag_records::PersonalBest::compare`], read once at the same capture site
/// that persists a race's `Observation` into `oag_records::Store` - never
/// recomputed here. `None` on every path that has no `oag_records::Store` to
/// compare against at all, which draws the panel exactly as it did before
/// this existed.
#[must_use]
pub fn draw_list(
    board: &Board,
    line_height: f32,
    personal_best: Option<&oag_records::PersonalBest>,
) -> Vec<Draw> {
    draw_table(board, line_height, personal_best, &ZoneHeads::default())
}

/// The heads of a Zone Battle's two columns: the title's own words for HD's `IG_HUD_ZONE`
/// and `ER_PERFECT`, as HD's table has them.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ZoneHeads([String; 2]);

impl Default for ZoneHeads {
    fn default() -> Self {
        Self(["ZONE".to_string(), "PERFECT".to_string()])
    }
}

impl ZoneHeads {
    fn read(strings: &oag_ui::language::StringTable) -> Self {
        let [zone, perfect] = Self::default().0;
        let word = |id, or: String| strings.get(id).map_or(or, str::to_uppercase);
        Self([word("IG_HUD_ZONE", zone), word("ER_PERFECT", perfect)])
    }
}

fn draw_table(
    board: &Board,
    line_height: f32,
    personal_best: Option<&oag_records::PersonalBest>,
    zone_heads: &ZoneHeads,
) -> Vec<Draw> {
    let line = (line_height + 2.0).max(10.0);
    let header_y = PANEL_Y + PAD + line * 1.6;
    let first_row_y = header_y + line * 1.4;
    let footer_y = first_row_y + board.rows.len() as f32 * line + PAD;
    let hint_y = footer_y + line * (1 + personal_best_lines(personal_best)) as f32;
    let panel_h = hint_y + line + PAD - PANEL_Y;

    let mut out = vec![Draw::Fill {
        rect: [PANEL_X, PANEL_Y, PANEL_W, panel_h],
        color: PANEL,
    }];

    let text = |x: f32, y: f32, align: Align, color: [f32; 4], text: String| Draw::Text {
        x,
        y,
        scale: 1.0,
        color,
        border: Some(BORDER),
        align,
        text,
        wrap_width: None,
    };

    out.push(text(
        PANEL_X + PANEL_W / 2.0,
        PANEL_Y + PAD,
        Align::Centre,
        TEXT,
        TITLE.to_string(),
    ));
    // A scored race (an Eliminator by awards) is decided on points and has no finishing
    // times, so its last column reads them.
    let last_caption = if board.scored() { "POINTS" } else { "TIME" };
    // The place column goes on a field of one - see [`Board::shows_place`] -
    // and its caption goes with it rather than heading an empty column.
    // A Zone Battle is decided on zones and counts no lap times.
    let zones = board.rows.iter().any(|row| row.zone.is_some());
    let [zone_head, perfect_head] = [&zone_heads.0[0], &zone_heads.0[1]];
    let columns: [(f32, Align, &str); 3] = if zones {
        [
            (LAPS_X, Align::Right, ""),
            (BEST_X, Align::Right, zone_head),
            (TIME_X, Align::Right, perfect_head),
        ]
    } else {
        [
            (LAPS_X, Align::Right, "LAPS"),
            (BEST_X, Align::Right, "BEST"),
            (TIME_X, Align::Right, last_caption),
        ]
    };
    let fixed = [
        (POS_X, Align::Right, "POS"),
        (CRAFT_X, Align::Left, "CRAFT"),
    ];
    for (x, align, caption) in fixed.into_iter().chain(columns) {
        if caption == "POS" && !board.shows_place() {
            continue;
        }
        out.push(text(x, header_y, align, CAPTION, caption.to_string()));
    }

    for (index, row) in board.rows.iter().enumerate() {
        let y = first_row_y + index as f32 * line;
        let color = if row.player { PLAYER } else { TEXT };
        if board.shows_place() {
            out.push(text(
                POS_X,
                y,
                Align::Right,
                color,
                format!("{}", row.place),
            ));
        }
        out.push(text(
            CRAFT_X,
            y,
            Align::Left,
            color,
            craft_label(row, board.persons() > 1),
        ));
        if let Some(zone) = row.zone {
            let tenths = format!("{}.{}", zone.tenths / 10, zone.tenths % 10);
            out.push(text(BEST_X, y, Align::Right, color, tenths));
            out.push(text(
                TIME_X,
                y,
                Align::Right,
                color,
                zone.perfect.to_string(),
            ));
            continue;
        }
        out.push(text(
            LAPS_X,
            y,
            Align::Right,
            color,
            match board.laps_target {
                Some(target) => format!("{}/{target}", row.laps_completed),
                None => format!("{}", row.laps_completed),
            },
        ));
        out.push(text(
            BEST_X,
            y,
            Align::Right,
            color,
            match row.best_lap_ticks {
                Some(ticks) => format_lap_time(u64::from(ticks), Precision::Hundredths),
                // A craft that never completed a lap has no best one. The race
                // ends after three, so this is the grid's back half on a circuit
                // long enough that the flag caught them on lap 1.
                None => "-".to_string(),
            },
        ));
        out.push(text(
            TIME_X,
            y,
            Align::Right,
            color,
            match (row.points.filter(|_| board.scored()), row.finish_tick) {
                (Some(score), _) => score.points.to_string(),
                (None, Some(tick)) => format_lap_time(tick, Precision::Hundredths),
                // Not `DNF`: the craft did not retire, the race ended under it
                // when the player crossed. A dash says "no time" without
                // claiming a rule this build does not implement.
                (None, None) => "-".to_string(),
            },
        ));
    }

    // The race's own length, once. The player's best lap used to be here too
    // and is now the `BEST` cell on their own row, where it is one of eight
    // rather than a figure that looked like the field's.
    out.push(text(
        PANEL_X + PAD,
        footer_y,
        Align::Left,
        CAPTION,
        format!(
            "RACE TIME {}",
            format_lap_time(board.tick, Precision::Hundredths)
        ),
    ));

    // The personal-best lines, one row under the race time and above the
    // hint - present only for what `personal_best` actually has to say, per
    // [`personal_best_lines`]. Highlighted in the same colour a player's own
    // row already uses when this race is the one that set the figure, so
    // "new" reads the same way here as it does in the standings above.
    let mut y = footer_y + line;
    if let Some(pb) = personal_best {
        if let Some(ticks) = pb.best_lap_ticks {
            out.push(text(
                PANEL_X + PAD,
                y,
                Align::Left,
                if pb.lap_improved { PLAYER } else { CAPTION },
                format!(
                    "PERSONAL BEST LAP {}{}",
                    format_lap_time(u64::from(ticks), Precision::Hundredths),
                    if pb.lap_improved { " - NEW!" } else { "" }
                ),
            ));
            y += line;
        }
        if let Some(medal) = pb.best_medal {
            out.push(text(
                PANEL_X + PAD,
                y,
                Align::Left,
                if pb.medal_improved { PLAYER } else { CAPTION },
                format!(
                    "BEST MEDAL {}{}",
                    medal_label(medal),
                    if pb.medal_improved { " - NEW!" } else { "" }
                ),
            ));
        }
    }

    out.push(text(
        PANEL_X + PANEL_W / 2.0,
        hint_y,
        Align::Centre,
        CAPTION,
        HINT.to_string(),
    ));

    out
}

/// What the craft column says: the row's name (a person's, or a craft's team), else who
/// the row is: `YOU` for a person, `-` for a craft of a race built without names.
///
/// **With several people** on the board `YOU` would name all of them, so each is
/// `P1`, `P2`... by the seat (the grid slot) they fly. Chosen, not measured.
fn craft_label(row: &Row, several_people: bool) -> String {
    if let Some(name) = row.name.as_deref() {
        name.to_uppercase()
    } else if row.player && several_people {
        format!("P{}", row.slot + 1)
    } else if row.player {
        "YOU".to_string()
    } else {
        "-".to_string()
    }
}

/// Sets a name too long for the craft column smaller, so it stays clear of the next one.
fn fit_craft_column(list: &mut [Draw], face: &Atlas) {
    for draw in list {
        if let Draw::Text {
            x,
            align: Align::Left,
            scale,
            text,
            ..
        } = draw
            && *x == CRAFT_X
        {
            *scale = crate::benchmark::screen::fitted(face, text, *scale, CRAFT_ROOM);
        }
    }
}

/// The tallest line the panels are set in, in grid units: Pure's caption face, the tallest of the
/// PSP-grid titles', so no face a title authors for this grid is changed.
const PANEL_LINE_HEIGHT: f32 = 12.0;

/// `face` brought into the panels' 480x272 grid. A title's caption face is authored in the title's
/// own grid, and HD's, Omega's and 2048's are 34 units tall in grids of 1920x1080 and 960x544:
/// drawn here as they stand they are three times the panel's rows and run off it
/// (`docs/tools/in-game-benchmark.md`, "Fitting the stats screen").
#[must_use]
pub fn panel_face(face: &Atlas) -> Atlas {
    face.clone()
        .with_texel_scale((PANEL_LINE_HEIGHT / face.line_height).min(1.0))
}

/// Draws a board over whatever is already in the target.
///
/// A renderer of its own rather than a method on [`crate::hud_overlay::Overlay`]: that
/// one draws a *layout* read off the disc and this draws a table of ours, and
/// the two share nothing but a font. It is built from the same
/// [`oag_hud::Assets`] the HUD is, so a source whose `HUDSmall` face is
/// unreadable draws this in the built-in 5x7 set and says so once, where the HUD
/// already said it.
pub struct Overlay {
    renderer: crate::render::Renderer,
    line_height: f32,
    series: Option<series::Pages>,
    zone_heads: ZoneHeads,
}

impl std::fmt::Debug for Overlay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Overlay")
            .field("line_height", &self.line_height)
            .finish()
    }
}

impl Overlay {
    /// Builds the renderer the board is drawn with.
    ///
    /// # Errors
    ///
    /// Propagates pipeline creation.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        assets: &oag_hud::Assets,
    ) -> anyhow::Result<Self> {
        let face = panel_face(&assets.small_font);
        let line_height = face.line_height;
        let renderer =
            crate::render::Renderer::new(device, queue, format, None, face, &assets.sheet)?;
        Ok(Self {
            renderer,
            line_height,
            series: None,
            zone_heads: ZoneHeads::read(&assets.strings),
        })
    }

    /// Draws the board, over the frame and inside the same target the HUD is
    /// composited into.
    ///
    /// `personal_best` is [`draw_list`]'s own parameter of the same name -
    /// `None` on every caller with no `oag_records::Store` to compare against.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        board: &Board,
        personal_best: Option<&oag_records::PersonalBest>,
        viewport: (f32, f32, f32, f32),
    ) {
        let mut list = match &self.series {
            None => draw_table(board, self.line_height, personal_best, &self.zone_heads),
            Some(pages) => {
                // No word on how to go on until a confirm does.
                let hint = match &pages.series.next {
                    Some(next) => next,
                    None if pages.held() => "",
                    None => HINT,
                };
                if pages.standings_shown() {
                    standings_list(&pages.series, self.line_height, hint)
                } else {
                    let mut list =
                        draw_table(board, self.line_height, personal_best, &self.zone_heads);
                    if let Some(Draw::Text { text, .. }) = list.last_mut() {
                        *text = hint.to_string();
                    }
                    list
                }
            }
        };
        fit_craft_column(&mut list, self.renderer.face());
        self.draw_list(device, queue, encoder, view, &list, viewport);
    }

    /// Adds a network Tournament's standings to the table, or retakes them: the server's
    /// totals land after the table is up. The pages keep their turn.
    pub fn set_series(&mut self, series: Series) {
        match &mut self.series {
            Some(pages) => {
                // The race's own page has its three seconds first once the standings are in.
                if pages.series.standings.is_empty() {
                    pages.ticks = 0;
                }
                pages.series = series;
            }
            None => {
                self.series = Some(series::Pages {
                    series,
                    ticks: 0,
                    seen: 0,
                });
            }
        }
    }

    /// One tick of the session for a Tournament's pages.
    pub fn tick_series(&mut self) {
        if let Some(pages) = &mut self.series {
            pages.tick();
        }
    }

    /// A confirm on a network Tournament's last results: `true` while it does not leave
    /// them, the standings still to come or not up long enough. On the race's own page it
    /// turns to them.
    pub fn swallow_final_confirm(&mut self) -> bool {
        self.series
            .as_mut()
            .filter(|pages| !pages.series.standings.is_empty())
            .is_none_or(series::Pages::swallow_final_confirm)
    }

    /// Whether the standings page is up, `None` while there are no standings.
    #[must_use]
    pub fn standings_shown(&self) -> Option<bool> {
        self.series
            .as_ref()
            .filter(|pages| !pages.series.standings.is_empty())
            .map(series::Pages::standings_shown)
    }

    /// The face the panels are set in, in the 480x272 grid ([`panel_face`]).
    #[must_use]
    pub fn face(&self) -> &Atlas {
        self.renderer.face()
    }

    /// Draws any panel's list over the frame: the renderer is this overlay's, the list is the
    /// caller's (the benchmark's stats screen is one).
    pub fn draw_list(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        list: &[Draw],
        viewport: (f32, f32, f32, f32),
    ) {
        self.renderer
            .overlay(device, queue, encoder, view, list, viewport);
    }
}
