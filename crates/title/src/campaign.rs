//! Which campaign a title's front end draws, and what of the campaign it
//! authors: per-title behaviour as data, [ADR-0058]'s second axis after
//! [`crate::effects`] and [`crate::endrace`].
//!
//! `oag-game` answered these by comparing a title's name against Wipeout HD's,
//! Omega's or Pulse's, in six places that each wanted a *different* subset of
//! the five titles. One flag per question is what keeps them apart:
//!
//! | question | Pulse | Pure | HD | 2048 | Omega |
//! | --- | --- | --- | --- | --- | --- |
//! | reader/screen set ([`Campaign::dialect`]) | Pulse | Pure | HD | Pulse | Omega |
//! | grids file `--campaign-cell` reads ([`Campaign::definition_entry`]) | yes | none | yes | none | none |
//! | list campaign read from ([`Campaign::list_entry`]) | none | `Definition.xml` | none | none | none |
//! | circuits gated by `<Unlock Grid>` ([`Campaign::circuit_unlocks`]) | yes | no | no | no | no |
//! | variants gated by loyalty rows ([`Campaign::loyalty_unlocks`]) | yes | no | no | no | no |
//! | `Campaign Selection` ids overlaid ([`Campaign::selection_strings`]) | no | no | yes | no | no |
//! | archive the screen file is read from ([`Campaign::screen_archive`]) | precedence | precedence | `DATA06` | precedence | precedence |
//! | archive the grid files are read from ([`Campaign::grid_archive`]) | precedence | precedence | `DATA06` | precedence | precedence |
//!
//! 2048 reads through Pulse's reader today because nothing else exists to read
//! it with; its [`Campaign::dialect`] is [`Origin::InheritedFrom`] Pulse, which
//! says so instead of leaving the fall-through of an `else` to imply it. It draws
//! no campaign screen (its front end carries no campaign layout), so the dialect
//! is read only by a path that then refuses. Pure's is its own: a list, not a
//! grid (`oag_tables::pure_campaign`).
//!
//! [ADR-0058]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0058-per-title-behaviour-is-title-data-with-provenance.md

use crate::effects::Origin;

/// How a title's `Class Selection` opens its classes (Pure: `ClassSelection_Build`,
/// `docs/formats/pure-campaign.md`, "The class gate"; measured).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassGate {
    /// The classes a fresh profile offers, by the name the class menu authors.
    pub at_start: &'static [&'static str],
    /// The tournament, by its `PI_Tournament` name, whose medal at the class
    /// before opens each later class: any tier counts.
    pub opened_by: &'static str,
}

/// Which reader and draw list a title's campaign screens use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CampaignDialect {
    /// Pulse's `CellMode_Definition.xml` grid and cell screens.
    Pulse,
    /// Wipeout HD/Fury's own copies of the same roles, with their own widget
    /// names (`Event`, `RC Laps`, `NextPoints`, `EPoints Title`).
    Hd,
    /// Wipeout Pure's: no grid at all, a list of events per speed class read off
    /// the plugin `Definition.xml` ([`Campaign::list_entry`]) and each circuit's
    /// `stats.xml`.
    Pure,
    /// Omega's: HD's `PI001` front-end plugin carried forward, read off its own
    /// nineteen grids.
    Omega,
}

impl CampaignDialect {
    /// Whether the screens are drawn with HD's draw list rather than Pulse's.
    ///
    /// Omega is HD's: it used to fall through to Pulse's, which has no arm for
    /// HD's widget names, so their raw ids and the `%d` template drew on
    /// screen.
    #[must_use]
    pub const fn draws_hd_screens(self) -> bool {
        matches!(self, Self::Hd | Self::Omega)
    }
}

/// The two front-end files a title's SINGLE PLAYER chain is read from
/// (`oag_tables::pure_flow`): the skin holding `Main Menu` and `Single Player`,
/// and the definition holding the selection screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlowFiles {
    /// The skin, by entry name.
    pub skin: &'static str,
    /// The selection screens' definition, by entry name.
    pub selection: &'static str,
    /// How far apart the chain's rows sit, in the PSP's 272-line grid. Not
    /// authored (the screens' `<Menu>` widgets state no pitch): **measured** on a
    /// PPSSPP capture, as rows 36 px apart in a window drawn at 2x,
    /// the same on `Main Menu`, `Single Player`, `Class Selection` and the
    /// screens after it.
    pub row_pitch: u16,
}

/// A string this project owns: its id in `assets/ui/strings/english.toml` and
/// the English text it falls back to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wording {
    /// The id.
    pub id: &'static str,
    /// The English text.
    pub text: &'static str,
}

/// How the main menu's campaign row reads on a title whose original names it
/// differently from this project's `RACE CAMPAIGN`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MainRow {
    /// The row's label.
    pub label: Wording,
    /// The line under it while selected.
    pub subtitle: Wording,
}

/// A flyer card's pose in front of its widget's camera: where its centre is and
/// how far it is turned. See `oag_game::flyer::Pose`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardPose {
    /// Turn about the card's vertical axis, radians; negative brings its right edge forward.
    pub yaw: f32,
    /// `(x right, y up, z)` of the card's centre, `z` negative in front of the camera.
    pub offset: [f32; 3],
}

/// `Campaign Selection`'s cards where the title's own code places them instead of leaving them
/// at their widgets' numbers (Omega).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SelectionCards {
    /// Where each card settles: a row per chosen campaign and in it a place per card, both in
    /// `campaignList` order.
    pub places: &'static [&'static [CardPlace]],
    /// How much larger the cards' picture is than `oag_game::flyer`'s camera makes it, about the
    /// middle of the screen, across and down.
    pub zoom: [f32; 2],
    /// How far each campaign's counter moves from where the screen authors it, on the screen's
    /// grid, so that it sits inside the corner marks its card has printed on it.
    pub counters: &'static [[f32; 2]],
}

/// One card's place on `Campaign Selection`, in its widget's units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardPlace {
    /// `(x right, y up, z)`, `z` negative in front of the camera.
    pub position: [f32; 3],
    /// `RotY`, about the widget's own pivot.
    pub yaw: f32,
}

/// Where a title's craft unlock rows are and how a row lands on a Select Team cell: 2048's
/// `SP.xml` `WOShipModelData` rows (`m_pCampaignUnlock`, `m_rankUnlock`), law
/// `ShipModelData_IsUnlocked` (`docs/ghidra/functions/vita-2048-eu-v104/campaign-unlocks.md`,
/// "Which craft are open").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CraftUnlocks {
    /// The campaign file the rows are read from, by entry name.
    pub entry: &'static str,
    /// The grid's columns: `M_TEAM` spellings, in the grid's team index order.
    pub teams: &'static [&'static str],
    /// The grid's rows: `M_LIVERY` spellings, in the grid's craft index order.
    pub liveries: &'static [&'static str],
    /// What the title shows when a craft or an event opens.
    pub presentation: &'static UnlockPresentation,
}

/// What a title shows around its craft and event unlocks: the post-race cards, the locked
/// craft's panel and the ship-unlock movie
/// (`docs/ghidra/functions/vita-2048-eu-v104/unlock-presentation.md`).
#[derive(Debug, PartialEq, Eq)]
pub struct UnlockPresentation {
    /// The event whose first pass unlocks the chrome skins.
    pub chrome_event: &'static str,
    /// The card for that.
    pub chrome: UnlockCard,
    /// One card per kind of rank-bound event, in queue order.
    pub kinds: &'static [KindCard],
    /// The picture behind a text card, which the executable loads over the authored widget
    /// (the patched `Unlocks_Definition.xml` gives it no `src`).
    pub card_background: &'static str,
    /// The ship-unlock movie's entry name, with `{team}` and `{livery}`.
    pub movie: &'static str,
    /// The locked craft's picture, with `{team}` and `{livery}`.
    pub locked_image: &'static str,
    /// The prototype row's `M_LIVERY` spelling.
    pub prototype_livery: &'static str,
    /// The string id of the "reach rank %d" text.
    pub rank_text: &'static str,
    /// The same for a prototype's challenge rank.
    pub prototype_rank_text: &'static str,
    /// The "complete the unlock event of season %d" text.
    pub season_text: &'static str,
}

impl UnlockPresentation {
    /// [`Self::movie`] for one craft.
    #[must_use]
    pub fn movie_for(&self, team: &str, livery: &str) -> String {
        fill(self.movie, team, livery)
    }

    /// [`Self::locked_image`] for one craft.
    #[must_use]
    pub fn locked_image_for(&self, team: &str, livery: &str) -> String {
        fill(self.locked_image, team, livery)
    }
}

fn fill(template: &str, team: &str, livery: &str) -> String {
    template.replace("{team}", team).replace("{livery}", livery)
}

/// One text card: its string ids and picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnlockCard {
    /// The heading's string id.
    pub title: &'static str,
    /// The line under the picture, where the original writes one.
    pub details: Option<&'static str>,
    /// The picture's entry name.
    pub image: &'static str,
}

/// The card for a kind of rank-bound event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KindCard {
    /// The `M_BUTTONSHAPE` values of the events it stands for.
    pub shapes: &'static [i64],
    /// What it shows.
    pub card: UnlockCard,
}

/// What a title's campaign is, with where each answer came from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Campaign {
    /// The reader and draw list.
    pub dialect: CampaignDialect,
    /// The plugin definition naming the campaign grids, by entry name, for the
    /// one reader that takes a grids file on its own (`--campaign-cell`).
    /// `None` on a title whose grids this build reads another way or not at
    /// all.
    pub definition_entry: Option<&'static str>,
    /// The plugin definition a **list-shaped** campaign is read from, by entry
    /// name: Wipeout Pure's `Definition.xml`, whose tracks, leagues and
    /// tournaments with their `<Unlock>` rows are the whole of its campaign.
    /// `None` on a title whose campaign is a grid.
    pub list_entry: Option<&'static str>,
    /// Where a **chain-shaped** campaign's screens are read from: Wipeout Pure's
    /// `Single Player` -> `Class Selection` -> ... walk. `None` on a title whose
    /// campaign is a grid.
    pub flow: Option<FlowFiles>,
    /// The speed classes the class menu hides until earned; `None` offers every
    /// class from the start.
    pub classes_at_start: Option<ClassGate>,
    /// The main menu's campaign row where the title's original names it
    /// differently (`SINGLE PLAYER` on Pure); `None` keeps `RACE CAMPAIGN`.
    pub main_row: Option<MainRow>,
    /// Whether `Confirm` on a locked tile of `Grid Selection` plays no cue; `false` plays the
    /// refused confirm's. HD/Fury's locked tile turns the screen's redirect off, so nothing
    /// hears the press (`docs/ghidra/functions/ps3-hdfury-eu/race-campaign.md`, "`Grid
    /// Selection`'s own gate").
    pub silent_locked_grid: bool,
    /// Whether circuits carry an `<Unlock Grid="...">` this build reads, and
    /// the Track Select list is cut to the ones the profile has opened.
    pub circuit_unlocks: bool,
    /// Whether craft variants carry `loyalty` unlock rows this build reads.
    pub loyalty_unlocks: bool,
    /// The grids definition a `PI_TeamModel`'s own `<Unlock>` rows are evaluated against, on a
    /// title whose models carry Wipeout HD/Fury's rows (`loyalty`, `MedalCountHD`,
    /// `MedalCountFURY`, `grid`): Ship Select offers a model only once its row holds. `None` gates
    /// no model. See `docs/formats/race-setup.md`, "HD-era model unlocks".
    pub model_unlocks: Option<&'static str>,
    /// Lists every `PI_TeamModel` of [`Self::model_unlocks`]'s title and holds none of their
    /// `<Unlock>` rows against the player. The title's own choice for players, where what the
    /// original holds back is not known; a test build uses `--unlock-all` instead.
    pub models_all_open: bool,
    /// Where a title's craft carry `WOShipModelData` unlock terms this build reads, and how
    /// they land on the Select Team grid. `None` locks no craft this way.
    pub craft_unlocks: Option<CraftUnlocks>,
    /// Where [`Self::circuit_unlocks`] and [`Self::loyalty_unlocks`] came from,
    /// apart from [`Self::origin`]: a `false` there is "measured absent" on one
    /// title (Pure authors none) and merely "not wired" on the others, which is
    /// [`Origin::Chosen`] and says so.
    pub unlocks_origin: Origin,
    /// Whether an event's medal, XP, unlocks, records row and ghost are filed only when the race
    /// ends (finish, wreck, END SESSION), so a pause's QUIT or RESTART keeps none of them; a
    /// Speed Lap's RESTART still keeps its best lap. `false` files the run at every pause.
    /// Read off 2048's executable (`docs/ghidra/functions/vita-2048-eu-v104/pause-quit.md`);
    /// only a title with its own events (`oag_2048::campaign`) reads it. A title whose Speed
    /// Lap pause screen builds no [`crate::PauseAction::EndSession`] cannot set it: its run
    /// would never end.
    pub events_file_at_race_end: bool,
    /// Whether `Campaign Selection`'s own ids are missing from the language
    /// table the front end carries and have to be overlaid from the archive
    /// that has them (HD/Fury only).
    pub selection_strings: bool,
    /// The archive label whose copy of the campaign screen file
    /// (`CellMode_Definition.xml`) is the one to read, where a title ships
    /// several that disagree and the front end's own precedence lands on the
    /// wrong one (Wipeout HD/Fury: `DATA06`'s later build, not `DATA02`'s).
    /// `None` reads the copy the source's ordinary precedence serves.
    pub screen_archive: Option<&'static str>,
    /// The archive label whose copy of each `grid_NN.xml` wins over the
    /// source's ordinary precedence, for a grid that archive carries; a grid it
    /// does not carry is read by precedence. Wipeout HD/Fury: `DATA06`, whose
    /// `grid_00`..`grid_07` carry the three medal rungs per cell where
    /// `DATA02`'s older copy carries one flat set, equal to the hard rung.
    /// `None` reads every grid by precedence.
    pub grid_archive: Option<&'static str>,
    /// The factor Fury's flyer card texels are multiplied by where a card is drawn over the
    /// page (no tone stage behind the menus) and it is not `oag_game::flyer::FURY_GAIN`, HD's
    /// stand-in for the exposure its front end applies.
    /// Omega: 1.0, fitted off one shadPS4 frame (red field 0x40 against 0x80 at 2.0), not read off a shader.
    pub fury_card_gain: Option<f32>,
    /// Where `Grid Selection`'s flyer card stands where it is not
    /// `oag_game::flyer::GRID_POSE` (HD's, fitted to RPCS3 frames). Omega:
    /// measured off one shadPS4 frame and chosen, its own camera constants
    /// unread (`docs/ui/campaign-screens.md`).
    pub grid_card_pose: Option<CardPose>,
    /// Where `Campaign Selection`'s cards stand where the title's code places them; `None` leaves
    /// each at its widget's numbers.
    pub selection_cards: Option<SelectionCards>,
    /// Which stored row of `Hexmedal_HD`'s difficulty block (0..3, 61 px apiece) holds gold,
    /// silver and bronze, where it is not HD's `[0, 1, 2]` (gold on top). Omega's atlas keeps
    /// HD's blocks in HD's order but stores each block's tiers bronze, silver, gold from the
    /// top, so the authored `v = 0/61/122` of `Target0/1/2 Medal` lands on bronze, silver, gold
    /// (`docs/formats/omega-status.md`, "The medal atlas"). `None` is HD's order; Pulse, Pure
    /// and 2048 draw no such atlas.
    pub medal_tier_rows: Option<[u8; 3]>,
    /// The campaign cell modes (`mode=` spellings, `oag_tables::race_campaign::Mode::as_str`)
    /// whose medal is a count to reach: the cell's `Gold`/`Silver`/`Bronze` are compared with
    /// `>=` where every other mode's are `<=` (a place or a time). A mode listed here is also
    /// measured as the player's count (an Eliminator's kills); one that is not is measured as
    /// a place. Pulse: Zone and Elimination (`Cell_EvaluateMedal`). HD and Omega: Zone and
    /// Detonator, so an Eliminator cell's `1`/`2`/`3` are place thresholds
    /// (`docs/ghidra/functions/ps3-hdfury-eu/cell-medal-award.md`).
    pub counting_modes: &'static [&'static str],
    /// Whether the front end ends its frame with the race's bloom over a glow mask its widgets
    /// stamp, and how well that is known. Pulse PSP: its Grid and Cell Selection frames end with
    /// `Bloom_Draw` (a GE dump), reading the stencil references the `Selector`, the card title
    /// and the footer tab write (`docs/ui/campaign-screens.md`, "The halo is the front end's
    /// bloom"). `None` draws no front-end bloom: Pure's is unmeasured, HD, Omega and 2048 draw
    /// theirs another way.
    pub frontend_glow: Option<Origin>,
    /// Where the dialect, grids file, selection flag, screen archive and grid
    /// archive came from.
    pub origin: Origin,
    /// Whether a mod's custom campaigns (`campaigns/*.toml`, ADR-0077) can be
    /// played on this title: its campaign draws the hex grid they compile to.
    /// **Chosen**: Pulse, HD/Fury and Omega; Pure draws a list and 2048 has no
    /// hex screens to draw them on yet.
    pub custom_campaigns: bool,
    /// Where an `SP.xml` event campaign's circuits live, as the directory holding one
    /// `<track_name>\track.vex` per `TrackDefinition`; `None` on a title that ships no such
    /// campaign. 2048: `Data\art\published\environments`; Omega: `Data\Environments2048`
    /// (10 of 10 `SP.xml` tracks resolve there, none under 2048's spelling).
    pub event_track_dir: Option<&'static str>,
}

impl Campaign {
    /// [`Self::medal_tier_rows`] with HD's order where the title does not set one.
    #[must_use]
    pub const fn medal_rows(&self) -> [u8; 3] {
        match self.medal_tier_rows {
            Some(rows) => rows,
            None => [0, 1, 2],
        }
    }
}
