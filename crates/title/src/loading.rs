//! What a title puts on screen while it loads.
//!
//! An axis because the three titles in hand give three answers: Pulse's
//! `oag_pulse::loading` entry names were once reached for whatever disc had
//! booted, true while the other title was Pure (which ships neither), until HD
//! shipped **something else**.
//!
//! | title | what its loading screen is |
//! | --- | --- |
//! | Pulse | a procedural [wave](Wave) over a glow strip, with one of the disc's tips and its [picture](TipCard) |
//! | Pure | nothing: neither the tips plugin nor the strip is on any of its archives |
//! | HD / Fury | a captioned title, one of five illustrated [features](Feature), and a bar |
//!
//! # Two shapes, not one field
//!
//! A Pulse tip and an HD feature are both "something to read while you wait" but
//! not the same data: a tip is a record in a plugin the disc ships (picture, title,
//! body and their positions); a feature is an **image, a title and a
//! description together**, named by the executable rather than any file (HD's tips
//! plugin was cut before release). Merging them means a `Feature` whose image is
//! always `None` on one title and a `Wave` whose tips live elsewhere on the other.
//!
//! See `docs/formats/hd-loading.md` and
//! `docs/ghidra/functions/psp-pulse-usa/loading-screen.md`.

/// A title's loading screen, as far as its own disc states it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loading {
    /// The procedural wave and the tips beside it, when the title authors them.
    /// `None` on a title with no glow strip (both that are not Pulse).
    pub wave: Option<Wave>,
    /// The illustrated features this title rotates through, grouped by the
    /// front-end style that selects between them. Empty on both PSP titles; one
    /// entry per style the disc ships art for. A source with no saved choice gets the
    /// one matching the served front end's ground ([`FeatureStyle::dark_ground`]).
    /// See [`FeatureStyle`] and [`Feature`].
    pub features: &'static [FeatureStyle],
    /// The four front-end globals this screen draws with, when the title names
    /// them. **Names, not colours**: looked up in the source's own `FEGlobals`, so a
    /// disc that re-tints its front end re-tints this screen (HD's `HD_*` globals
    /// differ between archives, black-and-red in one and white-and-blue in
    /// another). See [`Palette`].
    pub palette: Option<Palette>,
    /// The marks the screen is framed with: arrows, rules, bracket corners and the
    /// bar's fill. Empty on a title that frames it with nothing (both PSP ones:
    /// Pulse draws a wave and prose over a cleared frame). See [`Chrome`].
    pub chrome: &'static [(Chrome, &'static str)],
    /// The string table id of the word this screen leads with, when the title has
    /// one. An **id**, not a word: the player reads the disc's text in their
    /// language, and spelling it here would put shipped content in this repository.
    /// `None` falls back to this build's heading, which Pulse's screen has always
    /// drawn.
    pub caption: Option<&'static str>,
    /// Which of [`Self::features`] a race may show, by mode. `None` on a title with
    /// no features and on one whose rule is unread: the screen draws from every
    /// feature it has. See [`Deck`].
    pub deck: Option<Deck>,
    /// The small labels the screen names its regions with, when the title draws
    /// them. See [`Labels`].
    pub labels: Option<Labels>,
    /// How the progression bar fills, when the title's loader drives it. See
    /// [`Progression`].
    pub progression: Option<Progression>,
    /// The entry name of this title's loading layout file (`screen = "loading"`,
    /// `schemas/v1/screen-layout.tosd`), read through the asset layers so a player's
    /// override replaces it by path. `None` where the screen is drawn by code: the
    /// layout this build chose, in the PSP's 480x272 grid
    /// (`docs/formats/screen-layout.md`).
    pub layout: Option<&'static str>,
    /// The game tips the race load shows beside the event's card, when the title has them.
    /// See [`GameTips`].
    pub game_tips: Option<GameTips>,
    /// The picture the attract demo's race load draws in the card's place, as the front end
    /// spells every `Src=`; the layout file's `@demo-still` element places it. `None` on a
    /// title whose demo load is not that.
    pub demo_still: Option<&'static str>,
    /// Pictures the layout file places by name that are neither features nor chrome, each
    /// read off the source and packed into the screen's sheet. Empty on a title with none.
    pub pictures: &'static [Picture],
}

/// One picture of a loading screen, named by the `asset` of the layout elements that draw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Picture {
    /// The layout's name for it.
    pub asset: &'static str,
    /// Where its `.mip` is.
    pub source: PictureSource,
}

/// Where a [`Picture`]'s `.mip` bytes are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureSource {
    /// An archive entry. `{language}` in the name is the chosen language's English name in
    /// lower case, which is how the title spells one picture per language.
    Entry(&'static str),
    /// A `.mip` compiled into the disc's executable, found by its first eight header bytes
    /// (width, height, depth, flags), which occur once in the file. The offset differs between
    /// regions, so it is searched for and never written down.
    Executable {
        /// The executable's path on the disc.
        file: &'static str,
        /// The `.mip` header's first eight bytes.
        header: [u8; 8],
    },
}

/// One game tip: a picture, a title and a body, named by ids and a texture stem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameTip {
    /// The texture's stem in [`GameTips::dir`].
    pub texture: &'static str,
    /// The string id of the title.
    pub title: &'static str,
    /// The string id of the body; `None` on a row the executable draws by another routine.
    pub body: Option<&'static str>,
}

/// The class of an event, as a tip pick reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipClass {
    /// A lap race.
    Race,
    /// A zone event.
    Zone,
    /// A combat event.
    Combat,
    /// A speed lap.
    SpeedLap,
    /// A time trial.
    TimeTrial,
}

/// The row an event of one button shape adds in its class's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShapeRow {
    /// The event's button shape.
    pub shape: i64,
    /// The row added.
    pub row: u8,
}

/// The tip rows an event adds when its active weapon pads hold any of `pads`' bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PadRows {
    /// The bits of the event's active weapon pads that add [`Self::rows`].
    pub pads: u8,
    /// The rows added.
    pub rows: &'static [u8],
}

/// A title's game tips: the table and the pick's list of rows
/// (`GameTip_Pick`, `docs/ghidra/functions/vita-2048-eu-v104/race-load.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameTips {
    /// Where the pictures are, spelled as the front end spells every `Src=`.
    pub dir: &'static str,
    /// The `?` mark's stem in [`Self::dir`].
    pub question_mark: &'static str,
    /// The string id of the panel's header.
    pub header: &'static str,
    /// Every row.
    pub rows: &'static [GameTip],
    /// The rows every load may draw.
    pub always: &'static [u8],
    /// The rows added by the event's active weapon pads, in the executable's order.
    pub pad_rows: &'static [PadRows],
    /// The row of each class, in [`TipClass`] order: race, zone, combat, speed lap, time trial.
    pub class_rows: [u8; 5],
    /// The button shapes whose own row replaces the class's.
    pub shape_rows: &'static [ShapeRow],
    /// The button shapes that make a timed event a speed lap; any other is a time trial.
    pub speed_lap_shapes: &'static [i64],
    /// The extra row a combat event draws from.
    pub combat_row: u8,
    /// The row an offline event draws from.
    pub offline_row: u8,
}

impl GameTips {
    /// The class of a timed event (a speed lap or a time trial) of button shape `shape`.
    #[must_use]
    pub fn timed_class(&self, shape: Option<i64>) -> TipClass {
        if shape.is_some_and(|shape| self.speed_lap_shapes.contains(&shape)) {
            TipClass::SpeedLap
        } else {
            TipClass::TimeTrial
        }
    }

    /// The rows the pick draws from for an event of `class` and button shape `shape`, in the
    /// executable's order, its own row last. `active_pads` is the event's active weapon pads
    /// while weapons are on, `0` when they are off.
    #[must_use]
    pub fn candidates(&self, class: TipClass, shape: Option<i64>, active_pads: u8) -> Vec<u8> {
        let mut rows = self.always.to_vec();
        for added in self.pad_rows {
            if active_pads & added.pads != 0 {
                rows.extend_from_slice(added.rows);
            }
        }
        if class == TipClass::Combat {
            rows.push(self.combat_row);
        }
        rows.push(self.offline_row);
        rows.push(
            self.shape_rows
                .iter()
                .find(|own| Some(own.shape) == shape)
                .map_or(self.class_rows[class as usize], |own| own.row),
        );
        rows
    }

    /// A picture's entry name, `.gtf` as the front end spells every texture.
    #[must_use]
    pub fn entry(&self, stem: &str) -> String {
        format!("{}{stem}.gtf", self.dir)
    }
}

/// How a progression bar fills: a first target, the loader's milestones, and the
/// easing the bar chases them with.
///
/// HD's bar is **driven by the load's own stages**, not a clock: the constructor
/// stores a first target (`0x002b9a28`), the loader calls
/// `LoadingScreen_SetProgressTarget` (`0x002b2c60`) with a fraction at each stage,
/// and every frame the shown column count moves toward the target by a rate
/// (`0x002b6c88`). See `oag_hd::loading::PROGRESSION`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progression {
    /// The target the bar is built with, as a fraction of the bar.
    pub start: f32,
    /// The target each load stage sets, in order (the first is what the first
    /// reported stage sets). Targets never go back.
    pub milestones: &'static [f32],
    /// Columns the shown count advances each frame, and what the rate returns to
    /// once the bar has caught its target.
    pub rate: f32,
    /// Columns across the bar, which scales every fraction above.
    pub columns: f32,
    /// The three places two titles' loaders differ in how they chase a target.
    pub rules: Rules,
}

/// How a title's loader moves the shown count toward its targets.
///
/// Wipeout HD and Wipeout 2048 run the same class (`LoadingScreen`) and differ in three
/// places, each read from the executable: HD doubles the rate when a target is raised, 2048
/// rescales it by the gap; HD steps every frame, 2048 once per 1/30 s; HD's rate returns to
/// its base on reaching a target, 2048's race manager freezes the rate it has reached as the
/// one it returns to (`docs/ghidra/functions/vita-2048-eu-v104/race-load.md`, "The meter's law").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    /// What raising a target does to the rate.
    pub raise: Raise,
    /// Frames of the screen's own 60 Hz a step lasts: `1` steps every frame, `2` is one
    /// step per 1/30 s.
    pub frames_per_step: u8,
    /// Whether the load's last stage freezes the rate it reached as the rate a clamp
    /// returns to. `false` returns to [`Progression::rate`] for good.
    pub freezes_rate: bool,
}

impl Rules {
    /// Wipeout HD's: double on a raise, a step a frame, back to the base rate.
    pub const HD: Self = Self {
        raise: Raise::Double,
        frames_per_step: 1,
        freezes_rate: false,
    };
}

/// What a raised target does to the rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Raise {
    /// The rate doubles (HD, `0x002b2c60`).
    Double,
    /// The rate is multiplied by `(old gap + new gap) / new gap`, so the bar still reaches
    /// the new target in the time it had left for the old one plus the extra distance
    /// (2048, `LoadingScreen_SetCeiling`).
    Rescale,
}

impl Progression {
    /// The target, in columns, once `stage` stages have been reported: the first
    /// target at `0`, then one milestone per stage.
    #[must_use]
    pub fn target_after(&self, stage: usize) -> f32 {
        let fraction = match stage {
            0 => self.start,
            n => self.milestones.get(n - 1).copied().unwrap_or(1.0),
        };
        fraction * self.columns
    }
}

/// The four labels HD's loading screen writes over its regions, each behind a
/// square bullet.
///
/// **Drawn by the game itself, not a debug overlay.** `LoadingScreen_BuildText`
/// (`0x002b7cd0`) resolves these four from the string table by id; `LoadingScreen_Draw`
/// places them and the brand line (a literal on HD, a string id on Omega, so it lives in
/// the layout file) at fixed positions with `HD_Grey` and a 16 by 16 `square.gtf` bullet
/// (`docs/ghidra/functions/ps3-hdfury-eu/loading-screen.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Labels {
    /// The string table id of the label over the feature illustration.
    pub feature_image: &'static str,
    /// The id of the label over the feature's prose.
    pub feature_description: &'static str,
    /// The id of the label over the progression bar.
    pub progression_bar: &'static str,
    /// The id of the label over the mode icon.
    pub mode_icon: &'static str,
}

/// Which features a loading screen may draw, by the mode about to be raced.
///
/// **A law read out of HD's loading-screen constructor**, not a rotation: it
/// reduces a `rand()` result modulo a range the mode selects, and one mode skips
/// an index. So the law is the *set* of feature indices each mode may draw,
/// indexing [`FeatureStyle::features`], drawn from uniformly. See
/// `oag_hd::loading::DECK`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deck {
    /// Modes with a deck of their own: `(mode id, feature indices)`.
    /// The mode ids are the source executable's own, not any crate's enum.
    pub modes: &'static [(u32, &'static [u8])],
    /// Every other mode's deck when the source carries the Fury content.
    pub otherwise_fury: &'static [u8],
    /// Every other mode's deck when it does not.
    pub otherwise_base: &'static [u8],
    /// Whether this source carries the Fury content, which picks between the two.
    pub fury_content: bool,
}

impl Deck {
    /// The feature indices a race in `mode` may show. `None` mode (a screen not
    /// covering a race) gets every index either default deck names.
    #[must_use]
    pub fn indices(&self, mode: Option<u32>) -> &'static [u8] {
        let otherwise = if self.fury_content {
            self.otherwise_fury
        } else {
            self.otherwise_base
        };
        mode.and_then(|id| self.modes.iter().find(|(own, _)| *own == id))
            .map_or(otherwise, |(_, deck)| deck)
    }
}

/// The two entries the procedural wave needs. Only Pulse authors one. The numbers
/// that *drive* it are `oag_pulse::loading`'s constants (read out of one release's
/// executable; a second title authoring a wave would author its own).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wave {
    /// The entry holding the `<PI_LoadingScreen>` tips.
    pub tips: &'static str,
    /// The strip every column of the wave samples.
    pub glow_strip: &'static str,
    /// Each line's depth in stereo 3D, in [`Wave`]'s band order, as how far apart the eyes
    /// draw it at `3D DEPTH` 100: a share of the picture's width, positive behind the screen
    /// and negative in front of it (`docs/rendering/stereo.md`, "The loading wave").
    pub depth: [f32; 3],
    /// How the screen draws the one tip it shows over a race load: its own picture,
    /// title, body, help line and word. `None` draws the wave over the clear frame only.
    pub card: Option<TipCard>,
}

/// The layout of one tip on a race load, and which tips a race may show. Positions are in the
/// PSP's 480x272 screen and scale to the source's own grid; glyphs, scales and the line gap are
/// that grid's native pixels (`docs/ghidra/functions/psp-pulse-usa/loading-screen.md`, "The tip screen").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TipCard {
    /// The picture's drawn size, from the top left corner.
    pub picture: [f32; 2],
    /// Where the title and the body stand when the tip authors no position of its own.
    pub title_at: [f32; 2],
    /// See [`Self::title_at`].
    pub body_at: [f32; 2],
    /// The body's wrap width when the tip authors none.
    pub wrap: f32,
    /// The body's line pitch when the tip authors none; the help line's too.
    pub line_gap: f32,
    /// The title's scale and colour (straight `[r, g, b, a]`).
    pub title_scale: f32,
    /// See [`Self::title_scale`].
    pub title_colour: [f32; 4],
    /// The help line's string id and position; drawn when the tip asks for it and the string
    /// table carries the id.
    pub help: (&'static str, [f32; 2]),
    /// The platforms whose original draws that line.
    pub help_on: &'static [oag_disc::Platform],
    /// The word over the screen: string id and position, drawn black.
    pub loading: (&'static str, [f32; 2]),
    /// Which tips a race may show, by the tip's `LoadingGroup`.
    pub groups: &'static [(&'static str, TipRule)],
    /// The tips whose words this build writes itself; the picture stays the disc's.
    pub own: &'static [OwnTip],
}

/// Words of ours in place of one tip's, by ids of `assets/ui/strings`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnTip {
    /// The disc's body id (`StringSrc`) of the tip these replace.
    pub replaces: &'static str,
    /// The title's id, `None` to keep the disc's title.
    pub title: Option<&'static str>,
    /// The body's id.
    pub body: &'static str,
}

/// What refuses a tip of one `LoadingGroup`. A group with no rule is always accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipRule {
    /// In a race with no weapon pads, only the tip of this name is accepted.
    WeaponlessOnly(&'static str),
    /// In a race with no weapon pads, the tip of this name is refused.
    WeaponlessRefuses(&'static str),
    /// A tip named after one of these game types (campaign, racebox, LAN, online, in this
    /// order) is accepted only in that type.
    GameType([&'static str; 4]),
    /// In a network race the tip of this name is refused.
    NetworkRefuses(&'static str),
    /// Only the tip named after the race's speed class is accepted.
    SpeedClass,
}

/// The four front-end globals a loading screen resolves, by name.
///
/// **Recovered from the executable**, in this order: HD's loading-screen
/// constructor looks up `FE_HD_BG`, `FE_HD_Grey`, `FE_HD_Blue` and
/// `FE_HD_LightGrey` through the palette lookup and keeps the four at object offset
/// `0x95c`. The `FE_` prefix is the lookup's; the globals are `HD_BG` etc. in
/// `skin.xml`.
///
/// # The roles are the usage counts, not the names
///
/// Each palette names its colours relative to its own ground: where `HD_BG` is
/// white, `HD_Grey` is the *dark* ink; where black, the *light* one. So "light
/// grey" is not the bright one and cannot be read as the text colour. What settles
/// it is how often the original's draw function reads each, per screen variant:
/// `HD_BG` **once**, `HD_Grey` about **ten** times, `HD_Blue` **once**,
/// `HD_LightGrey` **once**: one ground, one workhorse and two single-element
/// colours, with `HD_Grey` the only legible ink against both grounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// The screen's ground. Read once, before the variant branch.
    pub background: &'static str,
    /// Everything written and every mark drawn: text, rules, bracket corners.
    /// Everything written and every mark drawn: text, rules, bracket corners. The
    /// workhorse, and the only one of the four legible against both grounds.
    pub ink: &'static str,
    /// The accent: Fury's red, the base game's pale blue. One element.
    pub accent: &'static str,
    /// The one translucent colour: the **unfilled dots of the progression bar**,
    /// the accent filling them from the left. On the served archive a half-alpha
    /// dark grey, confidence 88, identified from a live frame of the original's
    /// fade-in (`docs/ghidra/functions/ps3-hdfury-eu/loading-screen.md`,
    /// "`HD_LightGrey` is the unfilled dots of the progression bar").
    pub dim: &'static str,
}

/// One piece of a loading screen's own chrome. Named rather than positional so a
/// caller asks for the mark it wants instead of indexing a list in some
/// executable's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chrome {
    /// The marker before the screen's own title.
    TitleArrow,
    /// The marker before a feature's name.
    SubtitleArrow,
    /// The horizontal rules.
    Rule,
    /// The bracket marks round a region.
    Corner,
    /// The progression bar's fill.
    Dot,
    /// The square bullet before a region's label.
    Square,
}

/// One front-end style's worth of features, named as the disc names the style.
///
/// **HD ships every feature illustration twice**, white-and-blue for the base game
/// and black-and-red for Fury, and its `OPT_FE_STYLE` offers exactly two values,
/// `HD` and `FURY`. So the style is an axis of the disc's data, not a preference
/// this project invented, and [`Loading::features`] carries one of these per style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeatureStyle {
    /// What the disc calls this style, and what a settings file stores.
    pub name: &'static str,
    /// Whether this style is the one a front end served with a dark ground
    /// (`HD_BG` near black) is in.
    ///
    /// The front end's menus have no setting to follow: they are drawn in the
    /// style of the archive the source serves, so a source with no saved choice
    /// takes the style whose flag matches that ground, not the first of the
    /// list. See [`Palette::background`].
    pub dark_ground: bool,
    /// Its five, in the order the executable names them.
    pub features: &'static [Feature],
    /// The Bink clip the mode icon's panel plays, by the race's mode id (the
    /// source executable's ids, as [`Deck::modes`] keys them). Empty on a title with
    /// no such panel. A mode with no row draws no icon: which clip each unnamed id
    /// gets is unread (`oag_hd::loading::FEATURES`).
    pub mode_icons: &'static [(u32, &'static str)],
    /// The still the mode icon's panel shows, where the title draws a picture and not a clip.
    /// [`ModeStills::NONE`] on a title that plays clips or has no such panel.
    pub mode_stills: ModeStills,
    /// The track the menus loop in this style, by entry name, or `None` for the title's own
    /// ([`crate::Music::front_end`]). A source without the entry plays the title's own too.
    pub front_end_music: Option<&'static str>,
}

/// The picture the mode icon's panel shows, by the race's mode id (the source
/// executable's ids, as [`Deck::modes`] keys them).
///
/// Omega's constructor picks one texture per mode (`oag_omega::loading`); HD plays a clip
/// instead ([`FeatureStyle::mode_icons`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeStills {
    /// A mode's entry, or `None` for a mode that draws no picture.
    pub modes: &'static [(u32, Option<&'static str>)],
    /// The entry of every mode `modes` does not name; `None` draws nothing.
    pub otherwise: Option<&'static str>,
}

impl ModeStills {
    /// A title with no mode stills.
    pub const NONE: Self = Self {
        modes: &[],
        otherwise: None,
    };

    /// The entry the panel shows for `mode`, if any.
    #[must_use]
    pub fn entry(&self, mode: Option<u32>) -> Option<&'static str> {
        mode.and_then(|mode| self.modes.iter().find(|(id, _)| *id == mode))
            .map_or(self.otherwise, |(_, entry)| *entry)
    }

    /// Every distinct entry this table can show.
    pub fn entries(&self) -> impl Iterator<Item = &'static str> + '_ {
        let mut seen: Vec<&'static str> = Vec::new();
        self.modes
            .iter()
            .filter_map(|(_, entry)| *entry)
            .chain(self.otherwise)
            .filter(move |entry| {
                let fresh = !seen.contains(entry);
                seen.push(entry);
                fresh
            })
    }
}

/// One thing the loading screen teaches while it waits: a picture, a name and a
/// paragraph.
///
/// HD's screen is built around one at a time (its widgets are `FEATURE IMAGE` and
/// `FEATURE DESCRIPTION`), and which is up is what its `Feature type == %i` line
/// reports (`oag_hd::loading::FEATURES`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Feature {
    /// The archive entry holding the illustration.
    pub image: &'static str,
    /// The string table id of the feature's name, or `None` where a title has no
    /// name for one. All five of HD's are named (the text builder's slots were
    /// read); three reuse ids from other namespaces (`MAN_2_BR`, `MAN_2_SS`,
    /// `IG_HUD_ABSORB`).
    pub title: Option<&'static str>,
    /// The string table id of the paragraph under it.
    pub description: &'static str,
    /// The string table id of the heading over the paragraph, not the same on every
    /// feature: `FE_INSTRUCTIONS` over four, `ONL_CON_DESC` over Pilot Assist.
    pub heading: Option<&'static str>,
}
