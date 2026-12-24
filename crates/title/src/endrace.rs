//! Which dialect of screen a title's race-ending definition file is written in.
//!
//! [`crate::FrontEnd::endrace_entry`] says *where* the file is; this says *what
//! reader it needs*, which is the question `oag_game::endrace::load` used to
//! answer by comparing a title's name against Wipeout HD's. The dialects
//! share no widget vocabulary, so a reader for one cannot be pointed at another
//! file by changing the path alone:
//!
//! - [`EndRaceDialect::Pulse`]: the PSP's 480x272 `EndRace Results`/`EndRace
//!   Rewards`/`EndRace Menu`, a per-lap table and a populated option list.
//! - [`EndRaceDialect::Field`]: Wipeout HD/Fury's screens of the same names at
//!   1920x1080, a whole-field standings grid and one `<Block>` per option.
//! - [`EndRaceDialect::Pure`]: Wipeout Pure's `Race End *` screens, a chain of nine
//!   pages nested in `InGame_Definition.xml`'s `EndRace BoxArea` on the PSP's 480x272 grid,
//!   whose rows (laps, field, standings, the proceed menu) the engine fills.
//! - [`EndRaceDialect::Touch`]: Wipeout 2048's `EndRace` screen tree
//!   (`RaceSummary`, `ObjectiveSummary`, `Results`, `Podium`, `Badges`) on a 960x544
//!   touch grid, with an icon-button strip along the bottom.
//!
//! `None` on [`crate::FrontEnd::endrace_style`] means the title's file has not
//! been read, not that it ships none.

/// How a title's end-of-race definition file is written. See the module docs.
use crate::effects::Origin;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndRaceDialect {
    /// The PSP titles' own `EndRace Results`/`Rewards`/`Menu`.
    Pulse,
    /// Wipeout HD/Fury's whole-field `EndRace Results`/`Menu`.
    Field,
    /// Wipeout 2048's touch-grid `EndRace` tree.
    Touch,
    /// Wipeout Pure's `Race End *` chain inside `InGame_Definition.xml`.
    Pure,
}

/// A title's end-of-race dialect with its provenance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EndRaceStyle {
    /// The reader this title's file needs.
    pub dialect: EndRaceDialect,
    /// Where that came from: [`Origin`], ADR-0058's per-entry provenance.
    pub provenance: Origin,
    /// Widget groups of the file, by their `name`, that this title's executable
    /// shows only for a race this build does not run that way: the reader cuts
    /// them out before anything draws.
    pub omitted_groups: &'static [&'static str],
    /// The team and class emblems its results table draws beside a craft, `None` where it
    /// draws none.
    pub emblems: Option<&'static CraftEmblems>,
    /// The groups the results screen shows after one of the title's 2048 campaign events,
    /// `None` where the title has no such race on these screens.
    pub events: Option<EventGroups>,
}

/// The widget groups of a results screen that serves a 2048 event beside an HD race
/// (`docs/ui/endrace-screens.md`, "Omega's 2048 event page").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventGroups {
    /// Cut for an event: what the screen shows only for the other kind of race.
    pub omitted: &'static [&'static str],
    /// The XP block that shows while the race's XP counts.
    pub race_face: &'static str,
    /// The block at the same place that shows the profile's total and rank in turn.
    pub total_face: &'static str,
}

/// The emblem textures a results table draws per craft.
#[derive(Debug)]
pub struct CraftEmblems {
    /// The team logo and the class emblem of a craft id, each `None` where unknown.
    pub of: fn(&str) -> [Option<&'static str>; 2],
    /// Every texture [`Self::of`] can name.
    pub all: &'static [&'static str],
}

/// Two tables are the same where they name the same textures.
impl PartialEq for CraftEmblems {
    fn eq(&self, other: &Self) -> bool {
        self.all == other.all
    }
}

impl Eq for CraftEmblems {}

impl EndRaceStyle {
    /// A dialect read off the title's own file.
    #[must_use]
    pub const fn measured(dialect: EndRaceDialect) -> Self {
        Self {
            dialect,
            provenance: Origin::Measured,
            omitted_groups: &[],
            emblems: None,
            events: None,
        }
    }

    /// [`Self::events`] as `groups`.
    #[must_use]
    pub const fn showing_events(mut self, groups: EventGroups) -> Self {
        self.events = Some(groups);
        self
    }

    /// [`Self::emblems`] as `emblems`.
    #[must_use]
    pub const fn with_emblems(mut self, emblems: &'static CraftEmblems) -> Self {
        self.emblems = Some(emblems);
        self
    }

    /// [`Self::omitted_groups`] as `names`.
    #[must_use]
    pub const fn omitting(mut self, names: &'static [&'static str]) -> Self {
        self.omitted_groups = names;
        self
    }
}
