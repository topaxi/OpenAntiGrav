//! The fixed race every benchmark flies.
//!
//! One definition for the in-game benchmark; `scripts/bench-render.py`'s `COMMON` table is the
//! same race spelled as flags, and `the_offscreen_bench_flies_the_same_race` holds the two
//! together. A row changed here changes what every stored result means.
//!
//! Only what the simulation reads is pinned. Graphics settings, the HUD and the preset are the
//! player's (or the preset's): they change what the frames cost, never the race.

use oag_race::Mode;
use oag_raceplay::Options;

/// The world generator's seed.
pub const SEED: u64 = 1;

/// The race mode: a Single Race against the full AI field, weapons on.
pub const MODE: Mode = Mode::SingleRace;

/// The speed class: the CLI's default, which every title resolves against its own ladder.
pub const CLASS: &str = "venom";

/// Ticks after which a race that has not ended is stopped and reported `finished: false`.
pub const TICK_CAP: u32 = 40_000;

/// Ticks of the start-line countdown (`oag_race::state::COUNTDOWN_TICKS`): the frames drawn
/// before the craft are released are in the file's frame count and in no summary. The grid is
/// still, and the first drawn frames pay pipeline and buffer first use.
pub const COUNTDOWN_TICKS: u64 = oag_race::state::COUNTDOWN_TICKS;

/// Ticks a pre-race flyby that only a press ends (HD's repeats its 173 to 188 s tour for ever)
/// plays before the run presses for it: 27 s, the longest flyby Pulse's own circuits end on, so
/// a benchmark's flyby is about as long on every title (`docs/tools/in-game-benchmark.md`).
pub const SKIP_ONLY_FLYBY_TICKS: u32 = 27 * 60;

/// Sets every option the simulation reads to the benchmark's race, over whatever the front end
/// had chosen: the title's default circuit and team, a Single Race at the default class and the
/// default AI difficulty, the field and weapons the mode ships with, one person, no seats picked, no craft
/// posed. The player's craft is flown by the autopilot (`Session::autopilot`, not an option).
pub fn pin(options: &mut Options) {
    options.mode = MODE;
    options.seed = Some(SEED);
    options.track = None;
    options.foreign_track = None;
    options.team = None;
    options.hull_variant = None;
    options.skin = None;
    options.livery = None;
    options.class = CLASS.to_string();
    options.no_driver_for_class = !oag_ai::coverage::project_driver_covers(CLASS);
    options.difficulty = oag_ai::Difficulty::default();
    options.skill_level = None;
    options.laps_override = None;
    options.campaign_board = None;
    options.weapons_override = None;
    options.eliminator_kill_target = None;
    options.eliminator_score_target = None;
    options.eliminator_rules = oag_title::eliminator::RuleSet::Native;
    options.zone_stage = None;
    options.opponents = false;
    options.opponent_teams = Vec::new();
    options.grid_teams = Vec::new();
    options.seat_picks = Vec::new();
    options.field = Vec::new();
    options.pose = None;
    options.camera = None;
    options.fov_override = None;
    options.people = 0;
    options.demo = false;
}

/// Takes out of `options` everything of the player's that is not the game as shipped: the mods'
/// simulation modules, effects, shaders and sounds, texture packs, and the override directory
/// mounted ahead of the disc. A benchmark with its mods off flies the same race and draws the
/// same frames on every machine (`docs/tools/in-game-benchmark.md`).
pub fn without_mods(options: &mut Options) {
    options.extensions = Vec::new();
    options.find_extensions = None;
    options.recorded_mods = None;
    options.find_texture_packs = None;
    options.no_overrides = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_without_mods_clears_every_door_a_mod_comes_in_by() {
        let mut options = Options {
            find_extensions: Some(oag_raceplay::extensions::Finder(std::sync::Arc::new(
                || Ok(Vec::new()),
            ))),
            find_texture_packs: Some(oag_raceplay::texture_pack::Finder(std::sync::Arc::new(
                |_, _| Vec::new(),
            ))),
            ..Options::default()
        };
        without_mods(&mut options);
        assert!(options.find_extensions.is_none());
        assert!(options.extensions.is_empty());
        assert!(options.find_texture_packs.is_none());
        assert!(options.no_overrides);
    }

    /// `scripts/bench-render.py` is the offscreen bench's race; it must say what this says.
    #[test]
    fn the_offscreen_bench_flies_the_same_race() {
        let script = include_str!("../../../../scripts/bench-render.py");
        let common = script
            .split("COMMON = [")
            .nth(1)
            .and_then(|rest| rest.split(']').next())
            .expect("COMMON table");
        assert!(common.contains("\"--mode\", \"single_race\""), "{common}");
        assert!(
            common.contains(&format!("\"--seed\", \"{SEED}\"")),
            "{common}"
        );
        assert!(common.contains("\"--autopilot\""), "{common}");
        assert!(
            !common.contains("--class"),
            "the script takes the CLI's class default"
        );
        assert!(
            script.contains(&format!("TICK_CAP = {TICK_CAP}")),
            "tick cap"
        );
    }
}
