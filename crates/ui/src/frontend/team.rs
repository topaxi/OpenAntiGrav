//! `Team_Definition.xml`'s `team` screen: which team and craft slot a
//! campaign race flies.
//!
//! # The grid is `TouchTeamGrid_Item.cpp`'s, read in Ghidra
//!
//! Evidence page: `docs/ghidra/functions/vita-2048-eu-v104/team-grid.md`.
//!
//! The XML authors only `TouchTeamGrid`'s anchor `(16, 94)`; the grid is
//! native code (`/2048/eboot-vita-2048-eu-v104.elf`, vtable `0x8150edc8`).
//! What is read off it (confidence 85, decompiled, not a trace):
//!
//! - **Layout.** The constructor `FUN_813d0254` stores a 5 (teams) by 4
//!   (craft) grid, cell `80 x 65` ([`CELL_W`], [`CELL_H`]), pitch `+2`
//!   ([`PITCH_X`], [`PITCH_Y`]). The update `FUN_8110772e` hit-tests the
//!   cells from `y = anchor.y + 64`, so the strip of five team badges
//!   sits in `anchor.y .. anchor.y + 64` and row 0 starts at `158`.
//! - **Order.** Columns are the loader's own (`FUN_81105710`): Feisar,
//!   AG Systems, Qirex, Auricom, Pir-hana ([`TEAM_COLUMNS`]); rows are
//!   `speed`, `combat`, `agility`, `prototype` (the string table beside
//!   it, [`ROW_CRAFT`]). `NATIVE_TEAMS` stays alphabetical: races use it.
//! - **Draw.** `FUN_8110700e` (the 2048 half of the draw): a cell is
//!   `Blue2048`, `Orange2048` where the cursor is, the same Blue at
//!   alpha `0x80` when locked; the craft icon (`teamgrid/*.gtf`) is
//!   centred in it tinted `White2048` (alpha `0x80` when locked); a locked
//!   cell also draws `lock.gtf` 32x32, untinted, at `(+74, +38)` from the cell's
//!   top-left, centred on the icon's own size. The badge is the team
//!   texture centred in its column.
//! - **Prototype row.** The fourth row's icon depends on the column:
//!   AG Systems `ProtoAgility`, Qirex and Auricom `ProtoCombat`, the
//!   others `ProtoSpeed` ([`craft_icon`]).
//! - **Start.** The cursor starts on column 0, row 0: Feisar Speed
//!   (the constructor), unless the `Team2048`/`PlayerLivery2048` globals
//!   name another.
//! - **Padlocks** are drawn for the cells the game names
//!   ([`Frontend::set_team_unlocks`]; the law is `oag_tables::mjolnir::campaign::unlocks`, read
//!   from `ShipModelData_IsUnlocked` `0x812d16f6`). What the panel shows for a locked craft and
//!   the `NEW` badge are [`super::team_unlocks`].
//!
//! **Not drawn, and why.**
//!
//! - **The skin list.** `teamskin_touch` authors `Colour="0x00000000"` and
//!   `ArrowTouchOnly`; the original frame shows no list at all, so none is
//!   drawn (the labelled `FE_SKIN_*` stand-in is gone). Its three values
//!   still reach no setting.
//! - **The `<Model name="ShipModel">` hull** is the composition root's:
//!   [`Frontend::team_hull`] names the craft, `oag_game::team_hull` draws it.
//! - **The tutorial bubble** (`FE_SHIP_STATS_TUT`): open, see the handover
//!   thread. The statistics panel beside the grid is [`super::team_info`].
//!
//! # Controls
//!
//! Left/Right moves the cursor along the columns; Up/Down along the rows;
//! Circle leaves the way `select_button`'s own tick does
//! (`redirect="PreviousScreen"`). Pointer: a click on a cell selects it outright, a click on
//! the confirm tick leaves the way Cross does; a click elsewhere is a no-op the same way the
//! touch grids elsewhere in this crate treat one. A pad's cursor or a click on a locked cell
//! shows its panel without choosing it; Square or the `replay_unlock` tiles play an open craft's
//! unlock movie.
//!
//! # What feeds the campaign launch
//!
//! [`Frontend::team_choice`] is `None` until the player actually moves off
//! the screen's own starting point - the same "untouched means unchanged"
//! contract [`Frontend::chosen`] (the language picker) already carries -
//! so a player who never opens `Home` never has `settings.race.team`
//! overwritten from underneath a RACE BOX choice made a previous session.
//! Once it is `Some`, `oag_game`'s composition root writes
//! [`oag_2048::race::NATIVE_TEAMS`]`[team]` into `settings.race.team` and
//! [`oag_title::TeamVariant::suffix`] into `settings.race.variant` at the
//! same point it already applies the picked language - see
//! `crate::app::session::frame`'s own comment for why that is the one
//! place both can land before the menus first read either. From there the
//! existing [`oag_title::RaceDefaults::team_variants_for`]/`combine_variant`
//! machinery `Session::launch_race` and the RACE page and a mod's race page already use
//! settles it into a real `race::Options::team`, unchanged by this module.
//! The skin list is not drawn and reaches nothing: `teamskin_touch`'s three
//! values (`1`/`2`/`3`) do not obviously map onto `race::Options::skin`'s
//! own vocabulary without more reverse-engineering, so wiring it is left as
//! a follow-up rather than guessed at.

pub(super) use oag_2048::frontend::states as w2048;
pub(super) use oag_2048::race::{NATIVE_TEAMS, SHIP_TYPE_LABELS, SHIP_TYPES, TEAM_VARIANTS};
use oag_gameplay::cue::TouchCue;

use crate::pointer::{Pointer, contains};

use super::touch::TeamPick;
use super::*;

/// The grid's anchor: `TouchTeamGrid`'s authored `x`/`y`.
const GRID_X: f32 = 16.0;
const GRID_Y: f32 = 94.0;
/// The badge strip's height: the update's hit-test starts row 0 at
/// `anchor.y + 64`.
const BADGE_H: f32 = 64.0;
/// A cell and the pitch between cells, from the constructor's own floats.
const CELL_W: f32 = 80.0;
const CELL_H: f32 = 65.0;
const PITCH_X: f32 = CELL_W + 2.0;
const PITCH_Y: f32 = CELL_H + 2.0;
const ROWS: usize = 4;

/// The columns, left to right, as `NATIVE_TEAMS` names them: the order
/// `FUN_81105710` loads the badge textures in.
pub(super) const TEAM_COLUMNS: [&str; 5] = [
    "Feisar2048",
    "AG_Systems2048",
    "Qirex2048",
    "Auricom2048",
    "Piranha2048",
];

/// Each column's badge, in [`TEAM_COLUMNS`]' order.
const TEAM_BADGES: [&str; 5] = [
    r"Data\FE\NewImages\teamgrid\Feisar.gtf",
    r"Data\FE\NewImages\teamgrid\AG_SYS.gtf",
    r"Data\FE\NewImages\teamgrid\Qirex.gtf",
    r"Data\FE\NewImages\teamgrid\Auricom.gtf",
    r"Data\FE\NewImages\teamgrid\Pir-Hana.gtf",
];

/// The six craft icons, in the order the loader stores them.
const CRAFT_ICONS: [&str; 6] = [
    r"Data\FE\NewImages\teamgrid\Speed.gtf",
    r"Data\FE\NewImages\teamgrid\Fighter.gtf",
    r"Data\FE\NewImages\teamgrid\Agility.gtf",
    r"Data\FE\NewImages\teamgrid\ProtoSpeed.gtf",
    r"Data\FE\NewImages\teamgrid\ProtoCombat.gtf",
    r"Data\FE\NewImages\teamgrid\ProtoAgility.gtf",
];

const LOCK_ICON: &str = r"Data\FE\NewImages\teamgrid\lock.gtf";

/// A row's craft, as an index into `SHIP_TYPES` (fighter, agility, speed,
/// prototype): the rows read speed, combat, agility, prototype.
const ROW_CRAFT: [usize; ROWS] = [2, 0, 1, 3];

/// Every texture the grid draws and no widget names, for the sprite
/// sheet's `extra` list - see `oag_game::boot`.
#[must_use]
pub fn team_grid_textures() -> Vec<&'static str> {
    TEAM_BADGES
        .iter()
        .chain(CRAFT_ICONS.iter())
        .copied()
        .chain([LOCK_ICON])
        .collect()
}

/// The two authored hotspots that replay the craft's unlock movie: `replay_unlock` and
/// `replay_unlock_2`.
const REPLAY_TILE: &str = "replay_unlock";

/// The authored confirm tick's name in `Team_Definition.xml`.
pub(super) const CONFIRM_TILE: &str = "select_button";

/// The icon in `row` of `column`: the prototype row's depends on the team.
fn craft_icon(column: usize, row: usize) -> &'static str {
    let index = match (row, column) {
        (0, _) => 0,
        (1, _) => 1,
        (2, _) => 2,
        (_, 1) => 5,
        (_, 2 | 3) => 4,
        _ => 3,
    };
    CRAFT_ICONS[index]
}

fn column_of(team: usize) -> usize {
    TEAM_COLUMNS
        .iter()
        .position(|name| *name == NATIVE_TEAMS[team])
        .unwrap_or(0)
}

fn team_of(column: usize) -> usize {
    NATIVE_TEAMS
        .iter()
        .position(|name| *name == TEAM_COLUMNS[column])
        .unwrap_or(0)
}

fn row_of(craft: usize) -> usize {
    ROW_CRAFT.iter().position(|c| *c == craft).unwrap_or(0)
}

/// Where the cursor starts: the first column, the first row.
fn start() -> (usize, usize) {
    (team_of(0), ROW_CRAFT[0])
}

fn cell_rect(column: usize, row: usize) -> [f32; 4] {
    [
        GRID_X + column as f32 * PITCH_X,
        GRID_Y + BADGE_H + row as f32 * PITCH_Y,
        CELL_W,
        CELL_H,
    ]
}

fn badge_rect(column: usize) -> [f32; 4] {
    [GRID_X + column as f32 * PITCH_X, GRID_Y, CELL_W, BADGE_H]
}

/// A cell's hit area: the original tests `83 x 68` on the 82x67 pitch
/// (`FUN_8110772e`), so the cells tile with no dead strip and the
/// later cell wins the one-unit overlap, as the update's loop does.
fn hit_rect(column: usize, row: usize) -> [f32; 4] {
    let [x, y, ..] = cell_rect(column, row);
    [x, y, PITCH_X + 1.0, PITCH_Y + 1.0]
}

/// The grid cell a combined craft id (`Qirex2048\3`) names, when it is one of the native craft.
pub(super) fn cell_of_craft(id: &str) -> Option<(usize, usize)> {
    let (team, suffix) = id.split_once('\\')?;
    Some((
        NATIVE_TEAMS.iter().position(|native| *native == team)?,
        TEAM_VARIANTS
            .variants
            .iter()
            .position(|variant| variant.suffix == suffix)?,
    ))
}

impl Frontend {
    /// The team and craft slot the player has moved to, once they have moved
    /// off the screen's own starting point - see the module docs for why
    /// `None` is the contract, not a missing feature.
    #[must_use]
    pub fn team_choice(&self) -> Option<(&'static str, &'static str)> {
        let (team, craft) = self.touch.team_choice?;
        Some((NATIVE_TEAMS[team], TEAM_VARIANTS.variants[craft].suffix))
    }

    /// Whether [`Self::team_hull`]'s hull sits where `Profile`'s model widget is, not Select
    /// Team's.
    #[must_use]
    pub fn hull_on_profile(&self) -> bool {
        self.machine.is(w2048::PROFILE)
    }

    /// The craft whose hull the Select Team and `Profile` screens show, `(team, craft suffix)`:
    /// `Some` only on those screens. The drawing is the composition root's
    /// (`oag_game::team_hull`); the simulation-free front end only names the
    /// craft the cursor is on.
    #[must_use]
    pub fn team_hull(&self) -> Option<(&'static str, &'static str)> {
        if self.hull_on_profile() {
            let (team, craft) = self.team_chosen();
            return Some((NATIVE_TEAMS[team], TEAM_VARIANTS.variants[craft].suffix));
        }
        if !self.machine.is(w2048::TEAM) {
            return None;
        }
        if self.touch.hd.open {
            return Some(self.hd_hull());
        }
        self.team_hull_shown()
    }

    /// The craft [`Self::team_hull`] will name on opening, while a menu that leads to Select
    /// Team is up: what the composition root loads ahead.
    #[must_use]
    pub fn team_hull_ahead(&self) -> Option<(&'static str, &'static str)> {
        [w2048::GAME_MODE_CHOICE, w2048::NEW_FE_SHELL, w2048::HOME]
            .iter()
            .any(|state| self.machine.is(state))
            .then(|| self.team_hull_shown())
            .flatten()
    }

    fn team_hull_shown(&self) -> Option<(&'static str, &'static str)> {
        let (team, craft) = self.team_shown();
        // A locked craft shows its locked picture and no hull.
        if self.team_cell_locked(team, craft) {
            return None;
        }
        Some((NATIVE_TEAMS[team], TEAM_VARIANTS.variants[craft].suffix))
    }

    /// The choice: the cell the player moved to, else the screen's starting point.
    pub(super) fn team_chosen(&self) -> (usize, usize) {
        self.touch
            .team_choice
            .or(self.touch.team_seed)
            .unwrap_or_else(start)
    }

    /// The cell the hull, panel and header describe: a previewed locked one, else the choice.
    pub(super) fn team_shown(&self) -> (usize, usize) {
        self.touch
            .team_unlocks
            .preview
            .unwrap_or_else(|| self.team_chosen())
    }

    /// The cursor lands on `cell`: an open craft is chosen, a locked one only previewed.
    fn team_land(&mut self, cell: (usize, usize)) {
        if self.team_cell_locked(cell.0, cell.1) {
            self.touch.team_unlocks.preview = Some(cell);
            return;
        }
        self.touch.team_unlocks.preview = None;
        let left = self.team_chosen();
        if left != cell {
            self.team_snap(left);
        }
        self.touch.team_choice = Some(cell);
    }

    pub(super) fn update_team(&mut self, input: &mut Input) {
        if self.touch.hd.open {
            self.update_hd_team(input);
            return;
        }
        let (team, craft) = self.team_shown();
        self.team_look((team, craft));
        self.team_fade(self.team_chosen());
        let (mut column, mut row) = (column_of(team), row_of(craft));
        let mut moved = false;
        let mut sideways = 0;
        if input.is_pressed(Button::Right) {
            input.consume_press(Button::Right);
            sideways = 1;
        } else if input.is_pressed(Button::Left) {
            input.consume_press(Button::Left);
            sideways = TEAM_COLUMNS.len() - 1;
        }
        if sideways != 0 {
            moved = true;
            column = self.step_to_shown(column, sideways, TEAM_COLUMNS.len(), |c| (c, row));
        }
        let mut vertical = 0;
        if input.is_pressed(Button::Down) {
            input.consume_press(Button::Down);
            vertical = 1;
        } else if input.is_pressed(Button::Up) {
            input.consume_press(Button::Up);
            vertical = ROWS - 1;
        }
        if vertical != 0 {
            moved = true;
            row = self.step_to_shown(row, vertical, ROWS, |r| (column, r));
        }
        if moved {
            let (team, craft) = (team_of(column), ROW_CRAFT[row]);
            self.team_land((team, craft));
            self.team_look((team, craft));
            self.notes.push(format!(
                "team: {} / {}",
                NATIVE_TEAMS[team], SHIP_TYPES[craft]
            ));
        }
        // The `replay_unlock` tiles' pad key; chosen, the original's are touch only.
        if input.is_pressed(Button::Square) {
            input.consume_press(Button::Square);
            self.replay_unlock();
            return;
        }
        // Cross and Start press the confirm tick, which the file authors as
        // `PreviousScreen` like Circle; chosen, the original's tick is touch only.
        let back = self.touch.roles.back;
        for button in [back, Button::Cross, Button::Start] {
            if input.is_pressed(button) {
                input.consume_press(back);
                input.consume_press(Button::Cross);
                input.consume_press(Button::Start);
                self.team_done(button != back);
                break;
            }
        }
    }

    /// Leaves Select Team. A pick opened by a refused launch goes on into that launch when
    /// `confirmed` and the craft is now allowed, and puts the earlier choice back when not.
    pub(super) fn team_done(&mut self, confirmed: bool) {
        self.team_leave();
        self.touch.hd.open = false;
        let pick = self.touch.team_pick.take();
        if let Some(pick) = &pick
            && !confirmed
        {
            self.touch.team_choice = pick.prior;
        }
        // A pick that goes on into its launch is heard as the launch.
        let launches = confirmed
            && pick.is_some()
            && self
                .campaign
                .events
                .get(self.campaign.selected)
                .is_some_and(|event| self.craft_refused_for(event).is_none());
        if !launches {
            self.touch_sound(TouchCue::Select);
        }
        self.redirect_touch(w2048::TEAM, CONFIRM_TILE, "PreviousScreen");
        if confirmed && pick.is_some() {
            let allowed = self
                .campaign
                .events
                .get(self.campaign.selected)
                .is_some_and(|event| self.craft_refused_for(event).is_none());
            if allowed {
                if self.campaign.card.is_some() {
                    self.press_card_button(super::event_card::Button3::Launch);
                } else {
                    self.launch_selected_event();
                }
            }
        }
    }

    /// The selected event's bar as a craft id list, while Select Team is open for a refusal.
    fn pick_bar(&self) -> &[String] {
        match (
            &self.touch.team_pick,
            self.campaign.events.get(self.campaign.selected),
        ) {
            (Some(_), Some(event)) => &event.refused_craft,
            _ => &[],
        }
    }

    fn barred(&self, team: usize, craft: usize) -> bool {
        let id = TEAM_VARIANTS
            .join
            .combine(NATIVE_TEAMS[team], TEAM_VARIANTS.variants[craft].suffix);
        self.pick_bar().contains(&id)
    }

    /// Whether the grid leaves this craft out: barred by the event that opened the screen, unless
    /// that would leave nothing to pick.
    pub(super) fn team_hidden(&self, team: usize, craft: usize) -> bool {
        self.barred(team, craft)
            && (0..TEAM_COLUMNS.len())
                .flat_map(|column| ROW_CRAFT.iter().map(move |&craft| (team_of(column), craft)))
                .any(|(team, craft)| !self.barred(team, craft))
    }

    /// `index` advanced by `by` (modulo `len`) until the cell `cell` names is shown; `index` when
    /// the whole line is hidden.
    fn step_to_shown(
        &self,
        index: usize,
        by: usize,
        len: usize,
        cell: impl Fn(usize) -> (usize, usize),
    ) -> usize {
        let mut at = index;
        for _ in 0..len {
            at = (at + by) % len;
            let (column, row) = cell(at);
            if !self.team_hidden(team_of(column), ROW_CRAFT[row]) {
                return at;
            }
        }
        index
    }

    /// Opens Select Team for a launch the event's bar refused: the cursor starts on an allowed,
    /// open craft (the refused team's own first), and the screen hides what the event bars.
    /// Returns `false` and changes nothing where the front end has no Select Team (Omega's).
    pub(super) fn open_team_pick(&mut self) -> bool {
        if self.screens.by_name(w2048::TEAM).is_none() {
            return false;
        }
        self.touch.team_pick = Some(TeamPick {
            prior: self.touch.team_choice,
        });
        let (team, craft) = self.team_chosen();
        if self.team_hidden(team, craft) {
            let order = (0..TEAM_COLUMNS.len()).map(team_of);
            let pick = std::iter::once(team)
                .chain(order)
                .flat_map(|team| ROW_CRAFT.iter().map(move |&craft| (team, craft)))
                .find(|&(team, craft)| {
                    !self.team_hidden(team, craft) && !self.team_cell_locked(team, craft)
                });
            if let Some(cell) = pick {
                self.touch.team_choice = Some(cell);
            }
        }
        self.redirect_touch(w2048::NEW_FE_SHELL, "change craft", w2048::TEAM);
        true
    }

    /// Replays the shown craft's unlock movie, `team_unlock_video`: only an open craft has
    /// the `replay_unlock` tiles.
    fn replay_unlock(&mut self) {
        let (team, craft) = self.team_shown();
        if self.team_cell_locked(team, craft) {
            return;
        }
        if let Some(movie) = self.team_movie(team, craft) {
            self.touch_sound(TouchCue::Select);
            self.team_leave();
            self.show_unlock_video(movie);
        }
    }

    /// The pointer on the team screen - a click on a cell selects its team
    /// and craft. Returns whether the
    /// screen was on to take the click at all, the same contract
    /// [`Self::touch_pointer`] carries.
    pub(super) fn team_pointer(&mut self, pointer: &Pointer) -> bool {
        if !self.machine.is(w2048::TEAM) {
            return false;
        }
        let Some(at) = pointer.at else {
            return true;
        };
        if !pointer.clicked {
            return true;
        }
        if self.touch.hd.open {
            self.hd_team_pointer(pointer);
            return true;
        }
        let cell = (0..TEAM_COLUMNS.len())
            .flat_map(|column| (0..ROWS).map(move |row| (column, row)))
            .rfind(|&(column, row)| contains(hit_rect(column, row), at));
        if let Some((column, row)) = cell {
            let (team, craft) = (team_of(column), ROW_CRAFT[row]);
            if self.team_hidden(team, craft) {
                return true;
            }
            self.touch_sound(TouchCue::Select);
            self.team_land((team, craft));
            self.team_look((team, craft));
            self.notes
                .push(format!("team: {} tapped", NATIVE_TEAMS[team]));
            self.notes
                .push(format!("team: {} tapped", SHIP_TYPES[craft]));
        } else if self
            .tiles(w2048::TEAM)
            .iter()
            .any(|tile| tile.name.starts_with(REPLAY_TILE) && contains(tile.rect, at))
        {
            self.replay_unlock();
        } else if self
            .tiles(w2048::TEAM)
            .iter()
            .any(|tile| tile.name == CONFIRM_TILE && contains(tile.rect, at))
        {
            self.team_done(true);
        }
        true
    }

    /// The badge strip and the grid, over `team`'s own header and the
    /// authored tiles `draw_screen_at` already drew.
    pub(super) fn draw_team(&self, out: &mut Vec<Draw>) {
        if self.touch.hd.open {
            self.draw_hd_team(out);
            return;
        }
        let (team, craft) = self.team_shown();
        let chosen = self.team_chosen();
        let (cursor_column, cursor_row) = (column_of(team), row_of(craft));
        let (chosen_column, chosen_row) = (column_of(chosen.0), row_of(chosen.1));
        let blue = self.global_colour("Blue2048");
        if let Some(screen) = self.screens.by_name(w2048::TEAM) {
            self.underlay_header_blocks(screen, blue, out);
        }
        let orange = self.global_colour("Orange2048");
        let white = self.global_colour("White2048");
        let half = |colour: [f32; 4]| [colour[0], colour[1], colour[2], colour[3] * 0.5];
        for (column, badge) in TEAM_BADGES.iter().enumerate() {
            if let Some(placed) = self.placed(badge) {
                out.push(Self::sprite_at(
                    centred(badge_rect(column), placed),
                    placed,
                    [1.0; 4],
                ));
            }
        }
        for column in 0..TEAM_COLUMNS.len() {
            for (row, &row_craft) in ROW_CRAFT.iter().enumerate() {
                if self.team_hidden(team_of(column), row_craft) {
                    continue;
                }
                let rect = cell_rect(column, row);
                let locked = self.team_cell_locked(team_of(column), row_craft);
                // The original paints the chosen and the pressed cell orange.
                let fill = if (column, row) == (cursor_column, cursor_row)
                    || (column, row) == (chosen_column, chosen_row)
                {
                    orange
                } else if locked {
                    half(blue)
                } else {
                    blue
                };
                out.push(Draw::Fill { rect, color: fill });
                let tint = if locked { half(white) } else { white };
                if let Some(placed) = self.placed(craft_icon(column, row)) {
                    out.push(Self::sprite_at(centred(rect, placed), placed, tint));
                }
                if locked
                    && let Some(placed) = self.placed(LOCK_ICON)
                    && let Some(icon) = self.placed(craft_icon(column, row))
                {
                    // The original centres the lock on the craft icon's own
                    // size and draws it 32x32, in `White2048` at full alpha
                    // (`FUN_8110700e`).
                    out.push(Self::sprite_at(
                        [
                            rect[0] + 74.0 - icon.width as f32 * 0.5,
                            rect[1] + 38.0 - icon.height as f32 * 0.5,
                            32.0,
                            32.0,
                        ],
                        placed,
                        white,
                    ));
                }
                if !locked {
                    self.draw_team_new_cell((team_of(column), row_craft), rect, out);
                }
            }
        }
        self.draw_team_info(team, craft, out);
        if let Some(lock) = self.team_lock(team, craft) {
            self.draw_team_locked(lock, out);
        } else {
            self.draw_team_new_panel(team, craft, out);
        }
        // The confirm tick is the one authored button with an icon; `ar_view`
        // and the two `replay_unlock` hotspots are not drawn in the original
        // frame (the latter author `Colour="0x00000000"`).
        for tile in self
            .tiles(w2048::TEAM)
            .iter()
            .filter(|tile| tile.src.is_some())
        {
            self.draw_tile(tile, blue, false, orange, out);
        }
    }
}

/// `placed`'s own size, centred in `rect`.
pub(super) fn centred(rect: [f32; 4], placed: Placed) -> [f32; 4] {
    let (w, h) = (placed.width as f32, placed.height as f32);
    [
        rect[0] + (rect[2] - w) * 0.5,
        rect[1] + (rect[3] - h) * 0.5,
        w,
        h,
    ]
}
