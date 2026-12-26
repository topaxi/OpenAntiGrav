//! `Grid Selection`/`Cell Selection`'s own draw lists, split out of
//! `campaign.rs` once that file passed the 1,000-line rule
//! (`scripts/check-file-size.py`) - a move, with no behaviour change to the
//! functions carried across. The model types (`GridSelection`,
//! `CellSelection`, `Layout`, `GridSummary`) stay in the parent module;
//! this file only turns one into a [`oag_ui::menu::Layers`].

use oag_tables::race_campaign::{Cell, Difficulty, Medal, MedalTiers, Mode};

use oag_ui::font::{Atlas, wrap, wrap_pens};
use oag_ui::frontend::{Align, Draw, Placed};
use oag_ui::language::StringTable;
use oag_ui::menu::{Frame, Layers, Picture, Skin};
use oag_ui::screen::{Fill, Image, Text, argb_to_rgba};

use super::{
    CellSelection, GRIDS_PER_PAGE, GridSelection, GridSummary, Layout, MedalArt, hex_rect,
};

#[cfg(test)]
mod tests;

/// `Grid Selection`'s draw list.
///
/// `footer_overlay` is already-built `Draw`s to draw over everything else -
/// the scrolling tip ticker, off [`super::footer::ticker_draw`], since that widget
/// is authored once on the front-end root rather than per screen and this
/// function has no reason to know `Skin.xml` exists. Empty on any caller
/// that has not built one (every `--menu-page grid-select` capture today -
/// see `oag_game::campaign::Campaign::ticker`'s own doc).
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "the same eight facts a menu page or a picker takes, plus the footer overlay"
)]
pub fn grid_draw_list(
    model: &GridSelection,
    layout: &Layout,
    skin: &Skin,
    frame: &Frame,
    strings: &StringTable,
    backdrop: Option<Picture>,
    race_behind: bool,
    sprites: &dyn Fn(&str) -> Option<Placed>,
    footer_overlay: &[Draw],
) -> Layers {
    let mut layers = Layers::behind(skin, frame, backdrop, race_behind);
    layers.footer_in_body = true;
    let title = strings.get_or_id("FE_RACE_CAM").to_string();
    layers.push_title(skin, frame, title);
    layers.chrome.extend_from_slice(footer_overlay);

    let screen = &layout.screen;
    let mut out = Vec::new();
    for fill in &screen.fills {
        out.push(fill_draw(fill));
    }
    let page = model.page();
    let slot = model.slot();
    for image in &screen.images {
        let mut tier_medal = None;
        if let Some(name) = image.name.as_deref()
            && let Some(slot_index) = hex_slot_of(name, "Medal_", 1)
                .or_else(|| hex_slot_of(name, "Outline_", 1))
                .or_else(|| hex_slot_of(name, "Lock_", 1))
        {
            if page * GRIDS_PER_PAGE + slot_index >= model.grids().len() {
                continue;
            }
            if name.starts_with("Medal_") {
                // The medal-colour swatch draws only once the tier's points
                // reach a medal tier - `GridSummary::medal_tier`. Every
                // tier's base hex (`Outline_x_y`) still draws regardless -
                // see the module doc.
                let Some(medal) = model
                    .grids()
                    .get(page * GRIDS_PER_PAGE + slot_index)
                    .and_then(GridSummary::medal_tier)
                else {
                    continue;
                };
                tier_medal = Some(medal);
            }
            if name.starts_with("Lock_")
                && !model.tier_shows_lock(page * GRIDS_PER_PAGE + slot_index)
            {
                continue;
            }
        }
        let Some(placed) = sprites(&image.src) else {
            continue;
        };
        if image.name.as_deref() == Some("Selector") {
            if let Some(hex) = hex_rect(screen, slot, 0, sprites) {
                push_selector(&mut out, image, placed, hex, model.pulse(), skin);
            }
            continue;
        }
        if image
            .name
            .as_deref()
            .is_some_and(|n| n.starts_with("Medal_"))
        {
            if let Some(medal) = tier_medal {
                let hex = image
                    .name
                    .as_deref()
                    .and_then(|n| hex_slot_xy(n, "Medal_"))
                    .and_then(|(x, y)| hex_rect(screen, x as usize, y as usize, sprites));
                out.push(tinted_medal_draw(
                    image,
                    placed,
                    hex,
                    model.tiers().argb(medal),
                ));
            }
            continue;
        }
        if image
            .name
            .as_deref()
            .is_some_and(|n| n.starts_with("Outline_"))
        {
            out.push(image.sprite_draw(placed, image.x, image.y, TIER_OUTLINE_TINT));
            continue;
        }
        if image.name.as_deref() == Some("up arrow") {
            let argb = if page == 0 {
                ARROW_DISABLED_TINT
            } else {
                0xffff_ffff
            };
            out.push(image.sprite_draw(placed, image.x, image.y, argb));
            continue;
        }
        if image.name.as_deref() == Some("down arrow") {
            let last_page = model.grids().len().saturating_sub(1) / GRIDS_PER_PAGE;
            let argb = if page >= last_page {
                ARROW_DISABLED_TINT
            } else {
                0xffff_ffff
            };
            out.push(image.sprite_draw(placed, image.x, image.y, argb));
            continue;
        }
        out.push(image_draw(image, placed));
    }
    let Some(selected) = model.selected() else {
        layers.body = out;
        return layers;
    };
    for text in &screen.texts {
        let name = text.name.as_deref().unwrap_or("");
        let content = match name {
            "honey" => Some(model.counter()),
            "Title" => Some(grid_title(&selected.name, strings)),
            "Medals" => Some(format!("{}/{}", selected.gold_medals, selected.cell_count)),
            "Points" => Some(format!(
                "{:03}/{:03}",
                selected.points_earned, selected.max_points
            )),
            "Required" => Some(if selected.required_points == 0 {
                strings.get_or_id("FE_NA").to_string()
            } else {
                format!("{:03}", selected.required_points)
            }),
            _ => text.string.clone(),
        };
        let Some(content) = content else { continue };
        push_text(&mut out, text, &content, layout, model.pulse(), skin);
    }
    layers.body = out;
    layers
}

/// `Cell Selection`'s draw list.
///
/// `footer_overlay` is [`grid_draw_list`]'s own new parameter - here it
/// carries both the ticker and the `Confirm`/`Back` half of the button
/// legend ([`super::footer::NavigationLegend::draw`]), since this is the one
/// screen `docs/ui/campaign-screens.md`'s 2026-09-14 PPSSPP pass measured
/// showing both.
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "the same eight facts a menu page or a picker takes, plus the footer overlay"
)]
pub fn cell_draw_list(
    model: &CellSelection,
    layout: &Layout,
    skin: &Skin,
    frame: &Frame,
    strings: &StringTable,
    backdrop: Option<Picture>,
    race_behind: bool,
    sprites: &dyn Fn(&str) -> Option<Placed>,
    footer_overlay: &[Draw],
) -> Layers {
    let mut layers = Layers::behind(skin, frame, backdrop, race_behind);
    layers.footer_in_body = true;
    let title = strings.get_or_id("FE_RACE_CAM").to_string();
    layers.push_title(skin, frame, title);
    layers.chrome.extend_from_slice(footer_overlay);

    let screen = &layout.screen;
    let mut out = Vec::new();
    let occupied: Vec<(u32, u32)> = model.cells().iter().filter_map(Cell::grid_coords).collect();
    let selected_coords = model.selected().and_then(Cell::grid_coords);
    for fill in &screen.fills {
        if !line_bg_visible(fill, model) {
            continue;
        }
        out.push(fill_draw(fill));
    }
    for image in &screen.images {
        if let Some(name) = image.name.as_deref() {
            if let Some((x, y)) = hex_slot_xy(name, "Medal_")
                .or_else(|| hex_slot_xy(name, "Outline_"))
                .or_else(|| hex_slot_xy(name, "Lock_"))
                && !occupied.contains(&(x, y))
            {
                continue;
            }
            if let Some((x, y)) = hex_slot_xy(name, "Medal_")
                && model.medal_at(x, y).is_none()
            {
                // The medal-colour swatch draws only over a cell that has
                // one - `CellSelection_PopulateGrid`'s own `else` branch.
                // The base hex (`Outline_x_y`) still draws for every
                // occupied slot - see the module doc.
                continue;
            }
            if let Some((x, y)) = hex_slot_xy(name, "Lock_")
                && !model.cell_shows_lock(x, y)
            {
                continue;
            }
            // Drawn below, gated on `targets_visible` - not here, where
            // nothing yet knows the selected cell's own mode.
            if matches!(name, "Target0 Image" | "Target1 Image" | "Target2 Image") {
                continue;
            }
        }
        let Some(placed) = sprites(&image.src) else {
            continue;
        };
        if image.name.as_deref() == Some("Selector")
            && let Some((sx, sy)) = selected_coords
            && let Some(hex) = hex_rect(screen, sx as usize, sy as usize, sprites)
        {
            push_selector(&mut out, image, placed, hex, model.pulse(), skin);
            continue;
        }
        if let Some((x, y)) = image.name.as_deref().and_then(|n| hex_slot_xy(n, "Medal_")) {
            let hex = hex_rect(screen, x as usize, y as usize, sprites);
            out.push(match model.medal_at(x, y) {
                Some(medal) => medal_hex_draw(
                    image,
                    placed,
                    hex,
                    (medal, model.medal_block_at(x, y)),
                    (model.medal_art(), model.tiers()),
                    sprites,
                ),
                None => tinted_medal_draw(image, placed, hex, 0xffff_ffff),
            });
            continue;
        }
        out.push(image_draw(image, placed));
    }
    let Some(cell) = model.selected() else {
        layers.body = out;
        return layers;
    };

    let rows = model.target_rows();
    let counting = matches!(cell.mode, Mode::Zone | Mode::Elimination);
    let targets_visible = matches!(
        cell.mode,
        Mode::TimeTrial | Mode::Zone | Mode::Elimination | Mode::SpeedLap
    );
    let weapons_visible = matches!(cell.mode, Mode::Race | Mode::Head2Head | Mode::Tournament);

    for text in &screen.texts {
        let name = text.name.as_deref().unwrap_or("");
        let content = match name {
            "Title" => Some(cell_title(cell, strings)),
            "Track Line" => Some(track_line(cell, strings)),
            "Line1 Title" if cell.mode != Mode::Zone => {
                Some(strings.get_or_id("RC_SC").to_string())
            }
            "Line2 Title" => Some(strings.get_or_id("RC_LAPS").to_string()),
            "Line3 Title" if weapons_visible => Some(strings.get_or_id("RB_WEAP").to_string()),
            "Line6 Title" => Some(strings.get_or_id("ER_POINTS").to_string()),
            // `Best` shares its row with `Target0..2` rather than sitting
            // alongside them - see `docs/ui/campaign-screens.md`'s "Best/
            // Target looks mutually exclusive" finding.
            "Line7 Title" if !targets_visible => Some(strings.get_or_id("IG_HUD_BEST").to_string()),
            name if name.starts_with("Line") && name.ends_with("Title") => {
                // `Line4`/`Line5`/`Line8 Title` and the two above's own
                // negative case - no traced idstring, or hidden this cell.
                // See the module doc.
                None
            }
            "Line1" if cell.mode != Mode::Zone => Some(cell.class.clone()),
            "Line1" => None,
            "Line2" => Some(laps_line(cell, strings)),
            "Line3" if weapons_visible => {
                let id = if cell.weapons { "FE_ON" } else { "FE_OFF" };
                Some(strings.get_or_id(id).to_string())
            }
            "Line3" => None,
            // `Line5`: `Cell_SavedRecord` - see `CellSelection::selected_record`'s
            // own doc for which modes actually carry one today. `Line8`
            // authors the identical `OffsetX="260" OffsetY="180"` Target0
            // sits at (`CellMode_Definition.xml`), so drawing it whenever
            // `targets_visible` would overlap that row outright; nothing
            // traces what the original shows there instead, so it stays
            // blank rather than guessed. `Line4` never appears in
            // `CellSelection_PopulateDetail`'s own table at all.
            "Line5" => model
                .selected_record()
                .map(|value| record_value(value, &cell.mode, strings)),
            "Line4" | "Line8" => None,
            "Line6" => Some(format!(
                "{}/{}",
                model
                    .selected_medal()
                    .map_or(0, |m| model.tiers().points(m)),
                rows.as_ref().and_then(|rows| rows.first()).map_or_else(
                    || model.tiers().best_points(),
                    |(best, _)| model.tiers().points(*best),
                )
            )),
            "Line7" if !targets_visible => Some(medal_line(
                model.selected_medal(),
                model.selected_difficulty(),
                model.tiers(),
                strings,
            )),
            "Line7" => None,
            // The square-button prompt, `CellSelection_Update`'s own
            // `sprintf("%s (%s)", RB_AI_DIF, rung)` rebuilt every frame -
            // see `difficulty_button_line`'s own doc.
            "DifficultyButton" => Some(difficulty_button_line(model.difficulty(), strings)),
            "Target0 Title" | "Target1 Title" | "Target2 Title" if targets_visible => {
                let row = usize::from(name.as_bytes()[6] - b'0');
                (rows.as_ref().is_none_or(|rows| row < rows.len()))
                    .then(|| strings.get_or_id("IG_HUD_TARGET").to_string())
            }
            "Target0" | "Target1" | "Target2" if targets_visible => {
                let row = usize::from(name.as_bytes()[6] - b'0');
                match &rows {
                    Some(rows) => rows
                        .get(row)
                        .map(|(_, target)| target_value(*target, &cell.mode)),
                    None => Some(target_value(
                        [cell.gold, cell.silver, cell.bronze][row],
                        &cell.mode,
                    )),
                }
            }
            "Target0 Title" | "Target1 Title" | "Target2 Title" | "Target0" | "Target1"
            | "Target2" => None,
            _ => text.string.clone(),
        };
        let Some(content) = content else { continue };
        push_text(&mut out, text, &content, layout, model.pulse(), skin);
    }
    // The three medal-tier swatches: shown iff their own text row is.
    for image in &screen.images {
        let Some(name) = image.name.as_deref() else {
            continue;
        };
        if matches!(name, "Target0 Image" | "Target1 Image" | "Target2 Image") && targets_visible {
            let Some(placed) = sprites(&image.src) else {
                continue;
            };
            let row = usize::from(name.as_bytes()[6] - b'0');
            match &rows {
                Some(rows) => {
                    if let Some((medal, _)) = rows.get(row) {
                        out.push(image.sprite_draw(
                            placed,
                            image.x,
                            image.y,
                            model.tiers().argb(*medal),
                        ));
                    }
                }
                None => out.push(image_draw(image, placed)),
            }
        }
    }
    let _ = counting; // direction is `Cell::evaluate_medal`'s own concern, not this draw's
    layers.body = out;
    layers
}

/// Whether a `line bg{n}l`/`line bg{n}r` divider draws - the frames show one
/// stripe per *visible* detail row (`cell-selection-grid0-default-cell.png`:
/// 3 on a `Race` cell; `cell-selection-grid0-cell2-t0.png`: 2 on `Time
/// Trial`), not four unconditionally. `line bg1`/`2`/`3` pair with `Line1`/
/// `Line2`/`Line3`'s own visibility; `line bg4` never draws, since nothing
/// ever populates `Line4` (see the module doc) to sit above it. `Grid
/// Selection`'s own three stripes have no such gate - `Medals`/`Points`/
/// `Required` are always populated - so this only ever filters something out
/// on `Cell Selection`.
fn line_bg_visible(fill: &Fill, model: &CellSelection) -> bool {
    let Some(name) = &fill.name else { return true };
    let Some(cell) = model.selected() else {
        return true;
    };
    if name.starts_with("linebg1") {
        return cell.mode != Mode::Zone;
    }
    if name.starts_with("linebg2") {
        return true;
    }
    if name.starts_with("linebg3") {
        return matches!(cell.mode, Mode::Race | Mode::Head2Head | Mode::Tournament);
    }
    if name.starts_with("linebg4") {
        return false;
    }
    true
}

/// `Grid Selection`'s `Title`: the grid's own name, capitalised and looked
/// up as an idstring - `"grid0"` -> `"Grid0"` -> `RC_`-adjacent entry
/// `"Grid0"`, which the disc's own English table answers `"Grid 1"` (1-based,
/// the font upper-casing it to `"GRID 1"` on screen). Measured,
/// `docs/ui/campaign-screens.md`'s "Measured against PPSSPP": three separate
/// grids (`grid0`, `grid4`, `grid8`) read `"GRID 1"`/`"GRID 5"`/`"GRID 9"`
/// digit for digit against this lookup, and `grid12`..`grid15` are **not**
/// `"Grid 13"`..`"Grid 16"` - the table answers `"Phantom Grid 1"`..
/// `"Phantom Grid 4"` for those four instead, which is a real per-grid
/// idstring rather than a formula this build could derive. Falls back to
/// the raw name on a source whose table has no such entry, the same visible-
/// absence rule every other `get_or_id` call on this screen already follows.
fn grid_title(grid_name: &str, strings: &StringTable) -> String {
    let mut chars = grid_name.chars();
    let id = match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => return grid_name.to_string(),
    };
    strings
        .get(&id)
        .map_or_else(|| grid_name.to_string(), str::to_string)
}

/// `Cell Selection`'s `Title`: the localised mode name, not `cell.mode`'s
/// raw enum spelling. Measured for the five modes this engine implements
/// (`docs/ui/campaign-screens.md`'s "Measured against PPSSPP": a `Race` cell
/// reads `"SINGLE RACE"`, a `Time Trial` cell `"TIME TRIAL"`) by mirroring
/// [`oag_ui::menu::mode_label`]'s own `MSC_EVENT_*`-head-before-the-colon
/// reading, which [`oag_race::Mode`] does not have variants to receive
/// `Tournament`/`Head2Head` through - `oag_ui` cannot call
/// `oag_raceplay::campaign::race_mode_for_cell` either way, the dependency rule
/// this crate is on the wrong side of (`crate::campaign`'s own module doc
/// links the two). `MSC_EVENT_TOURN`/`MSC_EVENT_HTH` exist on disc and are
/// read the identical way, unmeasured against a live frame but the same
/// mechanism as the five that are. `Custom Grid`/`AI Race`/`Other` fall back
/// to the raw spelling, per `docs/ui/campaign-screens.md`.
pub(super) fn cell_title(cell: &Cell, strings: &StringTable) -> String {
    match cell.mode {
        Mode::Race => oag_ui::menu::mode_label(oag_race::Mode::SingleRace, strings),
        Mode::TimeTrial => oag_ui::menu::mode_label(oag_race::Mode::TimeTrial, strings),
        Mode::Zone => oag_ui::menu::mode_label(oag_race::Mode::Zone, strings),
        Mode::Elimination => oag_ui::menu::mode_label(oag_race::Mode::Eliminator, strings),
        Mode::SpeedLap => oag_ui::menu::mode_label(oag_race::Mode::SpeedLap, strings),
        Mode::Tournament => mode_event_label("MSC_EVENT_TOURN", strings, cell.mode.as_str()),
        Mode::Head2Head => mode_event_label("MSC_EVENT_HTH", strings, cell.mode.as_str()),
        Mode::CustomGrid | Mode::AiRace | Mode::Other(_) => cell.mode.as_str().to_string(),
    }
}

/// The head-before-the-colon reading [`oag_ui::menu::mode_label`] applies to
/// an `MSC_EVENT_*` id, duplicated here rather than shared: `mode_label`
/// takes an [`oag_race::Mode`], which has no variant for `Tournament`/
/// `Head2Head` to reach it through - see [`cell_title`]'s own doc.
fn mode_event_label(id: &str, strings: &StringTable, fallback: &str) -> String {
    const MAX: usize = 24;
    strings
        .get(id)
        .and_then(|text| text.split(':').next())
        .map(str::trim)
        .filter(|head| !head.is_empty() && head.chars().count() <= MAX)
        .unwrap_or(fallback)
        .to_string()
}

/// `Track Line`: the circuit's own display name, resolved the same way
/// every other fixed label on this screen is - `strings.get_or_id` - rather
/// than the raw `NN_Track` id `cell.track` carries. Measured,
/// `docs/ui/campaign-screens.md`'s "Measured against PPSSPP": `16_Track`
/// resolves to `"Talon's Junction White"` off the disc's own English table,
/// case for case with `PI_Track`'s own `name=` attribute - unlike Wipeout
/// HD, Pulse's single copy of the table needs no [`oag_ui::language::CircuitNames`]
/// fold to reach it.
fn track_line(cell: &Cell, strings: &StringTable) -> String {
    if cell.mode == Mode::Tournament {
        format!("{} Races", cell.tournament_tracks.len())
    } else {
        cell.track
            .as_deref()
            .map_or_else(String::new, |id| strings.get_or_id(id).to_string())
    }
}

/// `Line7`'s own resolution: `Cell_SavedMedal` maps onto `IG_HUD_GOLD`/
/// `SILVER`/`BRONZE`, `MSC_NONE` for no saved medal - suffixed with
/// `Cell_SavedDifficulty`'s own rung when `medal` is `Some` and
/// `difficulty` answers one, `"Gold (Medium)"` rather than a bare medal
/// word. `CellSelection_PopulateDetail`'s own `"%s (%s)"` format, decompiled
/// in full 2026-09-28 - see
/// `docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s "The
/// `DifficultyRC` persisted rung" section. `difficulty` is `None` on HD's
/// own call site (`hd.rs`'s `"Best"` widget): HD draws its own per-cell
/// rung through a hex medal icon (`hd_medal_frame`), not this text suffix,
/// which is unmeasured there - not invented onto a screen this build has
/// not seen show it.
pub(super) fn medal_line(
    medal: Option<Medal>,
    difficulty: Option<Difficulty>,
    tiers: &MedalTiers,
    strings: &StringTable,
) -> String {
    let name = match medal {
        Some(medal) => match tiers.get(medal).and_then(|tier| tier.string_id.as_deref()) {
            Some(id) => strings.get_or_id(id).to_string(),
            None => tiers
                .get(medal)
                .map_or_else(String::new, |tier| tier.name.to_ascii_uppercase()),
        },
        None => strings.get_or_id("MSC_NONE").to_string(),
    };
    if let (Some(_), Some(difficulty)) = (medal, difficulty) {
        return format!(
            "{name} ({})",
            strings.get_or_id(difficulty_rung_id(difficulty))
        );
    }
    name
}

/// The bare idstring `Cell_SavedDifficulty`/`CellSelection_Update` both key
/// on for a rung's own display name - `"Easy"`/`"Medium"`/`"Hard"`, no
/// `MSC_`/`FE_` prefix, read directly off the executable's own string table
/// at `0x08a826e4` (confidence 85). Not [`Difficulty`]'s own Rust
/// `Debug`/variant spelling reused as an idstring by convention - a
/// coincidence of English, confirmed by `read_memory` on the literal bytes,
/// not assumed from the enum's own name.
fn difficulty_rung_id(difficulty: Difficulty) -> &'static str {
    match difficulty {
        Difficulty::Easy => "Easy",
        Difficulty::Medium => "Medium",
        Difficulty::Hard => "Hard",
    }
}

/// `DifficultyButton`'s own text, Pulse's `Cell Selection`: the disc
/// authors the static `string="Change Difficulty"`, but `CellSelection_Update`
/// (`0x088d6430`) overwrites it every frame with `sprintf("%s (%s)",
/// resolve("RB_AI_DIF"), resolve(rung))` off the screen's own browsed
/// rung (`CellSelection::difficulty`, cycled on `Square`) - `"AI difficulty
/// (Medium)"`, matching the live PPSSPP capture
/// (`docs/ui/campaign-screens.md`'s "AI difficulty (square) cycles"
/// finding: `"AI difficulty (Medium)"` -> `"(Hard)"` on a `Square` press,
/// nothing else in the panel). `RB_AI_DIF` is the same idstring `Single
/// Player`'s own `Difficulty` row authors (`docs/formats/race-setup.md`),
/// resolved here rather than hardcoded so a non-English table changes this
/// widget's word too. See
/// `docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s "The
/// `DifficultyRC` persisted rung" section. Confidence 85.
pub(super) fn difficulty_button_line(difficulty: Difficulty, strings: &StringTable) -> String {
    format!(
        "{} ({})",
        strings.get_or_id("RB_AI_DIF"),
        strings.get_or_id(difficulty_rung_id(difficulty))
    )
}

pub(super) fn laps_line(cell: &Cell, strings: &StringTable) -> String {
    match cell.laps {
        Some(laps) if laps >= 1 && cell.mode != Mode::Zone => laps.to_string(),
        _ => strings.get_or_id("RC_INF").to_string(),
    }
}

/// A saved record's text: `"<n> ZONES"` for a Zone cell (`CellSelection_PopulateDetail`,
/// `docs/ghidra/functions/psp-pulse-usa/race-campaign.md`), [`target_value`] otherwise.
pub(super) fn record_value(value: i64, mode: &Mode, strings: &StringTable) -> String {
    if *mode == Mode::Zone {
        format!("{value} {}", strings.get_or_id("IG_HUD_ZONES"))
    } else {
        target_value(value, mode)
    }
}

/// `Target0..2`'s own value: a time for `Time Trial`/`Speed Lap`, a plain
/// number otherwise (`Zone`'s zone count, `Elimination`'s kill count).
pub(super) fn target_value(value: i64, mode: &Mode) -> String {
    if matches!(mode, Mode::TimeTrial | Mode::SpeedLap) {
        format_centiseconds(value)
    } else {
        value.to_string()
    }
}

/// Centiseconds to `M:SS.CC`, the unit `PI_Cell_ParseElement` stores a
/// `Gold`/`Silver`/`Bronze Target` in for a timed mode - see
/// `docs/ghidra/functions/psp-pulse-usa/race-campaign.md`.
pub(super) fn format_centiseconds(value: i64) -> String {
    let value = value.max(0);
    let minutes = value / 6000;
    let seconds = (value / 100) % 60;
    let centis = value % 100;
    format!("{minutes}:{seconds:02}.{centis:02}")
}

/// The hex slot index (`0..GRIDS_PER_PAGE`) a `Grid Selection` widget name
/// carries, e.g. `"Medal_2_0"` -> `2`. `coord` is which underscore-separated
/// number to read (both screens spell the coordinate the same way).
fn hex_slot_of(name: &str, prefix: &str, coord: usize) -> Option<usize> {
    let rest = name.strip_prefix(prefix)?;
    rest.split('_').nth(coord.saturating_sub(1))?.parse().ok()
}

/// The `(x, y)` a `Cell Selection` widget name carries, e.g.
/// `"Outline_3_2"` -> `(3, 2)`.
pub(super) fn hex_slot_xy(name: &str, prefix: &str) -> Option<(u32, u32)> {
    let rest = name.strip_prefix(prefix)?;
    let mut parts = rest.split('_');
    let x = parts.next()?.parse().ok()?;
    let y = parts.next()?.parse().ok()?;
    Some((x, y))
}

pub(crate) fn fill_draw(fill: &Fill) -> Draw {
    fill.draw()
}

/// An ordinary image widget, at its own authored position.
pub(crate) fn image_draw(image: &Image, placed: Placed) -> Draw {
    image.sprite_draw(placed, image.x, image.y, image.color)
}

/// A medal's hex: `art`'s atlas frame for the medal and the difficulty it was earned on when
/// the atlas is in the sprite sheet, the title's tinted swatch otherwise.
pub(super) fn medal_hex_draw(
    image: &Image,
    placed: Placed,
    hex: Option<[f32; 4]>,
    (medal, difficulty): (Medal, Difficulty),
    (art, tiers): (&MedalArt, &MedalTiers),
    sprites: &dyn Fn(&str) -> Option<Placed>,
) -> Draw {
    if let Some(frame) = art.frame(tiers, medal, difficulty)
        && let Some(atlas) = art.image().and_then(sprites)
    {
        let [x, y, width, height] = hex.unwrap_or([image.x, image.y, 32.0, 32.0]);
        let [u, v, frame_width, frame_height] = frame;
        let cropped = Image {
            width: Some(width),
            height: Some(height),
            u: Some(u),
            v: Some(v),
            texture_width: Some(frame_width),
            texture_height: Some(frame_height),
            ..image.clone()
        };
        return cropped.sprite_draw(atlas, x, y, 0xffff_ffff);
    }
    tinted_medal_draw(image, placed, hex, tiers.argb(medal))
}

/// A `Medal_x_y` swatch, tinted `argb` in place of the image's own authored
/// colour (always `0xffffffff` on both screens - neither XML tints per
/// medal itself, since the tint is a runtime choice).
///
/// Drawn at `hex`'s own origin - the slot's `Outline_x_y` rect from
/// [`hex_rect`] - not at its own authored `x`/`y`. Pulse PSP authors both at
/// the same place, so nothing moves there; the PS2 disc authors `Medal_x_y` at
/// `y="0"` and `Outline_x_y` at `y="9"`, which drew the swatch nine units above
/// the hex it fills. **Chosen, not measured**: no PS2 capture shows a
/// medal-bearing cell, and a swatch that sits off its own outline is the one
/// reading nobody would ship.
pub(super) fn tinted_medal_draw(
    image: &Image,
    placed: Placed,
    hex: Option<[f32; 4]>,
    argb: u32,
) -> Draw {
    let [x, y] = hex.map_or([image.x, image.y], |h| [h[0], h[1]]);
    image.sprite_draw(placed, x, y, argb)
}

/// `Selector`'s own draw, centred on `hex` - the selected hex's own rect
/// from [`hex_rect`]. **Chosen, not measured**: `CellMode_Definition.xml`
/// positions `Selector` at a fixed default (`x="30" y="95"`, overridden here
/// regardless) and authors no offset between its own 42x43 sprite and
/// whatever size a hex actually draws at (32x32, measured off
/// `hex_filled.mip`) - top-left aligning the two, as this build previously
/// did, draws the cursor visibly down-and-right of the hex it marks rather
/// than around it. See `docs/ui/campaign-screens.md`.
pub(super) fn centred_selector_draw(image: &Image, placed: Placed, hex: [f32; 4]) -> Draw {
    let width = image.width.unwrap_or(placed.width as f32);
    let height = image.height.unwrap_or(placed.height as f32);
    let x = hex[0] + (hex[2] - width) * 0.5;
    let y = hex[1] + (hex[3] - height) * 0.5;
    image.sprite_draw(placed, x, y, image.color)
}

/// [`centred_selector_draw`], but with the tint overridden rather than taken
/// from `image.color` - `Pulse`'s own `grid_draw_list`/`cell_draw_list` want
/// [`super::pulse::SelectorPulse::tint`] here, but [`super::hd::hd_grid_draw_list`] still calls
/// [`centred_selector_draw`] itself unchanged, so that function's own
/// signature (and HD's own, unmeasured, selected-tile look) is left alone
/// rather than threading a tint parameter through a call this crate does not
/// own the other end of.
pub(super) fn selector_tinted_draw(
    image: &Image,
    placed: Placed,
    hex: [f32; 4],
    argb: u32,
    origin: Option<(f32, f32)>,
) -> Draw {
    let [dx, dy] = origin.map_or(SELECTOR_ORIGIN, |(x, y)| [x, y]);
    image.sprite_draw(placed, hex[0] + dx, hex[1] + dy, argb)
}

/// `text`'s draw and, after it, what `Text_Draw` stamps into the glow mask for it
/// ([`Text::glow_stamp`]) over its glyph quads. The title gates whether the frame blooms, and the
/// skin whether a `pulse="true"` text stamps at all ([`Skin::pulse_text_glow`]).
pub(super) fn push_text(
    out: &mut Vec<Draw>,
    text: &Text,
    content: &str,
    layout: &Layout,
    pulse: &super::pulse::SelectorPulse,
    skin: &Skin,
) {
    out.push(text_draw(text, content, layout));
    if text.pulse && !skin.pulse_text_glow() {
        return;
    }
    let value = text.glow_stamp(pulse.text_seconds());
    if value > 0 {
        out.push(Draw::GlowText { value });
    }
}

/// `Selector`'s draw and, after it, the glow-mask stamp its quad writes. On Pulse PSP that is the
/// whole 42x43 rectangle, transparent texels included (alpha test off at the original's draw), at
/// [`super::pulse::SelectorPulse::stamp`]; where the skin's mask is the PS2's
/// ([`Skin::glow_by_texel`]) it is the quad's own texel alpha instead, and the pulse's stamp value
/// never reaches the mask. The title gates whether the frame blooms; see
/// `oag_title::Campaign::frontend_glow`.
pub(super) fn push_selector(
    out: &mut Vec<Draw>,
    image: &Image,
    placed: Placed,
    hex: [f32; 4],
    pulse: &super::pulse::SelectorPulse,
    skin: &Skin,
) {
    let draw = selector_tinted_draw(image, placed, hex, pulse.tint(), skin.selector_origin());
    if let Draw::Sprite { rect, .. } = &draw {
        let stamp = if skin.glow_by_texel() {
            Draw::GlowTexel
        } else {
            Draw::GlowStamp {
                rect: *rect,
                value: pulse.stamp(),
            }
        };
        out.push(draw.clone());
        out.push(stamp);
    } else {
        out.push(draw);
    }
}

/// `Selector`'s top-left relative to the selected hex's own top-left on Pulse PSP,
/// the widget update `0x088a3e8c` (live; its twin `GridController_UpdateSelectorPulse`
/// `0x088a5700` carries the same literals): the literals `5.0` and `7.0` in
/// its position update. **Measured**, confidence 85: a GE dump of Grid Selection draws the
/// 42x43 quad at (60,138) over the hex at (65,145), Cell Selection at (120,90) over
/// (125,97). The sprite's visible ring is 32x28 at (5,9) in its canvas, so
/// this lands it on the hex's own 32 px width and 2 px down inside its 32 px height; plain
/// centring of the canvas sat 1.5 px too low.
pub(super) const SELECTOR_ORIGIN: [f32; 2] = [-5.0, -7.0];

/// `Outline_x_y`'s own runtime tint on `Grid Selection` - **not** on `Cell
/// Selection`, whose own `CellSelection_PopulateGrid` never calls
/// `GridController_SetTileColor` on layer 1 at all, leaving that screen's
/// hex outlines at the XML's own multiply-neutral default. `grid_draw_list`
/// only, then: `GridSelection_PopulateTiles` (`0x088de6f4`) sets every
/// tier's own base hex - locked or not, selected or not, the tint is
/// unconditional - to `param_2 * 0.5 * 255` alpha over literal RGB
/// `0x34acc2`; steady state (`param_2` settled at `1.0` once its own
/// entrance fade finishes) gives `(int)(0.5 * 255.0)` truncated to `127`.
/// Measured, confidence 85 (decompile literal, not runtime-verified).
const TIER_OUTLINE_TINT: u32 = 0x7f34_acc2;

/// `up arrow`/`down arrow`'s own disabled tint - `FUN_088de9bc`, called at
/// the end of every `GridSelection_Update`: dark grey `0xff505050` opaque
/// when the current page is already the first (`up arrow`) or the last
/// (`down arrow`), full white otherwise. Measured, confidence 85.
const ARROW_DISABLED_TINT: u32 = 0xff50_5050;

/// The face a `font="small"` help paragraph draws in when the title holds it in a glyph slot
/// ([`crate::picker::FaceScales::small_role`]), for measuring the paragraph the way the renderer
/// wraps it.
#[derive(Debug, Clone, Copy)]
pub struct HelpFace<'a> {
    /// The glyph-slot role the paragraph is drawn in.
    pub role: &'a str,
    /// That role's atlas.
    pub atlas: &'a Atlas,
    /// The pen the renderer lays the face out on.
    pub pens: oag_ui::font::Pens,
}

/// `Cell Help`'s own overlay: every widget on that screen at its authored position, with no
/// animation.
///
/// The disc's copy scrolls its three paragraphs through a `Viewport`/`Animation` timeline
/// (`LimitVerticalScroll="10"`); `oag_ui::screen::Screens::collect_widgets` discards a timeline
/// like that everywhere else in this crate and keeps the widget, so this draws the panel as the
/// timeline's first key shows it.
///
/// **The paragraphs flow.** `Main Help`, `Speed Class Help` and `Event Help` each author
/// `PushHeight="true"` ([`Text::push_height`]): the paragraph's `y` is its distance below the
/// bottom of the one before, which is what the original's own capture shows (a paragraph's gap
/// equals the authored `y`, `docs/ui/campaign-screens.md`, "Back and Help on the PS2, and how `Cell Help` is laid out"). Drawing each at its raw
/// `y` laid all three over each other near the panel's top. The height of a paragraph is its
/// wrapped lines (`oag_ui::font::wrap`, the wrap the renderer draws it with, over `atlas`, the
/// primary face the `small` font draws in, or over `small`'s atlas on a title that holds the
/// `small` face in a glyph slot) times the atlas's line height.
///
/// `Speed Class Help`/`Event Help` are the disc's own literal authored text
/// (`MSC_LOAD_VENOM`/`MSC_EVENT_SR`) regardless of the cell actually selected: no per-cell
/// substitution for either idstring is traced (`docs/ghidra/functions/psp-pulse-usa/race-campaign.md`),
/// so this build does not invent one.
///
/// Draw it **above** the page ([`Layers::body`]'s end): the panel's own `0xE0000000` backdrop is
/// what dims the page behind it.
#[must_use]
pub fn cell_help_draw(
    layout: &Layout,
    sprites: &dyn Fn(&str) -> Option<Placed>,
    atlas: &Atlas,
    small: Option<HelpFace>,
) -> Vec<Draw> {
    let screen = &layout.screen;
    let mut out = screen.plain_draws(sprites);
    let mut bottom = 0.0_f32;
    for text in &screen.texts {
        let Some(content) = text.string.as_deref() else {
            continue;
        };
        let top = if text.push_height {
            bottom + text.y
        } else {
            text.y
        };
        let placed = Text {
            y: top,
            ..text.clone()
        };
        let draw = text_draw(&placed, content, layout);
        match (&draw, small) {
            (
                Draw::Text {
                    scale,
                    wrap_width: Some(width),
                    ..
                },
                _,
            ) => {
                let lines = wrap(atlas, content, *scale, *width).len();
                bottom = top + lines as f32 * atlas.line_height * scale;
            }
            (
                Draw::FacedText {
                    role,
                    scale,
                    wrap_width: Some(width),
                    ..
                },
                Some(face),
            ) if role.eq_ignore_ascii_case(face.role) => {
                let lines = wrap_pens(face.atlas, content, *scale, *width, face.pens).len();
                bottom = top + lines as f32 * face.atlas.line_height * scale;
            }
            _ => bottom = top,
        }
        out.push(draw);
    }
    out
}

/// **Routes through the `Default`-role atlas when `text.font` names it** -
/// `super::footer::face_role`, the same check `NavigationLegend::draw`
/// already makes for the `Confirm`/`Back` prompts, now meaningful here too:
/// lane 7's own `Default`-role atlas (`crates/ui-screens/src/shell/fonts.rs`'s
/// `face_atlas_slot`) is a real, second, mixed-case-capable face, not the
/// upper-case-only menu atlas every campaign-screen label drew through
/// before it landed. `Speed Class`/`Line1`..`8`/`Title`/`Track Line` all
/// author `font="default"` and reach this function, so they pick it up for
/// free. **Not [`Draw::in_role`]**: that helper always hardcodes
/// `wrap_width: None`, which would silently drop the wrap width a
/// `widthlimited="true"` text (`Required`/`Required Previous` on HD) still
/// needs - this preserves `text.wrap_width` on either face instead.
pub(crate) fn text_draw(text: &Text, content: &str, layout: &Layout) -> Draw {
    let x = text.x;
    let y = text.y;
    let scale = text.scale * layout.face_scale(&text.font);
    let color = argb_to_rgba(text.color);
    let align = match text.align.to_ascii_lowercase().as_str() {
        "right" => Align::Right,
        "centre" | "center" => Align::Centre,
        _ => Align::Left,
    };
    let content = content.to_string();
    let wrap_width = text.wrap_width;
    match super::footer::face_role_in(&layout.faces, &text.font) {
        Some(role) => Draw::FacedText {
            role,
            x,
            y,
            scale,
            color,
            border: None,
            align,
            text: content,
            wrap_width,
        },
        None => Draw::Text {
            x,
            y,
            scale,
            color,
            border: None,
            align,
            text: content,
            wrap_width,
        },
    }
}
