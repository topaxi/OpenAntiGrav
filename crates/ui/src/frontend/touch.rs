//! Wipeout 2048's touch-icon grids - `GameModeChoice` and `Home` - answering
//! a pad and a pointer, and drawn off their own `<TouchButton>` widgets.
//!
//! # What is authored, what is measured, what is chosen
//!
//! **Authored** (`NEWGUI/Definition.xml`, confidence 92): every tile's
//! size, icon texture, label id, `toggle` flag, `redirect` target
//! and `StringWidthLimit`; the header icon and title; `Blue2048`, `Grey2048`
//! and `Orange2048` as colours the skin declares. **Not the position, on
//! `GameModeChoice`:** the screen's own code overwrites it (and hides the tick
//! and an unmounted campaign's tile, and greys only the multiplayer and
//! cross-play tiles) - see [`super::mode_grid`].
//!
//! **Measured** off `data/reference/2048-frontend/08-game-mode-grid-clean.png`
//! (one Vita3K frame, confidence 80): an enabled tile is a solid square of
//! `Blue2048` (`0xff19295d` - the capture's tile pixels are exactly
//! `(25, 41, 93)`), a network-gated tile is `Grey2048` (`0xff717b96`, exactly
//! `(113, 123, 150)`) with its label still `Blue2048`, the icon is drawn at its texture's own size centred on
//! the tile (a 92px-wide glyph in a 128px texture lands 90px wide on screen),
//! and the label sits under the tile in the tile colour, its cap line 18px
//! below the tile's bottom edge, wrapped, 22px between lines. Off
//! `10-adhoc-game-list.png`: an unlabelled button (`cross.gtf`) is a box of
//! its authored 122x96 with the glyph centred, and a box that carries text
//! carries it inside, white, centred.
//!
//! **Authored, but not as a focus**: the executable's `TouchButton` item draws its fill in
//! `Orange2048` instead of `Blue2048` while the tile is pressed, latched (`toggle`) or flagged
//! by its screen (`FUN_810edc10`, `docs/ghidra/functions/vita-2048-eu-v104/pad-focus.md`).
//! **The mapping of that look onto a pad cursor is chosen, not measured**: none of the six
//! `Touch*` item classes reads a pad or the per-item focus flag, so the original's grids answer
//! touch only and draw no focus. The tile the pad is on is therefore filled in the tile's own
//! pressed colour. It shows whenever the pad is the device in use ([`TouchState::pad_cursor`]):
//! from the moment a screen is entered, so a controller player always sees where Cross lands;
//! never under a pointer, as in the original.
//!
//! # One tap on a mode tile
//!
//! `GameModeChoice`'s mode tiles are `toggle="true"` with no `redirect`;
//! an unlabelled one (`Icon_Tick.gtf`, `redirect="newFEshell"`) is
//! the tick, which the screen hides (`FUN_811241c2`), so a tap here fires the
//! tick's own `redirect` itself. **Measured on Vita3K v0.2.1 (2026-10-26, confidence 90):** one
//! touch of the SINGLE PLAYER tile, and one of the HD tile with the DLC
//! mounted, leaves the grid for the campaign map within a frame or two; the
//! tile is never left marked to wait for the tick. The pad's cross, pressed
//! after a right on the d-pad, did nothing visible: the original's grid
//! answers touch only. So a tap here chooses and fires the tick at once; the
//! tick is not drawn or hit-tested on this page. The pad is
//! this build's own (cursor and cross, **chosen, not measured**) and takes
//! the same one-press path. This replaces an earlier two-tap reading taken
//! off the screen file's shape. `Home`'s five tiles each carry their own
//! `redirect` and leave on the tap.
//!
//! Only `FE_SP_CAMPAIGN` can be confirmed here: the HD and Fury
//! tiles (v1.04) lead to another title's campaigns, and online, ad-hoc and
//! cross-play are network sessions this build does not have. Confirming one
//! of those says so in a note and stays.
//!
//! # Tiles the disc does not author: our rows on the grid
//!
//! **This build's own, not on the disc**, and the one place this module
//! adds to what the file draws. 2048 ships no race box and no
//! `CellMode_Definition.xml` - its front end is the campaign map and the
//! network modes - and every other title in this project reaches this
//! build's own race box, the pages mods attach under it and MULTIPLAYER from
//! its own front end. Each such row is an [`ExtraTile`], labelled as the menu
//! tree labels it, and goes to one of two places:
//!
//! - **On a disc tile's place** ([`ExtraTile::replaces`], title data:
//!   `oag_title::OriginalRow::tile`): MULTIPLAYER stands where ADHOC is and keeps its
//!   glyph, RACEBOX where CROSS-PLAY is with our own drawing
//!   ([`ExtraTile::icon`]). It takes that tile's rect, label place, position in
//!   the pad's order and colour, and is enabled. Which screen shows the tile is
//!   the disc's own layout ([`super::mode_grid`]).
//! - **In the left column** otherwise: a row that replaces no tile (REPLAYS, a
//!   mod's), or whose tile the mounted disc does not author. Drawn as the
//!   labelled 122x96 box the disc's own game-list screen authors for a text
//!   button - an authored shape holding an unauthored destination - stacked from
//!   the top ([`EXTRA_TILES`], **chosen, not measured**, clear of the v1.04
//!   grid's columns from x=228; a fifth box has no slot and is dropped with a
//!   warning). The pad's up and down stay within the column or within the grid.
//!   Left off a grid row's first tile goes to the box level with it, and right or
//!   left off a box to the grid tile beside it or at the far end.
//!
//! A compare shot leaves them all out (`oag-game --original-menu`), so the
//! disc's own tiles, ADHOC and CROSS-PLAY included, draw and answer as authored.
//!
//! An [`ExtraTile::icon`] is a vector drawing rasterised at load to a short
//! ladder of sizes; [`Frontend::set_pixels_per_unit`] picks the one the window
//! draws at.

use crate::pointer::{Pointer, contains};
use crate::screen::{Screen, TouchButton, argb_to_rgba, parse_argb};
use oag_gameplay::cue::TouchCue;

use super::*;

use oag_2048::frontend::states as w2048;

/// A screen's tick is authored 122 by 96; the profile's arrows are 64 wide and
/// the `team` hotspots 428 by 120 and 280 by 40.
fn is_tick_sized(rect: [f32; 4]) -> bool {
    (100.0..=130.0).contains(&rect[2]) && (80.0..100.0).contains(&rect[3])
}
/// The `<Screen>` around a sub-screen that authors its header and tick: `Profile`'s pages
/// sit in `profileshell`.
pub(super) fn shell_of(name: &str) -> Option<&'static str> {
    matches!(name, w2048::PROFILE | w2048::PROFILE_STATS).then_some("profileshell")
}

/// From the tile's bottom edge to the label's cap line. Measured - see the
/// module docs. The 22 units between a wrapped label's lines is not a
/// constant here: it is the face's own 37-unit line height at
/// [`LABEL_SCALE`], which the renderer's wrapping already steps by.
const LABEL_GAP: f32 = 18.0;
/// What a `smalltext="true"` tile's label measures against the others' size, and how far under
/// the tile its cap line stands. **Measured**, one Vita3K frame of 2048's pause screen, the
/// OPTIONS and PHOTO MODE tiles (95 wide): the caps are 11 units tall and 58 and 85 wide
/// (`OPTIONS`, `PHOTO MODE`) where this build's regular label draws 16 tall and 89 and 129 wide
/// (0.65 to 0.69), the cap line 13 under the tile's bottom edge against 18. Confidence 80.
pub(super) const SMALL_LABEL_RATIO: f32 = 0.655;
pub(super) const SMALL_LABEL_GAP: f32 = 13.0;
/// The label's scale against the `Default` face. `NEOSANS_BOLD_LARGE.fnt`
/// is 37 units tall per line; the capture's label caps are 16 units and its
/// header caps (`scale="1.0"`, the same face) 27, so the label draws at
/// their ratio. Measured, one capture.
pub(super) const LABEL_SCALE: f32 = 16.0 / 27.0;
/// How wide a capital of the `Default` face is at [`LABEL_SCALE`], for fitting a long word in a
/// text button: `MULTIPLAYER` drew about 135 units wide there. **Chosen, not measured**
/// (one screenshot, 11 capitals).
const CAPITAL_WIDTH: f32 = 12.4;
/// How far above the cap line the `Default` face's pen sits at scale 1:
/// the header's own `y="30"` puts its caps at 40 on the capture. Measured.
pub(super) const PEN_ABOVE_CAPS: f32 = 10.0;

/// A tile's label under its box: centred on the tile, the cap line [`LABEL_GAP`] below its
/// bottom edge, wrapped at `wrap`, in `color`. The one place the touch idiom's label sits, for
/// every screen that draws `<TouchButton>` tiles. A `small` label (`smalltext="true"`) is
/// [`SMALL_LABEL_RATIO`] of the size and [`SMALL_LABEL_GAP`] below.
#[must_use]
pub fn label_under_tile(
    rect: [f32; 4],
    text: String,
    color: [f32; 4],
    wrap: Option<f32>,
    small: bool,
    face: Option<&'static str>,
) -> Draw {
    let (ratio, gap) = if small {
        (SMALL_LABEL_RATIO, SMALL_LABEL_GAP)
    } else {
        (1.0, LABEL_GAP)
    };
    let scale = LABEL_SCALE * ratio;
    let x = rect[0] + rect[2] * 0.5;
    let y = rect[1] + rect[3] + gap - PEN_ABOVE_CAPS * scale;
    match face {
        // The face is its own size: its line is the same share of the `Default` one as
        // [`LABEL_SCALE`].
        Some(role) => Draw::FacedText {
            role,
            x,
            y,
            scale: ratio,
            color,
            border: None,
            align: Align::Centre,
            text,
            wrap_width: wrap,
        },
        None => Draw::Text {
            x,
            y,
            scale,
            color,
            border: None,
            align: Align::Centre,
            text,
            wrap_width: wrap,
        },
    }
}

/// What a confirmed tap asked the composition root for - see
/// [`Frontend::launch`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Launch {
    /// A campaign event by its `SP.xml` instance name: the map's own
    /// `redirect="Launch 2048"`, resolved by `oag_raceplay::load_event`.
    Event(String),
    /// A downloadable campaign's cell by its `PI_Cell` name (`grid0_3_1`): a
    /// node of one of [`super::Tier`]'s maps, resolved against the grids the
    /// boot read.
    Cell(String),
    /// A page of this build's menu tree, by id: what one of [`ExtraTile`]s opens (the race
    /// box's `race`, a mod's page, `multiplayer`).
    Page(String),
}

/// One of this build's own tiles on `GameModeChoice`, in the terms the
/// composition root fills it: a label already resolved through the
/// project's own string table, and where it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraTile {
    pub label: String,
    pub launch: Launch,
    /// The `idstring` of the disc tile whose place this row takes, where the
    /// title names one (`oag_title::OriginalRow`).
    pub replaces: Option<&'static str>,
    /// Our own drawing in place of the replaced tile's glyph.
    pub icon: Option<oag_title::main_menu::TileIcon>,
    /// The disc screen whose row of tiles this one follows
    /// (`oag_title::ScreenTile`); `None` is `GameModeChoice`.
    pub screen: Option<&'static str>,
}

/// The sizes an [`ExtraTile::icon`] is rasterised at, as pixels per layout unit:
/// 544p, 720p, 816p, 1080p, 1440p and 2160p windows.
pub const ICON_DENSITIES: [f32; 6] = [1.0, 1.33, 1.5, 2.0, 2.65, 4.0];

/// The sheet key of `icon`'s raster at `ICON_DENSITIES[step]`.
#[must_use]
pub fn icon_key(icon: &str, step: usize) -> String {
    format!("{icon}@{step}")
}

/// What a row too long for the screen at the disc's pitch keeps free at each side.
/// **Chosen, not measured**: the disc authors no row that long.
const ROW_MARGIN: f32 = 20.0;

/// Where the column's tiles sit, in the order [`Frontend::set_extra_tiles`]
/// was given them. **Chosen, not measured** - see the module docs. The
/// 122x96 is the tick's own authored size; the 20-unit gap between them
/// is this build's. Stacked in the left column, clear of the v1.04 grid's
/// three columns that start at x=228.
pub const EXTRA_TILES: [[f32; 4]; 4] = [
    [16.0, 110.0, 122.0, 96.0],
    [16.0, 226.0, 122.0, 96.0],
    [16.0, 342.0, 122.0, 96.0],
    [16.0, 458.0, 122.0, 80.0],
];

/// Where the touch front end is: which tile the pad is on, which mode has
/// been chosen, and what a confirmed tap asked the composition root for.
/// What a Select Team opened by a refused launch remembers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TeamPick {
    /// The choice before the screen moved the cursor to an allowed craft; Circle puts it back.
    pub(super) prior: Option<(usize, usize)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TouchState {
    /// Index into the current screen's [`Frontend::tiles`], in that order.
    pub selected: usize,
    /// The `idstring` of the toggle tile last tapped on `GameModeChoice`.
    pub chosen_mode: Option<String>,
    /// Whether the pad is the device in use: the focused tile is filled in
    /// `Orange2048` then, on every screen from its first frame. Set by any pad
    /// press and by [`Frontend::set_pad_driving`], cleared by a pointer that
    /// moves or clicks. The original's touch grids draw no focus at all (see
    /// the module docs).
    pub pad_cursor: bool,
    /// `2048extras` has no base manual, see [`Frontend::set_release_serial`].
    pub(super) extras_manual_hidden: bool,
    /// Keep the original's own set of controls, for a frame compared against it: no pad focus
    /// and none of this build's additions, see [`Frontend::use_original_controls`].
    pub original_controls: bool,
    /// The screen and back stack to come back to from a page opened by a settings panel, see
    /// [`Frontend::return_to_mode_grid`].
    pub(super) page_return: Option<(String, Vec<String>)>,
    /// The menu page that stands for the disc's OPTIONS panels.
    options_page: Option<&'static str>,
    /// What a confirmed tap asked for, once one has. Read by the
    /// composition root through [`Frontend::launch`].
    pub launch: Option<Launch>,
    /// This build's own tiles, see [`ExtraTile`]. Empty until the
    /// composition root supplies them, which draws the grid as the file
    /// authors it and nothing more.
    pub extra: Vec<ExtraTile>,
    /// Window pixels per layout unit, for choosing an icon's raster. Zero until
    /// [`Frontend::set_pixels_per_unit`], read as one.
    pub pixels_per_unit: f32,
    /// The pad buttons that leave a screen and open Home, see [`Frontend::set_roles`].
    pub roles: crate::roles::Roles,
    /// Screens left through [`Frontend::redirect_touch`], most recent last -
    /// what a `redirect="PreviousScreen"` tap pops. `Manual3D`'s own tick and
    /// `Team_Definition.xml`'s `select_button` both author that literal
    /// target rather than a screen name, which is Wipeout 2048's own "back"
    /// gesture and not one this build had a stack for until `Home`'s five
    /// destinations needed to leave the way they arrived. Never pushed by
    /// `newFEshell`'s own pad-driven Home/GameModeChoice hop, which fires
    /// directly and does not go through `redirect_touch` - so it never grows
    /// on ordinary campaign play, only while a player is under `Home`.
    pub history: Vec<String>,
    /// `Team_Definition.xml`'s own grid: `(team index, craft-slot index)`
    /// into [`oag_2048::race::NATIVE_TEAMS`]/`SHIP_TYPES`. `None` until the
    /// player moves off the screen's own starting point - see
    /// [`Frontend::team_choice`]'s own doc for why that is the contract.
    pub team_choice: Option<(usize, usize)>,
    /// The cell the screen opens on before the player moves off it: the craft the profile
    /// already flies ([`Frontend::seed_craft`]). Never a choice: [`Frontend::team_choice`] stays
    /// `None` until a move.
    pub(super) team_seed: Option<(usize, usize)>,
    /// The HD-derived roster's grid, see [`super::team_hd`].
    pub(super) hd: super::team_hd::HdGrid,
    /// Set while Select Team is open because the selected event refused the player's craft: the
    /// screen hides the craft the event bars, and confirming launches the event.
    pub(super) team_pick: Option<TeamPick>,
    /// The unlock cards and the movie replay, see `wipeout2048::unlock_cards`.
    pub(super) cards: super::wipeout2048::CardQueue,
    /// The rank the map's badge strip shows, see [`super::profile_strip`].
    pub(super) profile_rank: Option<super::ProfileRank>,
    /// The name `Profile`'s panel prints ([`Frontend::set_player_name`]).
    pub(super) player_name: String,
    /// What the profile has not opened and not looked at, see [`super::team_unlocks`].
    pub(super) team_unlocks: super::team_unlocks::TeamUnlocks,
    /// Every craft's `<FE>` ratings for the Select Team panel - see
    /// [`Frontend::set_team_ratings`]. Empty draws no rows.
    pub team_ratings: Vec<super::team_info::TeamRating>,
    /// `OptionsCamera`'s own choice - see [`Frontend::camera_choice`].
    pub camera_choice: Option<u8>,
    /// `OptionsAudio`'s `Music Volume` - see [`Frontend::music_choice`].
    pub music_choice: Option<u32>,
    /// `OptionsAudio`'s `SFX Volume` - see [`Frontend::sfx_choice`].
    pub sfx_choice: Option<u32>,
    /// The music order in the settings, `true` for random - see [`Frontend::set_music_order`].
    pub music_order_saved: bool,
    /// The one picked on `OptionsAudio` - see [`Frontend::music_order_choice`].
    pub music_order_choice: Option<bool>,
    /// Which of `OptionsAudio`'s rows Up/Down last focused: `0` music,
    /// `1` SFX, `2` the music order toggles.
    pub audio_slider: usize,
    /// `OptionsCamera`'s SCREEN SIZE control - see [`Frontend::set_screen_size`].
    pub screen_size: Option<super::options2048::ScreenSize>,
    /// Which of `OptionsCamera`'s two controls Up/Down last focused: `0` the camera list, `1`
    /// SCREEN SIZE.
    pub camera_row: usize,
    /// `OptionsControls`' `Motion Sensor` list. Drawn and cycled; not wired
    /// to any setting - see `frontend::options2048`'s module doc.
    pub controls_index: usize,
    /// `OptionsPilot`'s own choice - see [`Frontend::pilot_choice`].
    pub pilot_choice: Option<u8>,
    /// What those controls hold on a fresh install - see [`Frontend::set_option_defaults`].
    pub option_defaults: Option<super::options2048::OptionDefaults>,
}

/// What a tap on a tile does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Action {
    /// Marks the tile chosen; the screen's tick leaves. `GameModeChoice`.
    Toggle(String),
    /// Leaves for a screen by name.
    Redirect(String),
    /// Leaves the front end with a request for the composition root.
    Launch(Launch),
}

/// One tile as drawn and hit-tested: an authored `<TouchButton>` or one of
/// this build's own, in one shape so the cursor cannot land on one list and
/// the tap fire on another.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Tile {
    pub(super) rect: [f32; 4],
    /// The icon's texture name, as the widget spells it.
    pub(super) src: Option<String>,
    /// The sheet key of a drawing of ours, drawn over the whole tile in place of `src`.
    icon: Option<&'static str>,
    /// One of this build's left-column boxes, which up and down do not leave.
    column: bool,
    /// The label, already resolved to text.
    label: Option<String>,
    /// `StringWidthLimit`.
    wrap: Option<f32>,
    /// Whether the label is drawn inside the box (a text button) rather
    /// than under it (an icon tile).
    label_inside: bool,
    /// The icon's modulating colour.
    color: [f32; 4],
    /// A button with no box, its glyph tinted by this colour (`Profile`'s arrows).
    bare: Option<[f32; 4]>,
    /// The glyph is drawn mirrored.
    mirrored: bool,
    pub(super) action: Action,
    /// What to say in a note about this tile.
    pub(super) name: String,
    /// Its confirm leads nowhere this build has (a network session, a screen it does not load):
    /// drawn `Grey2048`, skipped by the pad, answering no tap.
    pub(super) disabled: bool,
}

impl Frontend {
    /// What the front end has asked the composition root to open, if
    /// anything. `Some` only once [`Frontend::is_finished`] is, on a title
    /// whose front end fires `Launch 2048` rather than `Launch Game`.
    #[must_use]
    pub fn launch(&self) -> Option<&Launch> {
        self.touch.launch.as_ref()
    }

    /// The mode chosen on `GameModeChoice`, by its `idstring`.
    #[must_use]
    pub fn chosen_mode(&self) -> Option<&str> {
        self.touch.chosen_mode.as_deref()
    }

    /// Keeps to the original's own controls from here on (`--original-menu`): no pad focus, no
    /// house on the mode grid and no button hints.
    pub fn use_original_controls(&mut self) {
        self.touch.original_controls = true;
        self.touch.options_page = None;
    }

    /// Has a tile that leads to the disc's OPTIONS panels open the page `page` of this
    /// build's menus instead.
    pub fn set_options_page(&mut self, page: &'static str) {
        self.touch.options_page = Some(page);
    }

    /// Gives `GameModeChoice` this build's own tiles - see the module docs.
    /// At most [`EXTRA_TILES`]`.len()` rows that replace no tile are placed;
    /// the rest are dropped with a note rather than drawn on top of each other.
    pub fn set_extra_tiles(&mut self, tiles: Vec<ExtraTile>) {
        let column = tiles
            .iter()
            .filter(|tile| tile.screen.is_none() && tile.replaces.is_none())
            .count();
        if column > EXTRA_TILES.len() {
            self.notes.push(format!(
                "{column} extra tiles offered for the column, {} placed: only that many \
                 positions are chosen",
                EXTRA_TILES.len()
            ));
        }
        self.touch.extra = tiles;
    }

    /// Puts each of `ours` after the last labelled tile of the screen, at the pitch of the
    /// last two, and before the unlabelled tick the pad leaves by. A row that would then
    /// leave the screen closes up to fit it. A row of fewer than two tiles to read a pitch
    /// from takes none.
    fn follow_the_row<'a>(&self, tiles: &mut Vec<Tile>, ours: impl Iterator<Item = &'a ExtraTile>) {
        for extra in ours {
            let row: Vec<usize> = (0..tiles.len())
                .filter(|&at| tiles[at].label.is_some())
                .collect();
            let [.., before, last] = row[..] else {
                continue;
            };
            let [x, y, width, height] = tiles[last].rect;
            let pitch = x - tiles[before].rect[0];
            if pitch <= 0.0 {
                continue;
            }
            let next = if x + pitch + width <= self.space().size.0 {
                x + pitch
            } else {
                // The whole row, ours included, closes up to an equal pitch across the screen.
                let pitch = (self.space().size.0 - 2.0 * ROW_MARGIN - width) / row.len() as f32;
                for (slot, &at) in row.iter().enumerate() {
                    tiles[at].rect[0] = ROW_MARGIN + slot as f32 * pitch;
                }
                ROW_MARGIN + row.len() as f32 * pitch
            };
            tiles.insert(
                last + 1,
                Tile {
                    rect: [next, y, width, height],
                    src: None,
                    icon: extra.icon.map(|icon| icon.key),
                    label: Some(extra.label.clone()),
                    wrap: tiles[last].wrap,
                    label_inside: false,
                    color: [1.0; 4],
                    bare: None,
                    mirrored: false,
                    action: Action::Launch(extra.launch.clone()),
                    name: extra.label.clone(),
                    disabled: false,
                    column: false,
                },
            );
        }
    }

    /// Window pixels per layout unit, for the raster of an icon of our own.
    pub fn set_pixels_per_unit(&mut self, pixels: f32) {
        self.touch.pixels_per_unit = pixels;
    }

    /// Every tile on screen `name`: the authored buttons, with this build's rows
    /// on the ones they replace, then its column on `GameModeChoice`.
    pub(super) fn tiles(&self, name: &str) -> Vec<Tile> {
        let Some(screen) = self.screens.by_name(name) else {
            return Vec::new();
        };
        let extra: Vec<&ExtraTile> = self
            .touch
            .extra
            .iter()
            .filter(|tile| {
                tile.screen
                    .map_or(name == w2048::GAME_MODE_CHOICE, |screen| name == screen)
            })
            .collect();
        let mut placed = vec![false; extra.len()];
        let shell = shell_of(name).and_then(|shell| self.screens.by_name(shell));
        let mut tiles: Vec<Tile> = screen
            .touch_buttons
            .iter()
            .chain(shell.into_iter().flat_map(|shell| &shell.touch_buttons))
            .filter_map(|button| {
                let tile = self.authored_tile(name, button)?;
                let Some(at) = extra.iter().position(|extra| {
                    extra.replaces.is_some() && extra.replaces == button.idstring.as_deref()
                }) else {
                    return Some(tile);
                };
                placed[at] = true;
                let ours = &extra[at];
                Some(Tile {
                    label: Some(ours.label.clone()),
                    action: Action::Launch(ours.launch.clone()),
                    name: ours.label.clone(),
                    disabled: false,
                    icon: ours.icon.map(|icon| icon.key),
                    ..tile
                })
            })
            .collect();
        self.lay_out_extras(&mut tiles);
        self.follow_the_row(
            &mut tiles,
            extra.iter().filter(|tile| tile.screen.is_some()).copied(),
        );
        let column = extra
            .iter()
            .zip(&placed)
            .filter_map(|(extra, placed)| (!placed && extra.screen.is_none()).then_some(*extra));
        for (extra, rect) in column.zip(EXTRA_TILES) {
            tiles.push(Tile {
                rect,
                src: None,
                icon: None,
                label: Some(extra.label.clone()),
                wrap: Some(rect[2] - 8.0),
                label_inside: true,
                color: [1.0; 4],
                bare: None,
                mirrored: false,
                action: Action::Launch(extra.launch.clone()),
                name: extra.label.clone(),
                disabled: false,
                column: true,
            });
        }
        tiles
    }

    /// `None` for a button the original hides on this screen.
    fn authored_tile(&self, screen: &str, button: &TouchButton) -> Option<Tile> {
        let rect = if screen == w2048::GAME_MODE_CHOICE {
            self.mode_button_rect(button)?
        } else {
            tile_rect(button)
        };
        let label = button
            .idstring
            .as_deref()
            .map(|id| self.strings.get_or_id(id).to_string())
            .or_else(|| button.string.clone());
        let name = button
            .idstring
            .clone()
            .or_else(|| button.name.clone())
            .unwrap_or_else(|| "confirm".to_string());
        let action = match (&button.idstring, &button.redirect) {
            (Some(id), _) if button.toggle => Action::Toggle(id.clone()),
            (_, Some(target)) => match self.touch.options_page {
                Some(page) if target == w2048::OPTIONS_CAMERA => {
                    Action::Launch(Launch::Page(page.to_string()))
                }
                _ => Action::Redirect(target.clone()),
            },
            _ => Action::Toggle(name.clone()),
        };
        let disabled = self.leads_nowhere(screen, &action);
        Some(Tile {
            rect,
            src: button.src.clone(),
            icon: None,
            column: false,
            label,
            wrap: button.string_width_limit,
            label_inside: false,
            color: argb_to_rgba(button.color),
            bare: button
                .bare
                .then(|| argb_to_rgba(button.detail_colour.unwrap_or(button.color))),
            mirrored: button.mirrored,
            action,
            name,
            disabled,
        })
    }

    /// Whether a tap on a tile with `action` on `screen` could go anywhere: a mode this build
    /// has no map or session for, or a redirect to a screen it does not load. **Chosen, not
    /// measured**: the original greys only the multiplayer and cross-play modes
    /// ([`super::mode_grid`], where `adhoc` stays the enabled blue, so it is not listed here);
    /// the other tiles listed are screens it has and this build does not, and a tile that
    /// does nothing is drawn as one that cannot be pressed.
    fn leads_nowhere(&self, screen: &str, action: &Action) -> bool {
        match action {
            Action::Toggle(id) => {
                screen == w2048::GAME_MODE_CHOICE
                    && !matches!(id.as_str(), "FE_SP_CAMPAIGN" | "FE_ADHOC")
                    && !self.has_campaign_tier(id)
            }
            Action::Redirect(target) => {
                target != "PreviousScreen" && !self.machine.contains(target)
            }
            Action::Launch(_) => false,
        }
    }

    /// The pad on a touch grid.
    pub(super) fn update_touch(&mut self, input: &mut Input) {
        let Some(current) = self.machine.current().map(str::to_string) else {
            return;
        };
        // The shell's own `<TouchHomeButton>` (`redirect="Home"`,
        // `moderedirect="GameModeChoice"`) is a 44-unit icon at `(16, 16)`
        // with no authored size, so it has no tile to point at yet; its
        // two targets are on the pad instead. **Which buttons is chosen,
        // not measured**: the widget names no button at all.
        if current == w2048::NEW_FE_SHELL {
            if self.event_card_open() {
                self.update_event_card(input);
                return;
            }
            if self.leave_hosted_map(input) {
                return;
            }
            for (button, target) in [
                (self.touch.roles.help, w2048::HOME),
                (self.touch.roles.back, w2048::GAME_MODE_CHOICE),
            ] {
                if input.is_pressed(button) {
                    input.consume_press(button);
                    self.notes
                        .push(format!("{current}: {button:?} pressed, firing {target}"));
                    if target == w2048::HOME {
                        self.open_home(&current);
                    } else {
                        self.touch_sound(TouchCue::Select);
                        self.open_mode_grid();
                    }
                    return;
                }
            }
            self.update_campaign_map(input);
            return;
        }
        if current == w2048::GAME_MODE_CHOICE
            && self.grid_has_home()
            && input.take(self.touch.roles.help)
        {
            self.notes
                .push(format!("{current}: help pressed, firing {}", w2048::HOME));
            self.open_home(&current);
            return;
        }
        let tiles = self.tiles(&current);
        let count = tiles.len();
        if count == 0 {
            return;
        }
        self.touch.selected = self.touch.selected.min(count - 1);
        if tiles[self.touch.selected].disabled
            && let Some(live) = (0..count).find(|&at| !tiles[at].disabled)
        {
            self.touch.selected = live;
        }
        let step = |from: usize, forward: bool| {
            (1..count)
                .map(|by| {
                    if forward {
                        (from + by) % count
                    } else {
                        (from + count - by) % count
                    }
                })
                .find(|&at| !tiles[at].disabled)
        };
        if input.is_pressed(Button::Right) {
            input.consume_press(Button::Right);
            self.touch.pad_cursor = true;
            let by_index = step(self.touch.selected, true);
            self.touch.selected = column_neighbour(&tiles, self.touch.selected, true)
                .or(by_index)
                .unwrap_or(self.touch.selected);
        } else if input.is_pressed(Button::Left) {
            input.consume_press(Button::Left);
            self.touch.pad_cursor = true;
            let by_index = step(self.touch.selected, false);
            self.touch.selected = column_neighbour(&tiles, self.touch.selected, false)
                .or(by_index)
                .unwrap_or(self.touch.selected);
        } else if input.is_pressed(Button::Down) || input.is_pressed(Button::Up) {
            let down = input.is_pressed(Button::Down);
            input.consume_press(if down { Button::Down } else { Button::Up });
            self.touch.pad_cursor = true;
            let from_column = tiles[self.touch.selected].column;
            let rects: Vec<[f32; 4]> = tiles
                .iter()
                .map(|tile| {
                    // Up and down stay in the column or in the grid.
                    if tile.disabled || tile.column != from_column {
                        [f32::NAN; 4]
                    } else {
                        tile.rect
                    }
                })
                .collect();
            if let Some(next) = vertical_neighbour(&rects, self.touch.selected, down) {
                self.touch.selected = next;
            }
        } else if input.is_pressed(Button::Cross) || input.is_pressed(Button::Start) {
            input.consume_press(Button::Cross);
            input.consume_press(Button::Start);
            self.touch.pad_cursor = true;
            self.activate_touch(&current, self.touch.selected);
        } else if self.touch.roles.back_pressed(input) {
            self.touch.roles.take_back(input);
            self.touch.pad_cursor = true;
            self.go_back(&current, &tiles);
        }
    }

    /// Back on a grid: the screen's own tick - the unlabelled button the file
    /// authors at the bottom right, which `Home` and the sub-screens leave by -
    /// else the way the screen was entered by (`PreviousScreen`'s stack).
    /// **Chosen, not measured**: the original's grids answer touch only.
    fn go_back(&mut self, current: &str, tiles: &[Tile]) {
        // The root grid: its own tick is the hidden confirm, and nothing is behind it.
        if current == w2048::GAME_MODE_CHOICE {
            return;
        }
        let tick = tiles.iter().find(|tile| {
            tile.label.is_none()
                && is_tick_sized(tile.rect)
                && matches!(tile.action, Action::Redirect(_))
        });
        if let Some(tick) = tick
            && let Action::Redirect(target) = tick.action.clone()
        {
            let label = tick.name.clone();
            self.touch_sound(TouchCue::Select);
            self.redirect_touch(current, &label, &target);
        } else if !self.touch.history.is_empty() {
            self.touch_sound(TouchCue::Select);
            self.redirect_touch(current, "Back", "PreviousScreen");
        }
    }

    /// The buttons the pad leaves a screen on and opens Home on, from
    /// `oag_title::Title::menu_buttons`.
    pub fn set_roles(&mut self, roles: crate::roles::Roles) {
        self.touch.roles = roles;
    }

    /// The pad is the device in use, or is not (the composition root's read
    /// of which device spoke last). Drives the focus fill on the touch grids.
    pub fn set_pad_driving(&mut self, driving: bool) {
        self.touch.pad_cursor = driving;
        if !driving {
            self.campaign.cursor.hide();
        }
    }

    /// Back to the first tile: a screen was left or entered. Which device is
    /// in use does not change with the screen.
    pub(super) fn reset_touch_cursor(&mut self) {
        self.touch.selected = 0;
    }

    /// Where `current`'s own `confirmButton` leads, when it authors one: the
    /// tick the original hides, fired for it by a tap on a mode.
    fn confirm_target(&self, current: &str) -> Option<String> {
        self.screens
            .by_name(current)?
            .touch_buttons
            .iter()
            .find(|button| button.name.as_deref() == Some("confirmButton"))?
            .redirect
            .clone()
    }

    /// A tap or a press on tile `at` of screen `current`.
    fn activate_touch(&mut self, current: &str, at: usize) {
        let tiles = self.tiles(current);
        let Some(tile) = tiles.get(at) else {
            return;
        };
        let label = tile.name.clone();
        self.touch_sound(TouchCue::Select);
        match tile.action.clone() {
            Action::Toggle(id) => {
                // One tap, measured on Vita3K (see the module docs): a mode
                // tile chooses and leaves at once, through the screen's own
                // tick. **Only on `GameModeChoice`**: every other screen this
                // build reaches generically may carry its own label-less
                // `Action::Redirect` tiles for an unrelated purpose -
                // `Team_Definition.xml`'s `replay_unlock`/`replay_unlock_2`
                // are exactly that, and without this guard a tap on any of
                // its toggle buttons would silently fire one of them instead
                // of simply choosing.
                if current == w2048::GAME_MODE_CHOICE
                    && let Some(target) = self.confirm_target(current)
                {
                    self.touch.chosen_mode = Some(id);
                    self.notes
                        .push(format!("{current}: {label} chosen, confirming"));
                    self.redirect_touch(current, &label, &target);
                    return;
                }
                self.touch.chosen_mode = Some(id);
                self.notes.push(format!("{current}: {label} chosen"));
            }
            Action::Redirect(target) => self.redirect_touch(current, &label, &target),
            Action::Launch(launch) => {
                // A page opened off a screen other than the mode grid comes back to it.
                if current != w2048::GAME_MODE_CHOICE {
                    self.touch.page_return =
                        Some((current.to_string(), self.touch.history.clone()));
                }
                self.notes.push(format!(
                    "{current}: {label} tapped, firing {} for {launch:?}",
                    w2048::LAUNCH_2048
                ));
                self.touch.launch = Some(launch);
                self.machine.fire(w2048::LAUNCH_2048);
            }
        }
    }

    /// A tile whose tap leaves for `target`, with the checks a target needs
    /// on these grids.
    ///
    /// `pub(super)` rather than private: [`super::team`] and
    /// [`super::options2048`] both leave their own screens through this same
    /// path rather than duplicating the `PreviousScreen`/history handling
    /// below.
    pub(super) fn redirect_touch(&mut self, current: &str, label: &str, target: &str) {
        // The confirm tick on the mode grid: only a chosen mode this build
        // can follow leaves. See the module docs.
        if current == w2048::GAME_MODE_CHOICE {
            let chosen = self.touch.chosen_mode.clone();
            match chosen.as_deref() {
                Some("FE_SP_CAMPAIGN") => {
                    self.show_campaign_map(None);
                }
                // A downloadable campaign whose package is mounted: its own map.
                Some(mode) if self.has_campaign_tier(mode) => {
                    self.show_campaign_map(Some(mode));
                }
                // The ad-hoc tile is the enabled blue the capture shows; its answer is the
                // disc's own "no ad-hoc session" page, the one `Home`'s community tile reaches.
                Some("FE_ADHOC") if self.machine.contains(w2048::COMMUNITY_ADHOC_CHECK) => {
                    self.notes.push(format!(
                        "{current}: FE_ADHOC tapped, firing {}",
                        w2048::COMMUNITY_ADHOC_CHECK
                    ));
                    self.touch.history.push(current.to_string());
                    self.reset_touch_cursor();
                    self.on_screen_for = 0.0;
                    self.machine.fire(w2048::COMMUNITY_ADHOC_CHECK);
                    return;
                }
                Some(mode) => {
                    self.notes.push(format!(
                        "{current}: {mode} needs a network session this build does not have"
                    ));
                    return;
                }
                None => {
                    self.notes.push(format!("{current}: no mode chosen yet"));
                    return;
                }
            }
        }
        // `Home`'s tick authors `newFEshell`; leaving returns to the screen it was opened from.
        if current == w2048::HOME
            && target == w2048::NEW_FE_SHELL
            && let Some(origin) = self.home_origin()
        {
            self.notes
                .push(format!("{current}: {label} tapped, returning to {origin}"));
            self.reset_touch_cursor();
            self.on_screen_for = 0.0;
            self.machine.fire(&origin);
            return;
        }
        // `redirect="PreviousScreen"` is Wipeout 2048's own back gesture -
        // `Team_Definition.xml`'s `select_button` and `manual3D`'s tick both
        // author this literal target rather than a screen name. Popped from
        // `TouchState::history` rather than looked up in the state machine:
        // there is no `"PreviousScreen"` state to find.
        if target == "PreviousScreen" {
            let Some(previous) = self.touch.history.pop() else {
                self.notes.push(format!(
                    "{current}: {label} tapped, but nothing is on the back stack"
                ));
                return;
            };
            self.notes.push(format!(
                "{current}: {label} tapped, returning to {previous}"
            ));
            self.reset_touch_cursor();
            self.on_screen_for = 0.0;
            self.machine.fire(&previous);
            return;
        }
        // `Home`'s five destinations are in includes this build does not
        // load (`oag_2048::frontend::includes::FOLLOWED`), so their names
        // resolve to no state; the machine would ignore the fire silently,
        // and a tap that does nothing should at least say why.
        if !self.machine.contains(target) {
            self.notes.push(format!(
                "{current}: {label} tapped, but {target} is a screen this build does not load"
            ));
            return;
        }
        self.notes
            .push(format!("{current}: {label} tapped, firing {target}"));
        self.touch.history.push(current.to_string());
        self.reset_touch_cursor();
        self.on_screen_for = 0.0;
        self.machine.fire(target);
    }

    /// The pointer on a touch grid: hovering selects, a click activates.
    ///
    /// Returns whether a touch grid was on screen to take it.
    pub(super) fn touch_pointer(&mut self, pointer: &Pointer) -> bool {
        let Some(current) = self.machine.current().map(str::to_string) else {
            return false;
        };
        match current.as_str() {
            w2048::NEW_FE_SHELL => return self.campaign_map_pointer(pointer),
            w2048::TEAM => return self.team_pointer(pointer),
            w2048::UNLOCKS | w2048::TEAM_UNLOCK_VIDEO => return self.unlock_pointer(pointer),
            w2048::OPTIONS_CAMERA
            | w2048::OPTIONS_AUDIO
            | w2048::OPTIONS_CONTROLS
            | w2048::OPTIONS_PILOT => return self.options_panel_pointer(pointer),
            w2048::GAME_MODE_CHOICE
            | w2048::HOME
            | w2048::PROFILE
            | w2048::PROFILE_STATS
            | w2048::OPTIONS
            | w2048::COMMUNITY_ADHOC_CHECK
            | w2048::EXTRAS
            | w2048::EXTRAS_MANUAL
            | w2048::EXTRAS_CREDITS => {}
            _ => return false,
        }
        if pointer.is_idle() {
            return true;
        }
        if pointer.moved || pointer.clicked {
            self.touch.pad_cursor = false;
        }
        let Some(at) = pointer.at else {
            return true;
        };
        if pointer.clicked
            && current == w2048::GAME_MODE_CHOICE
            && self.grid_has_home()
            && contains(super::nav2048::GRID_HOME_RECT, at)
        {
            self.notes
                .push(format!("{current}: home tapped, firing {}", w2048::HOME));
            self.open_home(&current);
            return true;
        }
        let hit = self
            .tiles(&current)
            .iter()
            .position(|tile| !tile.disabled && contains(tile.rect, at));
        if pointer.moved
            && let Some(hit) = hit
        {
            self.touch.selected = hit;
        }
        if pointer.clicked
            && let Some(hit) = hit
        {
            self.touch.selected = hit;
            self.activate_touch(&current, hit);
        }
        true
    }

    /// The tiles of screen `name`, over its own header widgets already in
    /// `out`.
    pub(super) fn draw_touch(&self, name: &str, out: &mut Vec<Draw>) {
        self.draw_touch_marking(
            name,
            (self.touch.pad_cursor && !self.touch.original_controls).then_some(self.touch.selected),
            out,
        );
        if name == w2048::GAME_MODE_CHOICE && self.grid_has_home() {
            self.draw_home_square(super::nav2048::GRID_HOME_RECT, out);
        }
        if name == w2048::PROFILE {
            self.draw_profile_panel(out);
        }
        self.draw_nav_hints(name, out);
    }

    /// [`Self::draw_touch`] with the marked tile given: the pad's, or the one the screen shows
    /// the state of (`options` marks the button of the panel that is open, as the original's).
    pub(super) fn draw_touch_marking(
        &self,
        name: &str,
        marked: Option<usize>,
        out: &mut Vec<Draw>,
    ) {
        let Some(screen) = self.screens.by_name(name) else {
            return;
        };
        let tile = self.global_colour("Blue2048");
        let gated = self.global_colour("Grey2048");
        let cursor = self.global_colour("Orange2048");
        self.underlay_header_blocks(screen, tile, out);
        if let Some(shell) = shell_of(name).and_then(|shell| self.screens.by_name(shell)) {
            self.underlay_header_blocks(shell, tile, out);
        }
        for (at, drawn) in self.tiles(name).iter().enumerate() {
            // The three network modes are `Grey2048` on the capture, taken
            // with no PSN session - the state this build is always in.
            let colour = if drawn.disabled { gated } else { tile };
            let focused = marked == Some(at) && !drawn.disabled;
            self.draw_tile(drawn, colour, focused, cursor, out);
            // `Home`'s Team tile carries the count of craft not yet looked at.
            if name == w2048::HOME
                && matches!(&drawn.action, Action::Redirect(to) if to == w2048::TEAM)
            {
                self.draw_home_team_count(drawn.rect, out);
            }
        }
    }

    /// A tile glyph's tint: the button's authored `color`, and `White2048` for the white a
    /// `<TouchButton>` that authors none reads as (`docs/formats/2048-frontend.md`, "The glyphs
    /// are `White2048`").
    fn glyph_colour(&self, authored: [f32; 4]) -> [f32; 4] {
        if authored == [1.0; 4] {
            self.global_colour("White2048")
        } else {
            authored
        }
    }

    /// The `Blue2048` block under a screen's white header icon.
    ///
    /// `GameModeChoice` authors `Icon_Mode_HomeBut.gtf` at `(15, 15)`,
    /// `70x70`, `color="FEGlobals->White2048"` - a white glyph, which on
    /// the capture sits on a `Blue2048` square at exactly that rect
    /// (`08-game-mode-grid-clean.png`, x 16-85, y 16-85). The square is
    /// not a widget; it is what the screen type draws under its header.
    /// Measured, one capture, confidence 80. The 4-unit rule the capture
    /// runs from the square to x=425 is not drawn: its right end is not
    /// derivable from anything the file authors.
    ///
    /// Each block is slotted in directly under its own glyph's sprite: the draw list is drawn
    /// in order, and a screen's earlier sprites (`GameModeChoice`'s lattice) would cover a block
    /// put under the first of them.
    pub(super) fn underlay_header_blocks(
        &self,
        screen: &Screen,
        tile: [f32; 4],
        out: &mut Vec<Draw>,
    ) {
        let white = self
            .screens
            .globals
            .get("White2048")
            .and_then(|value| parse_argb(value));
        for image in &screen.images {
            if white.is_none_or(|white| image.color != white) {
                continue;
            }
            let (Some(width), Some(height)) = (image.width, image.height) else {
                continue;
            };
            let rect = [image.x, image.y, width, height];
            let at = out
                .iter()
                .position(|draw| matches!(draw, Draw::Sprite { rect: glyph, .. } if *glyph == rect))
                .or_else(|| {
                    out.iter()
                        .position(|draw| matches!(draw, Draw::Sprite { .. }))
                })
                .unwrap_or(out.len());
            out.insert(at, Draw::Fill { rect, color: tile });
        }
    }

    pub(super) fn draw_tile(
        &self,
        tile: &Tile,
        colour: [f32; 4],
        focused: bool,
        pressed: [f32; 4],
        out: &mut Vec<Draw>,
    ) {
        let rect = tile.rect;
        // Every button is its own `Blue2048` box, labelled or not: the
        // bare `cross.gtf` back button on `10-adhoc-game-list.png` is a
        // 122x96 box - its authored size - with the glyph centred in it.
        // A boxless button gets the pad's mark as a box like every other tile, and is grey
        // when it leads nowhere. **Chosen, not measured** for both; the original's screens
        // take touch.
        let glyph = match tile.bare {
            Some(detail) if !focused => {
                if tile.disabled {
                    colour
                } else {
                    detail
                }
            }
            _ => {
                out.push(Draw::Fill {
                    rect,
                    color: if focused { pressed } else { colour },
                });
                self.glyph_colour(tile.color)
            }
        };
        if let Some(placed) = tile.icon.and_then(|icon| self.icon_raster(icon, rect)) {
            // Our drawing is authored on the tile's own square.
            out.push(Draw::Sprite {
                rect,
                uv: placed.sheet_rect([0.0, 0.0, placed.width as f32, placed.height as f32]),
                color: glyph,
            });
        } else if let Some(placed) = tile.src.as_deref().and_then(|src| self.placement(src)) {
            // The texture's own size, centred - measured, see the module
            // docs.
            let w = placed.width as f32;
            let h = placed.height as f32;
            let mut uv = placed.sheet_rect([0.0, 0.0, placed.width as f32, placed.height as f32]);
            if tile.mirrored {
                uv = [uv[0] + uv[2], uv[1], -uv[2], uv[3]];
            }
            out.push(Draw::Sprite {
                rect: [
                    rect[0] + (rect[2] - w) * 0.5,
                    rect[1] + (rect[3] - h) * 0.5,
                    w,
                    h,
                ],
                uv,
                color: glyph,
            });
        }
        let Some(label) = &tile.label else {
            return;
        };
        // A label whose longest word is wider than the box is drawn smaller to fit: this
        // build's own tiles carry words the disc's text buttons never did (`MULTIPLAYER`
        // is about 135 units at the label scale in a 114-unit box, `MULTIJOGADOR` more).
        // **Chosen, not measured**: a capital of this face is about 12.4 units wide.
        let scale = match (tile.label_inside, tile.wrap) {
            (true, Some(wrap)) => {
                let longest = label
                    .split_whitespace()
                    .map(|word| word.chars().count())
                    .max();
                let widest = longest.map_or(0.0, |chars| chars as f32 * CAPITAL_WIDTH);
                if widest > wrap {
                    LABEL_SCALE * wrap / widest
                } else {
                    LABEL_SCALE
                }
            }
            _ => LABEL_SCALE,
        };
        let (y, color) = if tile.label_inside {
            // Centred in the box, white on the tile - the game-list
            // screen's text buttons. The line count is the wrap's: a
            // label wider than the box breaks once, and this face's
            // glyphs average nine units at the label scale.
            let lines = if tile.wrap.is_some_and(|w| label.len() as f32 * 9.0 > w) {
                2.0
            } else {
                1.0
            };
            let line = self.default_line_height.unwrap_or(37.0) * scale;
            (
                rect[1] + (rect[3] - lines * line) * 0.5,
                [1.0, 1.0, 1.0, 1.0],
            )
        } else {
            // `Blue2048` under a `Grey2048` tile too: the capture's
            // ONLINE CAMPAIGN and CROSS-PLAY labels are the enabled tiles' navy.
            out.push(label_under_tile(
                rect,
                label.clone(),
                self.global_colour("Blue2048"),
                tile.wrap,
                false,
                self.label_face,
            ));
            return;
        };
        out.push(Draw::Text {
            x: rect[0] + rect[2] * 0.5,
            y,
            scale,
            color,
            border: None,
            align: Align::Centre,
            text: label.clone(),
            wrap_width: tile.wrap,
        });
    }

    fn placement(&self, src: &str) -> Option<Placed> {
        self.placements
            .iter()
            .find(|(name, _)| name == src)
            .map(|(_, placed)| *placed)
    }

    /// The raster of `icon` for a tile of `rect` in this window: the smallest one with
    /// at least as many pixels as the tile covers, else the largest.
    fn icon_raster(&self, icon: &str, rect: [f32; 4]) -> Option<Placed> {
        let wanted = rect[2] * self.touch.pixels_per_unit.max(1.0);
        let rasters: Vec<Placed> = (0..ICON_DENSITIES.len())
            .filter_map(|step| self.placement(&icon_key(icon, step)))
            .collect();
        rasters
            .iter()
            .find(|placed| placed.width as f32 + 1.0 >= wanted)
            .or_else(|| rasters.last())
            .copied()
    }

    /// A skin colour by its global name, or white: the names this reads
    /// (`Blue2048`, `Grey2048`, `Orange2048`) are declared in
    /// `NEWGUI/Skin.xml` and resolved into every include as fallbacks.
    pub(super) fn global_colour(&self, name: &str) -> [f32; 4] {
        self.screens
            .globals
            .get(name)
            .and_then(|value| parse_argb(value))
            .map_or([1.0, 1.0, 1.0, 1.0], argb_to_rgba)
    }
}

/// The tile `from` leaves for when the pad goes down or up: the nearest by
/// vertical distance, the same column preferred. `None` at the edge; the
/// grids do not wrap vertically.
fn vertical_neighbour(rects: &[[f32; 4]], from: usize, down: bool) -> Option<usize> {
    let centre = |rect: &[f32; 4]| (rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5);
    let from_rect = rects.get(from)?;
    let (fx, fy) = centre(from_rect);
    rects
        .iter()
        .enumerate()
        .filter_map(|(at, rect)| {
            let (x, y) = centre(rect);
            let dy = if down { y - fy } else { fy - y };
            // A neighbour in the next row, not a tile beside this one that happens to sit a
            // few units lower.
            let row = 0.5 * from_rect[3].min(rect[3]);
            (at != from && dy >= row).then_some((at, dy + 2.0 * (x - fx).abs()))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(at, _)| at)
}

/// Where left or right goes between this build's left column and the grid, by the picture:
/// off a column box onto the grid tile beside it, and left off the first tile of a grid row
/// onto the column box level with it. `None` for every other move, which keeps the file's
/// order.
fn column_neighbour(tiles: &[Tile], from: usize, right: bool) -> Option<usize> {
    let centre = |rect: [f32; 4]| (rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5);
    let origin = tiles.get(from)?;
    let (fx, fy) = centre(origin.rect);
    let live = |column: bool| {
        tiles
            .iter()
            .enumerate()
            .filter(move |(_, tile)| !tile.disabled && tile.column == column)
    };
    let nearest = |column: bool| {
        live(column)
            .map(|(at, tile)| {
                let (x, y) = centre(tile.rect);
                // Off the column's left edge the walk comes round to the far side.
                let dx = if right { (x - fx).abs() } else { -x };
                (at, dx + 2.0 * (y - fy).abs())
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(at, _)| at)
    };
    if origin.column {
        return nearest(false);
    }
    let row_starts = !right
        && !live(false).any(|(_, tile)| {
            let (x, y) = centre(tile.rect);
            x < fx && (y - fy).abs() < 0.5 * origin.rect[3]
        });
    if !row_starts {
        return None;
    }
    live(true)
        .map(|(at, tile)| (at, (centre(tile.rect).1 - fy).abs()))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(at, _)| at)
}

/// A button's own square.
fn tile_rect(button: &TouchButton) -> [f32; 4] {
    [button.x, button.y, button.width, button.height]
}
