//! Which AI flies a race's opponents: the recovered original driver
//! (`oag_ai::original`) or this project's own (`oag_ai::Driver`).
//!
//! **The original by default, in every race that has opponents**, until this
//! project's own driver is solid. The Racebox's AI DRIVER row picks this
//! project's instead for a Racebox race ([`racebox_ours`]); every other race
//! keeps the original. `--ai ours` is a developer's switch for testing our
//! driver and overrides every race, the campaign's included.
//!
//! [`decide`] is the pure half, so the rules test without a disc; [`apply`]
//! hands its answer to [`RaceSim::use_original_ai`](oag_raceplay::RaceSim::use_original_ai), which keeps its own honest
//! fallback (no tables for the title and class, or no closed lap) and logs it.

use oag_raceplay::Race;
use oag_title::original_driver::EventAi;

/// `--ai`: whose driver flies the opponents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum AiChoice {
    /// No `--ai`: the original driver, and in the Racebox whichever AI DRIVER says.
    #[default]
    #[value(skip)]
    Unset,
    /// The recovered original driver, with this project's driver as the
    /// fallback where its tables did not read.
    Original,
    /// This project's own driver everywhere, for testing it.
    Ours,
}

/// What the race being started is, as far as the AI choice cares.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Source {
    /// A campaign cell: its resolved `AI_ResolveSkillScale` (`None` for a cell
    /// that authors none, which reads the race's ambient value) and its rung.
    Campaign {
        /// The cell's resolved skill scale.
        skill: Option<f32>,
        /// The cell's integer rung, `0` Easy to `2` Hard.
        level: usize,
    },
    /// A 2048 campaign event and its authored AI, `None` for one with no `ai`
    /// block (Elimination), which keeps this project's driver.
    Event2048(Option<EventAi>),
    /// Anything else with opponents: race box, a two-title race, a direct `--race`. The
    /// race's `[ai] difficulty` stands in for the rung.
    Free(oag_ai::Difficulty),
}

/// Whose driver flies, and the reason when it is ours.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Decision {
    /// The original driver, at this skill scale (`None` reads the ambient
    /// `AI_ResolveSkillScale` the load resolved) and rung. `event` carries a
    /// 2048 event's two AI skills.
    Original {
        /// See [`Source::Campaign::skill`].
        skill: Option<f32>,
        /// The pack shuffle's level, `0..=2`.
        level: usize,
        /// A 2048 event's pad-tracking and weapon-avoidance skills.
        event: Option<(f32, f32)>,
    },
    /// This project's driver, and why.
    Ours(Reason),
}

/// Why a race keeps this project's driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// `--ai ours`.
    Flag,
    /// The race fields no opponents.
    NoOpponents,
    /// A 2048 event that authors no `ai` block (Elimination).
    EventWithoutAi,
    /// More than one human is racing. **Unread, not decided**: the original
    /// field's slot, place and rubber-band handling with several humans has
    /// not been recovered, and filtering slots there is a design question.
    MultipleHumans,
}

impl Reason {
    /// The words the race-start log line uses.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::Flag => "picked: the Racebox's AI DRIVER, or --ai ours",
            Self::NoOpponents => "the race has no opponents",
            Self::EventWithoutAi => "the 2048 event authors no AI block",
            Self::MultipleHumans => "more than one human is racing",
        }
    }
}

/// The rules: `opponents` is whether the grid holds any, `humans` how many
/// slots a person drives.
#[must_use]
pub fn decide(choice: AiChoice, opponents: bool, humans: usize, source: Source) -> Decision {
    if choice == AiChoice::Ours {
        return Decision::Ours(Reason::Flag);
    }
    if !opponents {
        return Decision::Ours(Reason::NoOpponents);
    }
    if humans > 1 {
        return Decision::Ours(Reason::MultipleHumans);
    }
    match source {
        Source::Campaign { skill, level } => Decision::Original {
            skill,
            level,
            event: None,
        },
        Source::Event2048(Some(ai)) => Decision::Original {
            skill: Some(ai.skill_scale),
            level: ai.level,
            event: Some((ai.pad_tracking, ai.weapon_avoidance)),
        },
        Source::Event2048(None) => Decision::Ours(Reason::EventWithoutAi),
        Source::Free(difficulty) => Decision::Original {
            skill: None,
            level: difficulty.level(),
            event: None,
        },
    }
}

/// `[ai] driver` for this project's own driver; anything else is the recovered original.
const OURS_SETTING: &str = "openantigrav";

/// Whether a Racebox race's opponents would fly this project's driver: the developer's `--ai`
/// where it was given, else the AI DRIVER row (`[ai] driver`).
#[must_use]
pub fn racebox_ours(choice: AiChoice, driver: &str) -> bool {
    match choice {
        AiChoice::Unset => driver.eq_ignore_ascii_case(OURS_SETTING),
        AiChoice::Original => false,
        AiChoice::Ours => true,
    }
}

/// Whether a Racebox race of this mode and class could fly either driver: it fields opponents,
/// this project's driver covers the class, and the original's tables name it.
#[must_use]
pub fn drivers_to_choose(title: &oag_title::Title, mode: oag_race::Mode, class: &str) -> bool {
    mode.has_opponents()
        && oag_ai::coverage::project_driver_covers(class)
        && oag_raceplay::original_driver_names_class(title.race, class)
}

/// The AI DRIVER row's values, the `[ai] driver` token and what the row draws for it: none where
/// there is nothing to choose, which leaves the row out.
#[must_use]
pub fn driver_choices(
    title: &oag_title::Title,
    mode: oag_race::Mode,
    class: &str,
) -> Vec<oag_ui::menu::Choice> {
    if !drivers_to_choose(title, mode, class) {
        return Vec::new();
    }
    [("original", "ORIGINAL"), (OURS_SETTING, "OPENANTIGRAV")]
        .into_iter()
        .map(|(value, label)| oag_ui::menu::Choice::labelled(value, label))
        .collect()
}

/// The AI PROTOTYPES row's values, `off` and `on`: none where a prototype could not fly, which
/// leaves the row out. It takes this project's driver, a pick from a roster that has prototypes
/// ([`oag_raceplay::prototype_roster`]) and a mode that fields opponents.
#[must_use]
pub fn prototype_choices(
    title: &oag_title::Title,
    team: &str,
    mode: oag_race::Mode,
    ours: bool,
) -> Vec<oag_ui::menu::Choice> {
    let native = oag_raceplay::prototype_roster(title.race, team).is_some();
    let fields = matches!(
        mode,
        oag_race::Mode::SingleRace | oag_race::Mode::Eliminator
    );
    if ours && native && fields {
        ["off", "on"]
            .into_iter()
            .map(oag_ui::menu::Choice::plain)
            .collect()
    } else {
        Vec::new()
    }
}

/// Decides and acts on `race`, logging once which AI flies and why. Returns
/// whether the original driver flies (`false` for the reasons in [`Reason`]
/// and for [`RaceSim::use_original_ai`](oag_raceplay::RaceSim::use_original_ai)'s own fallbacks, which it logs itself).
pub fn apply(race: &mut Race, choice: AiChoice, source: Source) -> bool {
    apply_noting(race, choice, source).0
}

/// [`apply`], and what a recording must carry to rebuild it: the original driver's request,
/// `None` when this project's flies or when a 2048 event's own skills went with it (those are
/// not in a replay's header, so a rebuild of that race is refused at tick zero by name).
pub fn apply_noting(
    race: &mut Race,
    choice: AiChoice,
    source: Source,
) -> (bool, Option<oag_raceplay::OriginalAi>) {
    let opponents = race.core.sim.world.ship_count > 1;
    let humans = race.core.sim.world.human_slots().count();
    match decide(choice, opponents, humans, source) {
        Decision::Ours(reason) => {
            log::info!("AI: this project's driver flies ({})", reason.text());
            (false, None)
        }
        Decision::Original {
            skill,
            level,
            event,
        } => {
            let flies = race.core.sim.use_original_ai(skill, level);
            if flies && let Some((pad_tracking, weapon_avoidance)) = event {
                race.core
                    .sim
                    .set_original_event_ai_skills(pad_tracking, weapon_avoidance);
            }
            let note =
                (flies && event.is_none()).then_some(oag_raceplay::OriginalAi { skill, level });
            (flies, note)
        }
    }
}

#[cfg(test)]
mod tests;
