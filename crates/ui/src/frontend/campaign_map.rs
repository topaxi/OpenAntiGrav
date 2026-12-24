//! Wipeout 2048's campaign map: `SP.xml`'s events, on the `newFEshell`
//! screen the disc's own `<TouchCampaign>` and `<FE3DCanvas>` live on, each
//! a tap away from its card (`event_card`), and from `Launch 2048` past that.
//!
//! # Where a tile sits
//!
//! The original's map is its `Canvas3D` triangle lattice with cells painted:
//! an event is the cells of its button's shape (`m_buttonShape`: a hexagon, a
//! speed lap's two-cell rhombus, ...) at a column and row its `M_X`/`M_Y`
//! scale to, raised into a prism, and its place on screen is the canvas
//! camera's (`docs/ghidra/functions/vita-2048-eu-v104/campaign-map-projection.md`,
//! "The law"). [`MapEvent::x`]/[`MapEvent::y`] carry that cell and
//! [`super::canvas_camera`] the camera, the way the shell's scroll moves it and
//! the two centring laws: the view the map opens on
//! ([`CampaignMap::open`]) and the view a selection scrolls to
//! ([`CampaignMap::follow`]). The lattice itself is drawn beneath the tiles
//! from the picture the title page bakes ([`super::canvas_lattice`]), shifted
//! by whole lattice periods to the view's phase.
//!
//! A tile is the prism the canvas's own programs draw ([`super::canvas_prism`]):
//! top face, walls and the shade at their foot, in the colours the canvas
//! paints a state with, carrying the glyph its cells hold
//! ([`super::canvas_glyph`]). An event not reached yet is not a prism but its cells
//! flat in a tint (a speed lap's white, so plain ground), and every event with a role ([`MapRole`]) has the ring of
//! striped or dotted cells the canvas paints around it ([`super::canvas_cells`]);
//! both are drawn between the lattice and the prisms. What stands in for the
//! original here: the season cards and the ground relief are not drawn, and the
//! side challenges the original hides until the player's rank reaches
//! `m_RankRequired` ([`MapEvent::rank_gated`]) stay hidden, with no tile, ring or
//! cursor, until found ([`super::campaign_reveal`]). The view's
//! travel limits are **chosen, not measured**: any event can be centred, with the
//! original's 650 px of margin past the outermost ones.
//!
//! # The pad's cursor and the mouse
//!
//! The right stick moves an arrow over the map and pushing it past the view's
//! edge pans, so a pad reaches every event, including ones the d-pad's steps
//! skip ([`super::map_cursor`]). A held left mouse button drags the view
//! (`oag_game`'s pointer window turns it into a finger's drag while this map is
//! up) and the wheel pans a row a detent ([`CampaignMap::pan`]).
//!
//! # The card
//!
//! A tap on a tile opens the event's card (`event_card`,
//! `docs/ghidra/functions/vita-2048-eu-v104/campaign-event-card.md`); the map
//! launches nothing by itself. [`Frontend::launch_selected_event`] applies the
//! craft restriction the original's card applies and, where the original refuses
//! silently, opens Select Team on the allowed craft
//! (`docs/formats/2048-campaign.md`, "Craft choice").
//!
//! # Progression: locked, open, passed, elite
//!
//! [`MapEvent::requires`] is authored data: the single event
//! `oag_2048::campaign::unlock_gates` names as this one's prerequisite. What
//! tier a finished attempt earned is a player's save, read by whatever calls
//! [`Frontend::refresh_campaign_progress`] (this crate carries no persistence,
//! so the medal lookup arrives as a closure). [`ProgressState`] folds the two
//! together. A tile's colour is one the canvas paints a state with
//! ([`canvas_prism::colours`]).

use crate::kinetic::{Bounds, Extent, Kinetic};
use crate::pointer::{Pointer, contains};
use oag_gameplay::cue::TouchCue;

use oag_title::MapRole;

use super::canvas_camera::{self, Camera};
use super::canvas_cells::{self, CanvasButton, Card, Tile};
use super::canvas_glyph;
use super::canvas_hit;
use super::canvas_lattice;
use super::canvas_prism;
use super::touch::{LABEL_SCALE, Launch};
use super::*;
use oag_2048::frontend::states as w2048;
use oag_2048::race::TEAM_VARIANTS;
use oag_title::canvas_shape::{self, CanvasShape, TierGlyph, TierMedal};

/// The disc's own selection ring (`data/FE/Images/hex_select.gxt`), a thicker
/// glow ring. No front-end widget names it, so `oag_game::boot::sprites::load`
/// asks for it through its `extra` list. Drawn only on a selected hexagon, in
/// `Orange2048`; any other button, and a sheet without it, gets the outline of
/// its own cells.
pub const HEX_SELECT: &str = r"Data\FE\Images\hex_select.gtf";

/// The home button's glyph, the texture `TouchHomeButton`'s item loads, drawn at its own size
/// centred in the square and tinted `White2048` (`0x810fa8e0`).
pub const HOME_ICON: &str = r"Data\FE\NewImages\Icon_Home_Canvas.gtf";

/// The home button's square, in viewport units: `(16, 16)` as the shell authors it, 44 wide
/// as the original's frame measures.
const HOME_RECT: [f32; 4] = [16.0, 16.0, 44.0, 44.0];

/// The tap region the shell's `<TouchHomeButton>` reads for its `moderedirect="GameModeChoice"`:
/// a fixed `(836, 472)` rectangle, 134 by 66, at the bottom right where the original draws its
/// two square icons (`docs/formats/2048-frontend.md`, "The map's mode tap").
const MODE_RECT: [f32; 4] = [836.0, 472.0, 134.0, 66.0];

/// Seconds on screen before the mode region answers.
const MODE_LIVE_AFTER: f64 = 1.0;

/// Where a header square's glyph sits: its own size, centred.
pub(super) fn header_glyph(square: [f32; 4], placed: Placed, scale: (f32, f32)) -> [f32; 4] {
    let (w, h) = (
        placed.width as f32 * scale.0,
        placed.height as f32 * scale.1,
    );
    [
        square[0] + (square[2] - w) * 0.5,
        square[1] + (square[3] - h) * 0.5,
        w,
        h,
    ]
}

/// The two squares the original draws over [`MODE_RECT`]: the single-player campaign's
/// (`Orange2048`) and the multiplayer campaign's (`Blue2048`), in viewport units as its frame
/// measures them (46 by 46 at `(846, 482)` and `(898, 482)`), each with the disc's 32 by 32
/// `gamemodechoice/mini_*` glyph centred. Which art and colour is the frame's; no executable
/// draw was read (`docs/formats/2048-frontend.md`, "The map's mode tap").
pub const MODE_ICONS: [ModeIcon; 2] = [
    ModeIcon {
        rect: [846.0, 482.0, 46.0, 46.0],
        glyph: r"Data\FE\NewImages\gamemodechoice\mini_spcampaign.gtf",
        colour: "Orange2048",
    },
    ModeIcon {
        rect: [898.0, 482.0, 46.0, 46.0],
        glyph: r"Data\FE\NewImages\gamemodechoice\mini_mpcampaign.gtf",
        colour: "Blue2048",
    },
];

/// One of [`MODE_ICONS`].
#[derive(Debug)]
pub struct ModeIcon {
    pub rect: [f32; 4],
    pub glyph: &'static str,
    pub colour: &'static str,
}

/// The glyph's side in viewport units: its texels, drawn one to one.
const MODE_GLYPH: f32 = 32.0;
/// How far past the outermost events the view may travel, in viewport pixels:
/// the margin the original widens its scroll bounds by.
const TRAVEL_MARGIN: f32 = 650.0;
/// Where the hexagon sits in the 128 x 128 hex art, as fractions of the
/// texture: left, top, right, bottom of its opaque texels (2..116 across,
/// 12..115 down, measured on the decoded `hex_filled.gxt`). The selection ring
/// is drawn in the rect that puts this hexagon over a tile's top face.
const HEX_ART: [f32; 4] = [2.0 / 128.0, 12.0 / 128.0, 116.0 / 128.0, 115.0 / 128.0];
/// Which of the disc's four campaign-event icons an event's kind draws,
/// `Data\FE\NewImages\callout\*_mode.gtf`: a chequered flag, a stopwatch, a
/// radar glyph and a crosshair. This crate's copy of
/// `oag_2048::campaign::EventKind` (plus the `laps == 0` Speed Lap split), so
/// `oag-ui` does not depend on the campaign tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventIcon {
    /// A lap race with one or more laps.
    Race,
    /// A lap race with `laps == Some(0)`, Speed Lap's own sentinel.
    SpeedLap,
    /// A Zone survival event.
    Zone,
    /// An Elimination event.
    Elimination,
}

impl EventIcon {
    /// The disc's own texture name, spelled the way every other front-end
    /// `Src=` is (`.gtf`, respelled `.gxt` by
    /// `oag_game::boot::sprites::read_front_end_first`).
    #[must_use]
    pub fn texture_name(self) -> &'static str {
        match self {
            Self::Race => r"Data\FE\NewImages\callout\race_mode.gtf",
            Self::SpeedLap => r"Data\FE\NewImages\callout\speed_mode.gtf",
            Self::Zone => r"Data\FE\NewImages\callout\zone_mode.gtf",
            Self::Elimination => r"Data\FE\NewImages\callout\combat_mode.gtf",
        }
    }
}

/// One campaign event, in the terms the map draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct MapEvent {
    /// The `SP.xml` instance name - what `Launch::Event` carries.
    pub name: String,
    /// The canvas cell the event's tile starts at, column then row: the first
    /// of the six lattice cells its hexagon covers
    /// (`oag_title::NodeMap::nudged` on the title's map nodes, or a
    /// downloadable campaign's `oag_title::NodeMap::node`).
    pub x: f32,
    pub y: f32,
    /// What to say about it: the circuit's display name, the kind, the
    /// class and the laps, already resolved to text by the caller.
    pub detail: String,
    /// The single other event whose completion opens this one -
    /// `oag_2048::campaign::unlock_gates`'s own name for it, `None` for an
    /// event open from the start. Authored data, read once at boot; see
    /// this module's own "Progression" section.
    pub requires: Option<String>,
    /// Which of the disc's own four mode icons this event draws - see
    /// [`EventIcon`].
    pub kind: EventIcon,
    /// `oag_2048::campaign::craft::forced_craft`'s own team id
    /// (e.g. `"Qirex2048\1"`) when this event authors
    /// `M_PPLAYERSHIPMODELDATA` - `None` for the 127 of 141 that leave the
    /// player's own craft alone. Forces the launch onto this craft
    /// unconditionally; [`Self::refused_craft`] is never consulted when this
    /// is `Some`, the same precedence `race::load_event` already applies.
    pub forced_craft: Option<String>,
    /// `oag_2048::campaign::craft::refused_craft`'s own set - every native
    /// team id this event's own `M_bPrevent*Ships` flags forbid. Empty for
    /// every unforced, unrestricted event (135 of 141) and always empty
    /// alongside [`Self::forced_craft`], which never coexists with a
    /// restriction on the real file.
    pub refused_craft: Vec<String>,
    /// What the event's own card says - see [`super::event_card`].
    pub card: super::event_card::EventCard,
    /// The button the event is on the canvas: its cells, ring and glyph.
    pub shape: &'static CanvasShape,
    /// A downloadable campaign's node: its glyph and ring. Such a node is always a
    /// raised tile, whatever its state (`0x810f7d68`).
    pub tier: Option<TierLook>,
    /// How the original's chain walk treats it, which decides the ring of cells
    /// painted around its tile.
    pub role: MapRole,
    /// The event authors the `m_options` bit the original tests as "locked"
    /// (`oag_2048::campaign::OPTION_LOCKED`): it has no tile, no ring and no cursor
    /// until a pass is earned on it. The original raises its progress by player
    /// rank (`m_RankRequired`); until the game says it was found
    /// ([`super::campaign_reveal`]) it stays hidden.
    pub rank_gated: bool,
    /// `M_RankRequired`, the player rank the event waits for; `None` on a chain member, which
    /// the rank never decides. The game decides whether the profile's rank meets it and tells
    /// the map through [`Frontend::refresh_campaign_reveals`] (a hidden event) and
    /// [`Frontend::refresh_campaign_ranks`] (any other); this crate keeps no XP.
    pub rank_required: Option<i32>,
}

/// How a downloadable campaign's node paints (`oag_title::canvas_shape::TierMap`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TierLook {
    pub glyph: TierGlyph,
    pub ring: u8,
    /// The node's canvas cell without the odd-column row: the point the map
    /// centres on when it opens (`canvas_camera::tier_opening_offset`).
    pub anchor: (u16, u16),
}

/// The ring mode of an event's button, the fill its ring cells take
/// (`canvas_cells::SHIFTS`): the chain's dark stripes (4) once the event is
/// reached, light stripes (3) before; a branch's dark dots (2) and light dots (1);
/// a speed lap's light stripes once reached. 0 is none. `0x810ef5fe`, `0x810ef536`
/// and the loop over the name table.
fn ring_mode(role: MapRole, reached: bool) -> u8 {
    match (role, reached) {
        (MapRole::Chain, true) => 4,
        (MapRole::Chain, false) => 3,
        (MapRole::Branch, true) => 2,
        (MapRole::Branch, false) => 1,
        (MapRole::SpeedLap, true) => 3,
        (MapRole::SpeedLap, false) | (MapRole::Side, _) => 0,
    }
}

/// A finished attempt's own two-tier result - this crate's copy of
/// `oag_2048::campaign::Tier`, kept separate so `oag-ui` never depends on
/// `oag_2048` or `oag_game::records`. See
/// [`Frontend::refresh_campaign_progress`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EarnedTier {
    /// Cleared the event's own pass bar.
    Pass,
    /// Cleared the harder elite bar.
    Elite,
}

/// Where an event sits once its own gate and a player's own save have both
/// been folded in - see this module's own "Progression" section.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ProgressState {
    /// [`MapEvent::requires`] names an event that has not been passed yet.
    /// Refuses a launch.
    Locked,
    /// Open, not yet finished with at least a pass. The starting state for
    /// an event with no gate, before any progress has been read in at all.
    #[default]
    Open,
    /// Finished with at least [`EarnedTier::Pass`].
    Passed,
    /// Finished with [`EarnedTier::Elite`].
    Elite,
}

/// Where the map is: which event the cursor is on and how far the view has
/// scrolled.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CampaignMap {
    pub(super) events: Vec<MapEvent>,
    /// [`EarnedTier`] per event, indexed the same as `events` - `None`
    /// until [`Frontend::refresh_campaign_progress`] runs, and for every
    /// event a save has no result for yet. Absence here reads exactly like
    /// "never played", which is correct both before the first refresh and
    /// after it.
    pub(super) earned: Vec<Option<EarnedTier>>,
    /// The events a run has been recorded on, by name: a speed lap's button takes its colour
    /// from that, see [`Frontend::set_recorded_events`].
    pub(super) recorded: std::collections::BTreeSet<String>,
    /// The medals earned on downloadable campaign cells, by name: their nodes
    /// paint white with the medal's hexagon (`0x810f7d68`).
    pub(super) medals: std::collections::BTreeMap<String, TierMedal>,
    pub(super) selected: usize,
    /// Which map is on screen: the `GameModeChoice` tile that opened it, `None`
    /// for the single-player map. See [`super::campaign_tiers`].
    pub(super) tile: Option<String>,
    /// The label names a downloadable map draws; empty on the single-player one.
    pub(super) labels: Vec<String>,
    /// The badge strip's emblems while a downloadable campaign's map is up.
    pub(super) emblems: Option<[&'static str; 2]>,
    /// Events a caller has closed, indexed the same as `events` - a
    /// downloadable campaign's grids stay shut until the one before them has
    /// earned its points (`oag_tables::race_campaign::grid_points_met`). Empty
    /// closes nothing.
    pub(super) closed: Vec<bool>,
    /// The maps not on screen. See [`super::campaign_tiers`].
    pub(super) parked: Vec<super::campaign_tiers::Parked>,
    /// The view's scroll over the canvas, x then y, in grid units.
    pub(super) scroll: [Kinetic; 2],
    /// The craft a fresh boot is about to race, before the player ever
    /// touches `Team` this session - `settings.race.team`/`variant`,
    /// combined the same way a campaign launch eventually loads with
    /// (`crate::app::session::menus::combine_variant`'s own return shape,
    /// e.g. `"Qirex2048\3"`). `Frontend::team_choice` stays `None` until the
    /// player actually moves on `Team` - `Session::frame` relies on that to
    /// tell "never touched" from "touched, first tile" - so this is the
    /// *only* place the untouched default reaches the front end at all. Set
    /// once, by [`Frontend::seed_craft`], next to
    /// [`Frontend::refresh_campaign_progress`] (`Session::finish_loading`'s
    /// own call site) since both need the save/settings a fresh boot has
    /// just read.
    pub(super) craft_seed: Option<String>,
    /// The per-event card, when one is open over the map.
    pub(super) card: Option<super::event_card::CardState>,
    /// The difficulty a card was turned to, until the game takes it
    /// ([`Frontend::take_cell_rung`]).
    pub(super) rung_chosen: Option<usize>,
    /// The card the last launch left, which the race load draws behind its box.
    pub(super) launched: Option<super::event_card::CardState>,
    /// The pad's pointer on the map. See [`super::map_cursor`].
    pub(super) cursor: super::map_cursor::MapCursor,
    /// The d-pad's focus. See [`super::map_focus`].
    pub(super) focus: super::map_focus::PadFocus,
    /// The one season the map shows, `0` to `2` for 2048, 2049, 2050; `None`
    /// shows all three. See [`Frontend::set_map_season`].
    pub(super) season: Option<u8>,
    /// The music wave round the current event. See [`super::campaign_wave`].
    pub(super) wave: super::canvas_wave::Wave,
    /// Seconds the wave has not stepped yet.
    pub(super) wave_owed: f32,
    /// Band 1 of the playing track's spectrum, when the music path has one.
    pub(super) band1: Option<f32>,
    /// How far each rank-gated event has come, indexed like `events`. See
    /// [`super::campaign_reveal`].
    pub(super) reveal: Vec<super::campaign_reveal::Reveal>,
    /// Names of the events found since the game last asked
    /// ([`Frontend::take_found_events`]).
    pub(super) found: Vec<String>,
    /// Events whose [`MapEvent::rank_required`] the profile has not reached, indexed like
    /// `events`. Empty closes nothing. See [`Frontend::refresh_campaign_ranks`].
    pub(super) rank_short: Vec<bool>,
}

impl CampaignMap {
    /// How far the view sits right and down of the canvas's reset camera, in
    /// viewport pixels: the negative of the original's scroll position.
    pub(super) fn scroll(&self) -> (f32, f32) {
        (self.scroll[0].offset(), self.scroll[1].offset())
    }

    /// The canvas camera of the current view.
    fn camera(&self) -> Camera {
        Camera::scrolled(self.scroll())
    }

    pub(super) fn cell(event: &MapEvent) -> (f32, f32) {
        (event.x, event.y)
    }

    /// The box of an event's top face, in viewport pixels: what the cursor
    /// sits on and what the hex art's hexagon is stretched over.
    fn face(camera: &Camera, event: &MapEvent) -> [f32; 4] {
        canvas_hit::face(camera, event.shape, Self::grid_cell(event))
    }

    /// [`Self::cell`] as whole cells.
    pub(super) fn grid_cell(event: &MapEvent) -> (i32, i32) {
        let (col, row) = Self::cell(event);
        (col.round() as i32, row.round() as i32)
    }

    /// The lattice point at the middle of an event's button, at the tile's
    /// height.
    pub(super) fn button_centre(event: &MapEvent) -> [f32; 3] {
        canvas_hit::centre(event.shape, Self::grid_cell(event))
    }

    /// The rect the hex art is drawn in for its hexagon to cover `face`.
    fn art(face: [f32; 4]) -> [f32; 4] {
        let width = face[2] / (HEX_ART[2] - HEX_ART[0]);
        let height = face[3] / (HEX_ART[3] - HEX_ART[1]);
        [
            face[0] - HEX_ART[0] * width,
            face[1] - HEX_ART[1] * height,
            width,
            height,
        ]
    }

    /// How far the view may travel along one axis: far enough to centre the
    /// outermost events, and [`TRAVEL_MARGIN`] past them.
    pub(super) fn limits(&self, axis: usize) -> (f32, f32) {
        let reset = Camera::scrolled((0.0, 0.0));
        let (low, high) = (0..self.events.len())
            .filter(|&at| !self.hidden(at))
            .map(|at| {
                let event = &self.events[at];
                let at = reset.project(canvas_camera::cell_ground(Self::cell(event)));
                match axis {
                    0 => at.0 - canvas_camera::CENTRE.0,
                    _ => at.1 - canvas_camera::CENTRE.1,
                }
            })
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), at| {
                (low.min(at), high.max(at))
            });
        if low > high {
            return (0.0, 0.0);
        }
        (low - TRAVEL_MARGIN, high + TRAVEL_MARGIN)
    }

    /// One axis of the view's travel: its limits, a tile's size as the pitch,
    /// and a rubber band half the view long past either end. Unsnapped: the
    /// map is a free canvas with no item to come to rest on.
    pub(super) fn extent(&self, axis: usize) -> Extent {
        let face = canvas_camera::tile_face();
        let (pitch, view) = match axis {
            0 => (face.0, canvas_camera::VIEWPORT.0),
            _ => (face.1, canvas_camera::VIEWPORT.1),
        };
        let (min, max) = self.limits(axis);
        Extent {
            pitch,
            max_fling: crate::kinetic::MAX_FLING,
            friction: crate::kinetic::FRICTION,
            snap: false,
            bounds: Bounds::Clamp {
                min,
                max,
                band: view * 0.5,
            },
        }
    }

    /// Scrolls the selected event to the middle of the view the way a tap on
    /// its tile does on the original: one application of the canvas's centring
    /// law from where the view is (`canvas_camera::centred_on`), eased there.
    /// **Chosen, not measured**: the ease (`Kinetic::glide_to`); the original's
    /// `TouchScroll` speed is 5.0 in units not yet read.
    pub(super) fn follow(&mut self) {
        let Some(event) = self.events.get(self.selected) else {
            return;
        };
        let to = canvas_camera::centred_on(Self::cell(event), self.scroll());
        self.scroll[0].glide_to(to.0);
        self.scroll[1].glide_to(to.1);
    }

    /// Puts the view where the map opens for the selected event
    /// (`canvas_camera::opening_offset`).
    pub(super) fn open(&mut self) {
        self.scroll = Default::default();
        let Some(event) = self.events.get(self.selected) else {
            return;
        };
        let to = match &event.tier {
            Some(tier) => canvas_camera::tier_opening_offset((
                f32::from(tier.anchor.0),
                f32::from(tier.anchor.1),
            )),
            None => canvas_camera::opening_offset(Self::cell(event)),
        };
        self.scroll[0].set(to.0);
        self.scroll[1].set(to.1);
    }

    /// Pans the view by a finger (the canvas follows it, coasts after a
    /// flick and bounces off the edges, through [`crate::kinetic`]) or a
    /// wheel (one tile row per detent), and returns the pointer as the
    /// map should read it - without the tap that caught a coasting map.
    ///
    /// A drag moves the scroll by the finger's travel, as the original's
    /// `<TouchScroll>` does, so the picture follows a hair faster than the
    /// finger across (the camera's shear, `canvas_camera::span`). **Chosen,
    /// not measured**: the coast and bounce, and how a mouse wheel moves the
    /// view. The selection stays where it is - a pan reveals the map, it
    /// does not pick an event.
    fn pan(&mut self, pointer: &Pointer, view: (f32, f32)) -> Pointer {
        let scale = (
            canvas_camera::VIEWPORT.0 / view.0,
            canvas_camera::VIEWPORT.1 / view.1,
        );
        let extents = [self.extent(0), self.extent(1)];
        if pointer.scroll != 0 {
            let (min, max) = self.limits(1);
            let wheel = pointer.scroll as f32 * canvas_camera::tile_face().1;
            let to = (self.scroll[1].offset() + wheel).clamp(min, max);
            self.scroll[1].set(to);
            self.scroll[1].settle(&extents[1]);
        }
        let seen = self.scroll[0].gesture(pointer, -pointer.drag.0 * scale.0, &extents[0]);
        self.scroll[1].gesture(&seen, -pointer.drag.1 * scale.1, &extents[1])
    }

    /// The box of event `index`'s top face where the view is now.
    pub(super) fn face_of(&self, index: usize) -> Option<[f32; 4]> {
        Some(Self::face(&self.camera(), self.events.get(index)?))
    }

    /// The event whose button owns the cell at `at` (the canvas viewport's
    /// coordinates), never one the map hides.
    pub(super) fn hit_at(&self, at: (f32, f32)) -> Option<usize> {
        let camera = self.camera();
        (0..self.events.len()).find(|&index| {
            let event = &self.events[index];
            !self.hidden(index)
                && canvas_hit::holds(&camera, event.shape.cells_at(Self::grid_cell(event)), at)
        })
    }

    /// Advances a coast or a bounce by one tick.
    pub(super) fn tick(&mut self, dt: f64) {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a tick is milliseconds; f32 holds it exactly"
        )]
        let dt = dt as f32;
        let extents = [self.extent(0), self.extent(1)];
        for (scroll, extent) in self.scroll.iter_mut().zip(&extents) {
            scroll.tick(dt, extent);
        }
    }

    /// Whether the map shows nothing for the event at `index`: a rank-gated event
    /// ([`MapEvent::rank_gated`]) that has not been passed.
    pub(super) fn hidden(&self, index: usize) -> bool {
        self.events.get(index).is_some_and(|event| event.rank_gated)
            && !self.is_found(index)
            && !matches!(
                self.state_of(index),
                ProgressState::Passed | ProgressState::Elite
            )
    }

    /// [`ProgressState`] for the event at `index` - `Locked` when
    /// [`MapEvent::requires`] names an event that has not been passed yet
    /// (an unknown name, e.g. one filtered out of the map entirely, reads as
    /// not passed rather than as open by default - see this module's own
    /// "Never invent" rule), the tier `earned` carries otherwise.
    pub(super) fn state_of(&self, index: usize) -> ProgressState {
        let Some(event) = self.events.get(index) else {
            return ProgressState::Locked;
        };
        if self.closed.get(index).copied().unwrap_or(false) {
            return ProgressState::Locked;
        }
        // Another season's events read as status 1 (`TouchCampaign_UpdateEvent`).
        if let (Some(shown), Some(own)) = (self.season, season_of(&event.name))
            && shown != own
        {
            return ProgressState::Locked;
        }
        let open = event.requires.as_deref().is_none_or(|gate| {
            self.events
                .iter()
                .position(|other| other.name == gate)
                .and_then(|at| self.earned.get(at).copied())
                .flatten()
                .is_some()
        });
        if !open || self.rank_short.get(index).copied().unwrap_or(false) {
            return ProgressState::Locked;
        }
        match self.earned.get(index).copied().flatten() {
            Some(EarnedTier::Elite) => ProgressState::Elite,
            Some(EarnedTier::Pass) => ProgressState::Passed,
            None => ProgressState::Open,
        }
    }
}

/// The season an event's instance name puts it in: `"2049 - Event 3"` is
/// season 1. Events whose name carries no year (speed laps, ship challenges)
/// belong to no season of their own and show in every one. The original reads
/// the season off the event (`event+0x308`, `CanvasButton_GetSeason`); where
/// that field is authored is unread, the year in the name is the stand-in.
fn season_of(name: &str) -> Option<u8> {
    let year: u16 = name.get(..4)?.parse().ok()?;
    name.get(4..)?
        .starts_with(" - ")
        .then(|| {
            year.checked_sub(2048)
                .and_then(|season| u8::try_from(season).ok())
        })
        .flatten()
        .filter(|season| *season < 3)
}

impl Frontend {
    /// Shows one season of the map (`0` to `2`), or all three with `None`.
    /// Omega's map has a current season picked ahead of it; focus never leaves
    /// it, the other seasons' events read as not reached. Vita 2048's map
    /// shows all three.
    pub fn set_map_season(&mut self, season: Option<u8>) {
        self.campaign.season = season;
    }

    /// Gives the map its events, in the order the file lists them. The
    /// cursor starts on the unlock graph's root: the first event with no
    /// [`MapEvent::requires`] that another event requires (2048's side
    /// challenges are open from the start too, but gate nothing). Failing
    /// that, the first ungated event, and failing that the first event. No
    /// name is read, so a downloadable or mod campaign opens on its own
    /// start.
    ///
    /// Every event reads [`ProgressState::Open`] or [`ProgressState::Locked`]
    /// (off its own [`MapEvent::requires`] alone, nothing earned yet) until
    /// [`Self::refresh_campaign_progress`] is called - a caller with a save
    /// to read should call it once, straight after this.
    pub fn set_campaign(&mut self, events: Vec<MapEvent>) {
        let ungated = |event: &MapEvent| event.requires.is_none() && !event.rank_gated;
        let gates_another = |event: &MapEvent| {
            events
                .iter()
                .any(|other| other.requires.as_deref() == Some(event.name.as_str()))
        };
        self.campaign.selected = events
            .iter()
            .position(|event| ungated(event) && gates_another(event))
            .or_else(|| events.iter().position(ungated))
            .unwrap_or(0);
        self.campaign.earned = vec![None; events.len()];
        self.campaign.reveal = vec![Default::default(); events.len()];
        self.campaign.closed = Vec::new();
        self.campaign.rank_short = Vec::new();
        self.campaign.events = events;
        self.campaign.open();
    }

    /// Folds a player's own save into the map: `earned(name)` is asked once
    /// per event and answers the tier that event's own best-ever result
    /// earned, or `None` for one never finished with at least a pass.
    ///
    /// A plain closure rather than a `Store` reference, on purpose - see
    /// this module's own "Progression" section for why `oag-ui` cannot
    /// depend on `oag_game::records` at all.
    ///
    /// Every map gets it, the one on screen and the parked ones
    /// ([`super::campaign_tiers`]): a downloadable campaign's cells are asked
    /// for by their own names, which no single-player event shares.
    pub fn refresh_campaign_progress(&mut self, earned: impl Fn(&str) -> Option<EarnedTier>) {
        self.campaign.each_map(|events, tiers, _| {
            *tiers = events.iter().map(|event| earned(&event.name)).collect();
        });
    }

    /// The events the profile holds a recorded run on. A reached speed lap is green with one and
    /// grey without, whatever it earned (`docs/ghidra/functions/vita-2048-eu-v104/campaign-map-projection.md`,
    /// "Speed laps once reached").
    pub fn set_tier_medals(&mut self, medals: impl IntoIterator<Item = (String, TierMedal)>) {
        self.campaign.medals = medals.into_iter().collect();
    }

    /// The medal a downloadable campaign's node paints, if it has one.
    fn medal_of(&self, event: &MapEvent) -> Option<TierMedal> {
        event.tier?;
        self.campaign.medals.get(&event.name).copied()
    }

    pub fn set_recorded_events(&mut self, names: impl IntoIterator<Item = String>) {
        self.campaign.recorded = names.into_iter().collect();
    }

    /// Tells the map what craft a launch will fly before the player ever
    /// touches `Team` this session - see [`CampaignMap::craft_seed`]'s own
    /// doc for why this is the only path that reaches the front end at all,
    /// and why it is a separate call from [`Self::refresh_campaign_progress`]
    /// rather than folded into it (a caller with no save still boots with a
    /// real craft, the two are independent facts).
    pub fn seed_craft(&mut self, team_id: String) {
        self.touch.team_seed = super::team::cell_of_craft(&team_id);
        self.campaign.craft_seed = Some(team_id);
    }

    /// The events on the map, in the order they were given.
    #[must_use]
    pub fn campaign_events(&self) -> &[MapEvent] {
        &self.campaign.events
    }

    /// The event the cursor is on.
    #[must_use]
    pub fn selected_event(&self) -> Option<&MapEvent> {
        self.campaign.events.get(self.campaign.selected)
    }

    /// Where `name` sits right now - `None` when it names no event on the
    /// map at all. A caller that only wants to check a save's own effect
    /// (a ground-truth test, most plausibly) can read this directly rather
    /// than driving the pad or the pointer to find out.
    #[must_use]
    pub fn campaign_event_state(&self, name: &str) -> Option<ProgressState> {
        let index = self
            .campaign
            .events
            .iter()
            .position(|event| event.name == name)?;
        Some(self.campaign.state_of(index))
    }

    /// Whether the campaign map is the screen and no event card is over it.
    pub(super) fn on_open_map(&self) -> bool {
        self.machine.is(w2048::NEW_FE_SHELL) && self.campaign.card.is_none()
    }

    /// The pad on the map: the d-pad moves the focus ([`super::map_focus`]),
    /// cross or start opens the card of the focused event.
    pub(super) fn update_campaign_map(&mut self, input: &mut Input) {
        if self.campaign.events.is_empty() {
            return;
        }
        if self.step_pad_focus(input) {
            return;
        }
        if input.is_pressed(Button::Cross) || input.is_pressed(Button::Start) {
            input.consume_press(Button::Cross);
            input.consume_press(Button::Start);
            // With the cursor up, Confirm opens what it points at, which the
            // view is not moved for (the cursor would leave the tile).
            if let Some(at) = self.campaign.cursor.at {
                // An event under the arrow wins: the arrow pans by resting at the view's
                // edges, where the corner controls are.
                if self.campaign.hit_at(at).is_none() && self.press_map_button(at) {
                    return;
                }
                if self.campaign.reveal_at(at).is_some() {
                    return;
                }
                if let Some(hit) = self.campaign.hit_at(at) {
                    self.campaign.selected = hit;
                    self.open_event_card();
                }
                return;
            }
            self.open_event_card();
        }
    }

    /// The current craft when `event` forbids it, `None` when it may fly.
    /// Nothing to check reads as allowed - see [`Self::launch_selected_event`].
    pub(super) fn craft_refused_for(&self, event: &MapEvent) -> Option<String> {
        if event.forced_craft.is_some() || event.refused_craft.is_empty() {
            return None;
        }
        let current = self
            .team_choice()
            .map(|(team, suffix)| TEAM_VARIANTS.join.combine(team, suffix))
            .or_else(|| self.campaign.craft_seed.clone())?;
        event.refused_craft.contains(&current).then_some(current)
    }

    pub(super) fn launch_selected_event(&mut self) {
        let Some(event) = self.campaign.events.get(self.campaign.selected) else {
            return;
        };
        if matches!(
            self.campaign.state_of(self.campaign.selected),
            ProgressState::Locked
        ) {
            self.notes.push(format!(
                "{}: {:?} is locked, refusing to launch",
                w2048::NEW_FE_SHELL,
                event.name
            ));
            return;
        }
        // `event.forced_craft` always wins over a restriction on the real
        // file (`MapEvent::forced_craft`'s own doc), so a forced event never
        // consults `refused_craft` at all - it launches unconditionally,
        // same as before this check existed. A restricted event with
        // neither `team_choice()` (untouched `Team` this session) nor a
        // `craft_seed` (a caller that never called `Self::seed_craft`, e.g.
        // a unit test building its own fixture) has no craft to check at
        // all, so it launches rather than refusing on missing data - the
        // same "never guess" rule [`MapEvent::refused_craft`]'s own
        // construction already follows.
        if let Some(current) = self.craft_refused_for(event) {
            let name = event.name.clone();
            let opened = self.open_team_pick();
            self.notes.push(format!(
                "{}: {name:?} forbids {current:?}, {}",
                w2048::NEW_FE_SHELL,
                if opened {
                    "opening Team to pick another"
                } else {
                    "refusing to launch (this front end has no Team screen)"
                },
            ));
            return;
        }
        self.notes.push(format!(
            "{}: {:?} tapped, firing {}",
            w2048::NEW_FE_SHELL,
            event.name,
            w2048::LAUNCH_2048
        ));
        self.touch.launch = Some(if self.campaign.tile.is_some() {
            Launch::Cell(event.name.clone())
        } else {
            Launch::Event(event.name.clone())
        });
        self.machine.fire(w2048::LAUNCH_2048);
        self.touch_sound(TouchCue::Confirm);
    }

    /// The pointer on the map: hovering selects, a click on the selected
    /// event opens its card, a click elsewhere selects.
    pub(super) fn campaign_map_pointer(&mut self, pointer: &Pointer) -> bool {
        if self.campaign.card.is_some() {
            return self.event_card_pointer(pointer);
        }
        if pointer.is_idle() {
            return true;
        }
        if pointer.clicked
            && let Some(at) = pointer.at
            && self.press_map_button((
                at.0 * canvas_camera::VIEWPORT.0 / self.space.size.0,
                at.1 * canvas_camera::VIEWPORT.1 / self.space.size.1,
            ))
        {
            return true;
        }
        let pointer = &self.campaign.pan(pointer, self.space.size);
        let Some(at) = pointer.at else {
            return true;
        };
        let (width, height) = self.space.size;
        let at = (
            at.0 * canvas_camera::VIEWPORT.0 / width,
            at.1 * canvas_camera::VIEWPORT.1 / height,
        );
        if pointer.clicked && self.campaign.reveal_at(at).is_some() {
            return true;
        }
        let hit = self.campaign.hit_at(at);
        // Against the selection *before* this tick's hover moved it: a tap
        // arrives with `moved` and `clicked` set together, and reading the
        // click against the hover it came with would launch on one tap.
        let was = self.campaign.selected;
        if pointer.moved
            && let Some(hit) = hit
        {
            self.campaign.selected = hit;
            self.campaign.focus.active = false;
        }
        if pointer.clicked
            && let Some(hit) = hit
        {
            if hit == was {
                self.open_event_card();
            } else {
                self.campaign.selected = hit;
                self.campaign.focus.active = false;
                self.campaign.follow();
            }
        }
        true
    }

    /// The shell's `<TouchHomeButton>`: a `Blue2048` square at `(16, 16)` with the house over it
    /// (`0x810fa8e0`).
    fn draw_home_button(&self, out: &mut Vec<Draw>) {
        self.draw_home_square(HOME_RECT, out);
    }

    /// A house square at `at`, in viewport units.
    pub(super) fn draw_home_square(&self, at: [f32; 4], out: &mut Vec<Draw>) {
        let (width, height) = self.space.size;
        let scale = (
            width / canvas_camera::VIEWPORT.0,
            height / canvas_camera::VIEWPORT.1,
        );
        let rect = [
            at[0] * scale.0,
            at[1] * scale.1,
            at[2] * scale.0,
            at[3] * scale.1,
        ];
        out.push(Draw::Fill {
            rect,
            color: self.global_colour("Blue2048"),
        });
        if let Some(icon) = self.placed(HOME_ICON) {
            let colour = self.global_colour("White2048");
            out.push(Self::sprite_at(
                header_glyph(rect, icon, scale),
                icon,
                colour,
            ));
        }
    }

    /// The two squares over the mode tap region ([`MODE_ICONS`]); a hosted map never reads the
    /// region, so it draws none.
    fn draw_mode_icons(&self, out: &mut Vec<Draw>) {
        if self.map_host.is_some() {
            return;
        }
        let (width, height) = self.space.size;
        let scale = (
            width / canvas_camera::VIEWPORT.0,
            height / canvas_camera::VIEWPORT.1,
        );
        for icon in &MODE_ICONS {
            let [x, y, w, h] = icon.rect;
            out.push(Draw::Fill {
                rect: [x * scale.0, y * scale.1, w * scale.0, h * scale.1],
                color: self.global_colour(icon.colour),
            });
            if let Some(glyph) = self.placed(icon.glyph) {
                let inset = ((w - MODE_GLYPH) * 0.5, (h - MODE_GLYPH) * 0.5);
                let rect = [
                    (x + inset.0) * scale.0,
                    (y + inset.1) * scale.1,
                    MODE_GLYPH * scale.0,
                    MODE_GLYPH * scale.1,
                ];
                out.push(Self::sprite_at(rect, glyph, [1.0, 1.0, 1.0, 1.0]));
            }
        }
    }

    /// Presses the home square, the badge strip or the mode region when `at` (viewport units)
    /// is on one. The mode region answers once the widget has been up a second, as its fade-in
    /// field reaches 3.0 at 3 a second (`0x810fb68c`); the other two answer at once. A hosted
    /// map has no mode region.
    pub(super) fn press_map_button(&mut self, at: (f32, f32)) -> bool {
        if contains(self.home_tap_rect(), at) {
            self.press_home_button();
        } else if self.profile_strip_holds(at) {
            self.open_profile();
        } else if self.map_host.is_none() && contains(MODE_RECT, at) {
            if self.on_screen_for >= MODE_LIVE_AFTER {
                self.press_mode_button();
            }
        } else {
            return false;
        }
        true
    }

    /// A tap on the home square: `Home` on the 2048 front end, out of the map on a hosted one -
    /// what the pad's help and back buttons do there.
    fn press_home_button(&mut self) {
        if let Some(host) = self.map_host.as_mut() {
            host.left = true;
            return;
        }
        self.notes.push(format!(
            "{}: home button tapped, firing {}",
            w2048::NEW_FE_SHELL,
            w2048::HOME
        ));
        self.open_home(w2048::NEW_FE_SHELL);
    }

    /// A tap on the bottom-right region: the `GameModeChoice` grid. A hosted map never reads it
    /// (Omega has no `TouchHomeButton`).
    fn press_mode_button(&mut self) {
        self.touch_sound(TouchCue::Select);
        self.notes.push(format!(
            "{}: mode region tapped, firing {}",
            w2048::NEW_FE_SHELL,
            w2048::GAME_MODE_CHOICE
        ));
        self.open_mode_grid();
    }

    /// Where `src` sits in the sheet, or `None` when it never decoded (or
    /// never loaded - every `oag-ui` unit test in this crate boots with an
    /// empty sheet, which is what makes the hex art in [`Self::draw_campaign_map`]
    /// optional rather than assumed).
    pub(super) fn placed(&self, src: &str) -> Option<Placed> {
        self.placements
            .iter()
            .find(|(name, _)| name == src)
            .map(|(_, placed)| *placed)
    }

    /// A sprite of `placed`'s own texture, stretched to `rect` and tinted
    /// `color` - the shared shape [`Self::draw_campaign_map`]'s three hex
    /// layers and its mode icon all draw with.
    pub(super) fn sprite_at(rect: [f32; 4], placed: Placed, color: [f32; 4]) -> Draw {
        Draw::Sprite {
            rect,
            uv: placed.sheet_rect([0.0, 0.0, placed.width as f32, placed.height as f32]),
            color,
        }
    }

    /// The canvas's lattice at the map's view: the picture the title page
    /// bakes, drawn at the view's phase. The picture is one camera's frame of a
    /// pattern that repeats by the two lattice vectors, so it is placed by the
    /// displacement between its camera and this one, reduced to one period,
    /// and repeated by the whole lattice vectors nearest its own size until
    /// the screen is covered. Nothing is drawn when the sheet has no picture.
    pub(super) fn draw_map_lattice(&self, out: &mut Vec<Draw>) {
        let Some(picture) = self.placed(canvas_lattice::TILE) else {
            return;
        };
        let (width, height) = self.space.size;
        let scale = (
            width / canvas_camera::VIEWPORT.0,
            height / canvas_camera::VIEWPORT.1,
        );
        // The outer copies first, so that the four over the grid lie on top.
        let copies = self.lattice_copies();
        let (near, outer) = copies.split_at(4);
        for &(x, y) in outer.iter().chain(near) {
            // One texel in from the picture's edge, so a filtered draw
            // never reads the sheet's neighbour along a seam.
            out.push(Draw::Sprite {
                rect: [
                    (x + 1.0) * scale.0,
                    (y + 1.0) * scale.1,
                    width - 2.0 * scale.0,
                    height - 2.0 * scale.1,
                ],
                uv: picture.sheet_rect([
                    1.0,
                    1.0,
                    picture.width as f32 - 2.0,
                    picture.height as f32 - 2.0,
                ]),
                color: [1.0; 4],
            });
        }
    }

    /// The canvas the window shows, `[left, top, right, bottom]` in viewport
    /// pixels: the viewport, and what a window of another shape shows past it.
    pub(super) fn visible(&self) -> [f32; 4] {
        let (side, extra) = self.window;
        let x = side * canvas_camera::VIEWPORT.0 / self.space.size.0;
        let y = extra * canvas_camera::VIEWPORT.1 / self.space.size.1;
        [
            -x,
            -y,
            canvas_camera::VIEWPORT.0 + x,
            canvas_camera::VIEWPORT.1 + y,
        ]
    }

    /// Where the lattice picture's copies sit, their top left corners in
    /// viewport pixels, whole pixels: what [`Self::draw_map_lattice`] draws and
    /// what a raised cell takes its face from ([`super::campaign_wave`]). The
    /// four over the viewport come first, then as many as the window's edges
    /// need.
    pub(super) fn lattice_copies(&self) -> Vec<(f32, f32)> {
        let (across, down) = Camera::lattice_period();
        let here = self.campaign.camera().project([0.0; 3]);
        let baked = Camera::scrolled(canvas_lattice::BAKED_VIEW).project([0.0; 3]);
        let mut phase = (here.0 - baked.0, here.1 - baked.1);
        let rows = (phase.1 / down.1).floor();
        phase = (phase.0 - rows * down.0, phase.1 - rows * down.1);
        phase.0 -= (phase.0 / across.0).floor() * across.0;
        let origin = (phase.0 - across.0 - down.0, phase.1 - down.1);
        // The picture's own repeat: whole lattice vectors just inside its size.
        let columns = (canvas_camera::VIEWPORT.0 / across.0).floor();
        let lines = (canvas_camera::VIEWPORT.1 / down.1).floor();
        let slip = lines * down.0 - (lines * down.0 / across.0).round() * across.0;
        let (width, height) = canvas_camera::VIEWPORT;
        let (step_x, step_y) = (columns * across.0, lines * down.1);
        let at = |line: i32, column: i32| {
            let (line, column) = (line as f32, column as f32);
            (
                (origin.0 + column * step_x + line * slip).round(),
                (origin.1 + line * step_y).round(),
            )
        };
        let mut copies: Vec<(f32, f32)> = [(0, 0), (0, 1), (1, 0), (1, 1)]
            .map(|(l, c)| at(l, c))
            .to_vec();
        let [left, top, right, bottom] = self.visible();
        #[expect(clippy::cast_possible_truncation, reason = "a handful of copies")]
        let range = |low: f32, high: f32, step: f32| {
            (low / step).floor() as i32..=(high / step).ceil() as i32
        };
        for line in range(top - origin.1 - height, bottom - origin.1, step_y) {
            let shift = origin.0 + line as f32 * slip;
            for column in range(left - shift - width, right - shift, step_x) {
                let (x, y) = at(line, column);
                let base = (0..=1).contains(&line) && (0..=1).contains(&column);
                if !base && x < right && x + width > left && y < bottom && y + height > top {
                    copies.push((x, y));
                }
            }
        }
        copies
    }

    /// A tile's prism: its shape's baked picture ([`canvas_prism`]) placed at
    /// the event's cell, tinted the state's colour. Not rounded to a whole
    /// pixel: the picture is soft shading and edges, and a rounded place would
    /// move a tile up to half a pixel off the camera's.
    fn prism_sprite(
        camera: &Camera,
        event: &MapEvent,
        prism: Placed,
        colour: [f32; 3],
        scale: (f32, f32),
    ) -> Draw {
        let layout = canvas_prism::layout(event.shape);
        let at = camera.project(canvas_prism::anchor(
            event.shape,
            CampaignMap::grid_cell(event),
        ));
        let origin = (at.0 - layout.anchor.0, at.1 - layout.anchor.1);
        // One texel in from the picture's edge, which the bake leaves clear, so
        // a filtered draw never reads the sheet's neighbour along it.
        Draw::Sprite {
            rect: [
                (origin.0 + 1.0) * scale.0,
                (origin.1 + 1.0) * scale.1,
                (layout.size.0 as f32 - 2.0) * scale.0,
                (layout.size.1 as f32 - 2.0) * scale.1,
            ],
            uv: prism.sheet_rect([
                1.0,
                1.0,
                prism.width as f32 - 2.0,
                prism.height as f32 - 2.0,
            ]),
            color: canvas_prism::tint(colour),
        }
    }

    /// The glyph a raised tile's cells carry, over its prism: nothing for a
    /// shape whose crop of the atlas is clear (the speed laps and challenges).
    fn glyph_sprite(&self, camera: &Camera, event: &MapEvent, scale: (f32, f32)) -> Option<Draw> {
        let first = CampaignMap::grid_cell(event);
        let (picture, (origin, size)) = match event.tier {
            Some(tier) => (
                self.placed(&match self.medal_of(event) {
                    Some(medal) => canvas_glyph::medal_name(medal),
                    None => canvas_glyph::tier_name(tier.glyph),
                })?,
                canvas_glyph::place(camera, &canvas_glyph::tier_shape([0.0; 2]), 0, first)?,
            ),
            None => {
                let art = canvas_glyph::art_of(event.shape, event.kind)?;
                (
                    self.placed(&canvas_glyph::name(event.shape, art))?,
                    canvas_glyph::place(camera, event.shape, art, first)?,
                )
            }
        };
        Some(Draw::Sprite {
            rect: [
                (origin.0 + 1.0) * scale.0,
                (origin.1 + 1.0) * scale.1,
                (size.0 as f32 - 2.0) * scale.0,
                (size.1 as f32 - 2.0) * scale.1,
            ],
            uv: picture.sheet_rect([
                1.0,
                1.0,
                picture.width as f32 - 2.0,
                picture.height as f32 - 2.0,
            ]),
            color: [1.0; 4],
        })
    }

    /// The colour of a raised tile: the state's, except a speed lap's, which the original takes
    /// from whether a lap time is recorded (`GameModeSpeedLapRace` `vtable+0x10`, `0x813ebb20`).
    fn reached_colour(&self, event: &MapEvent, state: ProgressState) -> [f32; 3] {
        if self.medal_of(event).is_some() {
            return [1.0; 3];
        }
        if event.role == MapRole::SpeedLap {
            return if self.campaign.recorded.contains(&event.name) {
                canvas_prism::colours::PASSED
            } else {
                canvas_prism::colours::OPEN
            };
        }
        match state {
            ProgressState::Passed => canvas_prism::colours::PASSED,
            ProgressState::Elite => canvas_prism::colours::ELITE,
            ProgressState::Locked if event.tier.is_some() => canvas_prism::colours::TIER_LOCKED,
            ProgressState::Open | ProgressState::Locked => canvas_prism::colours::OPEN,
        }
    }

    /// The flat tint of a tile that is not reached yet: the chain walk's colour for
    /// its walk (`0x810ef5fe` the chain's `0x817327c4`, `0x810ef536` the branch's
    /// `0x817327c8`). Neither walk visits a speed lap, whose button keeps the
    /// white it was built with: plain ground.
    fn unreached_colour(event: &MapEvent) -> [f32; 3] {
        match event.role {
            MapRole::Branch => canvas_prism::colours::UNREACHED_BRANCH,
            MapRole::SpeedLap => [1.0; 3],
            _ => canvas_prism::colours::UNREACHED,
        }
    }
    /// Every visible event as the canvas button it paints.
    pub(super) fn canvas_buttons(&self) -> Vec<CanvasButton> {
        (0..self.campaign.events.len())
            .filter(|&at| !self.campaign.hidden(at))
            .map(|at| {
                let event = &self.campaign.events[at];
                let reached = self.campaign.state_of(at) != ProgressState::Locked;
                CanvasButton {
                    cell: CampaignMap::grid_cell(event),
                    shape: event.shape,
                    tile: if reached || event.tier.is_some() {
                        Tile::Raised
                    } else {
                        Tile::Flat(Self::unreached_colour(event))
                    },
                    ring: event
                        .tier
                        .map_or_else(|| ring_mode(event.role, reached), |tier| tier.ring),
                }
            })
            .collect()
    }

    /// The canvas labels the map on screen shows: the single-player map's season
    /// cards, or a downloadable campaign's own wordmarks. A label with no linked
    /// event is always shown, one with a linked event once that event is open or passed
    /// (`0x81074da4` shows a label whose event's progress is above 1). A linked
    /// event this map does not carry hides the label.
    pub(super) fn map_cards(&self) -> Vec<Card> {
        let Some(screen) = self
            .screens
            .screens
            .iter()
            .find(|screen| !screen.canvas_labels.is_empty())
        else {
            return Vec::new();
        };
        let cards = match self.campaign.tile {
            None => canvas_cells::season_cards(&screen.canvas_labels),
            Some(_) => canvas_cells::named_cards(&screen.canvas_labels, &self.campaign.labels),
        };
        cards
            .into_iter()
            .filter(|card| {
                card.linked_event.as_deref().is_none_or(|name| {
                    self.campaign
                        .events
                        .iter()
                        .position(|event| event.name == name)
                        .is_some_and(|at| self.campaign.state_of(at) != ProgressState::Locked)
                })
            })
            .collect()
    }

    /// The canvas's ground cells that are neither lattice nor a raised tile: every
    /// ring cell and every unreached event's flat tint, by the canvas's priority
    /// rule ([`canvas_cells::resolve`]), drawn over the lattice and under the
    /// tiles. A sheet without the cell pictures draws none.
    fn draw_ground_cells(&self, camera: &Camera, out: &mut Vec<Draw>) {
        let (width, height) = self.space.size;
        let scale = (
            width / canvas_camera::VIEWPORT.0,
            height / canvas_camera::VIEWPORT.1,
        );
        let [left, top, right, bottom] = self.visible();
        let buttons = self.canvas_buttons();
        let cards = self.map_cards();
        for painted in canvas_cells::resolve(&buttons, &cards) {
            let up = canvas_cells::is_up(painted.cell);
            let Some(picture) = self.placed(canvas_cells::name(painted.fill, up)) else {
                continue;
            };
            let layout = canvas_cells::layout(up);
            // Whole pixels, as the lattice picture beneath is placed.
            let origin = canvas_cells::origin(camera, painted.cell);
            let (x, y) = (origin.0.round(), origin.1.round());
            if x + layout.size.0 as f32 <= left
                || y + layout.size.1 as f32 <= top
                || x >= right
                || y >= bottom
            {
                continue;
            }
            // One texel in from the picture's edge, which the bake leaves clear.
            out.push(Draw::Sprite {
                rect: [
                    (x + 1.0) * scale.0,
                    (y + 1.0) * scale.1,
                    (layout.size.0 as f32 - 2.0) * scale.0,
                    (layout.size.1 as f32 - 2.0) * scale.1,
                ],
                uv: picture.sheet_rect([
                    1.0,
                    1.0,
                    picture.width as f32 - 2.0,
                    picture.height as f32 - 2.0,
                ]),
                color: if painted.fill == 0 {
                    canvas_prism::tint(painted.colour)
                } else {
                    [1.0; 4]
                },
            });
        }
        // The season cards: one picture each, over the ring cells they outrank.
        for card in &cards {
            let Some(picture) = self.placed(&canvas_cells::card_name(card)) else {
                continue;
            };
            let size = canvas_cells::card_size(card);
            let origin = canvas_cells::card_origin(camera, card);
            let (x, y) = (origin.0.round(), origin.1.round());
            if x + size.0 as f32 <= left || y + size.1 as f32 <= top || x >= right || y >= bottom {
                continue;
            }
            out.push(Draw::Sprite {
                rect: [
                    (x + 1.0) * scale.0,
                    (y + 1.0) * scale.1,
                    (size.0 as f32 - 2.0) * scale.0,
                    (size.1 as f32 - 2.0) * scale.1,
                ],
                uv: picture.sheet_rect([
                    1.0,
                    1.0,
                    picture.width as f32 - 2.0,
                    picture.height as f32 - 2.0,
                ]),
                color: [1.0; 4],
            });
        }
    }

    /// The map: the lattice, then every tile in view with its mode glyph, and
    /// the cursor ring on the selected one.
    ///
    /// A tile is its shape's prism ([`canvas_prism`]) at the event's cell, in
    /// the colour of its [`ProgressState`], with the glyph its cells carry
    /// ([`canvas_glyph`]). A sheet without the baked prism draws a flat
    /// rectangle.
    pub(super) fn draw_campaign_map(&self, out: &mut Vec<Draw>) {
        let (width, height) = self.space.size;
        let scale = (
            width / canvas_camera::VIEWPORT.0,
            height / canvas_camera::VIEWPORT.1,
        );
        let on_screen = |rect: [f32; 4]| {
            [
                rect[0] * scale.0,
                rect[1] * scale.1,
                rect[2] * scale.0,
                rect[3] * scale.1,
            ]
        };
        let open = self.global_colour("Blue2048");
        let cursor = self.global_colour("Orange2048");
        let hex_select = self.placed(HEX_SELECT);
        self.draw_map_lattice(out);
        let camera = self.campaign.camera();
        self.draw_ground_cells(&camera, out);
        self.draw_wave(&camera, out);
        // Far to near, as the canvas's depth buffer would: a nearer tile's wall
        // covers a farther tile's shade.
        let mut order: Vec<usize> = (0..self.campaign.events.len()).collect();
        order.sort_by(|&a, &b| {
            self.campaign.events[a]
                .y
                .total_cmp(&self.campaign.events[b].y)
        });
        for at in order.into_iter().filter(|&at| !self.campaign.hidden(at)) {
            let event = &self.campaign.events[at];
            let face = CampaignMap::face(&camera, event);
            let rect = on_screen(CampaignMap::art(face));
            let (side, extra) = self.window;
            if rect[0] + rect[2] < -side
                || rect[1] + rect[3] < -extra
                || rect[0] > width + side
                || rect[1] > height + extra
            {
                continue;
            }
            let state = self.campaign.state_of(at);
            let reached = state != ProgressState::Locked;
            if reached || event.tier.is_some() {
                let mut colour = self.reached_colour(event, state);
                if at == self.campaign.selected && self.campaign.focus.active {
                    let lift = super::map_focus::pulse(self.campaign.focus.phase) / 255.0;
                    colour = colour.map(|channel| (channel + lift).min(1.0));
                }
                match self.placed(&canvas_prism::name(event.shape)) {
                    Some(prism) => {
                        out.push(Self::prism_sprite(&camera, event, prism, colour, scale))
                    }
                    None => out.push(Draw::Fill {
                        rect: on_screen(face),
                        color: canvas_prism::tint(colour),
                    }),
                }
                // The icon writer runs for a raised tile only (`0x8106fbd8`).
                out.extend(self.glyph_sprite(&camera, event, scale));
            } else if self.placed(canvas_cells::name(0, true)).is_none() {
                // No cell pictures in the sheet: the flat tint as a rectangle.
                out.push(Draw::Fill {
                    rect: on_screen(face),
                    color: canvas_prism::tint(Self::unreached_colour(event)),
                });
            }
            if at == self.campaign.selected && !self.campaign.focus.active {
                // The disc's ring art is a hexagon; another shape is ringed
                // along its own outline.
                match hex_select.filter(|_| event.shape.cells == canvas_shape::HEXAGON.cells) {
                    Some(select) => out.push(Self::sprite_at(rect, select, cursor)),
                    None => out.push(Draw::SolidTriangles {
                        triangles: canvas_hit::outline(
                            &camera,
                            event.shape,
                            CampaignMap::grid_cell(event),
                            scale,
                        ),
                        color: cursor,
                    }),
                }
            }
        }
        self.draw_home_button(out);
        self.draw_map_ships(scale, out);
        self.draw_profile_strip(scale, out);
        self.draw_mode_icons(out);
        self.draw_nav_hints(w2048::NEW_FE_SHELL, out);
        self.draw_map_scroll_bars(scale, out);
        if self.campaign.events.is_empty() {
            out.push(Draw::Text {
                x: width * 0.5,
                y: height * 0.5,
                scale: LABEL_SCALE,
                color: open,
                border: None,
                align: Align::Centre,
                text: "no campaign events were loaded".to_string(),
                wrap_width: None,
            });
        }
    }
}
