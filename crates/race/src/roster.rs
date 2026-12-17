//! Which team flies each grid slot: Pulse's own AI roster draw, and the draw
//! for a roster of several craft a team ([`craft_for_slots`]).
//!
//! **Recovered off Pulse PSP, `RaceSession_DrawAiRoster` (`0x08821bd4`)**, which
//! the race-session constructor `RaceSession_Construct` calls on every launch, and
//! confirmed live on seven Single Race launches with three different player
//! teams - see `docs/ghidra/functions/psp-pulse-usa/grid.md`, "Which team
//! flies which slot, recovered". Confidence 85 for what was seen live (the
//! player's team never among the AI, every other team on the grid, the order
//! different on every launch), lower for the parts read statically only (the
//! swap below, seven of more than eight with the DLC packs mounted).
//!
//! The original, in order:
//!
//! 1. Takes the team catalogue - `Type="Race"` entries only, which
//!    `oag_raceplay::catalogue::teams` already filters - and drops the player's own
//!    team by exact name, any team whose name contains `Zone`, and any team
//!    not yet unlocked.
//! 2. Shuffles **every** eligible team with a naive swap,
//!    `for i in 0..n { swap(i, rand() % n) }` - not Fisher-Yates, and the bias
//!    that leaves is part of the law, so it is kept.
//! 3. Gives the first seven to the AI racers and the player the last racer
//!    index. This project's slot 0 is the player's, so the seven land on
//!    slots 1 to 7 in draw order.
//!
//! **What is this project's, not the original's:**
//!
//! - **The seed.** The original seeds `srand` from `sceKernelGetSystemTimeWide`,
//!   the wall clock, so a different grid every launch. The simulation may not
//!   read a clock (`docs/architecture/determinism.md`), so the draw takes the
//!   race seed through a generator of its own, salted by [`ROSTER_SALT`]
//!   (chosen, not measured). One seed, one grid: a replay rebuilds it and a
//!   Tournament's legs share it. The original's later legs appear to keep the
//!   first leg's roster too (`Tournament_Construct` reuses a per-racer cache
//!   on its non-first branch), but that path is not fully read.
//! - **The unlock filter is not applied.** It is assumed, not checked, that
//!   the caller's list holds only teams the player could race against.
//! - **A list shorter than the grid cycles.** The original loops forever
//!   collecting seven teams that do not exist; Pure and the PS2 set can be
//!   shorter than the grid, and a repeated livery beats a hang. Chosen, not
//!   measured, and the load report names the repeat.
//!
//! **Every title with one id per team draws this way.** Pulse is the only one
//! measured; Pure, HD and the rest have no rule of their own on record, so they
//! inherit Pulse's law rather than an invented ordering. A 2048-era pick on
//! 2048 or Omega takes [`craft_for_slots`] instead
//! (`docs/gameplay/2048-grid-field.md`).

/// Mixed into the race seed so the roster draw has a stream of its own and
/// moving it never shifts a value the world's generator hands out.
///
/// Chosen, not measured: the original's seed is the wall clock.
pub const ROSTER_SALT: u64 = 0x5245_4f52_4441_4d53;

/// Which team flies each grid slot, the player first.
///
/// `available` is the catalogue's own order, `seed` the race's own
/// (`oag_raceplay::Options::seed` resolved, `oag_raceplay::SEED` when unset). Deterministic in all three
/// inputs. An empty list, or one holding only the player, gives every slot
/// the player's team, which is what a source with no readable definition gets.
#[must_use]
pub fn teams_for_slots(player: &str, available: &[String], slots: usize, seed: u64) -> Vec<String> {
    let mut out = Vec::with_capacity(slots);
    out.push(player.to_string());
    let mut eligible: Vec<&String> = available
        .iter()
        .filter(|team| *team != player && !team.contains("Zone"))
        .collect();
    if eligible.is_empty() {
        out.resize(slots, player.to_string());
        return out;
    }
    shuffle(&mut eligible, seed);
    for slot in 1..slots {
        out.push(eligible[(slot - 1) % eligible.len()].clone());
    }
    out
}

/// The order a 2048 event with `m_bShuffleGameModeGrid` deals its authored craft in:
/// `grid[i]` trades places with `grid[rand % n]` for each of the first `n` slots, `n` the
/// number of authored entries (the original's naive swap, not Fisher-Yates, so its bias is
/// kept). Drawn on the roster's own stream off the race seed; the original's `rand` is not
/// matched, only its algorithm (`docs/gameplay/2048-grid-field.md`, "The shuffle").
pub fn shuffle_grid(grid: &mut [Option<String>], seed: u64) {
    let authored = grid.iter().flatten().count();
    let authored = authored.min(grid.len());
    shuffle(&mut grid[..authored], seed);
}

/// The draw for a roster whose teams each fly several craft: every other team
/// once before any team repeats, and a team that repeats takes a craft it has
/// not flown yet.
///
/// `teams` holds each team's craft ids, `own` the index of the player's team
/// among them and `player` the player's full id, which no other slot takes in
/// any case. `authored[i]`, where set, is slot `i + 1`'s: it keeps that slot,
/// no drawn slot takes its craft, and its team counts as flying already. Each
/// round is the teams flying the fewest craft; once every craft is flying the
/// craft start over. Chosen, not measured (`docs/gameplay/2048-grid-field.md`).
#[must_use]
pub fn craft_for_slots(
    player: &str,
    own: Option<usize>,
    teams: &[Vec<String>],
    authored: &[Option<String>],
    slots: usize,
    seed: u64,
) -> Vec<String> {
    let mut rng = oag_core::rng::Rng::new(seed ^ ROSTER_SALT);
    let authored = &authored[..authored.len().min(slots.saturating_sub(1))];
    let mut flying = vec![0; teams.len()];
    if let Some(count) = own.and_then(|own| flying.get_mut(own)) {
        *count += 1;
    }
    for id in authored.iter().flatten() {
        let team = teams
            .iter()
            .position(|craft| craft.iter().any(|c| c.eq_ignore_ascii_case(id)));
        if let Some(team) = team {
            flying[team] += 1;
        }
    }
    let taken = |id: &str| {
        id.eq_ignore_ascii_case(player)
            || authored
                .iter()
                .flatten()
                .any(|a| a.eq_ignore_ascii_case(id))
    };
    let mut craft: Vec<Vec<&String>> = teams
        .iter()
        .map(|team| {
            team.iter()
                .filter(|id| !taken(id) && !id.contains("Zone"))
                .collect()
        })
        .collect();
    for team in &mut craft {
        swap_each(team, || rng.next_u32());
    }
    let wanted = (1..slots)
        .filter(|slot| authored.get(slot - 1).is_none_or(Option::is_none))
        .count();
    let mut drawn = Vec::with_capacity(wanted);
    let mut used = vec![0; craft.len()];
    while drawn.len() < wanted {
        let open = |team: &usize| used[*team] < craft[*team].len();
        let Some(fewest) = (0..craft.len()).filter(open).map(|t| flying[t]).min() else {
            if craft.iter().all(Vec::is_empty) {
                drawn.resize(wanted, player.to_string());
            } else {
                used.fill(0);
            }
            continue;
        };
        let mut round: Vec<usize> = (0..craft.len())
            .filter(open)
            .filter(|&team| flying[team] == fewest)
            .collect();
        swap_each(&mut round, || rng.next_u32());
        for team in round.into_iter().take(wanted - drawn.len()) {
            drawn.push(craft[team][used[team]].clone());
            used[team] += 1;
            flying[team] += 1;
        }
    }
    let mut drawn = drawn.into_iter();
    let mut out = vec![player.to_string()];
    out.extend((1..slots).filter_map(|slot| {
        authored
            .get(slot - 1)
            .cloned()
            .flatten()
            .or_else(|| drawn.next())
    }));
    out
}

/// The original's shuffle off the roster's own generator.
fn shuffle<T>(items: &mut [T], seed: u64) {
    let mut rng = oag_core::rng::Rng::new(seed ^ ROSTER_SALT);
    swap_each(items, || rng.next_u32());
}

/// The original's swap: each index in turn trades places with `draw() % n`,
/// the remainder of an unsigned divide (`divu`/`mfhi` at `0x08821cd8`).
fn swap_each<T>(items: &mut [T], mut draw: impl FnMut() -> u32) {
    let n = items.len();
    let Ok(n32) = u32::try_from(n) else {
        return;
    };
    for i in 0..n {
        let j = (draw() % n32) as usize;
        items.swap(i, j);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The original's loop, written out: `0x812b4486`'s `rand() % n` swap per slot.
    fn dealt_by_hand(grid: &[&str], seed: u64) -> Vec<Option<String>> {
        let mut out: Vec<Option<String>> = grid.iter().map(|id| Some((*id).to_string())).collect();
        let mut rng = oag_core::rng::Rng::new(seed ^ ROSTER_SALT);
        let n = out.len();
        for i in 0..n {
            out.swap(i, rng.next_u32() as usize % n);
        }
        out
    }

    #[test]
    fn the_authored_grid_is_dealt_by_one_naive_swap_a_slot() {
        let ids = ["a", "b", "c", "d", "e", "f", "g"];
        let mut orders = std::collections::BTreeSet::new();
        for seed in 0..64 {
            let mut grid: Vec<Option<String>> =
                ids.iter().map(|id| Some((*id).to_string())).collect();
            shuffle_grid(&mut grid, seed);
            assert_eq!(grid, dealt_by_hand(&ids, seed), "seed {seed}");
            let mut sorted: Vec<&str> = grid.iter().flatten().map(String::as_str).collect();
            sorted.sort_unstable();
            assert_eq!(sorted, ids, "seed {seed} changed the field");
            orders.insert(grid);
        }
        assert!(orders.len() > 32, "{} orders", orders.len());
    }

    /// Only the authored count is dealt: an event that authors its first slot alone
    /// keeps it there, and the empty tail stays empty.
    #[test]
    fn a_grid_of_one_authored_craft_does_not_move_it() {
        for seed in 0..16 {
            let mut grid = vec![Some("a".to_string()), None, None];
            shuffle_grid(&mut grid, seed);
            assert_eq!(grid, [Some("a".to_string()), None, None]);
        }
    }

    fn ids(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_string()).collect()
    }

    fn pulse() -> Vec<String> {
        ids(&[
            "AG_Systems",
            "Assegai",
            "EGX",
            "Feisar",
            "Goteki",
            "Piranha",
            "Qirex",
            "Triakis",
        ])
    }

    /// Measured live on all seven launches: the player's team never flies an
    /// AI slot, and the other seven all do, exactly once.
    #[test]
    fn the_ai_are_every_other_team_and_never_the_players() {
        for seed in 0..64 {
            for player in pulse() {
                let slots = teams_for_slots(&player, &pulse(), 8, seed);
                assert_eq!(slots[0], player);
                let mut ai = slots[1..].to_vec();
                assert!(!ai.contains(&player), "seed {seed}: {slots:?}");
                ai.sort();
                let mut others: Vec<String> =
                    pulse().into_iter().filter(|t| *t != player).collect();
                others.sort();
                assert_eq!(ai, others, "seed {seed}");
            }
        }
    }

    /// The law that dropping the draw would lose: the order varies. A
    /// file-order fill puts the same team on slot 1 for every seed.
    #[test]
    fn every_other_team_reaches_the_first_ai_slot_across_seeds() {
        let mut seen: Vec<String> = (0..256)
            .map(|seed| teams_for_slots("Assegai", &pulse(), 8, seed)[1].clone())
            .collect();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), 7, "{seen:?}");
    }

    /// The swap itself, off scripted draws, so the salt and the generator stay
    /// out of it. Forward Fisher-Yates gives `a, b, c` for `[0, 0, 0]` and
    /// Durstenfeld `b, c, a`; the original's swap gives `c, a, b`. A draw past
    /// `n` pins the remainder against a multiply-shift reduction, which maps
    /// `4` to `0` where `4 % 3` is `1`.
    #[test]
    fn the_swap_is_the_originals_not_fisher_yates() {
        let scripted = |draws: &[u32]| {
            let mut items = ['a', 'b', 'c'];
            let mut draws = draws.iter().copied();
            swap_each(&mut items, || draws.next().expect("a draw per index"));
            items
        };
        assert_eq!(scripted(&[0, 0, 0]), ['c', 'a', 'b']);
        assert_eq!(scripted(&[4, 0, 0]), ['c', 'b', 'a']);
    }

    #[test]
    fn one_seed_is_one_grid() {
        for seed in [0, 1, 7, u64::MAX] {
            assert_eq!(
                teams_for_slots("Feisar", &pulse(), 8, seed),
                teams_for_slots("Feisar", &pulse(), 8, seed)
            );
        }
    }

    /// The DLC case: twelve teams, eleven eligible, seven race - and which
    /// seven is the draw's, so a team past the first seven in file order
    /// reaches the grid for some seed. Truncating in file order never would.
    #[test]
    fn with_more_teams_than_slots_a_late_team_can_race() {
        let mut twelve = pulse();
        twelve.extend(ids(&["Harimau", "Icaras", "Mirage", "Tigron"]));
        let late = ["Harimau", "Icaras", "Mirage", "Tigron"];
        let raced = (0..64).any(|seed| {
            teams_for_slots("AG_Systems", &twelve, 8, seed)
                .iter()
                .any(|team| late.contains(&team.as_str()))
        });
        assert!(raced);
        for seed in 0..64 {
            let slots = teams_for_slots("AG_Systems", &twelve, 8, seed);
            let mut unique = slots.clone();
            unique.sort();
            unique.dedup();
            assert_eq!(
                unique.len(),
                8,
                "no repeat while eleven are eligible: {slots:?}"
            );
        }
    }

    /// `RaceSession_IsTeamEligible` drops any name containing `Zone`,
    /// case-sensitively.
    #[test]
    fn a_zone_named_team_never_races() {
        let mut with_zone = pulse();
        with_zone.push("Zone".to_string());
        for seed in 0..32 {
            let slots = teams_for_slots("Feisar", &with_zone, 8, seed);
            assert!(!slots.iter().any(|t| t == "Zone"), "{slots:?}");
        }
    }

    /// The Pure and PS2 case, chosen rather than measured: a repeated livery
    /// beats the original's hang.
    #[test]
    fn a_short_list_cycles_through_every_other_team() {
        let slots = teams_for_slots("a", &ids(&["a", "b", "c"]), 6, 3);
        assert_eq!(slots[0], "a");
        assert!(slots[1..].iter().all(|t| t == "b" || t == "c"), "{slots:?}");
        assert_ne!(slots[1], slots[2], "both others before either repeats");
    }

    #[test]
    fn no_other_teams_means_the_whole_grid_wears_the_players_hull() {
        assert_eq!(teams_for_slots("a", &[], 4, 1), ids(&["a", "a", "a", "a"]));
        assert_eq!(
            teams_for_slots("a", &ids(&["a"]), 4, 1),
            ids(&["a", "a", "a", "a"])
        );
    }

    fn squads(teams: &[&str]) -> Vec<Vec<String>> {
        teams
            .iter()
            .map(|team| (1..=3).map(|craft| format!("{team}{craft}")).collect())
            .collect()
    }

    #[test]
    fn craft_rounds_fly_every_other_team_before_any_repeats() {
        let teams = squads(&["a", "b", "c", "d", "e"]);
        for seed in 0..64 {
            let slots = craft_for_slots("A2", Some(0), &teams, &[], 8, seed);
            let mut first: Vec<&str> = slots[1..5].iter().map(|id| &id[..1]).collect();
            first.sort_unstable();
            assert_eq!(first, ["b", "c", "d", "e"], "seed {seed}: {slots:?}");
            let mut unique: Vec<&String> = slots[1..].iter().collect();
            unique.sort();
            unique.dedup();
            assert_eq!(unique.len(), 7, "seed {seed}: {slots:?}");
            assert!(!slots[1..].iter().any(|id| id == "a2"), "{slots:?}");
        }
    }

    /// More slots than craft: the rounds start over instead of hanging.
    #[test]
    fn craft_rounds_start_over_once_every_craft_is_flying() {
        let teams = vec![ids(&["a1"]), ids(&["b1", "b2"])];
        let slots = craft_for_slots("a1", Some(0), &teams, &[], 6, 3);
        assert_eq!(slots.len(), 6);
        assert!(
            slots[1..].iter().all(|id| id == "b1" || id == "b2"),
            "{slots:?}"
        );
        assert_eq!(
            craft_for_slots("a1", Some(0), &[ids(&["a1"])], &[], 3, 3),
            ids(&["a1", "a1", "a1"])
        );
    }

    #[test]
    fn one_slot_is_just_the_player() {
        assert_eq!(teams_for_slots("a", &ids(&["a", "b"]), 1, 1), ids(&["a"]));
    }
}
