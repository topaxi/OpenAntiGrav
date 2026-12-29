//! OPTIONS as a page of tiles with the chosen tile's settings beside them
//! ([`oag_title::pause_menu::options_hub`], `docs/ui/pause-menu.md`, "2048").
//!
//! The settings are the menu tree's: a tile's page is the tree's current page and the focused
//! control its cursor, so this holds only which tile and which of its short pages are up. The
//! tile grid, the row list and the page controls are **chosen**; AUDIO's sliders, buttons and
//! song bar, the heading and the tick stand where the disc's file authors them.

mod draw;
mod input;
mod sheets;

use oag_core::buttons::Button;
use oag_title::pause_menu::options_hub::OptionsHub;
use oag_ui::frontend::Placed;
use oag_ui::language::StringTable;
use oag_ui::screen::{Screens, argb_to_rgba, parse_argb};

use crate::campaign::Layout;
use crate::picker::FaceScales;

use draw::HubInk;
pub use draw::HubView;

/// The page of the tree the hub stands for.
pub const BASE: &str = "options";

/// The disc's screens and the words the hub draws.
#[derive(Debug, Clone)]
pub struct HubScreens {
    /// The title's table.
    pub table: &'static OptionsHub,
    chrome: Layout,
    audio: Layout,
    words: Vec<Option<String>>,
    skip: String,
    orders: [String; 2],
    ink: HubInk,
    /// The words for off and on.
    switch: [String; 2],
    loose: Option<String>,
}

impl HubScreens {
    /// Reads the chrome and AUDIO screens `table` names out of `screens`.
    #[must_use]
    pub fn read(
        table: &'static OptionsHub,
        screens: &Screens,
        strings: &StringTable,
        faces: FaceScales,
        grid: [f32; 2],
    ) -> Option<Self> {
        let read = |name: &str| Layout::read_authored(screens, name, strings, faces, grid, grid);
        let word = |id: &str| strings.get(id).map(str::to_string);
        let audio = read(table.audio)?;
        let colour = |global: &str| {
            screens
                .resolve(&format!("FEGlobals->{global}"))
                .and_then(parse_argb)
                .map(argb_to_rgba)
        };
        let ink = HubInk {
            rest: colour("Blue2048")?,
            cursor: colour("Orange2048")?,
            inactive: colour("Grey2048")?,
        };
        let button_word = |name: &str| {
            audio
                .screen
                .touch_buttons
                .iter()
                .find(|button| button.name.as_deref() == Some(name))
                .and_then(|button| button.idstring.as_deref())
                .and_then(word)
                .unwrap_or_default()
        };
        let switch = ["off", "on"].map(|value| {
            oag_ui::menu::value_words::word(strings, value).unwrap_or_else(|| value.to_string())
        });
        Some(Self {
            switch,
            loose: word(table.loose_word),
            table,
            ink,
            chrome: read(table.chrome)?,
            words: table
                .tiles
                .iter()
                .map(|tile| tile.word.and_then(word))
                .collect(),
            skip: button_word("Music Skip"),
            orders: [button_word("Music Sequential"), button_word("Music Random")],
            audio,
        })
    }

    /// The texture paths the hub draws, for the caller to place on its sheet.
    pub fn sprite_srcs(&self) -> impl Iterator<Item = &str> {
        let buttons = self
            .chrome
            .screen
            .touch_buttons
            .iter()
            .chain(&self.audio.screen.touch_buttons)
            .filter_map(|button| button.src.as_deref());
        self.chrome
            .screen
            .images
            .iter()
            .map(|image| image.src.as_str())
            .chain(buttons)
            .chain(self.table.tiles.iter().map(|tile| tile.icon))
            .chain(std::iter::once(draw::ARROW))
            .chain(std::iter::once(self.table.dot))
            .chain(self.table.strip.choices.iter().map(|&(_, icon)| icon))
    }

    fn audio_slider(&self, name: &str) -> Option<[f32; 4]> {
        self.audio
            .screen
            .touch_sliders
            .iter()
            .find(|slider| slider.name.as_deref() == Some(name))
            .map(|s| [s.x, s.y, s.width, s.height])
    }

    fn audio_button(&self, name: &str) -> Option<([f32; 4], Option<&str>)> {
        self.audio
            .screen
            .touch_buttons
            .iter()
            .find(|button| button.name.as_deref() == Some(name))
            .map(|b| ([b.x, b.y, b.width, b.height], b.src.as_deref()))
    }
}

/// Where the player is on the hub.
#[derive(Debug, Clone)]
pub struct Hub {
    /// The disc's screens.
    pub screens: HubScreens,
    tile: usize,
    sheet: usize,
    item: usize,
    on_tiles: bool,
    entered: bool,
    song: Option<String>,
    /// The pictures cut to their visible pixels, which stand in for the sheet's placements.
    icons: Vec<(String, Placed)>,
    binding: Option<Button>,
    /// Whether a race is parked under the menus: SKIP TRACK and the song bar need one.
    racing: bool,
    places: Vec<(String, Placed)>,
}

impl Hub {
    /// A hub not yet entered.
    #[must_use]
    pub fn new(screens: HubScreens, racing: bool) -> Self {
        Self {
            screens,
            tile: 0,
            sheet: 0,
            item: 0,
            on_tiles: true,
            entered: false,
            song: None,
            icons: Vec::new(),
            binding: None,
            racing,
            places: Vec::new(),
        }
    }

    /// Places the hub's pictures on the sheet `rgba`, `width` texels a row, as `place`
    /// answers them. A picture on a tile or a button is cut to its visible pixels, since it
    /// is sized by what shows (**chosen**).
    pub fn place_pictures(
        &mut self,
        rgba: &[u8],
        width: u32,
        place: &dyn Fn(&str) -> Option<Placed>,
    ) {
        self.places = self
            .screens
            .sprite_srcs()
            .filter_map(|src| Some((src.to_string(), place(src)?)))
            .collect();
        self.icons = self
            .places
            .iter()
            .map(|(src, placed)| (src.clone(), trimmed(*placed, rgba, width)))
            .collect();
    }

    pub(super) fn placed(&self, src: &str) -> Option<Placed> {
        self.places
            .iter()
            .find(|(held, _)| held == src)
            .map(|(_, placed)| *placed)
    }

    /// The song the bar under AUDIO names.
    pub fn set_song(&mut self, song: Option<String>) {
        self.song = song;
    }

    /// The button a click asked to be given a new key, once.
    pub fn take_binding(&mut self) -> Option<Button> {
        self.binding.take()
    }

    /// The song the bar names, if it has one.
    #[must_use]
    pub fn song(&self) -> Option<&str> {
        self.song.as_deref()
    }
}

/// `placed` narrowed to the box of its texels that are not transparent.
fn trimmed(placed: Placed, rgba: &[u8], width: u32) -> Placed {
    let [left, top, wide, high] = placed
        .sheet_rect([0.0, 0.0, placed.width as f32, placed.height as f32])
        .map(|v| v.round() as u32);
    let (mut x0, mut y0, mut x1, mut y1) = (wide, high, 0, 0);
    for y in 0..high {
        for x in 0..wide {
            let at = ((top + y) * width + left + x) as usize * 4 + 3;
            if rgba.get(at).is_some_and(|&alpha| alpha > 8) {
                (x0, y0) = (x0.min(x), y0.min(y));
                (x1, y1) = (x1.max(x + 1), y1.max(y + 1));
            }
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return placed;
    }
    let [sx, sy] = placed.scale;
    Placed {
        x: left + x0,
        y: top + y0,
        width: ((x1 - x0) as f32 / sx).round() as u32,
        height: ((y1 - y0) as f32 / sy).round() as u32,
        ..placed
    }
}
