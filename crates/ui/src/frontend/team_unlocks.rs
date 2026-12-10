//! What Select Team shows around unlocks: the locked craft's panel, the `NEW` badge on a
//! cell not yet looked at, and the count of them on `Home`'s Team tile.
//!
//! Evidence page: `docs/ghidra/functions/vita-2048-eu-v104/unlock-presentation.md`. All of it
//! is read off `TeamInfo_Item.cpp` (`0x810e0bf6`), `TouchTeamGrid_Item.cpp` (`0x8110700e`)
//! and the screen's update (`0x8113a3b0`), not traced live.
//!
//! The game decides which craft are locked and unseen and what their text says
//! ([`Frontend::set_team_unlocks`]); this crate keeps no save and hears what was looked at
//! through [`Frontend::take_team_seen`].
//!
//! # Chosen, not measured
//!
//! - The original previews a locked craft while a finger rests on its cell for 0.2 s. Here a
//!   click, or moving the pad cursor onto it, previews it until the cursor moves on; only an
//!   open craft becomes the choice either way.

use super::team::NATIVE_TEAMS;
use super::*;

/// The per-frame step the badge fades by on the chosen cell, `0x8110700e`'s `0.04`.
const FADE_STEP: f32 = 0.04;

/// The locked picture, `0x810e0bf6`'s quad `435 .. 947` by `20 .. 276`.
const PICTURE: [f32; 4] = [435.0, 20.0, 512.0, 256.0];
/// The centre of the `RB_LOCKED` plate (`anchor + (672, -200)`) and its height.
const PLATE_AT: [f32; 2] = [688.0, 107.0];
const PLATE_H: f32 = 44.0;
/// The plate's text scale, `0x3fb33333`.
const PLATE_SCALE: f32 = 1.4;
/// The text band under the picture: where the rating rows stand, `anchor.x + 416`.
const BAND: [f32; 4] = [432.0, 307.0, 512.0, 117.0];
/// The info text's place (`anchor + (417, 14)`) and wrap width, `0x1dd`.
const TEXT_AT: [f32; 2] = [433.0, 321.0];
const TEXT_WRAP: f32 = 477.0;
/// The big `NEW` circle over an unseen craft's hull: 128 square centred at `(510, 97)`.
const BIG_CIRCLE_AT: [f32; 4] = [446.0, 33.0, 128.0, 128.0];
const BIG_LABEL_AT: [f32; 2] = [510.0, 85.0];
/// The cell badge's label, from the cell's own corner, and its scale `0x3f333333`.
const CELL_LABEL_AT: [f32; 2] = [40.0, 23.0];
const CELL_LABEL_SCALE: f32 = 0.7;

/// The `NEW` circles: the grid's and the panel's.
const NEW_CIRCLE: &str = r"Data\FE\NewImages\teamgrid\new_circle.gtf";
const BIG_CIRCLE: &str = r"Data\FE\NewImages\big_circle.gtf";
const NEW_LABEL: &str = "ONL_CON_NEW";
const LOCKED_LABEL: &str = "RB_LOCKED";

/// A craft the profile has not opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamLock {
    /// Index into [`NATIVE_TEAMS`].
    pub team: usize,
    /// Index into `SHIP_TYPES`.
    pub craft: usize,
    /// The locked picture's texture name.
    pub image: String,
    /// The info text's string id and the number its `%d` takes.
    pub text: Option<(&'static str, u32)>,
}

/// Select Team's unlock state, held in `TouchState`.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct TeamUnlocks {
    locks: Vec<TeamLock>,
    /// Craft opened and not yet looked at, with the grid badge's alpha.
    unseen: Vec<((usize, usize), f32)>,
    /// The cell the panel shows when it is not the choice: a locked one.
    pub(super) preview: Option<(usize, usize)>,
    /// Cells whose panel was shown since the screen was entered.
    looked: Vec<(usize, usize)>,
    /// Cells to be kept as seen: what [`Frontend::take_team_seen`] hands out.
    seen: Vec<(usize, usize)>,
    /// Each craft's unlock movie, by archive entry name.
    movies: Vec<((usize, usize), String)>,
}

/// The textures Select Team draws for unlocks that no widget names.
#[must_use]
pub fn team_unlock_textures() -> Vec<&'static str> {
    vec![NEW_CIRCLE, BIG_CIRCLE]
}

impl Frontend {
    /// Gives Select Team what the profile has not opened and what it has opened but not
    /// looked at, `(team, craft)` as [`NATIVE_TEAMS`] and `SHIP_TYPES` index them.
    pub fn set_team_unlocks(&mut self, locks: Vec<TeamLock>, unseen: Vec<(usize, usize)>) {
        self.touch.team_unlocks.locks = locks;
        self.touch.team_unlocks.unseen = unseen.into_iter().map(|cell| (cell, 1.0)).collect();
    }

    /// Gives Select Team the unlock movie of every craft that has one.
    pub fn set_team_movies(&mut self, movies: Vec<((usize, usize), String)>) {
        self.touch.team_unlocks.movies = movies;
    }

    pub(super) fn team_movie(&self, team: usize, craft: usize) -> Option<String> {
        self.touch
            .team_unlocks
            .movies
            .iter()
            .find(|(cell, _)| *cell == (team, craft))
            .map(|(_, movie)| movie.clone())
    }

    /// Whether the cell is locked: the game said so through [`Self::set_team_unlocks`].
    #[must_use]
    pub fn team_cell_locked(&self, team: usize, craft: usize) -> bool {
        self.team_lock(team, craft).is_some()
    }

    /// Whether the cell is open and not yet looked at.
    #[must_use]
    pub fn team_cell_new(&self, team: usize, craft: usize) -> bool {
        self.touch
            .team_unlocks
            .unseen
            .iter()
            .any(|(cell, _)| *cell == (team, craft))
    }

    /// The cells looked at since the last call, as `(team name, craft index)`.
    pub fn take_team_seen(&mut self) -> Vec<(&'static str, usize)> {
        std::mem::take(&mut self.touch.team_unlocks.seen)
            .into_iter()
            .map(|(team, craft)| (NATIVE_TEAMS[team], craft))
            .collect()
    }

    pub(super) fn team_lock(&self, team: usize, craft: usize) -> Option<&TeamLock> {
        self.touch
            .team_unlocks
            .locks
            .iter()
            .find(|lock| (lock.team, lock.craft) == (team, craft))
    }

    /// Counts the cell the panel shows as looked at.
    pub(super) fn team_look(&mut self, cell: (usize, usize)) {
        let looked = &mut self.touch.team_unlocks.looked;
        if !looked.contains(&cell) {
            looked.push(cell);
        }
    }

    /// One tick on the chosen cell: its badge fades out.
    pub(super) fn team_fade(&mut self, chosen: (usize, usize)) {
        for (cell, alpha) in &mut self.touch.team_unlocks.unseen {
            if *cell == chosen {
                *alpha = (*alpha - FADE_STEP).max(0.0);
            }
        }
    }

    /// Another cell was chosen: a badge already fading on the old one is gone at once.
    pub(super) fn team_snap(&mut self, left: (usize, usize)) {
        for (cell, alpha) in &mut self.touch.team_unlocks.unseen {
            if *cell == left && *alpha < 1.0 {
                *alpha = 0.0;
            }
        }
    }

    /// Select Team is being left: what was looked at counts as seen from now on
    /// (`0x8113a31c`).
    pub(super) fn team_leave(&mut self) {
        let unlocks = &mut self.touch.team_unlocks;
        unlocks.preview = None;
        for cell in std::mem::take(&mut unlocks.looked) {
            if unlocks.unseen.iter().any(|(seen, _)| *seen == cell) {
                unlocks.unseen.retain(|(seen, _)| *seen != cell);
                unlocks.seen.push(cell);
            }
        }
    }

    /// The locked craft's panel, in place of the hull and the rating rows.
    pub(super) fn draw_team_locked(&self, lock: &TeamLock, out: &mut Vec<Draw>) {
        let blue = self.global_colour("Blue2048");
        let orange = self.global_colour("Orange2048");
        let white = self.global_colour("White2048");
        if let Some(placed) = self.placed(&lock.image) {
            out.push(Self::sprite_at(PICTURE, placed, [1.0; 4]));
        }
        let label = self.strings.get_or_id(LOCKED_LABEL).to_string();
        let scale = PLATE_SCALE * self.face_scale("NEOSANS_BOLD");
        // The original sizes the plate off the measured word; this front end has no glyph
        // advances, so it counts characters.
        let half = label.chars().count() as f32 * 7.0 * PLATE_SCALE + 10.0;
        out.push(Draw::Fill {
            rect: [PLATE_AT[0] - half, PLATE_AT[1], half * 2.0, PLATE_H],
            color: orange,
        });
        out.push(Draw::Text {
            x: PLATE_AT[0],
            y: PLATE_AT[1] + 4.0,
            scale,
            color: white,
            border: None,
            align: Align::Centre,
            text: label,
            wrap_width: None,
        });
        out.push(Draw::Fill {
            rect: BAND,
            color: self.global_colour("Transparent2048"),
        });
        if let Some((id, number)) = lock.text {
            out.push(Draw::Text {
                x: TEXT_AT[0],
                y: TEXT_AT[1],
                scale: self.face_scale("NEOSANS_BOLD"),
                color: blue,
                border: None,
                align: Align::Left,
                text: self
                    .strings
                    .get_or_id(id)
                    .replace("%d", &number.to_string()),
                wrap_width: Some(TEXT_WRAP),
            });
        }
    }

    /// The big `NEW` circle over the hull of a craft opened and not yet looked at.
    pub(super) fn draw_team_new_panel(&self, team: usize, craft: usize, out: &mut Vec<Draw>) {
        if !self.team_cell_new(team, craft) {
            return;
        }
        let orange = self.global_colour("Orange2048");
        if let Some(placed) = self.placed(BIG_CIRCLE) {
            out.push(Self::sprite_at(BIG_CIRCLE_AT, placed, orange));
        }
        out.push(Draw::Text {
            x: BIG_LABEL_AT[0],
            y: BIG_LABEL_AT[1],
            scale: self.face_scale("NEOSANS_BOLD"),
            color: self.global_colour("White2048"),
            border: None,
            align: Align::Centre,
            text: self.strings.get_or_id(NEW_LABEL).to_string(),
            wrap_width: None,
        });
    }

    /// The grid badge on `cell`, while it is open and unseen.
    pub(super) fn draw_team_new_cell(
        &self,
        cell: (usize, usize),
        rect: [f32; 4],
        out: &mut Vec<Draw>,
    ) {
        let Some(&(_, alpha)) = self
            .touch
            .team_unlocks
            .unseen
            .iter()
            .find(|(new, _)| *new == cell)
        else {
            return;
        };
        if alpha <= 0.0 {
            return;
        }
        let fade = |colour: [f32; 4]| [colour[0], colour[1], colour[2], colour[3] * alpha];
        if let Some(placed) = self.placed(NEW_CIRCLE) {
            let (w, h) = (placed.width as f32, placed.height as f32);
            out.push(Self::sprite_at(
                [
                    rect[0] + (rect[2] - w) * 0.5,
                    rect[1] + (rect[3] - h) * 0.5,
                    w,
                    h,
                ],
                placed,
                fade(self.global_colour("Orange2048")),
            ));
        }
        out.push(Draw::Text {
            x: rect[0] + CELL_LABEL_AT[0],
            y: rect[1] + CELL_LABEL_AT[1],
            scale: CELL_LABEL_SCALE * self.face_scale("NEOSANS_BOLD"),
            color: fade(self.global_colour("White2048")),
            border: None,
            align: Align::Centre,
            text: self.strings.get_or_id(NEW_LABEL).to_string(),
            wrap_width: None,
        });
    }

    /// The count of unseen craft on `Home`'s Team tile (`0x811271b8`), a plate pointing at
    /// `(tile.x + tile.w - 20, tile.y + 25)` (`0x810edc10`, shape 4 of `0x8105d52a`).
    pub(super) fn draw_home_team_count(&self, tile: [f32; 4], out: &mut Vec<Draw>) {
        let count = self.touch.team_unlocks.unseen.len();
        if count == 0 {
            return;
        }
        let orange = self.global_colour("Orange2048");
        let text = count.to_string();
        let (x, y) = (tile[0] + tile[2] - 20.0, tile[1] + 25.0);
        // 66 by 34 for one digit on the original's frame; wider counts are chosen.
        let half = text.len() as f32 * 6.0 + 27.0;
        let (top, bottom) = (y - 52.0, y - 18.0);
        out.push(Draw::Fill {
            rect: [x - half, top, half * 2.0, bottom - top],
            color: orange,
        });
        // The pointer: a right triangle from the plate's underside down to the anchor.
        for row in 0..18 {
            out.push(Draw::Fill {
                rect: [x, bottom + row as f32, 18.0 - row as f32, 1.0],
                color: orange,
            });
        }
        out.push(Draw::Text {
            x,
            y: top + 4.0,
            scale: self.face_scale("NEOSANS_BOLD"),
            color: self.global_colour("White2048"),
            border: None,
            align: Align::Centre,
            text,
            wrap_width: None,
        });
    }

    /// The unseen count, for tests and the draw.
    #[must_use]
    pub fn team_new_count(&self) -> usize {
        self.touch.team_unlocks.unseen.len()
    }
}
