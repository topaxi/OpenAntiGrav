//! One race, built the same way on the server and on every client.
//!
//! The protocol sends inputs and a state hash, never state, so the server and the
//! client must start from the same `RaceSim` bit for bit: the same content, the
//! same options, and the same settings applied after `Race::start`. Both ends go
//! through [`options`] and [`prepare`] here and nowhere else, and the client proves
//! it arrived at the server's state by the tick-0 hash ([`fingerprint`]) before the
//! race begins.
//!
//! # Chosen, not measured
//!
//! Version 1 races hold these fixed, each a setting that is one per race in this
//! engine rather than one per person:
//!
//! - **This project's AI driver flies the opponents.** The original driver's
//!   handling of several humans is unread (`oag_game::ai_choice`'s own
//!   `MultipleHumans`), and one rule for every network race keeps the server and
//!   the client on one path.
//! - **Pilot assist off** for every person (a per-seat assist is open work).
//! - **Weapons are the room's**, and they are predicted simulation, not server events
//!   (ADR-0071): a client compares the discrete weapon state at every confirmed tick
//!   ([`crate::weapon_sync`]).
//! - **Every person's slot is [`oag_gameplay::Controller::Remote`] on every peer**, the client's
//!   own included, because the controllers are hashed. Which slot is this machine's
//!   is view-side: `Race::set_seat`.

use crate::sentences;
use anyhow::{Context, Result, anyhow};
use oag_raceplay::race_mods::mounting::Mount;
use oag_raceplay::{Options, Race};
use oag_title::eliminator::RuleSet;

use crate::wire::RaceParams;
use crate::wire::board::{Board, BoardRow};

/// The race options `params` names, opened from `source` (this machine's own copy
/// of the title).
///
/// # Errors
///
/// A mode, difficulty or control scheme this build does not know.
pub fn options(params: &RaceParams, source: &str) -> Result<Options> {
    let mode = crate::series::mode(&params.mode)
        .ok_or_else(|| anyhow!("the server's race mode {:?} is unknown here", params.mode))?;
    let difficulty = oag_ai::Difficulty::from_name(&params.difficulty).ok_or_else(|| {
        anyhow!(
            "the server's difficulty {:?} is unknown here",
            params.difficulty
        )
    })?;
    scheme(params)?;
    let rules = rule_set(&params.eliminator_rules).ok_or_else(|| {
        anyhow!(
            "the server's Eliminator rules {:?} are unknown here",
            params.eliminator_rules
        )
    })?;
    let fury = mode == oag_race::Mode::Eliminator && rules == RuleSet::Fury;
    Ok(Options {
        source: source.to_string(),
        track: Some(params.track.clone()).filter(|t| !t.is_empty()),
        team: seat_team(params, 0),
        livery: seat_livery(params, 0),
        seat_picks: (1..usize::from(params.people).min(oag_gameplay::MAX_PLAYERS))
            // A seat with no team ends the list: a pick is the next slot's, so none may be skipped.
            .map_while(|seat| seat_team(params, seat).map(|team| (seat, team)))
            .map(|(seat, team)| oag_raceplay::SeatPick {
                team,
                hull_variant: None,
                skin: None,
                livery: seat_livery(params, seat),
            })
            .collect(),
        class: params.class.clone(),
        mode,
        difficulty,
        seed: Some(params.seed),
        people: params.people,
        opponents: params.opponents,
        weapons_override: Some(params.weapons),
        laps_override: lap_count(mode, params.laps),
        eliminator_rules: if fury { RuleSet::Fury } else { RuleSet::Native },
        zone_battle_target: (mode == oag_race::Mode::ZoneBattle && params.zone_target > 0)
            .then_some(u16::from(params.zone_target)),
        // `score_law` takes only a step the rules offer in a network race.
        eliminator_score_target: (mode == oag_race::Mode::Eliminator
            && params.eliminator_score_target > 0)
            .then_some(u32::from(params.eliminator_score_target)),
        eliminator_kill_target: (mode == oag_race::Mode::Eliminator
            && !fury
            && params.eliminator_kill_target > 0)
            .then_some(u32::from(params.eliminator_kill_target)),
        no_driver_for_class: !oag_ai::coverage::project_driver_covers(&params.class),
        server_source: true,
        // Every leg draws the first leg's field, on the grid the server dealt.
        roster_seed: params.series.as_ref().map(|series| series.roster_seed),
        tournament_grid: params
            .series
            .as_ref()
            .map_or_else(Vec::new, |series| series.grid.clone()),
        tournament_grid_places_people: params
            .series
            .as_ref()
            .is_some_and(|series| !series.grid.is_empty()),
        mixed_room: Some(params.family.clone()).filter(|family| !family.is_empty()),
        // A network race: it mounts the room's mods and nothing else that changes a race
        // (`load_with`).
        network: true,
        ..Options::default()
    })
}

/// The Eliminator rule set a wire name spells: empty is the title's own, `None` a name this
/// build does not know.
#[must_use]
pub fn rule_set(name: &str) -> Option<RuleSet> {
    if name.is_empty() {
        return Some(RuleSet::Native);
    }
    RuleSet::from_name(name)
}

/// What a race message or a room says of the Eliminator picks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EliminatorPicks {
    /// The rule set's name, empty for the title's own.
    pub rules: String,
    /// The FURY score target, `0` for the rules' own minimum.
    pub score_target: u16,
    /// The kill-count target, `0` for the mode's own.
    pub kill_target: u8,
}

/// The picks `options` holds, the inverse of [`options`]: nothing outside an Eliminator, the
/// score target under any rules, the kill target under the title's own.
#[must_use]
pub fn eliminator_picks(options: &Options) -> EliminatorPicks {
    if options.mode != oag_race::Mode::Eliminator {
        return EliminatorPicks::default();
    }
    let fury = options.eliminator_rules == RuleSet::Fury;
    EliminatorPicks {
        rules: if fury {
            options.eliminator_rules.name().to_string()
        } else {
            String::new()
        },
        score_target: options
            .eliminator_score_target
            .and_then(|target| u16::try_from(target).ok())
            .unwrap_or(0),
        kill_target: options
            .eliminator_kill_target
            .filter(|_| !fury)
            .and_then(|target| u8::try_from(target).ok())
            .unwrap_or(0),
    }
}

/// The mode a network race of a pick of `mode` runs, on a LAN host and in an online room alike:
/// `mode` itself where it seats any number of people, else a Single Race (Head to Head seats
/// exactly two, Detonator one: `Mode::max_people`).
#[must_use]
pub fn network_mode(mode: oag_race::Mode) -> oag_race::Mode {
    if mode.max_people().is_some() {
        oag_race::Mode::SingleRace
    } else {
        mode
    }
}

/// Whether a network race of `mode` has weapons, `pick` being the host's `WEAPONS` pick: only a
/// Single Race has the choice, every other mode keeps its own rule (ADR-0109).
#[must_use]
pub fn room_weapons(mode: oag_race::Mode, pick: bool) -> bool {
    if matches!(
        mode,
        oag_race::Mode::SingleRace | oag_race::Mode::Tournament
    ) {
        pick
    } else {
        mode.weapons_enabled()
    }
}

/// [`room_weapons`] for the race the RACE page holds in `options`; an untouched row is on.
#[must_use]
pub fn network_weapons(options: &Options) -> bool {
    room_weapons(
        network_mode(options.mode),
        options.weapons_override.unwrap_or(true),
    )
}

/// Whether `mode` ends on a lap count, so a room may set one. `Options::laps_override` must
/// not be set for the rest: Speed Lap and Zone never end on their own, and Eliminator ends on
/// kills.
#[must_use]
pub fn mode_has_laps(mode: oag_race::Mode) -> bool {
    mode.laps_target(oag_race::SpeedClass::ALL[0]).is_some()
}

/// The lap count a race runs: the room's, in a mode that ends on laps, else the mode's own.
fn lap_count(mode: oag_race::Mode, laps: u8) -> Option<u32> {
    (laps > 0 && mode_has_laps(mode)).then_some(u32::from(laps))
}

/// The team seat `seat` flies: its own entry in [`RaceParams::teams`], else the race's default.
fn seat_team(params: &RaceParams, seat: usize) -> Option<String> {
    let team = params
        .teams
        .get(seat)
        .filter(|team| !team.is_empty())
        .unwrap_or(&params.team);
    (!team.is_empty()).then(|| team.clone())
}

/// The skin seat `seat` flies its team in: its own entry in [`RaceParams::liveries`], if any.
fn seat_livery(params: &RaceParams, seat: usize) -> Option<String> {
    params
        .liveries
        .get(seat)
        .filter(|livery| !livery.is_empty())
        .cloned()
}

fn scheme(params: &RaceParams) -> Result<oag_gameplay::ControlScheme> {
    oag_gameplay::ControlScheme::from_name(&params.scheme).ok_or_else(|| {
        anyhow!(
            "the server's control scheme {:?} is unknown here",
            params.scheme
        )
    })
}

/// Applies what a network race holds fixed (the module doc) to a race just
/// started from [`options`]. Both ends call it before [`fingerprint`].
///
/// # Errors
///
/// A control scheme this build does not know.
pub fn prepare(race: &mut Race, params: &RaceParams) -> Result<()> {
    race.core.sim.set_control_scheme(scheme(params)?);
    race.core.sim.set_autopilot(false);
    // Off for everybody unless the room allowed it, in which case each seat flies the level
    // that person asked for: the same list on both ends, so the physics agrees.
    race.core
        .sim
        .set_pilot_assist(oag_physics::pilot_assist::Level::Off);
    race.core.sim.apply_room(&room(params));
    Ok(())
}

/// What `params` holds fixed beyond [`options`], for [`RaceSim::apply_room`](oag_raceplay::RaceSim::apply_room) and a recording's header.
#[must_use]
pub fn room(params: &RaceParams) -> oag_raceplay::replay::Room {
    let people = params
        .people
        .min(u8::try_from(oag_gameplay::MAX_PLAYERS).unwrap_or(u8::MAX));
    oag_raceplay::replay::Room {
        people,
        assists: (0..usize::from(people))
            .map(|seat| seat_assist(params, seat))
            .collect(),
        barrel_rolls: !params.no_barrel_rolls,
        zone_target: zone_target(params),
    }
}

/// The `options` table a recording of this room's race carries, so the file rebuilds as the
/// race: the launch settings `prepare` applies, and the room.
///
/// # Errors
///
/// A difficulty or control scheme this build does not know.
pub fn replay_options(params: &RaceParams) -> Result<std::collections::BTreeMap<String, String>> {
    let difficulty = oag_ai::Difficulty::from_name(&params.difficulty).ok_or_else(|| {
        anyhow!(
            "the server's difficulty {:?} is unknown here",
            params.difficulty
        )
    })?;
    let launch = oag_raceplay::replay::Launch {
        scheme: scheme(params)?,
        difficulty,
        autopilot: false,
        pilot_assist: oag_physics::pilot_assist::Level::Off,
        original_ai: None,
        zone_target: None,
        campaign_skill: None,
        skill_level: None,
    };
    let mut table = launch.to_table();
    table.extend(room(params).to_table());
    Ok(table)
}

/// The Pilot Assist level seat `seat` flies: its entry in [`RaceParams::assists`], else off.
fn seat_assist(params: &RaceParams, seat: usize) -> oag_physics::pilot_assist::Level {
    params
        .assists
        .get(seat)
        .and_then(|&i| oag_physics::pilot_assist::Level::ALL.get(usize::from(i)))
        .copied()
        .unwrap_or_default()
}

/// The zone a Zone race ends at, or `None` for the original's own Zone (and in any other mode).
fn zone_target(params: &RaceParams) -> Option<u16> {
    let zone = oag_race::Mode::from_name(&params.mode) == Some(oag_race::Mode::Zone);
    (zone && params.zone_target > 0).then_some(u16::from(params.zone_target))
}

/// Hands the craft of every seat in `away` (a [`crate::wire::TickRecord::retired`] mask) to the
/// driver that flies a dropped person's seat: a person who left must not hold the race open
/// (`RaceSim::finished` counts only people), and the craft crawls round with its pickup kept
/// (`Race::set_away`). Both ends call it with the same mask at the same tick. **Chosen, not
/// measured**: the original has no network race.
pub fn retire(race: &mut Race, away: u8) {
    for slot in 0..oag_gameplay::MAX_PLAYERS.min(8) {
        if away >> slot & 1 == 1 {
            race.set_away(slot);
        }
    }
}

/// Hands every away seat missing from `away` back to its person: the countdown of
/// `Race::hand_back`, with the pickup held before the drop still held.
pub fn return_seats(race: &mut Race, away: u8) -> bool {
    let mut returned = false;
    for slot in 0..oag_gameplay::MAX_PLAYERS.min(8) {
        if away >> slot & 1 == 0 {
            returned |= race.hand_back(slot);
        }
    }
    returned
}

/// [`retire`] and [`return_seats`] for one tick's mask: the whole of a seat's presence, applied
/// before the tick runs on the host and on a client's confirmed state alike.
pub fn presence(race: &mut Race, away: u8) {
    retire(race, away);
    // Only on a return: a client presents its confirmed state here, unfinished for some
    // ticks after its prediction finished and took the board the player is looking at.
    if return_seats(race, away) {
        race.core.discard_unfinished_results();
    }
    #[cfg(feature = "test-cheats")]
    staged_wreck(race);
}

/// A wreck a test stages, on every peer alike, so that a race one person leaves by wreck is
/// reached on purpose: `OAG_TEST_WRECK=<slot>` destroys that craft at
/// [`crate::host::CHEAT_AT`]. Part of [`presence`] because the host, a client's confirmed state
/// and the referee all pass through it before a tick. Built only with `test-cheats`.
#[cfg(feature = "test-cheats")]
fn staged_wreck(race: &mut Race) {
    if race.core.sim.world.tick != u64::from(crate::host::CHEAT_AT) {
        return;
    }
    let slot = std::env::var("OAG_TEST_WRECK")
        .ok()
        .and_then(|slot| slot.parse::<usize>().ok());
    if let Some(ship) = slot.and_then(|slot| race.core.sim.world.ships.get_mut(slot)) {
        ship.physics.craft_state = oag_physics::CraftState::Destroyed;
        ship.physics.state_timer = oag_physics::damage::DESTROYED_DURATION;
    }
}

/// The hash a prepared race starts from, which the client must reproduce to join: of its state,
/// or in a mixed room, where two copies of the circuit differ in a last bit, of its rules and
/// its field (`oag_raceplay::RaceSim::rules_hash`).
#[must_use]
pub fn fingerprint(race: &Race, params: &RaceParams) -> u64 {
    if mixed(params) {
        race.core.sim.rules_hash()
    } else {
        race.core.sim.state_hash()
    }
}

/// Whether the race seats another title of the family than the host's, so that the server's
/// state is sent and adopted.
#[must_use]
pub fn mixed(params: &RaceParams) -> bool {
    !params.family.is_empty()
}

/// Loads, starts and prepares the race `params` names, from `source`, and names
/// the title it opened. The server's path; the windowed client builds its race
/// through the game's own load (with [`options`]) and then calls [`prepare`].
///
/// The race is the simulation half on a headless view that carries the launch request a
/// recording writes, whether or not this build links a renderer: nothing here draws, and the
/// state hash is the same either way (`oag_raceplay`'s `view_independence_ground_truth`).
///
/// # Errors
///
/// Whatever `oag_raceplay::load_sim` refuses, a title other than `params.title` when that is
/// not empty, and a race that lists mods: this path holds none (the plain server, tests), so
/// loading it would run another race. A lobby's race child and referee load through
/// [`crate::server_mods::ServerMods::load_race`].
pub fn load(params: &RaceParams, source: &str) -> Result<(Box<Race>, &'static str)> {
    if !params.mods.is_empty() {
        let names: Vec<String> = params.mods.iter().map(|m| m.label()).collect();
        anyhow::bail!(
            "this machine holds no mods for a race that has {}",
            names.join(", ")
        );
    }
    load_with(params, source, None)
}

/// [`load`] for a machine that holds the race's listed mods, which mounts `mount`
/// ([`oag_raceplay::race_mods::mounting::race_mount`] of them).
///
/// # Errors
///
/// As [`load`], without the refusal of listed mods.
pub fn load_with(
    params: &RaceParams,
    source: &str,
    mount: Option<Mount>,
) -> Result<(Box<Race>, &'static str)> {
    let mut options = options(params, source)?;
    if let Some(mount) = mount {
        options.race_layering = Some(mount.layering);
        options.find_extensions = mount.modules;
    }
    let loaded = oag_raceplay::load_sim(&options).with_context(|| format!("loading {source}"))?;
    check_title(params, loaded.title.name)?;
    let title = loaded.title.name;
    // Boxed where it is made: a `Race` is 141 KB, and moved by value up an
    // unoptimised call chain its copies overflowed a test thread's 2 MiB stack.
    let view = oag_raceplay::ViewSetup::headless_on(&options, &loaded.circuit);
    let mut race = Box::new(Race::start(loaded.setup, view, loaded.modules));
    prepare(&mut race, params)?;
    Ok((race, title))
}

/// Refuses a title other than the server's, by name. A mixed room takes in the family's other
/// titles, and the load refuses one outside the family
/// (`oag_raceplay::Options::mixed_room`).
///
/// # Errors
///
/// The two titles differ.
pub fn check_title(params: &RaceParams, opened: &str) -> Result<()> {
    if !mixed(params) && !params.title.is_empty() && params.title != opened {
        return Err(anyhow!(sentences::other_title(
            format!("{:?}", params.title),
            format!("{opened:?}"),
        )));
    }
    Ok(())
}

/// Whether `circuit` is what a release of `params.title` reads for `params.track`, on a circuit
/// whose releases differ (`oag_title::Title::pressing_circuits`).
#[must_use]
pub fn known_circuit(params: &RaceParams, circuit: u64) -> bool {
    oag_source::title::ALL
        .iter()
        .filter(|title| params.title == title.name)
        .any(|title| {
            title
                .pressing_circuits
                .contains(&(params.track.as_str(), circuit))
        })
}

/// The race's final board in the wire's shape: the rows of `race.results()` with each person's
/// name from `names` (by slot, `None` or empty for a craft the AI flew). Empty before the
/// race has a result. The server sends this; a client builds its own the same way from its
/// confirmed state, and [`Board::same_race_as`] compares the two.
#[must_use]
pub fn final_board(race: &Race, names: &[Option<String>]) -> Board {
    let Some(board) = race.core.results() else {
        return Board::default();
    };
    let ships = &race.core.sim.world.ships;
    Board {
        rows: board
            .rows
            .iter()
            .map(|row| {
                let slot = usize::from(row.slot);
                BoardRow {
                    leg_points: 0,
                    total_points: 0,
                    place: row.place,
                    slot: row.slot,
                    name: if row.player {
                        names.get(slot).cloned().flatten().unwrap_or_default()
                    } else {
                        String::new()
                    },
                    laps: u16::try_from(row.laps_completed).unwrap_or(u16::MAX),
                    finish_ticks: row
                        .finish_tick
                        .map(|t| u32::try_from(t).unwrap_or(u32::MAX - 1)),
                    best_lap_ticks: row.best_lap_ticks,
                    eliminations: ships.get(slot).map_or(0, |ship| {
                        u16::try_from(ship.standing.kills).unwrap_or(u16::MAX)
                    }),
                }
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A room's zone target is a Zone Battle's launch option and a Zone room's race rule, never
    /// both.
    #[test]
    fn a_zone_target_goes_where_its_mode_reads_it() {
        let params = |mode: &str, zone_target| RaceParams {
            mode: mode.into(),
            difficulty: "elite".into(),
            scheme: "veteran".into(),
            zone_target,
            ..RaceParams::default()
        };
        let battle = params("zone_battle", 45);
        assert_eq!(options(&battle, "").unwrap().zone_battle_target, Some(45));
        assert_eq!(room(&battle).zone_target, None);
        assert_eq!(
            options(&params("zone_battle", 0), "")
                .unwrap()
                .zone_battle_target,
            None
        );
        let zone = params("zone", 45);
        assert_eq!(options(&zone, "").unwrap().zone_battle_target, None);
        assert_eq!(room(&zone).zone_target, Some(45));
    }

    /// Laps reach the race only in a mode that ends on laps: Speed Lap, Zone and Eliminator
    /// would end a race the original never ends.
    #[test]
    fn laps_are_set_only_for_a_mode_that_ends_on_laps() {
        use oag_race::Mode;
        assert_eq!(lap_count(Mode::SingleRace, 1), Some(1));
        assert_eq!(lap_count(Mode::SingleRace, 0), None);
        for mode in [Mode::SpeedLap, Mode::Zone, Mode::Eliminator] {
            assert_eq!(lap_count(mode, 5), None, "{mode:?}");
        }
    }

    /// Each seat's skin reaches that seat and no other: slot 0's as the race's own livery.
    #[test]
    fn each_seat_wears_its_own_skin() {
        let params = RaceParams {
            mode: "single_race".into(),
            difficulty: "elite".into(),
            scheme: "veteran".into(),
            teams: vec!["a".into(), "a".into(), "c".into()],
            liveries: vec!["livery2".into(), "livery3".into()],
            people: 3,
            ..RaceParams::default()
        };
        let options = options(&params, "x").expect("options");
        assert_eq!(options.livery.as_deref(), Some("livery2"));
        let worn: Vec<Option<&str>> = options
            .seat_picks
            .iter()
            .map(|pick| pick.livery.as_deref())
            .collect();
        assert_eq!(worn, [Some("livery3"), None]);
    }

    /// Every person flies their own team: seat 0 is the race's team, the rest are `seat_picks`
    /// in slot order, a seat that named none flies the default, and no seat is skipped.
    #[test]
    fn each_seat_flies_its_own_team() {
        let params = RaceParams {
            mode: "single_race".into(),
            difficulty: "elite".into(),
            scheme: "veteran".into(),
            team: "default".into(),
            teams: vec!["a".into(), String::new(), "c".into()],
            people: 3,
            ..RaceParams::default()
        };
        let options = options(&params, "x").expect("options");
        assert_eq!(options.team.as_deref(), Some("a"));
        let picks: Vec<&str> = options
            .seat_picks
            .iter()
            .map(|pick| pick.team.as_str())
            .collect();
        assert_eq!(picks, ["default", "c"]);
        // One person: no picks. No default and no choice: the title's own draw.
        let alone = RaceParams {
            people: 1,
            teams: Vec::new(),
            team: String::new(),
            ..params
        };
        let options = super::options(&alone, "x").expect("options");
        assert!(options.seat_picks.is_empty() && options.team.is_none());
    }
}
