//! Select Team over a downloadable campaign's card: `TouchTeamGrid`'s second layout, the twelve
//! HD-derived teams.
//!
//! Evidence page: `docs/ghidra/functions/vita-2048-eu-v104/team-grid.md`, "HD/Fury campaign mode".
//!
//! **Read off `FUN_81106a46`, `FUN_8110772e` and `FUN_81106580`.** Four columns by three rows of
//! `100 x 82` cells at the same anchor as the 2048 grid, row 0 at `anchor.y + 81`; a team is
//! `column * 3 + row` of the table at `0x8151ebd8`; the cell draws its `teamgrid/hd/` badge tinted
//! `White2048` over `Blue2048`, orange under the cursor. Every team is open with a package mounted.
//! With the Fury package mounted a `202 x 80` tab pair sits above the grid (`hd_logo_button`,
//! `fury_logo_button`) and switches between the HD skins and the Fury ones; with HD's alone the
//! `wipEout_HD_logo` sits there instead. The stored pick is `TeamHD` and `PlayerLiveryHD`, apart
//! from the 2048 one.
//!
//! **Ours.** The original's skin list is touch-only arrows with blank entries, over the hull. This
//! engine carries the three craft of each team (classic HD, Fury Concept, Fury Nitro), so the
//! HD tab is the classic craft and the Fury tab the Concept one, tapped again the Nitro one; the
//! shoulder buttons step the same three. The original's loyalty skins are not offered.

use oag_gameplay::cue::TouchCue;
use oag_title::{GuestRoster, TeamVariant};

use crate::pointer::{Pointer, contains};

use super::team::w2048;
use super::*;

/// The grid's columns, `0x8151ebd8`'s order: team `column * ROWS + row`.
const HD_TEAMS: [&str; 12] = [
    "Feisar",
    "Triakis",
    "Mirage",
    "Qirex",
    "Goteki",
    "Harimau",
    "Piranha",
    "EGX",
    "Auricom",
    "AG_Systems",
    "Assegai",
    "Icaras",
];
const COLUMNS: usize = 4;
const ROWS: usize = 3;

/// The anchor `TouchTeamGrid` authors.
const ANCHOR: [f32; 2] = [16.0, 94.0];
/// Mode 1's cell, `FUN_813d0254`, and the pitch `+2`.
const CELL: [f32; 2] = [100.0, 82.0];
const PITCH: [f32; 2] = [CELL[0] + 2.0, CELL[1] + 2.0];
/// Row 0 sits at `anchor.y + CELL_H - 1`.
const ROW0_Y: f32 = ANCHOR[1] + CELL[1] - 1.0;

/// A tab, `[0x7a]` x `[0x7b]`, and the step to the second one.
const TAB: [f32; 2] = [202.0, 80.0];
const TAB_STEP: f32 = TAB[0] + 2.0;
/// Where the lone HD logo is stretched without the Fury package.
const LOGO_RECT: [f32; 4] = [ANCHOR[0] + 29.0, ANCHOR[1] + 15.0, 350.0, 50.0];

const HD_TAB: &str = r"Data\FE\NewImages\teamgrid\hd\hd_logo_button.gtf";
const FURY_TAB: &str = r"Data\FE\NewImages\teamgrid\hd\fury_logo_button.gtf";
const HD_LOGO: &str = r"Data\FE\NewImages\wipEout_HD_logo.gtf";

/// The tile that opens the Fury campaign: it exists only with that package mounted.
const FURY_TILE: &str = "FE_RC_FURY";

/// The Select Team panel's rows over the HD grid, `+0x1c8` (`thrust`) the fourth.
pub(super) const ROW_LABELS: [&str; 4] = ["RC_SPEED", "RC_HANDLING", "RC_SHIELD", "RC_THRUST"];

/// What a `TeamInfo` rating's team is for the HD roster, and the `PI_TeamModel` names behind each
/// of the three craft, in `GUEST_TEAM_VARIANTS`' order.
pub const HD_RATING_MODELS: [&str; 3] = ["normal", "concept1", "nitro"];

/// The HD grid's state: which cell and craft, and whether Select Team is showing it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct HdGrid {
    /// Select Team was opened over a downloadable campaign's card.
    pub(super) open: bool,
    /// `(team, craft)` once the player has moved: `TeamHD` and `PlayerLiveryHD`.
    pub(super) choice: Option<(usize, usize)>,
    /// The stored pick the screen opens on.
    pub(super) seed: Option<(usize, usize)>,
    /// The title's guest roster, whose variants are the three craft.
    pub(super) roster: Option<&'static GuestRoster>,
}

/// Every texture the HD grid draws and no widget names.
#[must_use]
pub fn hd_team_textures() -> Vec<String> {
    HD_TEAMS
        .iter()
        .map(|team| badge(team))
        .chain([HD_TAB, FURY_TAB, HD_LOGO].map(str::to_string))
        .collect()
}

fn badge(team: &str) -> String {
    format!(r"Data\FE\NewImages\teamgrid\hd\{team}.gtf")
}

fn cell_rect(column: usize, row: usize) -> [f32; 4] {
    [
        ANCHOR[0] + column as f32 * PITCH[0],
        ROW0_Y + row as f32 * PITCH[1],
        CELL[0],
        CELL[1],
    ]
}

/// The cell's hit area, to the next cell's edge. The original tests 68 units tall here, which
/// leaves the lower part of an 82 unit cell dead.
fn hit_rect(column: usize, row: usize) -> [f32; 4] {
    let [x, y, ..] = cell_rect(column, row);
    [x, y, PITCH[0] + 1.0, PITCH[1] + 1.0]
}

fn tab_rect(second: bool) -> [f32; 4] {
    [
        ANCHOR[0] + if second { TAB_STEP } else { 0.0 },
        ANCHOR[1],
        TAB[0],
        TAB[1],
    ]
}

impl Frontend {
    /// Gives the HD grid the roster its teams' craft come from. Without it the grid has the
    /// classic craft alone and no picks are stored.
    pub fn set_hd_roster(&mut self, roster: Option<&'static GuestRoster>) {
        self.touch.hd.roster = roster;
    }

    fn hd_variants(&self) -> &'static [TeamVariant] {
        self.touch
            .hd
            .roster
            .map_or(&[], |roster| roster.variants.variants)
    }

    /// The craft word of craft `index`.
    pub(super) fn hd_label(&self, index: usize) -> &'static str {
        self.hd_variants()
            .get(index)
            .map_or("", |variant| variant.label)
    }

    /// The HD craft the player moved to on the HD grid, `(team, craft suffix)`; `None` until a
    /// move, the same contract [`Self::team_choice`] carries.
    #[must_use]
    pub fn hd_team_choice(&self) -> Option<(&'static str, &'static str)> {
        self.touch.hd.choice.map(|pick| self.hd_craft(pick))
    }

    /// The stored HD pick the screen opens on. An unknown team or suffix leaves the grid's own
    /// start, Feisar HD.
    pub fn seed_hd_team(&mut self, team: &str, suffix: &str) {
        let team = HD_TEAMS.iter().position(|name| *name == team);
        let craft = self
            .hd_variants()
            .iter()
            .position(|variant| variant.suffix == suffix);
        self.touch.hd.seed = team.map(|team| (team, craft.unwrap_or(0)));
    }

    fn hd_craft(&self, (team, craft): (usize, usize)) -> (&'static str, &'static str) {
        let suffix = self.hd_variants().get(craft).map_or("", |v| v.suffix);
        (HD_TEAMS[team], suffix)
    }

    pub(super) fn hd_shown(&self) -> (usize, usize) {
        let (team, craft) = self
            .touch
            .hd
            .choice
            .or(self.touch.hd.seed)
            .unwrap_or((0, 0));
        // A stored Fury craft without the Fury package shows as the classic one.
        (team, if self.fury_offered() { craft } else { 0 })
    }

    /// The craft whose hull the screen shows.
    pub(super) fn hd_hull(&self) -> (&'static str, &'static str) {
        self.hd_craft(self.hd_shown())
    }

    fn fury_offered(&self) -> bool {
        self.has_campaign_tier(FURY_TILE)
    }

    fn hd_land(&mut self, team: usize, craft: usize) {
        if (team, craft) != self.hd_shown() {
            self.touch.hd.choice = Some((team, craft));
            let (name, suffix) = self.hd_craft((team, craft));
            self.notes.push(format!("team: HD {name}{suffix}"));
        }
    }

    /// The craft one `by` steps of the three from `craft`; the classic one alone without Fury.
    fn hd_step(&self, craft: usize, by: usize) -> usize {
        if !self.fury_offered() {
            return 0;
        }
        (craft + by) % self.hd_variants().len().max(1)
    }

    pub(super) fn update_hd_team(&mut self, input: &mut Input) {
        let (team, mut craft) = self.hd_shown();
        let (mut column, mut row) = (team / ROWS, team % ROWS);
        for (button, dx, dy) in [
            (Button::Right, 1, 0),
            (Button::Left, COLUMNS - 1, 0),
            (Button::Down, 0, 1),
            (Button::Up, 0, ROWS - 1),
        ] {
            if input.is_pressed(button) {
                input.consume_press(button);
                column = (column + dx) % COLUMNS;
                row = (row + dy) % ROWS;
            }
        }
        for (button, by) in [(Button::R, 1), (Button::L, 2)] {
            if input.is_pressed(button) {
                input.consume_press(button);
                craft = self.hd_step(craft, by);
            }
        }
        self.hd_land(column * ROWS + row, craft);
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

    pub(super) fn hd_team_pointer(&mut self, pointer: &Pointer) {
        let Some(at) = pointer.at.filter(|_| pointer.clicked) else {
            return;
        };
        let (team, craft) = self.hd_shown();
        let cell = (0..COLUMNS)
            .flat_map(|column| (0..ROWS).map(move |row| (column, row)))
            .rfind(|&(column, row)| contains(hit_rect(column, row), at));
        if let Some((column, row)) = cell {
            self.touch_sound(TouchCue::Select);
            self.hd_land(column * ROWS + row, craft);
        } else if self.fury_offered() && contains(tab_rect(false), at) {
            self.touch_sound(TouchCue::Change);
            self.hd_land(team, 0);
        } else if self.fury_offered() && contains(tab_rect(true), at) {
            self.touch_sound(TouchCue::Change);
            self.hd_land(team, if craft == 1 { 2 } else { 1 });
        } else if self
            .tiles(w2048::TEAM)
            .iter()
            .any(|tile| tile.name == super::team::CONFIRM_TILE && contains(tile.rect, at))
        {
            self.team_done(true);
        }
    }

    pub(super) fn draw_hd_team(&self, out: &mut Vec<Draw>) {
        let (team, craft) = self.hd_shown();
        let blue = self.global_colour("Blue2048");
        let orange = self.global_colour("Orange2048");
        let white = self.global_colour("White2048");
        if let Some(screen) = self.screens.by_name(w2048::TEAM) {
            self.underlay_header_blocks(screen, blue, out);
        }
        if self.fury_offered() {
            for (second, texture) in [(false, HD_TAB), (true, FURY_TAB)] {
                let rect = tab_rect(second);
                let color = if second == (craft != 0) { orange } else { blue };
                out.push(Draw::Fill { rect, color });
                if let Some(placed) = self.placed(texture) {
                    out.push(Self::sprite_at(
                        super::team::centred(rect, placed),
                        placed,
                        white,
                    ));
                }
            }
        } else if let Some(placed) = self.placed(HD_LOGO) {
            out.push(Self::sprite_at(LOGO_RECT, placed, white));
        }
        for column in 0..COLUMNS {
            for row in 0..ROWS {
                let at = column * ROWS + row;
                let rect = cell_rect(column, row);
                let color = if at == team { orange } else { blue };
                out.push(Draw::Fill { rect, color });
                if let Some(placed) = self.placed(&badge(HD_TEAMS[at])) {
                    out.push(Self::sprite_at(
                        super::team::centred(rect, placed),
                        placed,
                        white,
                    ));
                }
            }
        }
        let (name, _) = self.hd_craft((team, craft));
        self.draw_hd_team_info(name, craft, out);
        for tile in self
            .tiles(w2048::TEAM)
            .iter()
            .filter(|tile| tile.src.is_some())
        {
            self.draw_tile(tile, blue, false, orange, out);
        }
    }
}
