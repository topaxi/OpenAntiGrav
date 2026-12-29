//! What an Eliminator is won on. A title states it here and the race resolves it once at load, so
//! nothing reads a title during a race.

/// A title's Eliminator rule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EliminatorRule {
    /// The first craft to a kill target ends it: Pulse
    /// (`docs/ghidra/functions/psp-pulse-usa/eliminator-kill-target.md`).
    Kills,
    /// The first craft to a score target ends it: HD and Fury, and 2048 and Omega on the same
    /// awards (`docs/ghidra/functions/ps3-hdfury-eu/eliminator-score.md`, "Other titles").
    Score(ScoreRule),
}

/// A title's Eliminator flip: the craft turns half about its own up axis on a button press.
/// `docs/ghidra/functions/ps3-hdfury-eu/eliminator-flip.md`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlipRule {
    /// How long the half turn takes, seconds, for a craft whose handling file authors no
    /// `eliminator_flip_time` of its own.
    pub seconds: f32,
}

impl FlipRule {
    /// HD and Fury's flip, and 2048's and Omega's on the same executable lineage: `0.2 s`
    /// (`docs/ghidra/functions/ps3-hdfury-eu/eliminator-flip.md`, "Per title").
    pub const FURY: Self = Self { seconds: 0.2 };
}

/// The awards of a score Eliminator and where a Racebox race's target comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScoreRule {
    /// Points per point of damage dealt.
    pub damage: f32,
    /// Points for a kill, on top of the fatal blow's damage points.
    pub kill: f32,
    /// Points for a lap.
    pub lap: f32,
    /// Points a destroyed craft loses, never below zero. Not scaled.
    pub death: f32,
    /// The target a race starts on when no event authors one.
    pub target: ScoreTarget,
    /// The floating `+N` a person's damage and kill awards raise at the victim, `None` where the
    /// title raises none.
    pub popups: Option<PopupStyle>,
}

/// How a title's executable writes the floating `+N` (`ScoreFeedBack0`-`15`) over the layout's
/// authored widgets: the size and the decimals
/// (`docs/ghidra/functions/ps3-hdfury-eu/eliminator-score.md`, "The popup";
/// `docs/ghidra/functions/vita-2048-eu-v104/score-popup.md`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PopupStyle {
    /// The scale under [`Self::LARGE_FROM`] points.
    pub small: f32,
    /// The scale from it.
    pub large: f32,
    /// When the amount is written with two decimals.
    pub decimals: PopupDecimals,
}

/// When a popup is `+%3.2f` and not `+%3.0f`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupDecimals {
    /// HD's: under one point only.
    UnderOne,
    /// 2048's and Omega's: whenever the amount has a fractional part, so `3.5` reads `+3.50`.
    Fractional,
}

impl PopupStyle {
    /// The points from which a popup takes [`Self::large`].
    pub const LARGE_FROM: f32 = 1000.0;
    /// HD and Fury's.
    pub const HD: Self = Self {
        small: 1.2,
        large: 2.0,
        decimals: PopupDecimals::UnderOne,
    };
    /// 2048's and Omega's, in the `HD_LINEAGE` game modes their Eliminator runs in.
    pub const LINEAGE_2048: Self = Self {
        small: 0.6,
        large: 1.0,
        decimals: PopupDecimals::Fractional,
    };

    /// The scale of a popup of `points`.
    #[must_use]
    pub fn scale_of(&self, points: f32) -> f32 {
        if points < Self::LARGE_FROM {
            self.small
        } else {
            self.large
        }
    }

    /// Whether a popup of `points` is written with two decimals.
    #[must_use]
    pub fn two_decimals(&self, points: f32) -> bool {
        match self.decimals {
            PopupDecimals::UnderOne => points < 1.0,
            PopupDecimals::Fractional => points.fract() != 0.0,
        }
    }
}

impl ScoreRule {
    /// HD and Fury's awards (`docs/ghidra/functions/ps3-hdfury-eu/eliminator-score.md`, "The
    /// law") with the given target source. One definition for every title that plays them: HD
    /// itself, the titles on its lineage, and Pulse's FURY rule set ([`FuryRules`]).
    pub const fn fury(target: ScoreTarget) -> Self {
        Self {
            damage: 0.1,
            kill: 20.0,
            lap: 5.0,
            death: 5.0,
            target,
            popups: None,
        }
    }
}

/// Where a score Eliminator's target comes from outside an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScoreTarget {
    /// The definition holding the Racebox slider whose minimum is the target, and whose steps
    /// the `TARGET` row offers.
    Slider(&'static str),
    /// The executable's own default, for a title with no such slider.
    Fixed(u32),
    /// A title with no slider of its own that plays another title's: the steps it offers, `min`
    /// to `max` by `step`, and a race with no pick starts on `min`. Pulse's FURY rule set carries
    /// HD's Racebox slider (`minSlide` 200, `maxSlide` 600, `incSlide` 20, read off HD's
    /// `racebox_definition.xml` by `selection_screens_ground_truth`).
    Range {
        /// The first step, and what an untouched row races on.
        min: u32,
        /// The last step.
        max: u32,
        /// What one press moves it by.
        step: u32,
    },
}

impl ScoreTarget {
    /// The steps a [`Self::Range`] offers, empty for the other sources.
    #[must_use]
    pub fn steps(self) -> Vec<u32> {
        match self {
            Self::Range { min, max, step } => {
                (min..=max.max(min)).step_by(step.max(1) as usize).collect()
            }
            Self::Slider(_) | Self::Fixed(_) => Vec::new(),
        }
    }
}

/// How a score Eliminator's opponents spend the weapons they hold, so a race reaches its target at
/// about the original's length (`docs/gameplay/race-modes.md`, "The pace of a score Eliminator").
/// Every term is ours: opponents fighting on the original's fire law take them only where
/// [`Self::binds_original_law`] says so.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScorePaceTerms {
    /// The share of a pilot's own trigger span every tier lays Mines and Bombs at.
    pub trigger_share: f32,
    /// Seconds an opponent holds a Mine, Bomb or Cannon before it spends it on the Shield instead,
    /// or `None` to hold it until it is used. A held weapon blocks the next pad.
    pub stale_seconds: Option<u32>,
    /// Whether these terms also bind opponents that fight on the original's fire law: `true` for a
    /// rule set no original plays (Pulse's FURY), `false` where the original decides for itself.
    pub binds_original_law: bool,
}

impl ScorePaceTerms {
    /// The terms tuned on a draw that still holds the Repulser and the Shuriken: both are spent
    /// within about a second and a half, so the three slow weapons are fewer of the grants.
    /// Pulse and Pure state it, where no score Eliminator reads it.
    pub const WITH_REPULSER_AND_SHURIKEN: Self = Self {
        trigger_share: 0.2,
        stale_seconds: None,
        binds_original_law: true,
    };
}

/// How a title plays HD/Fury's Eliminator beside its own, chosen per race (the Racebox's rule-set
/// row, a custom campaign event's `rules`). Every field is what the rule set changes: nothing
/// else of the race differs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FuryRules {
    /// What the race is won on.
    pub rule: EliminatorRule,
    /// The flip the rule set gives a craft.
    pub flip: Option<FlipRule>,
    /// How its opponents spend weapons, read where [`Self::rule`] is a score.
    pub score_pace: ScorePaceTerms,
    /// Whether a craft facing back down the track loses its engine
    /// (`oag_raceplay`'s `wrong_way_kill`). A rule set with a flip has none: the flip turns the
    /// craft round on purpose.
    pub wrong_way_kill: bool,
    /// The layout fragment that adds the field strip to the title's Eliminator HUD, an entry name
    /// the asset layers answer (this project's fallback when no disc holds it). `None`: the
    /// title's HUD is drawn as it is.
    pub field_strip: Option<&'static str>,
}

impl FuryRules {
    /// The steps the Racebox's `TARGET` row offers under these rules, empty where the rule set
    /// has no [`ScoreTarget::Range`].
    #[must_use]
    pub fn score_target_steps(&self) -> Vec<u32> {
        match self.rule {
            EliminatorRule::Score(rule) => rule.target.steps(),
            EliminatorRule::Kills => Vec::new(),
        }
    }
}

/// Which of a title's Eliminator rule sets a race plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RuleSet {
    /// The title's own: [`crate::Title::eliminator`].
    #[default]
    Native,
    /// HD/Fury's, as the title plays it: [`crate::Title::eliminator_fury`].
    Fury,
}

impl RuleSet {
    /// The spelling a setting, a campaign file and a replay header store.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Native => "native",
            Self::Fury => "fury",
        }
    }

    /// The set a stored name spells, `None` for any other word.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "native" => Some(Self::Native),
            "fury" => Some(Self::Fury),
            _ => None,
        }
    }
}
